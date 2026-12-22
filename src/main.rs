#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod b64;
mod kgp_cli;
mod config;
mod layout;
mod locale;
mod pty;
mod renderer;
mod term;
mod tabs;
mod terminal_setup;
mod desktop;
#[cfg(all(test, target_os = "linux"))]
mod wayland_tests;

use config::{Config, Theme};
use desktop::{clipboard::{clip_copy, clip_paste},
    effects::{blur_supported, kwin_blur_strength, apply_kwin_blur_strength, KWIN_BLUR_MAX}};
use layout::{Divider, Node, Rect};
use pty::Pty;
use renderer::{Frame, PaneView, Renderer, Target};
use std::{
    collections::HashMap,
    io::{Read, Write},
    path::PathBuf,
    sync::{mpsc, Arc, atomic::{AtomicBool, Ordering}},
    thread,
    time::{Duration, Instant},
};
use term::{Shape, Term};
use winit::{
    dpi::PhysicalSize,
    event::{ElementState, Event, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopProxy, EventLoopWindowTarget},
    keyboard::{Key, ModifiersState, NamedKey},
    window::{CursorIcon, Window, WindowBuilder},
};

#[derive(Debug)]
enum UserEvent {
    Wake,
    PaneExit(usize),
    ConfigChanged,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    SplitV,
    SplitH,
    Close,
    FocusL,
    FocusR,
    FocusU,
    FocusD,
    ResizeL,
    ResizeR,
    ResizeU,
    ResizeD,
    Copy,
    Paste,
    FontIncrease,
    FontDecrease,
    FontReset,
    Appearance,
    NewTab,
    CloseTab,
    NextTab,
    PreviousTab,
}

struct Binding {
    ctrl: bool,
    alt: bool,
    shift: bool,
    key: String,
}

fn parse_binding(s: &str) -> Option<Binding> {
    let mut b = Binding { ctrl: false, alt: false, shift: false, key: String::new() };
    for part in s.to_lowercase().split('+') {
        match part.trim() {
            "ctrl" | "control" => b.ctrl = true,
            "alt" => b.alt = true,
            "shift" => b.shift = true,
            "super" | "cmd" | "" => {}
            k => b.key = k.to_string(),
        }
    }
    if b.key.is_empty() { None } else { Some(b) }
}

fn key_name(k: &Key) -> Option<String> {
    match k {
        Key::Character(s) => Some(match s.as_str() {
            "+" => "plus".into(),
            "=" => "equal".into(),
            _ => s.to_lowercase(),
        }),
        Key::Named(n) => Some(
            match n {
                NamedKey::ArrowLeft => "left",
                NamedKey::ArrowRight => "right",
                NamedKey::ArrowUp => "up",
                NamedKey::ArrowDown => "down",
                NamedKey::PageUp => "pageup",
                NamedKey::PageDown => "pagedown",
                NamedKey::Home => "home",
                NamedKey::End => "end",
                NamedKey::Tab => "tab",
                NamedKey::Enter => "enter",
                NamedKey::Space => "space",
                NamedKey::Delete => "delete",
                NamedKey::Insert => "insert",
                NamedKey::Backspace => "backspace",
                NamedKey::Escape => "escape",
                NamedKey::F1 => "f1",
                NamedKey::F2 => "f2",
                NamedKey::F3 => "f3",
                NamedKey::F4 => "f4",
                NamedKey::F5 => "f5",
                NamedKey::F6 => "f6",
                NamedKey::F7 => "f7",
                NamedKey::F8 => "f8",
                NamedKey::F9 => "f9",
                NamedKey::F10 => "f10",
                NamedKey::F11 => "f11",
                NamedKey::F12 => "f12",
                _ => return None,
            }
            .to_string(),
        ),
        _ => None,
    }
}

fn compile_keys(cfg: &Config) -> Vec<(Action, Binding)> {
    let k = &cfg.keybindings;
    let list = [
        (Action::SplitV, &k.split_vertical),
        (Action::SplitH, &k.split_horizontal),
        (Action::Close, &k.close_pane),
        (Action::FocusL, &k.focus_left),
        (Action::FocusR, &k.focus_right),
        (Action::FocusU, &k.focus_up),
        (Action::FocusD, &k.focus_down),
        (Action::ResizeL, &k.resize_left),
        (Action::ResizeR, &k.resize_right),
        (Action::ResizeU, &k.resize_up),
        (Action::ResizeD, &k.resize_down),
        (Action::Copy, &k.copy),
        (Action::Paste, &k.paste),
        (Action::FontIncrease, &k.font_increase),
        (Action::FontDecrease, &k.font_decrease),
        (Action::FontReset, &k.font_reset),
        (Action::Appearance, &k.appearance),
        (Action::NewTab, &k.new_tab),
        (Action::CloseTab, &k.close_tab),
        (Action::NextTab, &k.next_tab),
        (Action::PreviousTab, &k.previous_tab),
    ];
    list.iter().filter_map(|(a, s)| parse_binding(s).map(|b| (*a, b))).collect()
}

fn shape_of(cfg: &Config) -> Shape {
    match cfg.cursor.style.as_str() {
        "beam" | "bar" => Shape::Beam,
        "underline" => Shape::Underline,
        _ => Shape::Block,
    }
}

const APP_COLS: usize = 44;
const APP_ROWS: usize = 9;

/// Opt-in timings for tab/split latency; never writes terminal contents.
fn trace_latency(label: &str, start: Instant) {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *ENABLED.get_or_init(|| std::env::var_os("KYOT_TRACE_LATENCY").is_some()) {
        eprintln!("kyot latency: {label}: {:.3} ms", start.elapsed().as_secs_f64() * 1000.0);
    }
}

fn appearance_term(
    theme: &Theme,
    themes: &[String],
    current: &str,
    selected: usize,
    blur: bool,
    strength: f32,
    opacity: f32,
    transparent: bool,
) -> Term {
    // O fundo do painel usa a mesma cor padrão do terminal (sem fundo RGB
    // explícito), então acompanha a opacidade e o blur da janela.
    let bg = config::hex(&theme.background);
    let fg = config::hex(&theme.foreground);
    let sel = config::selection_highlight_background(theme);
    let selected_fg = if theme.selection_foreground.trim().is_empty() { fg }
        else { config::hex(&theme.selection_foreground) };
    let inner = APP_COLS - 2;
    let plain = format!("\x1b[0m\x1b[38;2;{};{};{}m", fg[0], fg[1], fg[2]);
    let active_style = format!("\x1b[48;2;{};{};{}m\x1b[38;2;{};{};{}m",
        sel[0], sel[1], sel[2], selected_fg[0], selected_fg[1], selected_fg[2]);

    let pad = |s: &str| -> String {
        let mut out: String = s.chars().take(inner).collect();
        let n = out.chars().count();
        out.extend(std::iter::repeat(' ').take(inner - n));
        out
    };
    let solid = |text: &str| -> String {
        let mut out: String = text.chars().take(APP_COLS).collect();
        let n = out.chars().count();
        out.extend(std::iter::repeat(' ').take(APP_COLS - n));
        format!("{plain}{out}")
    };
    let row = |text: &str, index: usize| -> String {
        let text = pad(text);
        let style = if index == selected + 1 { &active_style } else { &plain };
        format!("{style}│{text}│")
    };
    let label = |name: &str| -> String { format!(" {:<12}", name) };

    let status = if !blur {
        "desligado".to_string()
    } else if !transparent {
        "ligado (sem transparência)".to_string()
    } else if blur_supported() {
        "ligado".to_string()
    } else {
        "ligado (sem suporte aqui)".to_string()
    };
    let mode = if transparent {
        "GPU · blur e transparência"
    } else {
        "GPU · sem transparência"
    };
    let opacity = opacity.clamp(0.0, 1.0);
    let ofilled = (opacity * 10.0).round() as usize;
    let obar = format!("{}{}", "█".repeat(ofilled), "░".repeat(10 - ofilled));
    let pct = (opacity * 100.0).round() as u32;
    let strength = strength.clamp(0.0, 1.0);
    let k = kwin_blur_strength(strength);
    let sfilled = ((k as f32 / KWIN_BLUR_MAX as f32) * 10.0).round() as usize;
    let sbar = format!("{}{}", "█".repeat(sfilled), "░".repeat(10 - sfilled));
    let index = themes.iter().position(|n| n == current).map_or(1, |i| i + 1);
    let total = themes.len().max(1);

    let mut lines = vec![
        solid(&format!("┌ Aparência {}┐", "─".repeat(APP_COLS - 12))),
        row(&format!("{}{}  < {} >", label("Tema"), format!("{index}/{total}"), current), 1),
        row(&format!("{}{}", label("Blur"), status), 2),
        row(&format!("{}{} {}/{}", label("Intensidade"), sbar, k, KWIN_BLUR_MAX), 3),
        row(&format!("{}{} {}%", label("Opacidade"), obar, pct), 4),
        row(&format!("{}{}", label("Modo"), mode), 5),
        row("", 6),
        row(" ↑↓ escolher   ←→ alterar   Esc fechar", 7),
        solid(&format!("└{}┘", "─".repeat(APP_COLS - 2))),
    ];
    lines.truncate(APP_ROWS);
    let mut t = Term::new(APP_COLS, APP_ROWS, 0);
    t.cursor_visible = false;
    t.theme_fg = fg;
    t.theme_bg = bg;
    t.advance(lines.join("\r\n").as_bytes());
    t
}

const SETUP_COLS: usize = 64;
const SETUP_ROWS: usize = 7;

/// Diálogo exibido uma única vez antes do primeiro shell: pede autorização
/// antes de alterar as preferências de terminal do ambiente gráfico.
fn setup_term(theme: &Theme, selected: usize) -> Term {
    setup_term_localized(theme, selected, &locale::system_language())
}

