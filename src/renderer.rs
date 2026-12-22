use crate::config::{hex, Theme};
use crate::term::{Color, Shape, Term, BOLD, DIM, HIDDEN, INVERSE, ITALIC, STRIKE, UNDERLINE};
use bytemuck::{Pod, Zeroable};
use freetype::{face::LoadFlag, Face, Library};
use std::{collections::HashMap, path::PathBuf, sync::Arc};
use crate::desktop::fonts::find as fc;
use winit::window::Window;

const ATLAS: u32 = 2048;

fn responsive_present_mode(modes: &[wgpu::PresentMode]) -> wgpu::PresentMode {
    // Mailbox replaces queued stale frames without waiting for the next refresh.
    // Both choices are tear-free; FIFO is the universally supported fallback.
    if modes.contains(&wgpu::PresentMode::Mailbox) {
        wgpu::PresentMode::Mailbox
    } else {
        wgpu::PresentMode::Fifo
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Inst {
    pos: [f32; 2],
    size: [f32; 2],
    uv: [f32; 4],
    color: [f32; 4],
    kind: f32,
}

impl Inst {
    fn clip(&mut self, rect: [f32; 4]) {
        let [x, y] = self.pos;
        let [w, h] = self.size;
        if x >= rect[0] && y >= rect[1] && x + w <= rect[2] && y + h <= rect[3] { return; }
        let (left, top) = (x.max(rect[0]), y.max(rect[1]));
        let (right, bottom) = ((x + w).min(rect[2]), (y + h).min(rect[3]));
        if right <= left || bottom <= top || w <= 0. || h <= 0. {
            self.size = [0., 0.];
            return;
        }
        if self.kind != 0. {
            let [u0, v0, u1, v1] = self.uv;
            self.uv = [u0 + (u1-u0)*(left-x)/w, v0 + (v1-v0)*(top-y)/h,
                u0 + (u1-u0)*(right-x)/w, v0 + (v1-v0)*(bottom-y)/h];
        }
        self.pos = [left, top];
        self.size = [right-left, bottom-top];
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uni {
    screen: [f32; 2],
    atlas: [f32; 2],
    post: f32,
    pad: [f32; 3],
}

#[derive(Clone, Copy)]
struct Glyph {
    uv: [f32; 4],
    w: f32,
    h: f32,
    x: f32,
    y: f32,
}

pub struct PaneView<'a> {
    pub uid: u32,
    pub term: &'a Term,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub focused: bool,
    pub active: bool,
}

pub struct Frame<'a> {
    pub panes: Vec<PaneView<'a>>,
    pub dividers: Vec<[f32; 4]>,
    pub cursor_default: Shape,
    pub bold_as_bright: bool,
}

struct GpuImage {
    gen: u64,
    bind_group: wgpu::BindGroup,
    _tex: wgpu::Texture,
}

struct ImgDraw {
    key: u64,
    idx: usize,
    above: bool,
    rect: (u32, u32, u32, u32),
}

pub enum Target {
    Window(Arc<Window>),
    Offscreen,
}

pub struct Renderer {
    backend: GpuRenderer,
    pub cell_w: u32,
    pub cell_h: u32,
    pub opacity: f32,
}

impl Renderer {
    pub fn new(target: Target, size: (u32, u32), family: &str, pt: f32, scale: f64, height: f32) -> Self {
        let backend = GpuRenderer::new(target, size, family, pt, scale, height);
        let mut r = Self { backend, cell_w: 1, cell_h: 1, opacity: 1. };
        r.sync();
        r
    }
    fn sync(&mut self) {
        (self.cell_w, self.cell_h, self.opacity) =
            (self.backend.cell_w, self.backend.cell_h, self.backend.opacity);
    }
    pub fn set_font(&mut self, family: &str, pt: f32, scale: f64, height: f32) {
        self.backend.set_font(family, pt, scale, height);
        self.sync();
    }
    pub fn set_theme(&mut self, theme: &Theme, opacity: f32) {
        self.backend.set_theme(theme, opacity);
        self.sync();
    }
    pub fn theme_fg_bg(&self) -> ([u8; 3], [u8; 3]) {
        self.backend.theme_fg_bg()
    }
    pub fn resize(&mut self, width: u32, height: u32) {
        self.backend.resize(width, height);
    }
    pub fn build(&mut self, frame: &Frame) {
        self.backend.build(frame);
    }
    pub fn present(&mut self) {
        self.backend.present();
    }
    pub fn snapshot(&mut self) -> Vec<u8> {
        self.backend.snapshot()
    }
}

struct GpuRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: Option<wgpu::Surface<'static>>,
    pub sconf: wgpu::SurfaceConfiguration,
    post_alpha: bool,
    pub has_alpha: bool,
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    atlas_tex: wgpu::Texture,
    inst_buf: wgpu::Buffer,
    inst_cap: usize,
    insts: Vec<Inst>,
    bgl: wgpu::BindGroupLayout,
    lin_sampler: wgpu::Sampler,
    images: HashMap<u64, GpuImage>,
    layers: (usize, usize),
    img_draws: Vec<ImgDraw>,
    // fontes (FreeType sob demanda: só as faces realmente usadas ficam na memória)
    library: Library,
    faces: Vec<Face>,
    face_paths: Vec<(PathBuf, u32)>,
    style_faces: [Option<usize>; 4],
    attempted_style: [bool; 4],
    family: String,
    pub cell_w: u32,
    pub cell_h: u32,
    ascent: i32,
    px: u32,
    glyphs: HashMap<(char, u8), Option<Glyph>>,
    ax: u32,
    ay: u32,
    arow: u32,
    // tema
    palette: [[u8; 3]; 256],
    fg: [u8; 3],
    bg: [u8; 3],
    cursor_col: [u8; 3],
    sel_bg: [u8; 3],
    sel_fg: Option<[u8; 3]>,
    sel_opacity: f32,
    pub opacity: f32,
}

fn build_palette(th: &Theme) -> [[u8; 3]; 256] {
    let mut p = [[0u8; 3]; 256];
    for i in 0..8 {
        p[i] = th.normal.get(i).map(|s| hex(s)).unwrap_or([0, 0, 0]);
        p[i + 8] = th.bright.get(i).map(|s| hex(s)).unwrap_or(p[i]);
    }
    let lv = [0u8, 95, 135, 175, 215, 255];
    for i in 0..216 {
        p[16 + i] = [lv[i / 36], lv[(i / 6) % 6], lv[i % 6]];
    }
    for i in 0..24 {
        let v = (8 + i * 10) as u8;
        p[232 + i] = [v, v, v];
    }
    p
}

fn f3(c: [u8; 3], a: f32) -> [f32; 4] {
    [c[0] as f32 / 255.0 * a, c[1] as f32 / 255.0 * a, c[2] as f32 / 255.0 * a, a]
}

#[cfg(test)]
fn ansi_color_fixture() -> Term {
    let mut t = Term::new(16, 4, 0);
    t.cursor_visible = false;
    for color in 40..48 { t.advance(format!("\x1b[{color}m \x1b[0m").as_bytes()); }
    t.advance(b"\r\n");
    for color in 100..108 { t.advance(format!("\x1b[{color}m \x1b[0m").as_bytes()); }
    t.advance("\r\n\x1b[0;31m█\x1b[1;31m█\x1b[38;2;18;52;86m█\x1b[0m\r\n\x1b[48;2;18;52;86m ".as_bytes());
    t
}

#[cfg(test)]
fn assert_ansi_colors(pixels: &[u8], width: usize, cell: (u32,u32), theme: &Theme) {
    let sample = |col: usize, row: usize| {
        let at = ((row * cell.1 as usize + cell.1 as usize / 2) * width
            + col * cell.0 as usize + cell.0 as usize / 2) * 4;
        &pixels[at..at+4]
    };
    for i in 0..8 {
        let normal = hex(&theme.normal[i]);
        let bright = hex(&theme.bright[i]);
        assert_eq!(sample(i,0), &[normal[0],normal[1],normal[2],255]);
        assert_eq!(sample(i,1), &[bright[0],bright[1],bright[2],255]);
    }
    assert_eq!(&sample(0,2)[..3], &hex(&theme.normal[1]));
    assert_eq!(&sample(1,2)[..3], &hex(&theme.bright[1]));
    assert_eq!(sample(2,2), &[18,52,86,255]);
    assert_eq!(sample(0,3), &[18,52,86,255]);
}

impl GpuRenderer {
    pub fn new(target: Target, size: (u32, u32), family: &str, font_pt: f32, scale: f64, line_height: f32) -> GpuRenderer {
        crate::desktop::trace("initialize graphics");
        let backends = match std::env::var("KYOT_GPU_BACKEND").as_deref() {
            Ok("vulkan") => wgpu::Backends::VULKAN,
            Ok("all") => wgpu::Backends::all(),
            Ok("gl") => wgpu::Backends::GL,
            Ok("metal") => wgpu::Backends::METAL,
            Ok("dx12") => wgpu::Backends::DX12,
            _ => wgpu::Backends::PRIMARY | wgpu::Backends::GL,
        };
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..Default::default()
        });
        let surface = match &target {
            Target::Window(w) => Some(instance.create_surface(w.clone()).expect("surface")),
            Target::Offscreen => None,
        };
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: surface.as_ref(),
            force_fallback_adapter: false,
        }))
        .expect("nenhuma GPU/driver Vulkan ou GL encontrado");
        crate::desktop::trace(&format!("adapter: {:?}", adapter.get_info()));
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("kyot"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            },
            None,
        ))
        .expect("device");
        crate::desktop::trace("graphics device ready");

        let (format, alpha_mode, post_alpha, has_alpha, present_mode) = if let Some(s) = &surface {
            let caps = s.get_capabilities(&adapter);
            let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).unwrap_or(caps.formats[0]);
            let (am, post, has) = if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::PreMultiplied) {
                (wgpu::CompositeAlphaMode::PreMultiplied, false, true)
            } else if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::PostMultiplied) {
                (wgpu::CompositeAlphaMode::PostMultiplied, true, true)
            } else if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::Inherit) {
                (wgpu::CompositeAlphaMode::Inherit, false, true)
            } else {
                (caps.alpha_modes[0], false, false)
            };
            (format, am, post, has, responsive_present_mode(&caps.present_modes))
        } else {
            (wgpu::TextureFormat::Rgba8Unorm, wgpu::CompositeAlphaMode::Auto, false, true, wgpu::PresentMode::Fifo)
        };
        let sconf = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.0.max(1),
            height: size.1.max(1),
            present_mode,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 1,
        };
        if let Some(s) = &surface {
            s.configure(&device, &sconf);
        }

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kyot-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let atlas_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atlas"),
            size: wgpu::Extent3d { width: ATLAS, height: ATLAS, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let atlas_view = atlas_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let lin_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniform"),
            size: std::mem::size_of::<Uni>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&atlas_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });
        let attrs = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x4, 4 => Float32];
        let blend = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kyot-pipeline"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs",
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Inst>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attrs,
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs",
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
        });
        let inst_cap = 4096;
        let inst_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instances"),
            size: (inst_cap * std::mem::size_of::<Inst>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let mut r = GpuRenderer {
            device,
            queue,
            surface,
            sconf,
            post_alpha,
            has_alpha,
            pipeline,
            bind_group,
            uniform,
            atlas_tex,
            inst_buf,
            inst_cap,
            insts: Vec::new(),
            bgl,
            lin_sampler,
            images: HashMap::new(),
            layers: (0, 0),
            img_draws: vec![],
            library: Library::init().expect("FreeType"),
            faces: vec![],
            face_paths: vec![],
            style_faces: [None; 4],
            attempted_style: [false; 4],
            family: family.into(),
            cell_w: 8,
            cell_h: 16,
            ascent: 13,
            px: 16,
            glyphs: HashMap::new(),
            ax: 1,
            ay: 1,
            arow: 0,
            palette: [[0; 3]; 256],
            fg: [255; 3],
            bg: [0; 3],
            cursor_col: [255; 3],
            sel_bg: [80; 3],
            sel_fg: None,
            sel_opacity: 1.0,
            opacity: 1.0,
        };
        crate::desktop::trace("load system fonts");
        r.set_font(family, font_pt, scale, line_height);
        crate::desktop::trace("renderer ready");
        r
    }

    fn load_face(&mut self, path: PathBuf, index: u32) -> Option<usize> {
        if let Some(i) = self.face_paths.iter().position(|p| *p == (path.clone(), index)) { return Some(i); }
        let face = self.library.new_face(&path, index as isize).ok()?;
        face.set_pixel_sizes(0, self.px).ok()?;
        self.face_paths.push((path, index));
        self.faces.push(face);
        Some(self.faces.len() - 1)
    }

    fn style_face(&mut self, style: usize) -> usize {
        if !self.attempted_style[style] {
            self.attempted_style[style] = true;
            let suffix = ["", ":bold", ":italic", ":bold:italic"][style];
            let found = if std::path::Path::new(&self.family).is_absolute() {
                Some((PathBuf::from(&self.family), 0, String::new()))
            } else {
                fc(&format!("{}{suffix}", self.family))
            };
            self.style_faces[style] = found.and_then(|(path, index, _)| self.load_face(path, index));
            if style == 0 && self.style_faces[0].is_none() {
                for p in [
                    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
                    "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
                    "/usr/share/fonts/dejavu/DejaVuSansMono.ttf",
                ] {
                    if let Some(i) = self.load_face(PathBuf::from(p), 0) {
                        self.style_faces[0] = Some(i);
                        break;
                    }
                }
            }
            if style == 0 && self.style_faces[0].is_none() {
                eprintln!("kyot: nenhuma fonte monoespaçada encontrada (instale fonts-dejavu-core)");
                std::process::exit(1);
            }
        }
        self.style_faces[style].or(self.style_faces[0]).expect("fonte monoespaçada")
    }

    pub fn set_font(&mut self, family: &str, pt: f32, scale: f64, line_height: f32) {
        let px = (pt * 96.0 / 72.0 * scale as f32).round().max(6.0) as u32;
        let family_changed = self.family != family || self.faces.is_empty();
        if family_changed {
            self.family = family.into();
            self.faces.clear();
            self.face_paths.clear();
            self.style_faces = [None; 4];
            self.attempted_style = [false; 4];
        }
        if family_changed || self.px != px {
            self.glyphs.clear();
            self.ax = 1;
            self.ay = 1;
            self.arow = 0;
            self.px = px;
            for face in &mut self.faces { let _ = face.set_pixel_sizes(0, px); }
        }
        let i = self.style_face(0);
        let (cell_w, cell_h, ascent) = {
            let face = &mut self.faces[i];
            face.load_char('0' as usize, LoadFlag::DEFAULT).expect("font metrics");
            let cw = ((face.glyph().advance().x + 32) / 64).max(1) as u32;
            let metrics = face.size_metrics().expect("font size");
            let ch = ((metrics.height as f32 / 64.0) * line_height).round().max(1.0) as u32;
            let asc = (metrics.ascender / 64) as i32
                + ((ch as i32 - ((metrics.ascender - metrics.descender) / 64) as i32) / 2);
            (cw, ch, asc)
        };
        self.cell_w = cell_w;
        self.cell_h = cell_h;
        self.ascent = ascent;
    }

    pub fn set_theme(&mut self, th: &Theme, opacity: f32) {
        self.palette = build_palette(th);
        self.fg = hex(&th.foreground);
        self.bg = hex(&th.background);
        self.cursor_col = hex(&th.cursor);
        self.sel_bg = hex(&th.selection_background);
        self.sel_fg = if th.selection_foreground.trim().is_empty() { None } else { Some(hex(&th.selection_foreground)) };
        self.sel_opacity = th.selection_opacity.unwrap_or(1.0).clamp(0.0, 1.0);
        self.opacity = if self.has_alpha { opacity.clamp(0.0, 1.0) } else { 1.0 };
    }

    pub fn theme_fg_bg(&self) -> ([u8; 3], [u8; 3]) {
        (self.fg, self.bg)
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if self.sconf.width == w.max(1) && self.sconf.height == h.max(1) { return; }
        self.sconf.width = w.max(1);
        self.sconf.height = h.max(1);
        if let Some(s) = &self.surface {
            s.configure(&self.device, &self.sconf);
        }
    }

    // ---------- glifos ----------
    fn glyph(&mut self, ch: char, style: u8) -> Option<Glyph> {
        if let Some(g) = self.glyphs.get(&(ch, style)) {
            return *g;
        }
        let g = self.rasterize(ch, style);
        self.glyphs.insert((ch, style), g);
        g
    }

    fn rasterize(&mut self, ch: char, style: u8) -> Option<Glyph> {
        let mut fi = self.style_face(style as usize);
        if self.faces[fi].get_char_index(ch as usize).is_none() {
            if let Some(found) = self.faces.iter().position(|face| face.get_char_index(ch as usize).is_some()) {
                fi = found;
            } else if self.faces.len() < 12 {
                if let Some((path, index, _)) = fc(&format!("{}:charset={:x}", self.family, ch as u32)) {
                    if let Some(found) = self.load_face(path, index) { fi = found; }
                }
            }
        }
        let (w, h, left, top, bmp) = {
            let face = &mut self.faces[fi];
            if face.get_char_index(ch as usize).is_none() { return None; }
            face.load_char(ch as usize, LoadFlag::RENDER | LoadFlag::TARGET_NORMAL).ok()?;
            let glyph = face.glyph();
            let bitmap = glyph.bitmap();
            let (width, height) = (bitmap.width().max(0) as usize, bitmap.rows().max(0) as usize);
            if width == 0 || height == 0 { return None; }
            let pitch = bitmap.pitch();
            let mut data = Vec::with_capacity(width * height);
            // FreeType may use padded or upside-down rows.
            for y in 0..height {
                let row = if pitch < 0 { height - 1 - y } else { y };
                let start = row * pitch.unsigned_abs() as usize;
                let source = bitmap.buffer();
                for x in 0..width {
                    let value = match bitmap.pixel_mode() {
                        Ok(freetype::bitmap::PixelMode::Mono) => {
                            if source.get(start + x / 8).copied().unwrap_or(0) & (0x80 >> (x % 8)) != 0 { 255 } else { 0 }
                        }
                        _ => source.get(start + x).copied().unwrap_or(0),
                    };
                    data.push(value);
                }
            }
            (width as u32, height as u32, glyph.bitmap_left(), glyph.bitmap_top(), data)
        };
        if self.ax + w + 1 > ATLAS {
            self.ax = 1;
            self.ay += self.arow + 1;
            self.arow = 0;
        }
        if self.ay + h + 1 > ATLAS {
            // atlas cheio: recomeça (glifos já emitidos neste frame podem sair errados uma vez)
            self.glyphs.clear();
            self.ax = 1;
            self.ay = 1;
            self.arow = 0;
        }
        let (x, y) = (self.ax, self.ay);
        self.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &self.atlas_tex,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &bmp,
            wgpu::ImageDataLayout { offset: 0, bytes_per_row: Some(w), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.ax += w + 1;
        self.arow = self.arow.max(h);
        let a = ATLAS as f32;
        Some(Glyph {
            uv: [x as f32 / a, y as f32 / a, (x + w) as f32 / a, (y + h) as f32 / a],
            w: w as f32,
            h: h as f32,
            x: left as f32,
            y: self.ascent as f32 - top as f32,
        })
    }

    // ---------- montagem do frame ----------
    fn color(&self, c: Color, default: [u8; 3], bright: bool) -> [u8; 3] {
        match c {
            Color::Default => default,
            Color::Idx(i) => self.palette[if bright && i < 8 { i + 8 } else { i } as usize],
            Color::Rgb(r, g, b) => [r, g, b],
        }
    }

    fn quad(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        self.insts.push(Inst { pos: [x, y], size: [w, h], uv: [0.0; 4], color, kind: 0.0 });
    }

    fn build_pane(&mut self, t: &Term, ox: f32, oy: f32, focused: bool, bold_as_bright: bool, cursor_default: Shape, overlay: bool, bgs: &mut Vec<Inst>, fgs: &mut Vec<Inst>) {
        let (cw, ch) = (self.cell_w as f32, self.cell_h as f32);
        let op = self.opacity;
        // O painel de aparência acompanha a opacidade da janela também nos
        // fundos explícitos (ex.: linha selecionada).
        let fixed_alpha = if overlay { op } else { 1.0 };
        let thick = (self.px as f32 / 14.0).round().max(1.0);
        let scrolled = t.scroll_off > 0;

        for r in 0..t.rows {
            let row = t.display_row(r);
            let abs = t.display_abs(r);
            let y = oy + r as f32 * ch;
            let mut run: Option<(usize, [u8; 3], f32)> = None; // (início, cor, alpha)
            let mut c = 0;
            while c < t.cols.min(row.len()) {
                let cell = row[c];
                if cell.wide == 2 {
                    c += 1;
                    continue;
                }
                let span = if cell.wide == 1 { 2 } else { 1 };
                let selected = t.selected(abs, c);
                let is_cursor = !scrolled && t.cursor_visible && focused && r == t.cy && (c == t.cx || (span == 2 && c + 1 == t.cx));
                let bright = bold_as_bright && cell.attrs & BOLD != 0;
                let mut fg = self.color(cell.fg, self.fg, bright);
                let mut bgc = self.color(cell.bg, self.bg, false);
                let mut default_bg = cell.bg == Color::Default;
                // Window opacity affects the default background, not explicit
                // ANSI/RGB swatches or an application's coloured UI surfaces.
                let mut alpha = if default_bg { op } else { 1.0 };
                if cell.attrs & INVERSE != 0 {
                    std::mem::swap(&mut fg, &mut bgc);
                    default_bg = false;
                    alpha = fixed_alpha;
                }
                if cell.attrs & DIM != 0 {
                    for k in 0..3 {
                        fg[k] = ((fg[k] as f32) * 0.65 + (bgc[k] as f32) * 0.35) as u8;
                    }
                }
                if selected {
                    // Keep explicit application/ANSI backgrounds under the
                    // translucent selection. Default backgrounds are already
                    // drawn by the window's background quad.
                    if self.sel_opacity < 1.0 && !default_bg {
                        bgs.push(Inst {
                            pos: [ox + c as f32 * cw, y],
                            size: [span as f32 * cw, ch], uv: [0.0; 4],
                            color: f3(bgc, alpha), kind: 0.0,
                        });
                    }
                    bgc = self.sel_bg;
                    if let Some(sf) = self.sel_fg {
                        fg = sf;
                    }
                    default_bg = false;
                    alpha = self.sel_opacity * fixed_alpha;
                }
                let shape = t.cursor_shape.unwrap_or(cursor_default);
                if is_cursor && shape == Shape::Block {
                    bgc = self.cursor_col;
                    fg = self.bg;
                    default_bg = false;
                    alpha = fixed_alpha;
                }
                if cell.attrs & HIDDEN != 0 {
                    fg = bgc;
                }
                // fundo (agrupa células vizinhas de mesma cor)
                if default_bg {
                    if let Some((s, col, a)) = run.take() {
                        bgs.push(Inst { pos: [ox + s as f32 * cw, y], size: [(c - s) as f32 * cw, ch], uv: [0.0; 4], color: f3(col, a), kind: 0.0 });
                    }
                } else {
                    match run {
                        Some((s, col, a)) if col == bgc && (a - alpha).abs() < 0.001 => run = Some((s, col, a)),
                        Some((s, col, a)) => {
                            bgs.push(Inst { pos: [ox + s as f32 * cw, y], size: [(c - s) as f32 * cw, ch], uv: [0.0; 4], color: f3(col, a), kind: 0.0 });
                            run = Some((c, bgc, alpha));
                        }
                        None => run = Some((c, bgc, alpha)),
                    }
                }
                let x = ox + c as f32 * cw;
                let ncells = span as f32;
                // texto
                if cell.ch != ' ' && cell.attrs & HIDDEN == 0 {
                    let style = (cell.attrs & BOLD != 0) as u8 | (((cell.attrs & ITALIC != 0) as u8) << 1);
                    if let Some(rs) = box_rects(cell.ch, cw * ncells, ch, thick) {
                        for (x0, y0, x1, y1) in rs {
                            fgs.push(Inst {
                                pos: [x + x0, y + y0],
                                size: [x1 - x0, y1 - y0],
                                uv: [0.0; 4],
                                color: f3(fg, 1.0),
                                kind: 0.0,
                            });
                        }
                    } else if let Some(rects) = block_rects(cell.ch) {
                        for (x0, y0, x1, y1, a) in rects {
                            fgs.push(Inst {
                                pos: [x + x0 * cw, y + y0 * ch],
                                size: [(x1 - x0) * cw, (y1 - y0) * ch],
                                uv: [0.0; 4],
                                color: f3(fg, a),
                                kind: 0.0,
                            });
                        }
                    } else if let Some(g) = self.glyph(cell.ch, style) {
                        fgs.push(Inst {
                            pos: [x + g.x, y + g.y],
                            size: [g.w, g.h],
                            uv: g.uv,
                            color: f3(fg, 1.0),
                            kind: 1.0,
                        });
                    }
                }
                if cell.attrs & UNDERLINE != 0 {
                    fgs.push(Inst { pos: [x, y + ch - thick - 1.0], size: [cw * ncells, thick], uv: [0.0; 4], color: f3(fg, 1.0), kind: 0.0 });
                }
                if cell.attrs & STRIKE != 0 {
                    fgs.push(Inst { pos: [x, y + (ch / 2.0).floor()], size: [cw * ncells, thick], uv: [0.0; 4], color: f3(fg, 1.0), kind: 0.0 });
                }
                // cursor não-bloco
                if !scrolled && t.cursor_visible && r == t.cy && c == t.cx {
                    let cc = f3(self.cursor_col, 1.0);
                    if !focused {
                        let tk = thick.max(1.0);
                        fgs.push(Inst { pos: [x, y], size: [cw, tk], uv: [0.0; 4], color: cc, kind: 0.0 });
                        fgs.push(Inst { pos: [x, y + ch - tk], size: [cw, tk], uv: [0.0; 4], color: cc, kind: 0.0 });
                        fgs.push(Inst { pos: [x, y], size: [tk, ch], uv: [0.0; 4], color: cc, kind: 0.0 });
                        fgs.push(Inst { pos: [x + cw - tk, y], size: [tk, ch], uv: [0.0; 4], color: cc, kind: 0.0 });
                    } else if shape == Shape::Beam {
                        fgs.push(Inst { pos: [x, y], size: [(thick * 1.5).max(2.0), ch], uv: [0.0; 4], color: cc, kind: 0.0 });
                    } else if shape == Shape::Underline {
                        fgs.push(Inst { pos: [x, y + ch - thick * 2.0], size: [cw, thick * 2.0], uv: [0.0; 4], color: cc, kind: 0.0 });
                    }
                }
                c += span;
            }
            if let Some((s, col, a)) = run.take() {
                let end = t.cols.min(row.len());
                bgs.push(Inst { pos: [ox + s as f32 * cw, y], size: [(end - s) as f32 * cw, ch], uv: [0.0; 4], color: f3(col, a), kind: 0.0 });
            }
        }
    }

    pub fn build(&mut self, f: &Frame) {
        self.insts.clear();
        let (w, h) = (self.sconf.width as f32, self.sconf.height as f32);
        let (bg, op) = (self.bg, self.opacity);
        self.quad(0.0, 0.0, w, h, f3(bg, op));
        let mut bgs: Vec<Inst> = vec![];
        let mut fgs: Vec<Inst> = vec![];
        let multi = f.panes.len() > 1;
        // O painel de aparência (uid u32::MAX) é desenhado por cima de todo o
        // texto dos terminais; por isso o fundo dele entra na camada de frente.
        let mut overlay: Option<(Vec<Inst>, Vec<Inst>)> = None;
        for pv in &f.panes {
            let is_overlay = pv.uid == u32::MAX;
            let mut obgs: Vec<Inst> = vec![];
            let mut ofgs: Vec<Inst> = vec![];
            let (bg_start, fg_start) = if is_overlay { (0, 0) } else { (bgs.len(), fgs.len()) };
            let (tb, tf) = if is_overlay { (&mut obgs, &mut ofgs) } else { (&mut bgs, &mut fgs) };
            self.build_pane(pv.term, pv.x, pv.y, pv.focused, f.bold_as_bright, f.cursor_default, is_overlay, tb, tf);
            // Text and backgrounds need pane clipping too, not only image textures.
            let clip = [pv.x, pv.y, pv.x + pv.w, pv.y + pv.h];
            if is_overlay {
                for inst in obgs.iter_mut().chain(ofgs.iter_mut()) {
                    inst.clip(clip);
                }
                overlay = Some((obgs, ofgs));
            } else {
                for inst in bgs[bg_start..].iter_mut().chain(fgs[fg_start..].iter_mut()) {
                    inst.clip(clip);
                }
                if multi && !pv.active {
                    fgs.push(Inst { pos: [pv.x, pv.y], size: [pv.w, pv.h], uv: [0.0; 4], color: f3(bg, 0.30), kind: 0.0 });
                }
            }
        }
        let fgc = self.fg;
        for d in &f.dividers {
            fgs.push(Inst { pos: [d[0], d[1]], size: [d[2], d[3]], uv: [0.0; 4], color: f3(fgc, 0.35), kind: 0.0 });
        }
        if let Some((ob, of)) = overlay {
            fgs.extend(ob);
            fgs.extend(of);
        }
        self.insts.extend(bgs);
        let bg_end = self.insts.len();
        self.insts.extend(fgs);
        let fg_end = self.insts.len();
        self.layers = (bg_end, fg_end);

        // imagens (KGP), por painel
        self.img_draws.clear();
        let ch = self.cell_h as f32;
        let mut valid: std::collections::HashSet<u64> = Default::default();
        for pv in &f.panes {
            for id in pv.term.images.keys() {
                valid.insert(((pv.uid as u64) << 32) | *id as u64);
            }
        }
        self.images.retain(|k, _| valid.contains(k));
        for pv in &f.panes {
            let t = pv.term;
            let base = t.sb_len() as isize - t.scroll_off.min(t.sb_len()) as isize;
            let mut vis: Vec<&crate::term::Placement> = t.placements.iter().filter(|p| p.alt == t.alt).collect();
            vis.sort_by_key(|p| p.z);
            for p in vis {
                let row = p.abs - base;
                if row + p.rows as isize <= 0 || row >= t.rows as isize {
                    continue;
                }
                let img = match t.images.get(&p.image) {
                    Some(i) => i,
                    None => continue,
                };
                let key = ((pv.uid as u64) << 32) | p.image as u64;
                self.ensure_image(key, img);
                let (sx, sy, sw, sh) = p.src;
                let (iw, ih) = (img.w as f32, img.h as f32);
                let (dx, dw, dh) = p.geometry(t.cols, t.rows, (self.cell_w, self.cell_h));
                let idx = self.insts.len();
                self.insts.push(Inst {
                    pos: [pv.x + dx, pv.y + row as f32 * ch],
                    size: [dw, dh],
                    uv: [sx as f32 / iw, sy as f32 / ih, (sx + sw) as f32 / iw, (sy + sh) as f32 / ih],
                    color: [1.0, 1.0, 1.0, 1.0],
                    kind: 2.0,
                });
                let (sw_, sh_) = (self.sconf.width, self.sconf.height);
                let rx = (pv.x.max(0.0) as u32).min(sw_.saturating_sub(1));
                let ry = (pv.y.max(0.0) as u32).min(sh_.saturating_sub(1));
                let rw = (pv.w as u32).max(1).min(sw_ - rx);
                let rh = (pv.h as u32).max(1).min(sh_ - ry);
                self.img_draws.push(ImgDraw { key, idx, above: p.z >= 0, rect: (rx, ry, rw, rh) });
            }
        }
    }

    fn ensure_image(&mut self, key: u64, img: &crate::term::Image) {
        if let Some(g) = self.images.get(&key) {
            if g.gen == img.gen {
                return;
            }
        }
        let max = self.device.limits().max_texture_dimension_2d.min(8192);
        let (mut w, mut h) = (img.w, img.h);
        let mut owned: Option<Vec<u8>> = None;
        if w > max || h > max {
            let sc = (max as f32 / w.max(h) as f32).min(1.0);
            let (nw, nh) = (((w as f32 * sc) as u32).max(1), ((h as f32 * sc) as u32).max(1));
            if let Some(buf) = image::ImageBuffer::<image::Rgba<u8>, Vec<u8>>::from_raw(w, h, img.rgba.clone()) {
                let r = image::imageops::resize(&buf, nw, nh, image::imageops::FilterType::Triangle);
                w = nw;
                h = nh;
                owned = Some(r.into_raw());
            }
        }
        let data: &[u8] = owned.as_deref().unwrap_or(&img.rgba);
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("img"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::ImageCopyTexture { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            data,
            wgpu::ImageDataLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.lin_sampler) },
            ],
        });
        self.images.insert(key, GpuImage { gen: img.gen, bind_group, _tex: tex });
    }

    // ---------- desenho ----------
    fn upload(&mut self) {
        if self.insts.len() > self.inst_cap {
            self.inst_cap = self.insts.len().next_power_of_two();
            self.inst_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("instances"),
                size: (self.inst_cap * std::mem::size_of::<Inst>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        self.queue.write_buffer(&self.inst_buf, 0, bytemuck::cast_slice(&self.insts));
        let u = Uni {
            screen: [self.sconf.width as f32, self.sconf.height as f32],
            atlas: [ATLAS as f32, ATLAS as f32],
            post: if self.post_alpha { 1.0 } else { 0.0 },
            pad: [0.0; 3],
        };
        self.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
    }

    fn encode(&mut self, view: &wgpu::TextureView) -> wgpu::CommandEncoder {
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let (bg_end, fg_end) = self.layers;
            let full = (self.sconf.width, self.sconf.height);
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, self.inst_buf.slice(..));
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.draw(0..6, 0..bg_end as u32);
            for d in self.img_draws.iter().filter(|d| !d.above) {
                if let Some(g) = self.images.get(&d.key) {
                    pass.set_bind_group(0, &g.bind_group, &[]);
                    pass.set_scissor_rect(d.rect.0, d.rect.1, d.rect.2, d.rect.3);
                    pass.draw(0..6, d.idx as u32..d.idx as u32 + 1);
                }
            }
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_scissor_rect(0, 0, full.0, full.1);
            pass.draw(0..6, bg_end as u32..fg_end as u32);
            for d in self.img_draws.iter().filter(|d| d.above) {
                if let Some(g) = self.images.get(&d.key) {
                    pass.set_bind_group(0, &g.bind_group, &[]);
                    pass.set_scissor_rect(d.rect.0, d.rect.1, d.rect.2, d.rect.3);
                    pass.draw(0..6, d.idx as u32..d.idx as u32 + 1);
                }
            }
        }
        enc
    }

    pub fn present(&mut self) {
        self.upload();
        let surface = match self.surface.take() {
            Some(s) => s,
            None => return,
        };
        match surface.get_current_texture() {
            Ok(frame) => {
                let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
                let enc = self.encode(&view);
                self.queue.submit(Some(enc.finish()));
                frame.present();
            }
            Err(wgpu::SurfaceError::Lost) | Err(wgpu::SurfaceError::Outdated) => {
                surface.configure(&self.device, &self.sconf);
            }
            Err(e) => eprintln!("kyot: erro de superfície: {e:?}"),
        }
        self.surface = Some(surface);
    }

    /// Renderiza fora da tela e devolve RGBA (pré-multiplicado).
    pub fn snapshot(&mut self) -> Vec<u8> {
        self.upload();
        let (w, h) = (self.sconf.width, self.sconf.height);
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.sconf.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let mut enc = self.encode(&view);
        let padded = (w * 4 + 255) / 256 * 256;
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (padded * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        enc.copy_texture_to_buffer(
            wgpu::ImageCopyTexture { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::ImageCopyBuffer {
                buffer: &buf,
                layout: wgpu::ImageDataLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit(Some(enc.finish()));
        let slice = buf.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device.poll(wgpu::Maintain::Wait);
        let data = slice.get_mapped_range();
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            let s = (y * padded) as usize;
            out.extend_from_slice(&data[s..s + (w * 4) as usize]);
        }
        out
    }
}

/// Blocos Unicode (▀ ▄ █ ▌ ▐ ░ ▒ ▓...) desenhados como retângulos pra não ter fresta entre células.
#[cfg(test)]
mod tests {
    #[test]
    fn presentation_prefers_mailbox_with_safe_fifo_fallback() {
        use wgpu::PresentMode::*;
        assert_eq!(super::responsive_present_mode(&[Fifo, Mailbox]), Mailbox);
        assert_eq!(super::responsive_present_mode(&[Fifo]), Fifo);
        assert_eq!(super::responsive_present_mode(&[]), Fifo);
    }

    use super::*;

    #[test]
    #[ignore = "requires a graphics adapter and system fonts"]
    fn classic_selection_is_a_thirty_percent_white_layer_preserving_text_colors() {
        let mut r = GpuRenderer::new(Target::Offscreen, (100, 50), "monospace", 12., 1., 1.);
        r.set_theme(&Theme::default(), 0.2);
        let (cw, ch) = (r.cell_w, r.cell_h);
        let (w, h) = (4 * cw, ch);
        r.resize(w, h);
        let mut term = Term::new(4, 1, 0);
        term.cursor_visible = false;
        term.advance("\x1b[31m█ █".as_bytes());
        term.sel = Some(((0, 0), (0, 1)));
        r.build(&Frame { panes: vec![PaneView { uid: 0, term: &term,
            x: 0., y: 0., w: w as f32, h: h as f32, focused: false, active: true }],
            dividers: vec![], cursor_default: Shape::Block, bold_as_bright: true });
        let pixels = r.snapshot();
        let at = |col: u32| ((ch / 2 * w + col * cw + cw / 2) * 4) as usize;
        assert_eq!(&pixels[at(0)..at(0) + 4], &[205, 0, 0, 255]);
        let selected = &pixels[at(1)..at(1) + 4];
        // White at 0.3 over a black background at 0.2: premultiplied
        // RGB = 0.3 and total alpha = 0.3 + 0.2 * 0.7 = 0.44.
        for channel in &selected[..3] { assert!((76..=77).contains(channel), "{selected:?}"); }
        assert!((111..=113).contains(&selected[3]), "{selected:?}");
        assert_eq!(&pixels[at(2)..at(2) + 4], &[205, 0, 0, 255]);

        term.advance(b"\x1b[4G\x1b[44m ");
        term.sel = Some(((0, 3), (0, 3)));
        r.build(&Frame { panes: vec![PaneView { uid: 0, term: &term,
            x: 0., y: 0., w: w as f32, h: h as f32, focused: false, active: true }],
            dividers: vec![], cursor_default: Shape::Block, bold_as_bright: true });
        let pixels = r.snapshot();
        let selected = &pixels[at(3)..at(3) + 4];
        // Classic ANSI blue is (44,92,255). The underlying color must survive.
        for (actual, expected) in selected.iter().zip([107u8, 141, 255, 255]) {
            assert!(actual.abs_diff(expected) <= 1, "{selected:?}");
        }
    }

    #[test]
    #[ignore = "requires a graphics adapter and system fonts"]
    fn gpu_explicit_ansi_backgrounds_stay_opaque_with_transparent_window_background() {
        let theme = crate::config::builtin_themes().remove(1);
        let mut r = GpuRenderer::new(Target::Offscreen, (200,100), "monospace", 12.,1.,1.);
        r.set_theme(&theme, 0.2);
        let cell = (r.cell_w,r.cell_h);
        let (w,h) = (16*cell.0,4*cell.1);
        r.resize(w,h);
        let t = ansi_color_fixture();
        r.build(&Frame { panes: vec![PaneView { uid:0, term:&t, x:0., y:0., w:w as f32,h:h as f32,
            focused:false,active:true }], dividers:vec![],cursor_default:Shape::Block,bold_as_bright:true });
        assert_ansi_colors(&r.snapshot(),w as usize,cell,&theme);
    }

    #[test]
    fn pane_clipping_crops_glyph_uvs_and_discards_overflow() {
        let mut inst = Inst { pos: [90., 0.], size: [20., 20.], uv: [0.,0.,1.,1.],
            color: [1.;4], kind: 1. };
        inst.clip([0.,0.,100.,100.]);
        assert_eq!(inst.size, [10.,20.]);
        assert_eq!(inst.uv, [0.,0.,0.5,1.]);
        inst.pos = [100.,0.];
        inst.clip([0.,0.,100.,100.]);
        assert_eq!(inst.size, [0.,0.]);
    }

    #[test]
    #[ignore = "requires a graphics adapter and system fonts"]
    fn gpu_readback_has_no_text_or_image_pixels_in_the_neighbouring_pane() {
        let mut r = GpuRenderer::new(Target::Offscreen, (160, 80), "monospace", 12., 1., 1.);
        r.set_theme(&Theme::default(), 1.);
        let mut art = Term::new(40, 4, 100);
        art.cursor_visible = false;
        art.advance(b"MMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMM");
        let data = crate::b64::encode(&crate::demo_png());
        art.advance(b"\x1b[1;1H\x1b_KGP1;begin;20;1;4;1;0;0\x1b\\");
        for chunk in data.as_bytes().chunks(4096) {
            art.advance(format!("\x1b_KGP1;data;{}\x1b\\", std::str::from_utf8(chunk).unwrap()).as_bytes());
        }
        art.advance(b"\x1b_KGP1;end\x1b\\");
        let mut blank = Term::new(10,4,0);
        blank.cursor_visible = false;
        r.build(&Frame {
            panes: vec![
                PaneView { uid: 0, term: &art, x: 0., y: 0., w: 64., h: 80., focused: false, active: true },
                PaneView { uid: 1, term: &blank, x: 80., y: 0., w: 80., h: 80., focused: false, active: true },
            ], dividers: vec![], cursor_default: Shape::Block, bold_as_bright: true,
        });
        let pixels = r.snapshot();
        for y in 0..80 {
            for x in 64..160 {
                let at = (y*160+x)*4;
                assert_eq!(&pixels[at..at+3], &[0,0,0], "pixel escaped pane at {x},{y}");
            }
        }
        assert!(pixels.chunks_exact(4).any(|p| p[0] == 255));
    }

    #[test]
    #[ignore = "requires a graphics adapter and system fonts"]
    fn resizing_font_reuses_loaded_faces_and_keeps_metrics_correct() {
        let mut r = GpuRenderer::new(Target::Offscreen, (64, 64), "monospace", 12., 1., 1.);
        let count = r.faces.len();
        let styles = r.style_faces;
        assert_eq!(count, 1, "only the regular style loads at startup");
        let started = std::time::Instant::now();
        for size in [6., 8., 10., 12., 18., 24., 12.] {
            r.set_font("monospace", size, 1., 1.);
            assert_eq!(r.faces.len(), count);
            assert_eq!(r.style_faces, styles);
            assert_eq!(r.px, (size * 96. / 72.).round().max(6.) as u32);
            let face = &mut r.faces[r.style_faces[0].unwrap()];
            face.load_char('0' as usize, LoadFlag::DEFAULT).unwrap();
            assert_eq!(r.cell_w, ((face.glyph().advance().x + 32) / 64).max(1) as u32);
        }
        println!("7 cached font-size changes: {:?}", started.elapsed());
    }
}

fn block_rects(c: char) -> Option<Vec<(f32, f32, f32, f32, f32)>> {
    let u = c as u32;
    match u {
        0x2580 => Some(vec![(0.0, 0.0, 1.0, 0.5, 1.0)]),
        0x2581..=0x2588 => {
            let n = (u - 0x2580) as f32 / 8.0;
            Some(vec![(0.0, 1.0 - n, 1.0, 1.0, 1.0)])
        }
        0x2589..=0x258f => {
            let n = (0x2590 - u) as f32 / 8.0;
            Some(vec![(0.0, 0.0, n, 1.0, 1.0)])
        }
        0x2590 => Some(vec![(0.5, 0.0, 1.0, 1.0, 1.0)]),
        0x2591 => Some(vec![(0.0, 0.0, 1.0, 1.0, 0.25)]),
        0x2592 => Some(vec![(0.0, 0.0, 1.0, 1.0, 0.5)]),
        0x2593 => Some(vec![(0.0, 0.0, 1.0, 1.0, 0.75)]),
        _ => None,
    }
}

const BOX: [[u8; 4]; 128] = [
[1,1,0,0],[2,2,0,0],[0,0,1,1],[0,0,2,2],[1,1,0,0],[2,2,0,0],[0,0,1,1],[0,0,2,2],[1,1,0,0],[2,2,0,0],[0,0,1,1],[0,0,2,2],[0,1,0,1],[0,2,0,1],[0,1,0,2],[0,2,0,2],[1,0,0,1],[2,0,0,1],[1,0,0,2],[2,0,0,2],[0,1,1,0],[0,2,1,0],[0,1,2,0],[0,2,2,0],[1,0,1,0],[2,0,1,0],[1,0,2,0],[2,0,2,0],[0,1,1,1],[0,2,1,1],[0,1,2,1],[0,1,1,2],[0,1,2,2],[0,2,2,1],[0,2,1,2],[0,2,2,2],[1,0,1,1],[2,0,1,1],[1,0,2,1],[1,0,1,2],[1,0,2,2],[2,0,2,1],[2,0,1,2],[2,0,2,2],[1,1,0,1],[2,1,0,1],[1,2,0,1],[2,2,0,1],[1,1,0,2],[2,1,0,2],[1,2,0,2],[2,2,0,2],[1,1,1,0],[2,1,1,0],[1,2,1,0],[2,2,1,0],[1,1,2,0],[2,1,2,0],[1,2,2,0],[2,2,2,0],[1,1,1,1],[2,1,1,1],[1,2,1,1],[2,2,1,1],[1,1,2,1],[1,1,1,2],[1,1,2,2],[2,1,2,1],[1,2,2,1],[2,1,1,2],[1,2,1,2],[2,2,2,1],[2,2,1,2],[2,1,2,2],[1,2,2,2],[2,2,2,2],[1,1,0,0],[2,2,0,0],[0,0,1,1],[0,0,2,2],[3,3,0,0],[0,0,3,3],[0,3,0,1],[0,1,0,3],[0,3,0,3],[3,0,0,1],[1,0,0,3],[3,0,0,3],[0,3,1,0],[0,1,3,0],[0,3,3,0],[3,0,1,0],[1,0,3,0],[3,0,3,0],[0,3,1,1],[0,1,3,3],[0,3,3,3],[3,0,1,1],[1,0,3,3],[3,0,3,3],[3,3,0,1],[1,1,0,3],[3,3,0,3],[3,3,1,0],[1,1,3,0],[3,3,3,0],[3,3,1,1],[1,1,3,3],[3,3,3,3],[0,1,0,1],[1,0,0,1],[1,0,1,0],[0,1,1,0],[0,0,0,0],[0,0,0,0],[0,0,0,0],[1,0,0,0],[0,0,1,0],[0,1,0,0],[0,0,0,1],[2,0,0,0],[0,0,2,0],[0,2,0,0],[0,0,0,2],[1,2,0,0],[0,0,1,2],[2,1,0,0],[0,0,2,1]
];

/// Traços de caixa (─ │ ┌ ┐ └ ┘ ├ ┤ ┬ ┴ ┼ ═ ║ ╔ ...) desenhados por código: emendam perfeitamente.
/// Retorna retângulos (x0, y0, x1, y1) em pixels dentro da célula.
fn box_rects(c: char, cw: f32, ch: f32, t: f32) -> Option<Vec<(f32, f32, f32, f32)>> {
    let u = c as u32;
    if !(0x2500..0x2580).contains(&u) {
        return None;
    }
    let [l, r, up, d] = BOX[(u - 0x2500) as usize];
    if l + r + up + d == 0 {
        return None;
    }
    let ext = |w: u8| -> f32 {
        match w {
            0 => 0.0,
            1 => t,
            2 => 2.0 * t,
            _ => 3.0 * t,
        }
    };
    // centro e faixas
    let cx0 = ((cw - t) / 2.0).floor();
    let cy0 = ((ch - t) / 2.0).floor();
    let (mid_x, mid_y) = (cx0 + t / 2.0, cy0 + t / 2.0);
    let vert_half = ext(up.max(d)) / 2.0;
    let horiz_half = ext(l.max(r)) / 2.0;
    let mut out = vec![];
    // bandas (offset, espessura) para cada peso
    let bands = |w: u8| -> Vec<(f32, f32)> {
        match w {
            1 => vec![(-t / 2.0, t)],
            2 => vec![(-t, 2.0 * t)],
            3 => vec![(-1.5 * t, t), (0.5 * t, t)],
            _ => vec![],
        }
    };
    let h_full = l > 0 && r > 0;
    let v_full = up > 0 && d > 0;
    for (w, left) in [(l, true), (r, false)] {
        for (off, th) in bands(w) {
            let y0 = (mid_y + off).round();
            let (x0, x1) = if left {
                (0.0, if h_full { cw } else { mid_x + vert_half.max(t / 2.0) })
            } else {
                (if h_full { 0.0 } else { mid_x - vert_half.max(t / 2.0) }, cw)
            };
            out.push((x0.round(), y0, x1.round(), y0 + th));
        }
    }
    for (w, top) in [(up, true), (d, false)] {
        for (off, th) in bands(w) {
            let x0 = (mid_x + off).round();
            let (y0, y1) = if top {
                (0.0, if v_full { ch } else { mid_y + horiz_half.max(t / 2.0) })
            } else {
                (if v_full { 0.0 } else { mid_y - horiz_half.max(t / 2.0) }, ch)
            };
            out.push((x0, y0.round(), x0 + th, y1.round()));
        }
    }
    let _ = ext;
    Some(out)
}
