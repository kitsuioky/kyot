//! Armazenamento de imagens e posicionamento inline usados pelo KGP.
use super::kgp::Sizing;
use super::Term;
use std::collections::HashSet;

pub struct Image {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    pub gen: u64,
}

#[derive(Clone)]
pub struct Placement {
    pub image: u32,
    /// linha absoluta (scrollback + grade) do canto superior esquerdo
    pub abs: isize,
    pub col: usize,
    pub cols: usize,
    pub rows: usize,
    pub z: i32,
    /// recorte da imagem em pixels (x, y, w, h)
    pub src: (u32, u32, u32, u32),
    pub alt: bool,
    /// regras de tamanho do KGP (a imagem acompanha o layout ao redimensionar)
    pub sizing: Sizing,
    pub reserved_rows: usize,
}

impl Placement {
    pub fn geometry(&self, cols: usize, rows: usize, cell: (u32, u32)) -> (f32, f32, f32) {
        let (cw, ch) = (cell.0.max(1) as f32, cell.1.max(1) as f32);
        let x = self.col as f32 * cw;
        let spec = self.sizing;
        let area = cols.saturating_sub(self.col).max(1) as f32 * cw;
        let (w, h) = spec.size(self.src.2, self.src.3, area, rows.saturating_sub(1).max(1) as f32 * ch, cw, ch);
        (if spec.center { x + (area - w) / 2. } else { x }, w, h)
    }
}

impl Term {
    pub(super) fn k_store(&mut self, id: u32, mut img: Image) -> bool {
        if img.rgba.len() > self.max_image_bytes {
            return false;
        }
        self.gen_counter += 1;
        img.gen = self.gen_counter;
        self.img_bytes += img.rgba.len();
        if let Some(old) = self.images.insert(id, img) {
            self.img_bytes -= old.rgba.len();
        }
        while self.img_bytes > self.max_image_bytes {
            let used: HashSet<u32> = self.placements.iter().map(|p| p.image).collect();
            let victim = self
                .images
                .iter()
                .filter(|(k, _)| **k != id)
                .min_by_key(|(k, im)| (used.contains(k), im.gen))
                .map(|(k, _)| *k);
            match victim {
                Some(v) => {
                    if let Some(im) = self.images.remove(&v) {
                        self.img_bytes -= im.rgba.len();
                    }
                    self.placements.retain(|p| p.image != v);
                }
                None => break,
            }
        }
        true
    }

    pub(super) fn shift_main_placements(&mut self) {
        self.layout_lines = self.layout_lines.drain().filter_map(|row| row.checked_sub(1)).collect();
        for p in self.placements.iter_mut().filter(|p| !p.alt) {
            p.abs -= 1;
        }
        self.placements.retain(|p| p.alt || p.abs + p.rows as isize > 0);
    }

    pub(super) fn shift_alt_placements(&mut self) {
        let (t, b) = (self.top as isize, self.bottom as isize);
        for p in self.placements.iter_mut().filter(|p| p.alt) {
            if p.abs >= t && p.abs <= b {
                p.abs -= 1;
            }
        }
        self.placements.retain(|p| !p.alt || p.abs + p.rows as isize > t);
    }

    pub(super) fn erase_placements(&mut self, from: usize, to: usize) {
        let sb = self.sb_len() as isize;
        let alt = self.alt;
        self.placements.retain(|p| {
            if p.alt != alt {
                return true;
            }
            let row = p.abs - sb;
            !(row >= from as isize && row <= to as isize)
        });
    }
}