fn setup_term_localized(theme: &Theme, selected: usize, language: &str) -> Term {
    let text = locale::setup_text(language);
    let bg = config::hex(&theme.background);
    let fg = config::hex(&theme.foreground);
    let sel = config::selection_highlight_background(theme);
    let inner = SETUP_COLS - 2;
    let plain = format!("\x1b[0m\x1b[38;2;{};{};{}m", fg[0], fg[1], fg[2]);
    let selected_fg = if theme.selection_foreground.trim().is_empty() { fg }
        else { config::hex(&theme.selection_foreground) };
    let active_style = format!("\x1b[48;2;{};{};{}m\x1b[38;2;{};{};{}m",
        sel[0], sel[1], sel[2], selected_fg[0], selected_fg[1], selected_fg[2]);

    let solid = |text: &str| -> String {
        let mut out: String = text.chars().take(SETUP_COLS).collect();
        let n = out.chars().count();
        out.extend(std::iter::repeat(' ').take(SETUP_COLS - n));
        format!("{plain}{out}")
    };
    let row = |text: &str, highlighted: bool| -> String {
        let mut out: String = text.chars().take(inner).collect();
        let n = out.chars().count();
        out.extend(std::iter::repeat(' ').take(inner - n));
        let style = if highlighted { &active_style } else { &plain };
        format!("{style}│{out}│")
    };
    let heading = format!(" Kyot — {} ", text.title);
    let dashes = SETUP_COLS.saturating_sub(2 + heading.chars().count());
    let lines = vec![
        solid(&format!("┌{heading}{}┐", "─".repeat(dashes))),
        row(text.question, false),
        row(&format!(" {} {}", if selected == 0 { "▸" } else { " " }, text.yes), selected == 0),
        row(&format!(" {} {}", if selected == 1 { "▸" } else { " " }, text.no), selected == 1),
        row("", false),
        row(text.hint, false),
        solid(&format!("└{}┘", "─".repeat(inner))),
    ];
    let mut t = Term::new(SETUP_COLS, SETUP_ROWS, 0);
    t.cursor_visible = false;
    t.theme_fg = fg;
    t.theme_bg = bg;
    t.advance(lines.join("\r\n").as_bytes());
    t
}

fn fitted_font_size(font: &config::FontCfg, cell: (u32, u32), rects: &[(usize, Rect)], zoom: f32) -> f32 {
    let mut factor = 1.0_f32;
    if font.auto_fit {
        for (_, rc) in rects {
            factor = factor.min(rc.w / (cell.0.max(1) as f32 * font.fit_columns.max(1) as f32));
            factor = factor.min(rc.h / (cell.1.max(1) as f32 * font.fit_rows.max(1) as f32));
        }
    }
    let minimum = font.min_size.clamp(6.0, 72.0);
    let base = (font.size * factor).clamp(minimum, 72.0);
    ((base + zoom).clamp(minimum, 72.0) * 4.0).round() / 4.0
}

fn can_split_pane(rc: Rect, vertical: bool, gap: f32, minimum_cell: (u32, u32)) -> bool {
    let (w, h) = (36. * minimum_cell.0.max(1) as f32, 18. * minimum_cell.1.max(1) as f32);
    if vertical { rc.w >= 2.*w + gap && rc.h >= h }
    else { rc.h >= 2.*h + gap && rc.w >= w }
}

#[cfg(test)]
mod font_tests {
    use super::*;

    #[test]
    fn splits_cannot_start_a_shell_too_narrow_for_a_logo() {
        let rc = Rect { x: 0., y: 0., w: 229., h: 900. };
        assert!(!can_split_pane(rc, true, 8., (5,10)));
        assert!(can_split_pane(Rect { w: 466., ..rc }, true, 8., (5,10)));
        assert!(can_split_pane(rc, false, 8., (5,10)));
        assert!(!can_split_pane(Rect { h: 300., ..rc }, false, 8., (5,10)));
    }

    #[test]
    fn auto_fit_shrinks_for_tiling_and_restores_without_drift() {
        let font = config::FontCfg::default();
        let full = vec![(0, Rect { x: 0., y: 0., w: 960., h: 600. })];
        let tiled = vec![(0, Rect { x: 0., y: 0., w: 480., h: 300. })];
        assert_eq!(fitted_font_size(&font, (10, 20), &full, 0.), 12.);
        assert_eq!(fitted_font_size(&font, (10, 20), &tiled, 0.), 7.25);
        assert_eq!(fitted_font_size(&font, (10, 20), &tiled, 1.), 8.25);
        assert_eq!(fitted_font_size(&font, (10, 20), &full, 0.), 12.);
    }

    #[test]
    fn auto_fit_can_be_disabled_and_font_size_is_bounded() {
        let mut font = config::FontCfg::default();
        font.auto_fit = false;
        let tiled = vec![(0, Rect { x: 0., y: 0., w: 100., h: 100. })];
        assert_eq!(fitted_font_size(&font, (10, 20), &tiled, 0.), 12.);
        assert_eq!(fitted_font_size(&font, (10, 20), &tiled, -50.), 6.);
        assert_eq!(fitted_font_size(&font, (10, 20), &tiled, 100.), 72.);
    }

    #[test]
    fn old_configs_receive_new_font_options_and_shortcuts() {
        let cfg: Config = serde_json::from_str(r#"{"font":{"size":14},"keybindings":{}}"#).unwrap();
        assert!(cfg.font.auto_fit);
        let bindings = compile_keys(&cfg);
        assert!(bindings.iter().any(|(a, b)| *a == Action::FontIncrease && b.ctrl && b.key == "equal"));
        assert!(bindings.iter().any(|(a, b)| *a == Action::FontDecrease && b.ctrl && b.key == "-"));
        assert!(bindings.iter().any(|(a, b)| *a == Action::FontReset && b.ctrl && b.key == "0"));
        assert!(bindings.iter().any(|(a, b)| *a == Action::Appearance && b.ctrl && b.shift && b.key == "p"));
        assert!(bindings.iter().any(|(a, b)| *a == Action::NewTab && b.ctrl && b.shift && b.key == "t"));
        assert!(bindings.iter().any(|(a, b)| *a == Action::CloseTab && b.ctrl && b.shift && b.key == "q"));
        assert!(bindings.iter().any(|(a, b)| *a == Action::NextTab && b.ctrl && b.key == "pagedown"));
        assert!(bindings.iter().any(|(a, b)| *a == Action::PreviousTab && b.ctrl && b.key == "pageup"));
    }

    #[test]
    fn appearance_panel_fits_its_frame_and_shows_effective_values() {
        let theme = config::builtin_themes().remove(0);
        let themes = vec!["classic".to_string(), "dracula".to_string()];
        let t = appearance_term(&theme, &themes, "dracula", 2, true, 9.0 / 14.0, 0.65, true);
        assert_eq!((t.cols, t.rows), (APP_COLS, APP_ROWS));
        let text: Vec<String> = (0..t.rows).map(|r| t.display_row(r).iter().map(|c| c.ch).collect()).collect();
        assert!(text[1].contains("dracula"), "{:?}", text[1]);
        assert!(text[2].contains("ligado"), "{:?}", text[2]);
        assert!(text[3].contains("10/15"), "{:?}", text[3]);
        assert!(text[4].contains("65%"), "{:?}", text[4]);
        assert!(text.iter().all(|line| line.chars().count() == APP_COLS), "{:?}", text);
        let opaque = appearance_term(&theme, &themes, "classic", 1, true, 1.0, 1.0, false);
        let line: String = opaque.display_row(2).iter().map(|c| c.ch).collect();
        assert!(line.contains("sem transparência"), "{:?}", line);
    }

    #[test]
    fn appearance_panel_background_follows_window_opacity_and_blur() {
        let theme = config::builtin_themes().remove(0);
        let themes = vec!["classic".to_string()];
        // linha 2 (Blur) selecionada: as demais usam o fundo padrão da janela
        let t = appearance_term(&theme, &themes, "classic", 1, true, 1.0, 0.8, true);
        for r in 0..t.rows {
            let row = t.display_row(r);
            if r == 2 {
                assert!(row.iter().all(|c| matches!(c.bg, crate::term::Color::Rgb(..))),
                    "linha selecionada deveria ter destaque RGB");
            } else {
                assert!(row.iter().all(|c| c.bg == crate::term::Color::Default),
                    "linha {r} deveria usar o fundo padrão (opacidade/blur da janela)");
            }
        }
        assert_eq!(t.theme_bg, config::hex(&theme.background));
    }

    #[test]
    fn first_run_terminal_prompt_asks_before_changing_the_system() {
        let theme = config::builtin_themes().remove(0);
        let t = setup_term_localized(&theme, 0, "pt");
        assert_eq!((t.cols, t.rows), (SETUP_COLS, SETUP_ROWS));
        let lines: Vec<String> = (0..t.rows)
            .map(|r| t.display_row(r).iter().map(|c| c.ch).collect())
            .collect();
        assert!(lines.iter().all(|line| line.chars().count() == SETUP_COLS), "{lines:?}");
        assert!(lines[1].contains("terminal padrão"), "{lines:?}");
        assert!(lines[2].contains("Sim"), "{lines:?}");
        assert!(lines[3].contains("Não"), "{lines:?}");
        assert!(!lines.iter().any(|line| line.contains("Dolphin")));
        assert!(t.display_row(2).iter().all(|c| matches!(c.bg, crate::term::Color::Rgb(..))));
        assert!(t.display_row(3).iter().all(|c| c.bg == crate::term::Color::Default));
        let no = setup_term_localized(&theme, 1, "pt");
        assert!(no.display_row(3).iter().all(|c| matches!(c.bg, crate::term::Color::Rgb(..))));
    }

    #[test]
    fn blur_strength_maps_to_kwin_range() {
        assert_eq!(kwin_blur_strength(0.0), 1);
        assert_eq!(kwin_blur_strength(0.5), 8);
        assert_eq!(kwin_blur_strength(1.0), 15);
        assert_eq!(kwin_blur_strength(2.0), 15);
        assert_eq!(kwin_blur_strength(-1.0), 1);
    }
}

fn shell_argv(cfg: &Config, cmd: &Option<Vec<String>>) -> Vec<String> {
    if let Some(c) = cmd {
        if !c.is_empty() {
            return c.clone();
        }
    }
    let sh = cfg
        .shell
        .clone()
        .unwrap_or_else(desktop::default_shell);
    vec![sh]
}



struct Pane {
    term: Term,
    // Disconnect the output queue and close stdin before closing ConPTY.
    // Otherwise its final output can block on a receiver being destroyed later.
    rx: mpsc::Receiver<Vec<u8>>,
    writer: Box<dyn Write + Send>,
    pty: Pty,
    started: Instant,
    startup_title_seen: bool,
}

struct Appearance {
    term: Term,
    selected: usize,
    themes: Vec<String>,
}

struct SetupPrompt {
    term: Term,
    selected: usize,
}

struct App {
    window: Arc<Window>,
    r: Renderer,
    panes: HashMap<usize, Pane>,
    tabs: tabs::Tabs,
    next_id: usize,
    rects: Vec<(usize, Rect)>,
    dividers: Vec<Rect>,
    cfg: Config,
    theme: Theme,
    keys: Vec<(Action, Binding)>,
    mods: ModifiersState,
    focused: bool,
    mouse: (f64, f64),
    last_cell: (usize, usize),
    btn_down: Option<u8>,
    selecting: Option<usize>,
    anchor: (usize, usize),
    wheel_acc: f32,
    scale: f64,
    base_cell: (u32, u32),
    rendered_font_size: f32,
    font_zoom: f32,
    dragging: Option<Divider>,
    cursor_icon: CursorIcon,
    layout_due: Option<Instant>,
    initial_command: Option<Option<Vec<String>>>,
    initial_cwd: Option<PathBuf>,
    proxy: EventLoopProxy<UserEvent>,
    wake_pending: Arc<AtomicBool>,
    appearance: Option<Appearance>,
    setup: Option<SetupPrompt>,
    quit: bool,
}

impl Drop for App {
    fn drop(&mut self) {
        desktop::trace("close terminal sessions");
        self.panes.clear();
        desktop::trace("terminal sessions closed");
    }
}

impl App {
    fn shutdown(&mut self) {
        self.quit = true;
        desktop::trace("shutdown: disconnect and close terminal sessions");
        self.panes.clear();
        desktop::trace("shutdown: terminal sessions closed");
    }

    fn new(el: &EventLoop<UserEvent>, cmd: Option<Vec<String>>, cwd: Option<PathBuf>) -> App {
        let (cfg, theme) = config::load();
        let wb = WindowBuilder::new()
            .with_title("Kyot")
            .with_transparent(true)
            .with_decorations(cfg.window.decorations)
            .with_inner_size(PhysicalSize::new(900u32, 600u32));
        let wb = desktop::window_identity(wb);
        desktop::trace("create native window");
        let window = Arc::new(wb.build(el).expect("janela"));
        desktop::trace("native window ready");
        let scale = window.scale_factor();
        let size = window.inner_size();
        let mut r = Renderer::new(
            Target::Window(window.clone()),
            (size.width, size.height),
            &cfg.font.family,
            cfg.font.size,
            scale,
            cfg.font.line_height,
        );
        r.set_theme(&theme, theme.opacity.unwrap_or(cfg.window.opacity));
        window.set_blur(theme.blur.unwrap_or(cfg.window.blur) && r.opacity < 1.0);

        let pad = (cfg.window.padding as f64 * scale) as u32;
        let (cols, rows) = (cfg.window.columns as usize, cfg.window.rows as usize);
        let want = PhysicalSize::new(cols as u32 * r.cell_w + 2 * pad,
            rows as u32 * r.cell_h + 2 * pad + r.cell_h + (6.0 * scale).round() as u32);
        let _ = window.request_inner_size(want);

        let keys = compile_keys(&cfg);
        let base_cell = (r.cell_w, r.cell_h);
        let rendered_font_size = cfg.font.size;
        let proxy = el.create_proxy();
        let setup = if cfg.setup_done || !cfg!(target_os = "linux") || std::env::var_os("FLATPAK_ID").is_some() {
            None
        } else {
            Some(SetupPrompt { term: setup_term(&theme, 0), selected: 0 })
        };
        let mut app = App {
            window,
            r,
            panes: HashMap::new(),
            tabs: tabs::Tabs::new(0),
            next_id: 1,
            rects: vec![],
            dividers: vec![],
            cfg,
            theme,
            keys,
            mods: ModifiersState::empty(),
            focused: true,
            mouse: (0.0, 0.0),
            last_cell: (usize::MAX, usize::MAX),
            btn_down: None,
            selecting: None,
            anchor: (0, 0),
            wheel_acc: 0.0,
            scale,
            base_cell,
            rendered_font_size,
            font_zoom: 0.0,
            dragging: None,
            cursor_icon: CursorIcon::Default,
            layout_due: None,
            initial_command: Some(cmd),
            initial_cwd: cwd,
            proxy: proxy.clone(),
            wake_pending: Arc::new(AtomicBool::new(false)),
            appearance: None,
            setup,
            quit: false,
        };
        if app.effective_blur() {
            apply_kwin_blur_strength(app.effective_blur_strength());
        }
        app.compute_rects(want.width, want.height);
        app.window.request_redraw();

        thread::spawn(move || {
            let mut last = config::stamp();
            loop {
                thread::sleep(Duration::from_millis(400));
                let s = config::stamp();
                if s != last {
                    last = s;
                    if proxy.send_event(UserEvent::ConfigChanged).is_err() {
                        break;
                    }
                }
            }
        });
        app
    }

    fn pad(&self) -> f32 {
        (self.cfg.window.padding as f64 * self.scale) as f32
    }

    fn spawn_pane(&mut self, id: usize, cols: usize, rows: usize, cwd: Option<PathBuf>, cmd: Option<Vec<String>>, px_w: u32, px_h: u32) {
        let start = Instant::now();
        desktop::trace("spawn native shell");
        let pty = Pty::spawn(&shell_argv(&self.cfg, &cmd), cols as u16, rows as u16, cwd).expect("não consegui abrir o shell");
        desktop::trace("native shell ready");
        pty.resize(cols as u16, rows as u16, px_w as u16, px_h as u16);
        let writer = pty.writer().expect("pty writer");
        let reader = pty.reader().expect("pty reader");
        let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(8);
        let proxy = self.proxy.clone();
        let wake_pending = self.wake_pending.clone();
        thread::spawn(move || {
            let mut f = reader;
            loop {
                match pty::read_batch(&mut f) {
                    Ok(bytes) if bytes.is_empty() => break,
                    Ok(bytes) => {
                        if tx.send(bytes).is_err() {
                            break;
                        }
                        if !wake_pending.swap(true, Ordering::AcqRel) {
                            let _ = proxy.send_event(UserEvent::Wake);
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
            let _ = proxy.send_event(UserEvent::PaneExit(id));
        });
        let mut term = Term::new(cols, rows, self.cfg.scrollback);
        let (fg, bg) = self.r.theme_fg_bg();
        term.theme_fg = fg;
        term.theme_bg = bg;
        term.cell_px = (self.r.cell_w, self.r.cell_h);
        self.panes.insert(id, Pane { term, pty, writer, rx, started: start, startup_title_seen: false });
        trace_latency("spawn shell", start);
    }

    fn gap(&self) -> f32 {
        (8.0 * self.scale as f32).round().max(6.0)
    }

    fn tab_bar_height(&self) -> f32 {
        self.r.cell_h as f32 + (6.0 * self.scale as f32).round()
    }

    fn content_area(&self, w: u32, h: u32) -> Rect {
        let pad = self.pad();
        let top = pad + self.tab_bar_height();
        Rect { x: pad, y: top, w: (w as f32 - 2.0 * pad).max(1.0),
            h: (h as f32 - top - pad).max(1.0) }
    }

    fn compute_rects(&mut self, w: u32, h: u32) {
        let area = self.content_area(w, h);
        self.rects.clear();
        let mut divs = vec![];
        let thick = (self.scale as f32).round().max(1.0);
        let gap = self.gap();
        self.tabs.selected().layout.layout(area, gap, thick, &mut self.rects, &mut divs);
        self.dividers = divs;
    }

    fn schedule_relayout(&mut self) {
        // Many pointer/configure events share one resize, at most about 60 Hz.
        if self.layout_due.is_none() {
            self.layout_due = Some(Instant::now() + Duration::from_millis(16));
        }
    }

    fn pane_size(&self, rc: &Rect) -> (usize, usize) {
        (
            ((rc.w / self.r.cell_w as f32).floor() as usize).max(1),
            ((rc.h / self.r.cell_h as f32).floor() as usize).max(1),
        )
    }

    fn fitted_font_config(&self) -> config::FontCfg {
        let mut font = self.cfg.font.clone();
        let width = self.panes.iter().filter(|(id, _)| self.tabs.selected().layout.contains(**id))
            .map(|(_, p)| p.term.layout_width()).max().unwrap_or(0);
        font.fit_columns = font.fit_columns.max(36).max(width.min(1024) as u16);
        font.fit_rows = font.fit_rows.max(18);
        font
    }

    fn minimum_pane_cell(&self) -> (u32, u32) {
        if !self.cfg.font.auto_fit || self.font_zoom > 0. { return (self.r.cell_w, self.r.cell_h); }
        let ratio = self.cfg.font.min_size.clamp(6.,72.) / self.cfg.font.size.clamp(6.,72.);
        ((self.base_cell.0 as f32 * ratio).ceil().max(1.) as u32,
            (self.base_cell.1 as f32 * ratio).ceil().max(1.) as u32 + 1)
    }

    fn relayout(&mut self) {
        let start = Instant::now();
        self.layout_due = None;
        let s = self.window.inner_size();
        if s.width == 0 || s.height == 0 { return; }
        // Consume bytes produced with the old PTY dimensions before reflow.
        self.drain();
        self.r.resize(s.width, s.height);
        self.compute_rects(s.width, s.height);
        // Keep glyphs stable while dragging; auto-fit once more on release.
        let font = self.fitted_font_config();
        let mut size = if self.dragging.is_some() { self.rendered_font_size }
            else { fitted_font_size(&font, self.base_cell, &self.rects, self.font_zoom) };
        if (size - self.rendered_font_size).abs() >= 0.01 {
            self.r.set_font(&self.cfg.font.family, size, self.scale, self.cfg.font.line_height);
            self.rendered_font_size = size;
        }
        self.compute_rects(s.width, s.height);
        // Font hinting rounds cell metrics non-linearly at small sizes. Verify
        // the actual cells instead of trusting only a proportional estimate.
        let minimum = font.min_size.clamp(6.,72.);
        if font.auto_fit && self.dragging.is_none() && self.font_zoom <= 0. {
            while size > minimum && self.rects.iter().any(|(_,rc)|
                rc.w < self.r.cell_w as f32 * font.fit_columns as f32
                    || rc.h < self.r.cell_h as f32 * font.fit_rows as f32) {
                size = (size - 0.25).max(minimum);
                self.r.set_font(&font.family,size,self.scale,font.line_height);
                self.rendered_font_size = size;
                self.compute_rects(s.width, s.height);
            }
        }
        let cell = (self.r.cell_w, self.r.cell_h);
        let rects = self.rects.clone();
        for (id, rc) in rects {
            let (cols, rows) = self.pane_size(&rc);
            if let Some(p) = self.panes.get_mut(&id) {
                p.term.resize_with_cell(cols, rows, cell);
                // Pixel dimensions matter to applications even when cols/rows stay the same.
                p.pty.resize(cols as u16, rows as u16, rc.w as u16, rc.h as u16);
            }
        }
        self.window.request_redraw();
        trace_latency("relayout", start);
    }

    fn update_title(&mut self) {
        if let Some(p) = self.panes.get_mut(&self.tabs.active()) {
            p.term.title_dirty = false;
            let t = if p.term.title.is_empty() { "Kyot".to_string() } else { format!("{} — Kyot", p.term.title) };
            self.window.set_title(&t);
        }
    }

    fn effective_opacity(&self) -> f32 {
        self.theme.opacity.unwrap_or(self.cfg.window.opacity).clamp(0.2, 1.0)
    }

    fn effective_blur(&self) -> bool {
        self.theme.blur.unwrap_or(self.cfg.window.blur)
    }

    fn effective_blur_strength(&self) -> f32 {
        self.theme.blur_strength.unwrap_or(self.cfg.window.blur_strength).clamp(0.0, 1.0)
    }

    fn apply_appearance(&mut self) {
        self.r.set_theme(&self.theme, self.effective_opacity());
        let (fg, bg) = self.r.theme_fg_bg();
        for p in self.panes.values_mut() {
            p.term.theme_fg = fg;
            p.term.theme_bg = bg;
        }
        self.window.set_blur(self.effective_blur() && self.r.opacity < 1.0);
        self.window.request_redraw();
    }

    fn set_theme_name(&mut self, name: &str) {
        self.cfg.theme = name.to_string();
        self.theme = config::load_theme(name);
        config::save(&self.cfg);
        if self.effective_blur() {
            apply_kwin_blur_strength(self.effective_blur_strength());
        }
        self.apply_appearance();
    }

    fn set_appearance_values(&mut self, opacity: f32, blur: bool, blur_strength: f32) {
        let opacity = (opacity.clamp(0.2, 1.0) * 100.0).round() / 100.0;
        let blur_strength = blur_strength.clamp(0.0, 1.0);
        self.cfg.window.opacity = opacity;
        self.cfg.window.blur = blur;
        self.cfg.window.blur_strength = blur_strength;
        self.theme.opacity = Some(opacity);
        self.theme.blur = Some(blur);
        self.theme.blur_strength = Some(blur_strength);
        config::save(&self.cfg);
        config::save_theme_appearance(&self.cfg.theme, opacity, blur, blur_strength);
        if blur {
            apply_kwin_blur_strength(blur_strength);
        }
        self.apply_appearance();
    }

    fn open_appearance(&mut self) {
        if self.appearance.is_some() {
            self.appearance = None;
            self.window.request_redraw();
            return;
        }
        let mut themes = config::theme_names();
        if !themes.iter().any(|n| n == &self.cfg.theme) {
            themes.push(self.cfg.theme.clone());
            themes.sort();
        }
        let term = appearance_term(
            &self.theme,
            &themes,
            &self.cfg.theme,
            0,
            self.effective_blur(),
            self.effective_blur_strength(),
            self.effective_opacity(),
            self.r.opacity < 1.0,
        );
        self.appearance = Some(Appearance { term, selected: 0, themes });
        self.window.request_redraw();
    }

    fn appearance_step(&mut self, dir: i32) {
        let selected = match &self.appearance { Some(a) => a.selected, None => return };
        match selected {
            0 => {
                let name = match &self.appearance {
                    Some(a) if !a.themes.is_empty() => {
                        let len = a.themes.len() as i32;
                        let index = a.themes.iter().position(|n| n == &self.cfg.theme).unwrap_or(0) as i32;
                        a.themes[(((index + dir) % len + len) % len) as usize].clone()
                    }
                    _ => return,
                };
                self.set_theme_name(&name);
            }
            1 => {
                let blur = !self.effective_blur();
                self.set_appearance_values(self.effective_opacity(), blur, self.effective_blur_strength());
            }
            2 => {
                let steps = self.effective_blur_strength() * (KWIN_BLUR_MAX - 1) as f32;
                let next = ((steps.round() + dir as f32).clamp(0.0, (KWIN_BLUR_MAX - 1) as f32))
                    / (KWIN_BLUR_MAX - 1) as f32;
                self.set_appearance_values(self.effective_opacity(), self.effective_blur(), next);
            }
            _ => {
                let opacity = self.effective_opacity() + 0.05 * dir as f32;
                self.set_appearance_values(opacity, self.effective_blur(), self.effective_blur_strength());
            }
        }
    }

    fn on_appearance_key(&mut self, key: &Key) -> bool {
        if self.appearance.is_none() {
            return false;
        }
        let name = key_name(key);
        let toggle = self.keys.iter().any(|(a, b)| *a == Action::Appearance
            && b.ctrl == self.mods.control_key()
            && b.alt == self.mods.alt_key()
            && b.shift == self.mods.shift_key()
            && name.as_deref() == Some(b.key.as_str()));
        if toggle || matches!(key, Key::Named(NamedKey::Escape) | Key::Named(NamedKey::Enter)) {
            self.appearance = None;
            self.window.request_redraw();
            return true;
        }
        match key {
            Key::Named(NamedKey::ArrowUp) => {
                if let Some(a) = &mut self.appearance {
                    a.selected = a.selected.saturating_sub(1);
                }
            }
            Key::Named(NamedKey::ArrowDown) => {
                if let Some(a) = &mut self.appearance {
                    a.selected = (a.selected + 1).min(3);
                }
            }
            Key::Named(NamedKey::ArrowLeft) => self.appearance_step(-1),
            Key::Named(NamedKey::ArrowRight) => self.appearance_step(1),
            _ => {}
        }
        self.window.request_redraw();
        true
    }

    fn finish_setup(&mut self, make_default: bool) {
        self.setup = None;
        self.cfg.setup_done = true;
        config::save(&self.cfg);
        if make_default {
            if let Err(e) = terminal_setup::configure_default_terminal() {
                eprintln!("kyot: falha ao configurar o terminal padrão: {e}");
            }
        }
        self.window.request_redraw();
    }

    fn on_setup_key(&mut self, key: &Key) {
        let Some(selected) = self.setup.as_ref().map(|s| s.selected) else { return };
        match key {
            Key::Named(
                NamedKey::ArrowUp | NamedKey::ArrowDown | NamedKey::ArrowLeft
                | NamedKey::ArrowRight | NamedKey::Tab,
            ) => {
                if let Some(s) = &mut self.setup {
                    s.selected = 1 - selected;
                }
            }
            Key::Named(NamedKey::Enter | NamedKey::Space) => self.finish_setup(selected == 0),
            Key::Named(NamedKey::Escape) => self.finish_setup(false),
            Key::Character(s)
                if s.eq_ignore_ascii_case("y") || s.eq_ignore_ascii_case("s") => self.finish_setup(true),
            Key::Character(s) if s.eq_ignore_ascii_case("n") => self.finish_setup(false),
            _ => {}
        }
        self.window.request_redraw();
    }

    fn reload(&mut self) {
        let (cfg, theme) = config::load();
        let font_changed = cfg.font.family != self.cfg.font.family
            || cfg.font.size != self.cfg.font.size
            || cfg.font.line_height != self.cfg.font.line_height;
        self.cfg = cfg;
        self.theme = theme;
        self.keys = compile_keys(&self.cfg);
        if font_changed {
            self.r.set_font(&self.cfg.font.family, self.cfg.font.size, self.scale, self.cfg.font.line_height);
            self.base_cell = (self.r.cell_w, self.r.cell_h);
            self.rendered_font_size = self.cfg.font.size;
        }
        for p in self.panes.values_mut() {
            p.term.max_scrollback = self.cfg.scrollback;
        }
        self.apply_appearance();
        self.window.set_decorations(self.cfg.window.decorations);
        self.relayout();
    }

    fn send(&mut self, id: usize, bytes: &[u8]) {
        if let Some(p) = self.panes.get_mut(&id) {
            let _ = p.writer.write_all(bytes);
        }
    }

    fn drain(&mut self) {
        // Reset before draining: a concurrent producer can schedule the next wake.
        self.wake_pending.store(false, Ordering::Release);
        let mut any = false;
        let mut title = false;
        let active = self.tabs.active();
        for (id, p) in self.panes.iter_mut() {
            let mut got = false;
            let mut processed = 0;
            while let Ok(d) = p.rx.try_recv() {
                p.term.advance(&d);
                got = true;
                processed += d.len();
                // Continuous output must not starve mouse/resize events.
                if processed >= 512 * 1024 { break; }
            }
            if got {
                if p.term.title_dirty && !p.startup_title_seen {
                    p.startup_title_seen = true;
                    trace_latency("shell first title", p.started);
                }
                any |= self.tabs.selected().layout.contains(*id);
                if !p.term.replies.is_empty() {
                    let r = std::mem::take(&mut p.term.replies);
                    let _ = p.writer.write_all(&r);
                }
                if p.term.title_dirty && *id == active {
                    title = true;
                }
            }
        }
        if title {
            self.update_title();
        }
        if any {
            self.window.request_redraw();
        }
    }

    fn redraw(&mut self) {
        if self.quit { return; }
        if self.setup.is_none() && self.initial_command.is_some() {
            let size = self.window.inner_size();
            if size.width == 0 || size.height == 0 { return; }
            self.relayout();
            let cmd = self.initial_command.take().unwrap();
            let cwd = self.initial_cwd.take();
            let rc = self.rects[0].1;
            let (cols, rows) = self.pane_size(&rc);
            self.spawn_pane(0, cols, rows, cwd, cmd, rc.w as u32, rc.h as u32);
        }
        let tab_bar = if self.appearance.is_none() && self.setup.is_none() {
            let numbers: Vec<_> = self.tabs.items.iter().map(|tab| tab.number).collect();
            Some(tabs::bar_term(&self.theme, self.tab_bar_columns(), &numbers, self.tabs.current))
        } else { None };
        let mut panes = vec![];
        if let Some(term) = &tab_bar {
            panes.push(PaneView { uid: u32::MAX - 1, term,
                x: self.pad(), y: self.pad(), w: term.cols as f32 * self.r.cell_w as f32,
                h: self.r.cell_h as f32, focused: false, active: true });
        }
        // Com um diálogo aberto, esconde o terminal atrás: só o diálogo é desenhado.
        if self.appearance.is_none() && self.setup.is_none() {
            for (id, rc) in &self.rects {
                if let Some(p) = self.panes.get(id) {
                    panes.push(PaneView {
                        uid: *id as u32,
                        term: &p.term,
                        x: rc.x,
                        y: rc.y,
                        w: rc.w,
                        h: rc.h,
                        focused: self.focused && *id == self.tabs.active(),
                        active: *id == self.tabs.active(),
                    });
                }
            }
        }
        if self.appearance.is_some() {
            let term = {
                let a = self.appearance.as_ref().unwrap();
                appearance_term(
                    &self.theme,
                    &a.themes,
                    &self.cfg.theme,
                    a.selected,
                    self.effective_blur(),
                    self.effective_blur_strength(),
                    self.effective_opacity(),
                    self.r.opacity < 1.0,
                )
            };
            self.appearance.as_mut().unwrap().term = term;
            let a = self.appearance.as_ref().unwrap();
            let (cw, ch) = (self.r.cell_w as f32, self.r.cell_h as f32);
            let (w, h) = (APP_COLS as f32 * cw, APP_ROWS as f32 * ch);
            let size = self.window.inner_size();
            let x = ((size.width as f32 - w) / 2.0).max(0.0);
            let y = ((size.height as f32 - h) / 2.0).max(0.0);
            panes.push(PaneView {
                uid: u32::MAX,
                term: &a.term,
                x,
                y,
                w,
                h,
                focused: false,
                active: false,
            });
        }
        if self.setup.is_some() {
            let term = setup_term(&self.theme, self.setup.as_ref().unwrap().selected);
            self.setup.as_mut().unwrap().term = term;
            let s = self.setup.as_ref().unwrap();
            let (cw, ch) = (self.r.cell_w as f32, self.r.cell_h as f32);
            let (w, h) = (SETUP_COLS as f32 * cw, SETUP_ROWS as f32 * ch);
            let size = self.window.inner_size();
            let x = ((size.width as f32 - w) / 2.0).max(0.0);
            let y = ((size.height as f32 - h) / 2.0).max(0.0);
            panes.push(PaneView {
                uid: u32::MAX,
                term: &s.term,
                x,
                y,
                w,
                h,
                focused: false,
                active: false,
            });
        }
        let dividers = if self.appearance.is_some() || self.setup.is_some() {
            vec![]
        } else {
            self.dividers.iter().map(|d| [d.x, d.y, d.w, d.h]).collect()
        };
        let frame = Frame {
            panes,
            dividers,
            cursor_default: shape_of(&self.cfg),
            bold_as_bright: self.cfg.font.bold_as_bright,
        };
        self.r.build(&frame);
        self.r.present();
    }

    // ---------- abas e painéis ----------
    fn tab_bar_columns(&self) -> usize {
        ((self.window.inner_size().width as f32 - 2.0 * self.pad()).max(1.0)
            / self.r.cell_w.max(1) as f32).floor().max(1.0) as usize
    }

    fn in_tab_bar(&self) -> bool {
        let pad = self.pad();
        self.mouse.0 >= pad as f64
            && self.mouse.0 < (self.window.inner_size().width as f32 - pad) as f64
            && self.mouse.1 >= pad as f64
            && self.mouse.1 < (pad + self.tab_bar_height()) as f64
    }

    fn reset_pointer_state(&mut self) {
        self.dragging = None;
        self.selecting = None;
        self.btn_down = None;
        self.wheel_acc = 0.0;
        self.last_cell = (usize::MAX, usize::MAX);
        self.window.set_cursor_icon(CursorIcon::Default);
        self.cursor_icon = CursorIcon::Default;
    }

    fn select_tab(&mut self, index: usize) {
        if !self.tabs.select(index) { return; }
        self.reset_pointer_state();
        self.relayout();
        self.update_title();
    }

    fn cycle_tab(&mut self, delta: isize) {
        let n = self.tabs.items.len() as isize;
        if n == 0 { return; }
        let next = (self.tabs.current as isize + delta).rem_euclid(n) as usize;
        self.select_tab(next);
    }

    fn new_tab(&mut self) {
        let start = Instant::now();
        let cwd = self.panes.get(&self.tabs.active()).and_then(|p| p.pty.cwd());
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.add(id);
        self.reset_pointer_state();
        self.relayout();
        let rc = self.rects[0].1;
        let (cols, rows) = self.pane_size(&rc);
        self.spawn_pane(id, cols, rows, cwd, None, rc.w as u32, rc.h as u32);
        self.update_title();
        self.window.request_redraw();
        trace_latency("new tab", start);
    }

    fn close_tab(&mut self, index: usize) {
        let Some(tab) = self.tabs.remove_tab(index) else { return };
        // All panes in this tab are terminated; other shells keep running.
        self.panes.retain(|id, _| !tab.layout.contains(*id));
        self.reset_pointer_state();
        if self.tabs.items.is_empty() {
            self.quit = true;
        } else {
            self.relayout();
            self.update_title();
        }
    }

    fn split(&mut self, vertical: bool) {
        let start = Instant::now();
        self.dragging = None;
        let rc = match self.rects.iter().find(|(i, _)| *i == self.tabs.active()) {
            Some((_, rc)) => *rc,
            None => return,
        };
        if !can_split_pane(rc, vertical, self.gap(), self.minimum_pane_cell()) {
            return; // painel pequeno demais pra dividir
        }
        let id = self.next_id;
        let active = self.tabs.active();
        let cwd = self.panes.get(&active).and_then(|p| p.pty.cwd());
        if !self.tabs.selected_mut().layout.split(active, id, vertical) {
            return;
        }
        self.next_id += 1;
        // Fit the font and resize existing panes before the new shell can emit output.
        // Otherwise startup tools see a temporary, much narrower PTY.
        self.relayout();
        let nrc = self.rects.iter().find(|(i, _)| *i == id).map(|x| x.1).unwrap_or(rc);
        let (cols, rows) = self.pane_size(&nrc);
        self.spawn_pane(id, cols, rows, cwd, None, nrc.w as u32, nrc.h as u32);
        self.tabs.selected_mut().active = id;
        self.window.request_redraw();
        self.update_title();
        trace_latency("split", start);
    }

    fn close_pane(&mut self, id: usize) {
        self.dragging = None;
        if self.panes.remove(&id).is_none() {
            return;
        }
        if self.selecting == Some(id) {
            self.selecting = None;
        }
        self.tabs.remove_pane(id);
        if self.tabs.items.is_empty() {
            self.quit = true;
        } else {
            self.reset_pointer_state();
            self.relayout();
            self.update_title();
        }
    }

    fn focus_dir(&mut self, dx: f32, dy: f32) {
        let cur = match self.rects.iter().find(|(i, _)| *i == self.tabs.active()) {
            Some((_, rc)) => *rc,
            None => return,
        };
        let (cx, cy) = (cur.x + cur.w / 2.0, cur.y + cur.h / 2.0);
        let mut best: Option<(f32, usize)> = None;
        for (id, rc) in &self.rects {
            if *id == self.tabs.active() {
                continue;
            }
            let (ox, oy) = (rc.x + rc.w / 2.0 - cx, rc.y + rc.h / 2.0 - cy);
            let (along, across) = if dx != 0.0 { (ox * dx, oy.abs()) } else { (oy * dy, ox.abs()) };
            if along <= 0.0 {
                continue;
            }
            let score = along + 2.0 * across;
            if best.map_or(true, |(b, _)| score < b) {
                best = Some((score, *id));
            }
        }
        if let Some((_, id)) = best {
            self.tabs.selected_mut().active = id;
            self.update_title();
            self.window.request_redraw();
        }
    }

    fn resize_dir(&mut self, vertical: bool, delta: f32) {
        let active = self.tabs.active();
        if self.tabs.selected_mut().layout.adjust(active, vertical, delta) {
            self.relayout();
        }
    }

    fn change_font_size(&mut self, delta: f32) {
        let base = fitted_font_size(&self.fitted_font_config(), self.base_cell, &self.rects, 0.0);
        let minimum = self.cfg.font.min_size.clamp(6.0, 72.0);
        self.font_zoom = (self.rendered_font_size + delta).clamp(minimum, 72.0) - base;
        self.relayout();
    }

    fn do_action(&mut self, a: Action) {
        match a {
            Action::SplitV => self.split(true),
            Action::SplitH => self.split(false),
            Action::Close => {
                let id = self.tabs.active();
                self.close_pane(id);
            }
            Action::FocusL => self.focus_dir(-1.0, 0.0),
            Action::FocusR => self.focus_dir(1.0, 0.0),
            Action::FocusU => self.focus_dir(0.0, -1.0),
            Action::FocusD => self.focus_dir(0.0, 1.0),
            Action::ResizeL => self.resize_dir(true, -0.05),
            Action::ResizeR => self.resize_dir(true, 0.05),
            Action::ResizeU => self.resize_dir(false, -0.05),
            Action::ResizeD => self.resize_dir(false, 0.05),
            Action::Copy => {
                if let Some(t) = self.panes.get(&self.tabs.active()).and_then(|p| p.term.selection_text()) {
                    clip_copy(&t);
                }
            }
            Action::Paste => self.paste(false),
            Action::FontIncrease => {
                self.change_font_size(1.0);
            }
            Action::FontDecrease => {
                self.change_font_size(-1.0);
            }
            Action::FontReset => {
                self.font_zoom = 0.0;
                self.relayout();
            }
            Action::Appearance => self.open_appearance(),
            Action::NewTab => self.new_tab(),
            Action::CloseTab => self.close_tab(self.tabs.current),
            Action::NextTab => self.cycle_tab(1),
            Action::PreviousTab => self.cycle_tab(-1),
        }
    }

    fn match_binding(&self, key: &Key) -> Option<Action> {
        let name = key_name(key)?;
        let m = self.mods;
        // "+" varies by keyboard layout; accept it with or without Shift.
        if self.cfg.keybindings.font_increase == "ctrl+equal"
            && m.control_key() && !m.alt_key() && !m.super_key() && name == "plus" {
            return Some(Action::FontIncrease);
        }
        self.keys
            .iter()
            .find(|(_, b)| b.ctrl == m.control_key() && b.alt == m.alt_key() && b.shift == m.shift_key() && b.key == name)
            .map(|(a, _)| *a)
    }

    // ---------- teclado ----------
    fn encode_key(&self, key: &Key, text: Option<&str>, app: bool) -> Option<Vec<u8>> {
        let m = self.mods;
        let (ctrl, alt, shift) = (m.control_key(), m.alt_key(), m.shift_key());
        let modn = 1 + shift as u8 + 2 * alt as u8 + 4 * ctrl as u8;
        let csi = |c: char| -> Vec<u8> {
            if modn > 1 {
                format!("\x1b[1;{modn}{c}").into_bytes()
            } else if app {
                format!("\x1bO{c}").into_bytes()
            } else {
                format!("\x1b[{c}").into_bytes()
            }
        };
        let tilde = |n: u8| -> Vec<u8> {
            if modn > 1 { format!("\x1b[{n};{modn}~").into_bytes() } else { format!("\x1b[{n}~").into_bytes() }
        };
        let fkey = |c: char| -> Vec<u8> {
            if modn > 1 { format!("\x1b[1;{modn}{c}").into_bytes() } else { format!("\x1bO{c}").into_bytes() }
        };
        let esc = |mut v: Vec<u8>| -> Vec<u8> {
            if alt {
                v.insert(0, 0x1b);
            }
            v
        };
        match key {
            Key::Named(n) => Some(match n {
                NamedKey::Enter => esc(b"\r".to_vec()),
                NamedKey::Backspace => {
                    if ctrl { vec![0x08] } else { esc(vec![0x7f]) }
                }
                NamedKey::Tab => {
                    if shift { b"\x1b[Z".to_vec() } else { esc(b"\t".to_vec()) }
                }
                NamedKey::Escape => vec![0x1b],
                NamedKey::Space => {
                    if ctrl { vec![0] } else { esc(b" ".to_vec()) }
                }
                NamedKey::ArrowUp => csi('A'),
                NamedKey::ArrowDown => csi('B'),
                NamedKey::ArrowRight => csi('C'),
                NamedKey::ArrowLeft => csi('D'),
                NamedKey::Home => csi('H'),
                NamedKey::End => csi('F'),
                NamedKey::Insert => tilde(2),
                NamedKey::Delete => tilde(3),
                NamedKey::PageUp => tilde(5),
                NamedKey::PageDown => tilde(6),
                NamedKey::F1 => fkey('P'),
                NamedKey::F2 => fkey('Q'),
                NamedKey::F3 => fkey('R'),
                NamedKey::F4 => fkey('S'),
                NamedKey::F5 => tilde(15),
                NamedKey::F6 => tilde(17),
                NamedKey::F7 => tilde(18),
                NamedKey::F8 => tilde(19),
                NamedKey::F9 => tilde(20),
                NamedKey::F10 => tilde(21),
                NamedKey::F11 => tilde(23),
                NamedKey::F12 => tilde(24),
                _ => return text.map(|t| esc(t.as_bytes().to_vec())),
            }),
            Key::Character(s) => {
                let mut chars = s.chars();
                if let (true, Some(c), None) = (ctrl, chars.next(), chars.next()) {
                    let lc = c.to_ascii_lowercase();
                    let b = match lc {
                        'a'..='z' => Some(lc as u8 - 96),
                        '@' | '2' | ' ' => Some(0),
                        '[' | '3' => Some(27),
                        '\\' | '4' => Some(28),
                        ']' | '5' => Some(29),
                        '^' | '6' => Some(30),
                        '_' | '7' | '/' => Some(31),
                        '8' => Some(127),
                        _ => None,
                    };
                    if let Some(b) = b {
                        return Some(esc(vec![b]));
                    }
                }
                text.map(|t| esc(t.as_bytes().to_vec()))
            }
            _ => text.map(|t| t.as_bytes().to_vec()),
        }
    }

    fn paste(&mut self, primary: bool) {
        let bp = self.panes.get(&self.tabs.active()).map(|p| p.term.bracketed_paste).unwrap_or(false);
        if let Some(t) = clip_paste(primary) {
            let t = t.replace('\x1b', "");
            let id = self.tabs.active();
            if bp {
                let mut v = b"\x1b[200~".to_vec();
                v.extend_from_slice(t.as_bytes());
                v.extend_from_slice(b"\x1b[201~");
                self.send(id, &v);
            } else {
                let t = t.replace("\r\n", "\r").replace('\n', "\r");
                self.send(id, t.as_bytes());
            }
        }
    }

    fn on_key(&mut self, ev: &KeyEvent) {
        if ev.state != ElementState::Pressed {
            return;
        }
        if self.setup.is_some() {
            self.on_setup_key(&ev.logical_key);
            return;
        }
        if self.initial_command.is_some() { return; }
        if self.appearance.is_some() {
            self.on_appearance_key(&ev.logical_key);
            return;
        }
        if let Some(a) = self.match_binding(&ev.logical_key) {
            self.do_action(a);
            return;
        }
        if self.mods.alt_key() && !self.mods.control_key() && !self.mods.shift_key() && !self.mods.super_key() {
            if let Key::Character(s) = &ev.logical_key {
                if let Ok(number @ 1..=9) = s.parse::<usize>() {
                    self.select_tab(number - 1);
                    return;
                }
            }
        }
        let id = self.tabs.active();
        let (alt_screen, app) = match self.panes.get(&id) {
            Some(p) => (p.term.alt, p.term.app_cursor),
            None => return,
        };
        if self.mods.shift_key() && !alt_screen {
            let rows = self.panes[&id].term.rows as isize;
            let delta = match &ev.logical_key {
                Key::Named(NamedKey::PageUp) => Some(rows - 1),
                Key::Named(NamedKey::PageDown) => Some(-(rows - 1)),
                _ => None,
            };
            if let Some(d) = delta {
                if let Some(p) = self.panes.get_mut(&id) {
                    p.term.scroll_view(d);
                }
                self.window.request_redraw();
                return;
            }
        }
        let text = ev.text.as_ref().map(|s| s.as_str());
        if let Some(bytes) = self.encode_key(&ev.logical_key, text, app) {
            if let Some(p) = self.panes.get_mut(&id) {
                if p.term.scroll_off > 0 || p.term.sel.is_some() {
                    p.term.scroll_off = 0;
                    p.term.sel = None;
                    self.window.request_redraw();
                }
            }
            self.send(id, &bytes);
        }
    }

    // ---------- mouse ----------
    fn divider_at_mouse(&self) -> Option<Divider> {
        let size = self.window.inner_size();
        let area = self.content_area(size.width, size.height);
        self.tabs.selected().layout.divider_at(area, self.gap(), self.mouse.0 as f32, self.mouse.1 as f32)
    }

    fn update_mouse_cursor(&mut self) {
        let divider = self.dragging.as_ref().cloned().or_else(|| {
            if self.selecting.is_none() && self.btn_down.is_none() { self.divider_at_mouse() } else { None }
        });
        let icon = match divider {
            Some(d) if d.vertical => CursorIcon::ColResize,
            Some(_) => CursorIcon::RowResize,
            None => CursorIcon::Default,
        };
        if self.cursor_icon != icon {
            self.window.set_cursor_icon(icon);
            self.cursor_icon = icon;
        }
    }

    fn pane_at(&self) -> Option<usize> {
        let (x, y) = (self.mouse.0 as f32, self.mouse.1 as f32);
        self.rects.iter().find(|(_, rc)| rc.contains(x, y)).map(|(i, _)| *i)
    }

    fn cell_at(&self, id: usize) -> (usize, usize) {
        let rc = match self.rects.iter().find(|(i, _)| *i == id) {
            Some((_, rc)) => *rc,
            None => return (0, 0),
        };
        let (cols, rows) = self.panes.get(&id).map(|p| (p.term.cols, p.term.rows)).unwrap_or((1, 1));
        let c = (((self.mouse.0 - rc.x as f64) / self.r.cell_w as f64).floor().max(0.0) as usize).min(cols - 1);
        let r = (((self.mouse.1 - rc.y as f64) / self.r.cell_h as f64).floor().max(0.0) as usize).min(rows - 1);
        (c, r)
    }

    fn mouse_report(&mut self, id: usize, btn: u8, pressed: bool, motion: bool) {
        let (c, r) = self.cell_at(id);
        let sgr = match self.panes.get(&id) {
            Some(p) => p.term.sgr_mouse,
            None => return,
        };
        let m = &self.mods;
        let mut b = btn + if m.shift_key() { 4 } else { 0 } + if m.alt_key() { 8 } else { 0 } + if m.control_key() { 16 } else { 0 };
        if motion {
            b += 32;
        }
        let bytes = if sgr {
            format!("\x1b[<{};{};{}{}", b, c + 1, r + 1, if pressed { 'M' } else { 'm' }).into_bytes()
        } else {
            if c + 1 > 222 || r + 1 > 222 {
                return;
            }
            let cb = if !pressed && btn < 64 { 3 + (b & !3) } else { b };
            vec![0x1b, b'[', b'M', 32 + cb, 32 + (c + 1) as u8, 32 + (r + 1) as u8]
        };
        self.send(id, &bytes);
    }

    fn on_mouse_button(&mut self, state: ElementState, button: MouseButton) {
        if self.setup.is_some() || self.appearance.is_some() || self.initial_command.is_some() || self.quit { return; }
        let pressed = state == ElementState::Pressed;
        if self.in_tab_bar() {
            if pressed {
                let column = ((self.mouse.0 - self.pad() as f64) / self.r.cell_w.max(1) as f64) as usize;
                let hit = tabs::bar_hit(self.tab_bar_columns(), self.tabs.items.len(), self.tabs.current, column);
                match (button, hit) {
                    (MouseButton::Left, Some(tabs::Hit::New)) => self.new_tab(),
                    (MouseButton::Middle, Some(tabs::Hit::Select(index))) => self.close_tab(index),
                    (MouseButton::Left, Some(tabs::Hit::Select(index))) => self.select_tab(index),
                    _ => {}
                }
            }
            if !pressed {
                self.selecting = None;
                self.btn_down = None;
                if self.dragging.take().is_some() { self.relayout(); }
            }
            return;
        }
        if button == MouseButton::Left {
            if !pressed && self.dragging.take().is_some() {
                self.relayout();
                self.update_mouse_cursor();
                return;
            }
            if pressed {
                if let Some(divider) = self.divider_at_mouse() {
                    self.dragging = Some(divider);
                    self.selecting = None;
                    self.btn_down = None;
                    self.update_mouse_cursor();
                    return;
                }
            } else if self.pane_at().is_none() {
                self.selecting = None;
                self.btn_down = None;
                self.update_mouse_cursor();
                return;
            }
        }
        let id = match self.pane_at() {
            Some(i) => i,
            None => return,
        };
        if pressed && id != self.tabs.active() {
            self.tabs.selected_mut().active = id;
            self.update_title();
            self.window.request_redraw();
        }
        let reporting = self.panes.get(&id).map(|p| p.term.mouse_mode > 0).unwrap_or(false) && !self.mods.shift_key();
        let code = match button {
            MouseButton::Left => 0,
            MouseButton::Middle => 1,
            MouseButton::Right => 2,
            _ => return,
        };
        if reporting {
            self.btn_down = if pressed { Some(code) } else { None };
            self.mouse_report(id, code, pressed, false);
            return;
        }
        match (button, pressed) {
            (MouseButton::Left, true) => {
                let (c, r) = self.cell_at(id);
                if let Some(p) = self.panes.get_mut(&id) {
                    self.anchor = (p.term.display_abs(r), c);
                    p.term.sel = None;
                }
                self.selecting = Some(id);
                self.window.request_redraw();
            }
            (MouseButton::Left, false) => {
                if let Some(sid) = self.selecting.take() {
                    if let Some(p) = self.panes.get_mut(&sid) {
                        if let Some((a, b)) = p.term.sel {
                            if a == b {
                                p.term.sel = None;
                            }
                        }
                    }
                }
                self.window.request_redraw();
            }
            (MouseButton::Middle, true) => self.paste(true),
            _ => {}
        }
    }

    fn on_mouse_move(&mut self) {
        if self.setup.is_some() || self.appearance.is_some() || self.quit { return; }
        self.update_mouse_cursor();
        if let Some(divider) = self.dragging.as_ref() {
            let gap = self.gap();
            let cell = self.minimum_pane_cell();
            let minimum = (cell.0 as f32 * 36.0, cell.1 as f32 * 18.0);
            if self.tabs.selected_mut().layout.drag_divider(divider, gap, self.mouse.0 as f32, self.mouse.1 as f32, minimum) {
                self.schedule_relayout();
            }
            return;
        }
        if let Some(sid) = self.selecting {
            let (c, r) = self.cell_at(sid);
            let anchor = self.anchor;
            if let Some(p) = self.panes.get_mut(&sid) {
                p.term.sel = Some((anchor, (p.term.display_abs(r), c)));
            }
            self.window.request_redraw();
            return;
        }
        let id = match self.pane_at() {
            Some(i) => i,
            None => return,
        };
        let cell = self.cell_at(id);
        let mm = self.panes.get(&id).map(|p| p.term.mouse_mode).unwrap_or(0);
        if mm > 0 && !self.mods.shift_key() && cell != self.last_cell {
            self.last_cell = cell;
            if mm == 3 || (mm == 2 && self.btn_down.is_some()) {
                let b = self.btn_down.unwrap_or(3);
                self.mouse_report(id, b, true, true);
            }
        }
    }

    fn on_wheel(&mut self, delta: MouseScrollDelta) {
        if self.setup.is_some() || self.appearance.is_some() || self.quit { return; }
        self.wheel_acc += match delta {
            MouseScrollDelta::LineDelta(_, y) => y * 3.0,
            MouseScrollDelta::PixelDelta(p) => p.y as f32 / self.r.cell_h as f32,
        };
        let n = self.wheel_acc.trunc() as isize;
        if n == 0 {
            return;
        }
        self.wheel_acc -= n as f32;
        if self.in_tab_bar() {
            self.cycle_tab(if n > 0 { -1 } else { 1 });
            return;
        }
        let id = self.pane_at().unwrap_or(self.tabs.active());
        let (mm, alt, app) = match self.panes.get(&id) {
            Some(p) => (p.term.mouse_mode, p.term.alt, p.term.app_cursor),
            None => return,
        };
        let up = n > 0;
        if mm > 0 && !self.mods.shift_key() {
            for _ in 0..n.abs() {
                self.mouse_report(id, if up { 64 } else { 65 }, true, false);
            }
        } else if alt {
            let a: &[u8] = match (up, app) {
                (true, true) => b"\x1bOA",
                (true, false) => b"\x1b[A",
                (false, true) => b"\x1bOB",
                (false, false) => b"\x1b[B",
            };
            for _ in 0..n.abs() {
                self.send(id, a);
            }
        } else {
            if let Some(p) = self.panes.get_mut(&id) {
                p.term.scroll_view(n);
            }
            self.window.request_redraw();
        }
    }

    fn handle(&mut self, event: Event<UserEvent>, elwt: &EventLoopWindowTarget<UserEvent>) {
        if self.quit {
            elwt.exit();
            return;
        }
        match event {
            Event::UserEvent(UserEvent::Wake) => self.drain(),
            Event::UserEvent(UserEvent::PaneExit(id)) => {
                self.drain();
                self.close_pane(id);
            }
            Event::UserEvent(UserEvent::ConfigChanged) => self.reload(),
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    self.shutdown();
                    elwt.exit();
                }
                WindowEvent::Resized(_) => {
                    self.dragging = None;
                    self.schedule_relayout();
                }
                WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                    self.scale = scale_factor;
                    self.r.set_font(&self.cfg.font.family, self.cfg.font.size, self.scale, self.cfg.font.line_height);
                    self.base_cell = (self.r.cell_w, self.r.cell_h);
                    self.rendered_font_size = self.cfg.font.size;
                    self.relayout();
                }
                WindowEvent::RedrawRequested => {
                    self.drain();
                    self.redraw();
                }
                WindowEvent::ModifiersChanged(m) => self.mods = m.state(),
                WindowEvent::Focused(f) => {
                    self.focused = f;
                    if !f {
                        if self.dragging.take().is_some() { self.relayout(); }
                        self.selecting = None;
                        self.btn_down = None;
                        self.window.set_cursor_icon(CursorIcon::Default);
                        self.cursor_icon = CursorIcon::Default;
                    }
                    self.window.request_redraw();
                }
                WindowEvent::KeyboardInput { event, .. } => self.on_key(&event),
                WindowEvent::MouseInput { state, button, .. } => self.on_mouse_button(state, button),
                WindowEvent::CursorMoved { position, .. } => {
                    self.mouse = (position.x, position.y);
                    self.on_mouse_move();
                }
                WindowEvent::MouseWheel { delta, .. } => self.on_wheel(delta),
                WindowEvent::CursorLeft { .. } if self.dragging.is_none() => {
                    self.window.set_cursor_icon(CursorIcon::Default);
                    self.cursor_icon = CursorIcon::Default;
                }
                _ => {}
            },
            Event::AboutToWait => {
                if self.layout_due.is_some_and(|due| Instant::now() >= due) {
                    self.relayout();
                }
                elwt.set_control_flow(match self.layout_due {
                    Some(due) => ControlFlow::WaitUntil(due),
                    None => ControlFlow::Wait,
                });
            }
            _ => {}
        }
        if self.quit {
            elwt.exit();
        }
    }
}

// ---------- modo snapshot (teste sem janela) ----------
fn snapshot(path: &str, cmd: Vec<String>, cols: usize, rows: usize, wait_ms: u64, split: Option<bool>, workdir: Option<PathBuf>) {
    let (cfg, theme) = config::load();
    let mut r = Renderer::new(Target::Offscreen, (1, 1), &cfg.font.family, cfg.font.size, 1.0, cfg.font.line_height);
    r.set_theme(&theme, cfg.window.opacity);
    let pad = cfg.window.padding as f32;
    let (cw, ch) = (r.cell_w as f32, r.cell_h as f32);
    let (w, h) = ((cols as f32 * cw + 2.0 * pad) as u32, (rows as f32 * ch + 2.0 * pad) as u32);
    r.resize(w, h);
    let mut layout = Node::Leaf(0);
    if let Some(v) = split {
        layout.split(0, 1, v);
    }
    let mut rects = vec![];
    let mut divs = vec![];
    let area = Rect { x: pad, y: pad, w: w as f32 - 2.0 * pad, h: h as f32 - 2.0 * pad };
    layout.layout(area, 8.0, 1.0, &mut rects, &mut divs);
    let mut panes: Vec<(usize, Rect, Term, Pty, Box<dyn Write + Send>, mpsc::Receiver<Vec<u8>>)> = vec![];
    for (id, rc) in &rects {
        let (c, rw) = (((rc.w / cw) as usize).max(1), ((rc.h / ch) as usize).max(1));
        let mut term = Term::new(c, rw, cfg.scrollback);
        let (fg, bg) = r.theme_fg_bg();
        term.theme_fg = fg;
        term.theme_bg = bg;
        term.cell_px = (r.cell_w, r.cell_h);
        let pty = Pty::spawn(&cmd, c as u16, rw as u16, workdir.clone()).expect("spawn");
        pty.resize(c as u16, rw as u16, rc.w as u16, rc.h as u16);
        let mut reader = pty.reader().unwrap();
        let writer = pty.writer().unwrap();
        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        thread::spawn(move || {
            let mut buf = vec![0u8; 65536];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
        panes.push((*id, *rc, term, pty, writer, rx));
    }
    let deadline = std::time::Instant::now() + Duration::from_millis(wait_ms);
    while std::time::Instant::now() < deadline {
        for p in panes.iter_mut() {
            if let Ok(d) = p.5.recv_timeout(Duration::from_millis(20)) {
                p.2.advance(&d);
                if !p.2.replies.is_empty() {
                    let rep = std::mem::take(&mut p.2.replies);
                    let _ = p.4.write_all(&rep);
                }
            }
        }
    }
    let views = panes
        .iter()
        .map(|(id, rc, term, _, _, _)| PaneView { uid: *id as u32, term, x: rc.x, y: rc.y, w: rc.w, h: rc.h, focused: *id == 0, active: *id == 0 })
        .collect();
    let frame = Frame {
        panes: views,
        dividers: divs.iter().map(|d| [d.x, d.y, d.w, d.h]).collect(),
        cursor_default: shape_of(&cfg),
        bold_as_bright: cfg.font.bold_as_bright,
    };
    r.build(&frame);
    let rgba = r.snapshot();
    std::fs::write(path, rgba).expect("escrever snapshot");
    println!("{w}x{h}");
}

fn reflow_selftest() {
    let mut t = Term::new(20, 5, 100);
    t.advance(b"abcdefghijklmnopqrstuvwxyz0123456789\r\nlinha dois\r\n$ ");
    let dump = |t: &Term, tag: &str| {
        println!("== {tag}: {}x{} cursor=({},{}) scrollback={}", t.cols, t.rows, t.cx, t.cy, t.scrollback.len());
        for r in 0..t.rows {
            let s: String = t.grid[r].iter().map(|c| c.ch).collect();
            println!("|{}|", s.trim_end());
        }
    };
    dump(&t, "20 colunas");
    t.resize(10, 5);
    dump(&t, "10 colunas");
    t.resize(40, 5);
    dump(&t, "40 colunas");
}

fn demo_png() -> Vec<u8> {
    let (w, h) = (480u32, 270u32);
    let img = image::ImageBuffer::from_fn(w, h, |x, y| {
        let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
        let (dx, dy) = (x as f32 - 240.0, y as f32 - 135.0);
        if (dx * dx + dy * dy).sqrt() < 70.0 {
            image::Rgba([255u8, 255, 255, 255])
        } else {
            image::Rgba([(fx * 255.0) as u8, (fy * 200.0) as u8, (255.0 * (1.0 - fx)) as u8, 255])
        }
    });
    let mut c = std::io::Cursor::new(vec![]);
    let _ = image::DynamicImage::ImageRgba8(img).write_to(&mut c, image::ImageFormat::Png);
    c.into_inner()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|s| s.as_str()) == Some("--version") { println!("Kyot {} (KGP 1.3)", env!("CARGO_PKG_VERSION")); return; }
    if args.first().map(|s| s.as_str()) == Some("img") { if let Err(e)=kgp_cli::run(&args[1..]) { eprintln!("kyot img: {e}"); std::process::exit(1); } return; }
    if args.first().map(|s| s.as_str()) == Some("--set-default-terminal") {
        match terminal_setup::configure_default_terminal() {
            Ok(()) => {
                let (mut cfg, _) = config::load();
                cfg.setup_done = true;
                config::save(&cfg);
                println!("Kyot configurado como terminal padrão (KDE/Dolphin, XFCE/Thunar e XDG; GSettings quando disponível).");
            }
            Err(e) => {
                eprintln!("kyot: falha ao configurar o terminal padrão: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if args.first().map(|s| s.as_str()) == Some("--reflow-test") {
        reflow_selftest();
        return;
    }
    let mut cmd: Option<Vec<String>> = None;
    let mut smoke_test = false;
    let mut snap: Option<String> = None;
    let mut workdir: Option<PathBuf> = None;
    let (mut cols, mut rows, mut wait) = (80usize, 24usize, 1500u64);
    let mut split: Option<bool> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--low-memory" => {
                eprintln!("kyot: o modo CPU foi removido; execute kyot para usar GPU.");
                std::process::exit(2);
            }
            "--gpu" => {} // Compatibilidade com atalhos de versões anteriores.
            "-e" | "--command" => {
                cmd = Some(args[i + 1..].to_vec());
                break;
            }
            "--workdir" => {
                if let Some(dir) = args.get(i + 1) {
                    workdir = Some(PathBuf::from(dir));
                    i += 1;
                }
            }
            s if s.starts_with("--workdir=") => {
                workdir = Some(PathBuf::from(&s["--workdir=".len()..]));
            }
            "--snapshot" => {
                snap = args.get(i + 1).cloned();
                i += 1;
            }
            "--cols" => {
                cols = args.get(i + 1).and_then(|x| x.parse().ok()).unwrap_or(80);
                i += 1;
            }
            "--rows" => {
                rows = args.get(i + 1).and_then(|x| x.parse().ok()).unwrap_or(24);
                i += 1;
            }
            "--split" => {
                split = args.get(i + 1).map(|x| x == "v");
                i += 1;
            }
            "--wait" => {
                wait = args.get(i + 1).and_then(|x| x.parse().ok()).unwrap_or(1500);
                i += 1;
            }
            "--smoke-test" => { smoke_test = true; }
            "--config-dir" => {
                println!("{}", config::dir().display());
                return;
            }
            "-h" | "--help" => {
                println!("kyot — Seu terminal. Suas regras.\n  kyot [--workdir DIR] [-e comando args...]\n  Janela nativa e GPU; Linux: Wayland ou X11\n  KYOT_WINDOW_BACKEND=auto|wayland|x11 seleciona o backend Linux\n  Transparencia conforme o tema; blur opcional conforme o ambiente\n  --gpu          aceito por compatibilidade; GPU sempre ativa\n  --workdir DIR  abre o shell na pasta\n  --set-default-terminal  configura o terminal padrao (Linux)\n  --config-dir   mostra a pasta de config/temas\n  --snapshot ARQ [--cols N --rows N --wait MS] -e cmd   renderiza sem janela\n  Abas: Ctrl+Shift+T nova, Ctrl+PageUp/PageDown alterna, Alt+1..9 seleciona\n  Ctrl+Shift+Q fecha a aba; Ctrl+Shift+W fecha o painel\n  Fonte: Ctrl++ / Ctrl+= aumenta, Ctrl+- diminui, Ctrl+0 restaura");
                return;
            }
            _ => {}
        }
        i += 1;
    }
    if let Some(path) = snap {
        let c = cmd.unwrap_or_else(|| vec![desktop::default_shell()]);
        snapshot(&path, c, cols, rows, wait, split, workdir);
        return;
    }
    let event_loop = desktop::event_loop::<UserEvent>()
        .unwrap_or_else(|error| {
            eprintln!("kyot: não foi possível abrir a janela: {error}");
            std::process::exit(1);
        });
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App::new(&event_loop, cmd, workdir);
    desktop::trace("application ready; entering event loop");
    let start = Instant::now();
    let mut frames = 0;
    event_loop.run(move |event, elwt| {
        if matches!(&event, Event::WindowEvent { event: WindowEvent::RedrawRequested, .. }) {
            frames += 1;
        }
        let tick = matches!(&event, Event::AboutToWait);
        app.handle(event, elwt);
        if smoke_test && tick {
            if frames > 0 && !app.panes.is_empty() && start.elapsed() > Duration::from_secs(2) {
                app.shutdown();
                eprintln!("kyot: native window/GPU smoke check passed ({frames} frames)");
                elwt.exit();
            } else if start.elapsed() > Duration::from_secs(15) {
                eprintln!("kyot: native window/GPU smoke check timed out");
                std::process::exit(1);
            } else {
                app.window.request_redraw();
                elwt.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(50)));
            }
        }
    }).expect("loop");
}
