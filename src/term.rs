//! Emulador de terminal do zero: parser VT/xterm + grade de células.
use std::collections::{HashMap, HashSet, VecDeque};

mod image;
mod kgp;
pub use image::{Image, Placement};

pub const BOLD: u8 = 1;
pub const DIM: u8 = 2;
pub const ITALIC: u8 = 4;
pub const UNDERLINE: u8 = 8;
pub const INVERSE: u8 = 16;
pub const HIDDEN: u8 = 32;
pub const STRIKE: u8 = 64;
/// marca interna: a linha continua na próxima (quebra automática); usada no reflow
pub const WRAPF: u8 = 128;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Color {
    Default,
    Idx(u8),
    Rgb(u8, u8, u8),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cell {
    pub ch: char,
    pub fg: Color,
    pub bg: Color,
    pub attrs: u8,
    /// 0 normal, 1 cabeça larga, 2 metade direita, 3 preenchimento antes de quebra larga
    pub wide: u8,
}

impl Cell {
    pub fn blank(bg: Color) -> Cell {
        Cell { ch: ' ', fg: Color::Default, bg, attrs: 0, wide: 0 }
    }
}

#[derive(Clone, Copy)]
struct Pen {
    fg: Color,
    bg: Color,
    attrs: u8,
}
impl Pen {
    const DEFAULT: Pen = Pen { fg: Color::Default, bg: Color::Default, attrs: 0 };
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Block,
    Underline,
    Beam,
}

#[derive(Clone, Copy, PartialEq)]
enum St {
    Ground,
    Esc,
    EscInter,
    Csi,
    CsiIgnore,
    Str(u8),
    StrEsc(u8),
}

#[derive(Clone, Copy)]
struct Saved {
    cx: usize,
    cy: usize,
    pen: Pen,
    wrap_pending: bool,
}

pub fn char_width(c: char) -> usize {
    let u = c as u32;
    if u < 0x20 || (0x7f..0xa0).contains(&u) {
        return 0;
    }
    if (0x300..=0x36f).contains(&u) || (0x200b..=0x200f).contains(&u) || u == 0xfe0f || u == 0xfe0e || (0x20d0..=0x20ff).contains(&u) {
        return 0;
    }
    let wide = (0x1100..=0x115f).contains(&u)
        || (0x2e80..=0x303e).contains(&u)
        || (0x3041..=0x33ff).contains(&u)
        || (0x3400..=0x4dbf).contains(&u)
        || (0x4e00..=0x9fff).contains(&u)
        || (0xa000..=0xa4cf).contains(&u)
        || (0xac00..=0xd7a3).contains(&u)
        || (0xf900..=0xfaff).contains(&u)
        || (0xfe30..=0xfe6f).contains(&u)
        || (0xff00..=0xff60).contains(&u)
        || (0xffe0..=0xffe6).contains(&u)
        || (0x1f300..=0x1f64f).contains(&u)
        || (0x1f900..=0x1f9ff).contains(&u)
        || (0x20000..=0x3fffd).contains(&u);
    if wide { 2 } else { 1 }
}

fn gfx_char(c: char) -> char {
    match c {
        'j' => '┘', 'k' => '┐', 'l' => '┌', 'm' => '└', 'n' => '┼', 'q' => '─',
        't' => '├', 'u' => '┤', 'v' => '┴', 'w' => '┬', 'x' => '│', 'a' => '▒',
        '`' => '◆', 'f' => '°', 'g' => '±', 'o' => '⎺', 's' => '⎽', '~' => '·',
        '{' => 'π', '|' => '≠', '}' => '£', _ => c,
    }
}

pub struct Term {
    // Cursor-addressed tables/logos are spatial layouts, not paragraphs.
    layout_lines: HashSet<usize>,
    layout_context: bool,
    pub cols: usize,
    pub rows: usize,
    pub grid: Vec<Vec<Cell>>,
    alt_grid: Vec<Vec<Cell>>,
    pub scrollback: VecDeque<Vec<Cell>>,
    pub max_scrollback: usize,
    max_scrollback_bytes: usize,
    pub(super) max_image_bytes: usize,
    pub scroll_off: usize,
    pub cx: usize,
    pub cy: usize,
    wrap_pending: bool,
    pen: Pen,
    saved: Saved,
    saved_alt: Saved,
    top: usize,
    bottom: usize,
    tabs: Vec<bool>,
    pub alt: bool,
    // modos
    autowrap: bool,
    insert: bool,
    origin: bool,
    pub cursor_visible: bool,
    pub app_cursor: bool,
    pub bracketed_paste: bool,
    pub mouse_mode: u8,
    pub sgr_mouse: bool,
    pub cursor_shape: Option<Shape>,
    charset_gfx: bool,
    last_char: char,
    // saída
    pub title: String,
    pub title_dirty: bool,
    pub replies: Vec<u8>,
    pub theme_fg: [u8; 3],
    pub theme_bg: [u8; 3],
    // seleção em coordenadas absolutas (linha no scrollback+grade, coluna)
    pub sel: Option<((usize, usize), (usize, usize))>,
    // imagens (KGP)
    pub images: HashMap<u32, Image>,
    pub placements: Vec<Placement>,
    kgp_pending: Option<kgp::Transfer>,
    next_img_id: u32,
    gen_counter: u64,
    img_bytes: usize,
    pub cell_px: (u32, u32),
    // parser
    st: St,
    params: Vec<(u32, bool)>,
    cur: Option<u32>,
    next_sub: bool,
    private: u8,
    inter: u8,
    strbuf: Vec<u8>,
    u8need: u8,
    u8cp: u32,
}

impl Term {
    pub fn new(cols: usize, rows: usize, max_scrollback: usize) -> Term {
        let cols = cols.max(1);
        let rows = rows.max(1);
        let blank = vec![vec![Cell::blank(Color::Default); cols]; rows];
        let sv = Saved { cx: 0, cy: 0, pen: Pen::DEFAULT, wrap_pending: false };
        let mut t = Term {
            layout_lines: HashSet::new(),
            layout_context: false,
            cols,
            rows,
            grid: blank.clone(),
            alt_grid: blank,
            scrollback: VecDeque::new(),
            max_scrollback,
            max_scrollback_bytes: usize::MAX,
            max_image_bytes: 768 << 20,
            scroll_off: 0,
            cx: 0,
            cy: 0,
            wrap_pending: false,
            pen: Pen::DEFAULT,
            saved: sv,
            saved_alt: sv,
            top: 0,
            bottom: rows - 1,
            tabs: vec![],
            alt: false,
            autowrap: true,
            insert: false,
            origin: false,
            cursor_visible: true,
            app_cursor: false,
            bracketed_paste: false,
            mouse_mode: 0,
            sgr_mouse: false,
            cursor_shape: None,
            charset_gfx: false,
            last_char: ' ',
            title: String::new(),
            title_dirty: false,
            replies: vec![],
            theme_fg: [255, 255, 255],
            theme_bg: [0, 0, 0],
            sel: None,
            images: HashMap::new(),
            placements: vec![],
            kgp_pending: None,
            next_img_id: 1 << 30,
            gen_counter: 0,
            img_bytes: 0,
            cell_px: (8, 16),
            st: St::Ground,
            params: vec![],
            cur: None,
            next_sub: false,
            private: 0,
            inter: 0,
            strbuf: vec![],
            u8need: 0,
            u8cp: 0,
        };
        t.reset_tabs();
        t
    }

    fn reset_tabs(&mut self) {
        self.tabs = (0..self.cols).map(|i| i % 8 == 0).collect();
    }

    // ---------- acesso pro renderer ----------
    pub fn sb_len(&self) -> usize {
        if self.alt { 0 } else { self.scrollback.len() }
    }
    pub fn abs_line(&self, abs: usize) -> Option<&Vec<Cell>> {
        let sb = self.sb_len();
        if abs < sb { self.scrollback.get(abs) } else { self.grid.get(abs - sb) }
    }
    pub fn display_row(&self, r: usize) -> &Vec<Cell> {
        let abs = self.sb_len() - self.scroll_off.min(self.sb_len()) + r;
        self.abs_line(abs).unwrap_or(&self.grid[0])
    }
    pub fn display_abs(&self, r: usize) -> usize {
        self.sb_len() - self.scroll_off.min(self.sb_len()) + r
    }
    pub fn selected(&self, abs: usize, col: usize) -> bool {
        match self.sel {
            None => false,
            Some((a, b)) => {
                let (s, e) = if a <= b { (a, b) } else { (b, a) };
                (abs, col) >= s && (abs, col) <= e
            }
        }
    }
    pub fn selection_text(&self) -> Option<String> {
        let (a, b) = self.sel?;
        let (s, e) = if a <= b { (a, b) } else { (b, a) };
        let mut out = String::new();
        for abs in s.0..=e.0 {
            let line = match self.abs_line(abs) {
                Some(l) => l,
                None => continue,
            };
            let from = if abs == s.0 { s.1 } else { 0 };
            let to = if abs == e.0 { e.1.min(self.cols - 1) } else { self.cols - 1 };
            let mut row = String::new();
            for c in from..=to.max(from) {
                if let Some(cell) = line.get(c) {
                    if cell.wide != 2 && cell.wide != 3 {
                        row.push(cell.ch);
                    }
                }
            }
            let soft_wrap = to == self.cols - 1 && line.last().is_some_and(|c| c.attrs & WRAPF != 0);
            out.push_str(if soft_wrap { &row } else { row.trim_end() });
            if abs != e.0 && !soft_wrap {
                out.push('\n');
            }
        }
        if out.is_empty() { None } else { Some(out) }
    }
    pub fn scroll_view(&mut self, delta: isize) {
        if self.alt {
            return;
        }
        let max = self.scrollback.len() as isize;
        self.scroll_off = (self.scroll_off as isize + delta).clamp(0, max) as usize;
    }

    // ---------- parser ----------
    pub fn advance(&mut self, data: &[u8]) {
        for &b in data {
            self.byte(b);
        }
    }

    fn byte(&mut self, b: u8) {
        match self.st {
            St::Str(k) => {
                match b {
                    0x07 => self.end_str(k),
                    0x1b => self.st = St::StrEsc(k),
                    0x18 | 0x1a => self.st = St::Ground,
                    _ => {
                        if self.strbuf.len() < 1 << 20 {
                            self.strbuf.push(b)
                        }
                    }
                }
                return;
            }
            St::StrEsc(k) => {
                self.end_str(k);
                if b != b'\\' {
                    self.st = St::Esc;
                    self.esc(b);
                }
                return;
            }
            _ => {}
        }
        if self.st == St::Ground && (b >= 0x20 || self.u8need > 0) {
            self.ground(b);
            return;
        }
        if b < 0x20 {
            match b {
                0x1b => {
                    self.u8need = 0;
                    self.st = St::Esc;
                }
                0x18 | 0x1a => self.st = St::Ground,
                _ => self.execute(b),
            }
            return;
        }
        match self.st {
            St::Esc => self.esc(b),
            St::EscInter => {
                if (0x30..=0x7e).contains(&b) {
                    if self.inter == b'(' {
                        self.charset_gfx = b == b'0';
                    }
                    self.st = St::Ground;
                }
            }
            St::Csi => self.csi_byte(b),
            St::CsiIgnore => {
                if (0x40..=0x7e).contains(&b) {
                    self.st = St::Ground;
                }
            }
            _ => {}
        }
    }

    fn ground(&mut self, b: u8) {
        if self.u8need > 0 {
            if b & 0xc0 == 0x80 {
                self.u8cp = (self.u8cp << 6) | (b & 0x3f) as u32;
                self.u8need -= 1;
                if self.u8need == 0 {
                    let c = char::from_u32(self.u8cp).unwrap_or('\u{fffd}');
                    self.print(c);
                }
                return;
            }
            self.u8need = 0;
            self.print('\u{fffd}');
        }
        match b {
            0x20..=0x7e => self.print(b as char),
            0x7f => {}
            0xc2..=0xdf => {
                self.u8need = 1;
                self.u8cp = (b & 0x1f) as u32;
            }
            0xe0..=0xef => {
                self.u8need = 2;
                self.u8cp = (b & 0x0f) as u32;
            }
            0xf0..=0xf4 => {
                self.u8need = 3;
                self.u8cp = (b & 0x07) as u32;
            }
            _ => self.print('\u{fffd}'),
        }
    }

    fn esc(&mut self, b: u8) {
        self.st = St::Ground;
        match b {
            b'[' => {
                self.params.clear();
                self.cur = None;
                self.next_sub = false;
                self.private = 0;
                self.inter = 0;
                self.st = St::Csi;
            }
            b']' | b'_' | b'P' | b'^' | b'X' => {
                self.strbuf.clear();
                self.st = St::Str(b);
            }
            0x20..=0x2f => {
                self.inter = b;
                self.st = St::EscInter;
            }
            b'7' => self.save_cursor(),
            b'8' => self.restore_cursor(),
            b'D' => self.linefeed(),
            b'E' => {
                self.cx = 0;
                self.linefeed();
            }
            b'M' => self.reverse_index(),
            b'H' => {
                if self.cx < self.tabs.len() {
                    self.tabs[self.cx] = true;
                }
            }
            b'c' => self.full_reset(),
            _ => {}
        }
    }

    fn end_str(&mut self, kind: u8) {
        self.st = St::Ground;
        if kind == b'_' {
            if self.strbuf.starts_with(b"KGP1;") {
                let p = std::mem::take(&mut self.strbuf);
                self.kgp_command(&p[5..]);
            }
            return;
        }
        if kind != b']' {
            return;
        }
        let s = String::from_utf8_lossy(&self.strbuf).to_string();
        let (num, rest) = match s.split_once(';') {
            Some((n, r)) => (n.to_string(), r.to_string()),
            None => (s.clone(), String::new()),
        };
        match num.as_str() {
            "0" | "2" => {
                self.title = rest;
                self.title_dirty = true;
            }
            "10" | "11" if rest == "?" => {
                let c = if num == "10" { self.theme_fg } else { self.theme_bg };
                let r = format!(
                    "\x1b]{};rgb:{:02x}{:02x}/{:02x}{:02x}/{:02x}{:02x}\x1b\\",
                    num, c[0], c[0], c[1], c[1], c[2], c[2]
                );
                self.replies.extend_from_slice(r.as_bytes());
            }
            _ => {}
        }
    }

    fn csi_byte(&mut self, b: u8) {
        match b {
            b'0'..=b'9' => {
                let v = self.cur.unwrap_or(0).saturating_mul(10).saturating_add((b - b'0') as u32);
                self.cur = Some(v.min(65535));
            }
            b';' | b':' => {
                self.params.push((self.cur.unwrap_or(0), self.next_sub));
                self.cur = None;
                self.next_sub = b == b':';
            }
            b'<'..=b'?' => {
                if self.params.is_empty() && self.cur.is_none() && self.private == 0 {
                    self.private = b;
                } else {
                    self.st = St::CsiIgnore;
                }
            }
            0x20..=0x2f => self.inter = b,
            0x40..=0x7e => {
                if self.cur.is_some() || !self.params.is_empty() {
                    self.params.push((self.cur.unwrap_or(0), self.next_sub));
                }
                self.st = St::Ground;
                self.csi_dispatch(b);
            }
            _ => self.st = St::CsiIgnore,
        }
    }

    fn arg(&self, i: usize, def: usize) -> usize {
        match self.params.get(i) {
            Some(&(v, _)) if v != 0 => v as usize,
            _ => def,
        }
    }

    fn execute(&mut self, b: u8) {
        match b {
            0x08 => {
                if self.cx > 0 {
                    self.cx -= 1;
                }
                self.wrap_pending = false;
            }
            0x09 => {
                let mut x = self.cx + 1;
                while x < self.cols - 1 && !self.tabs.get(x).copied().unwrap_or(false) {
                    x += 1;
                }
                self.cx = x.min(self.cols - 1);
                self.wrap_pending = false;
            }
            0x0a | 0x0b | 0x0c => self.linefeed(),
            0x0d => {
                self.cx = 0;
                self.wrap_pending = false;
            }
            _ => {}
        }
    }

    // ---------- operações de grade ----------
    fn blank(&self) -> Cell {
        Cell::blank(self.pen.bg)
    }

    fn blank_row(&self) -> Vec<Cell> {
        vec![self.blank(); self.cols]
    }

    fn linefeed(&mut self) {
        if self.cy == self.bottom {
            self.scroll_up(1);
        } else if self.cy < self.rows - 1 {
            self.cy += 1;
        }
        self.wrap_pending = false;
    }

    fn reverse_index(&mut self) {
        if self.cy == self.top {
            self.scroll_down(1);
        } else if self.cy > 0 {
            self.cy -= 1;
        }
        self.wrap_pending = false;
    }

    fn scroll_up(&mut self, n: usize) {
        let n = n.min(self.bottom + 1 - self.top);
        for _ in 0..n {
            let line = self.grid.remove(self.top);
            if self.alt {
                self.shift_alt_placements();
            }
            if self.top == 0 && !self.alt && self.max_scrollback > 0 {
                self.scrollback.push_back(line);
                self.trim_scrollback();
                if self.scroll_off > 0 {
                    self.scroll_off = (self.scroll_off + 1).min(self.scrollback.len());
                }
            } else if self.top == 0 && self.bottom + 1 == self.rows && !self.alt {
                self.shift_main_placements();
            }
            let blank = self.blank_row();
            self.grid.insert(self.bottom, blank);
        }
    }

    fn scroll_down(&mut self, n: usize) {
        let n = n.min(self.bottom + 1 - self.top);
        for _ in 0..n {
            self.grid.remove(self.bottom);
            let blank = self.blank_row();
            self.grid.insert(self.top, blank);
        }
    }

    fn print(&mut self, c: char) {
        if !self.alt && self.cx == 0 && !self.layout_lines.contains(&(self.sb_len() + self.cy)) {
            self.layout_context = false;
        }
        // Keep cursor-addressed columns in a bounded virtual row. Wrapping a
        // table's value to column zero overwrites the logo on the following row.
        let spatial = !self.alt && self.layout_context
            && self.layout_lines.contains(&(self.sb_len() + self.cy));
        let columns = if spatial { self.cols.max(1024) } else { self.cols };
        let c = if self.charset_gfx { gfx_char(c) } else { c };
        let w = char_width(c).min(columns);
        if w == 0 {
            return;
        }
        // At the virtual-row cap, discard excess layout text until the next
        // cursor/newline command instead of spilling into another logo row.
        if spatial && self.wrap_pending { return; }
        self.last_char = c;
        if self.wrap_pending && self.autowrap {
            let last = columns - 1;
            self.grid[self.cy][last].attrs |= WRAPF;
            self.cx = 0;
            self.linefeed();
        }
        self.wrap_pending = false;
        if self.cx + w > columns {
            if self.autowrap {
                let last = columns - 1;
                self.grid[self.cy][last] = self.blank();
                self.grid[self.cy][last].wide = 3;
                self.grid[self.cy][last].attrs |= WRAPF;
                self.cx = 0;
                self.linefeed();
            } else {
                self.cx = columns - w.min(columns);
            }
        }
        let (cx, cy) = (self.cx, self.cy);
        // New output replaces any hidden tail retained from an earlier wider layout.
        if spatial {
            let needed = self.cols.max(cx + w);
            if self.grid[cy].len() < needed {
                self.grid[cy].resize(needed, Cell::blank(Color::Default));
            }
        } else { self.grid[cy].truncate(self.cols); }
        let row_wrap = self.grid[cy].last().map_or(0, |c| c.attrs & WRAPF);
        self.grid[cy].last_mut().unwrap().attrs &= !WRAPF;
        if self.insert {
            let blank = self.blank();
            let row = &mut self.grid[cy];
            for _ in 0..w {
                row.pop();
                row.insert(cx, blank);
            }
        }
        // limpa metades de caracteres largos que serão sobrescritos
        let blank = self.blank();
        {
            let row = &mut self.grid[cy];
            if row[cx].wide == 2 && cx > 0 {
                row[cx - 1] = blank;
            }
            if row[cx].wide == 1 && cx + 1 < row.len() {
                row[cx + 1] = blank;
            }
            if w == 2 && cx + 1 < row.len() && row[cx + 1].wide == 1 && cx + 2 < row.len() {
                row[cx + 2] = blank;
            }
        }
        let pen = self.pen;
        let row = &mut self.grid[cy];
        row[cx] = Cell { ch: c, fg: pen.fg, bg: pen.bg, attrs: pen.attrs, wide: if w == 2 { 1 } else { 0 } };
        if w == 2 && cx + 1 < row.len() {
            row[cx + 1] = Cell { ch: ' ', fg: pen.fg, bg: pen.bg, attrs: pen.attrs, wide: 2 };
        }
        row.last_mut().unwrap().attrs |= row_wrap;
        self.cx += w;
        if self.cx >= columns {
            self.cx = columns - 1;
            self.wrap_pending = true;
        }
    }

    fn save_cursor(&mut self) {
        self.saved = Saved { cx: self.cx, cy: self.cy, pen: self.pen, wrap_pending: self.wrap_pending };
    }
    fn restore_cursor(&mut self) {
        let s = self.saved;
        self.cx = s.cx.min(self.cols - 1);
        self.cy = s.cy.min(self.rows - 1);
        self.pen = s.pen;
        self.wrap_pending = s.wrap_pending;
    }

    fn erase_cells(&mut self, y: usize, from: usize, to: usize) {
        let blank = self.blank();
        if !self.alt && from == 0 && to >= self.cols {
            self.layout_lines.remove(&(self.sb_len() + y));
        }
        let row = &mut self.grid[y];
        row.truncate(self.cols);
        let to = to.min(row.len());
        let wrap = if from == 0 && to == row.len() { 0 } else {
            row.last().map_or(0, |c| c.attrs & WRAPF)
        };
        for c in from..to {
            row[c] = blank;
        }
        row.last_mut().unwrap().attrs |= wrap;
    }

    fn set_alt(&mut self, on: bool, save: bool) {
        if on == self.alt {
            return;
        }
        self.layout_context = false;
        self.sel = None;
        self.scroll_off = 0;
        self.placements.retain(|p| !p.alt);
        if on {
            if save {
                self.saved_alt = Saved { cx: self.cx, cy: self.cy, pen: self.pen, wrap_pending: self.wrap_pending };
            }
            std::mem::swap(&mut self.grid, &mut self.alt_grid);
            self.alt = true;
            let blank = self.blank_row();
            for r in self.grid.iter_mut() {
                *r = blank.clone();
            }
        } else {
            std::mem::swap(&mut self.grid, &mut self.alt_grid);
            self.alt = false;
            if save {
                let s = self.saved_alt;
                self.cx = s.cx.min(self.cols - 1);
                self.cy = s.cy.min(self.rows - 1);
                self.pen = s.pen;
                self.wrap_pending = s.wrap_pending;
            }
        }
    }

    fn full_reset(&mut self) {
        let (c, r, m) = (self.cols, self.rows, self.max_scrollback);
        let (fg, bg, cp) = (self.theme_fg, self.theme_bg, self.cell_px);
        let budgets = (self.max_scrollback_bytes, self.max_image_bytes);
        *self = Term::new(c, r, m);
        self.theme_fg = fg;
        self.theme_bg = bg;
        self.cell_px = cp;
        self.max_scrollback_bytes = budgets.0;
        self.max_image_bytes = budgets.1;
    }

    /// Refaz a quebra de linha ao mudar a largura (o texto "volta ao normal").
    fn reflow(&mut self, nc: usize, nr: usize) {
        let blank = Cell::blank(Color::Default);
        let is_blank = |c: &Cell| c.ch == ' ' && c.bg == Color::Default && c.attrs & 127 == 0 && c.wide == 0;
        let mut rows_all: Vec<Vec<Cell>> = self.scrollback.drain(..).collect();
        let sb0 = rows_all.len();
        rows_all.extend(self.grid.drain(..));
        let mut cur_abs = sb0 + self.cy;
        self.resize_image_space(&mut rows_all, &mut cur_abs, nc, nr);
        let mut image_rows = HashSet::new();
        for p in self.placements.iter().filter(|p| !p.alt && p.reserved_rows > 0) {
            let end = (p.abs + p.reserved_rows as isize).max(0) as usize;
            for row in p.abs.max(0) as usize..end.min(rows_all.len()) {
                if rows_all[row].iter().all(|c| c.ch == ' ' && c.bg == Color::Default && c.attrs & !WRAPF == 0) {
                    image_rows.insert(row);
                }
            }
        }
        let cx = self.cx + usize::from(self.wrap_pending);
        let map_images = self.placements.iter().any(|p| !p.alt && p.abs >= 0);
        let mut anchors = vec![];

        struct Logical {
            cells: Vec<Cell>,
            cursor: Option<usize>,
            fixed: bool,
            layout: bool,
        }
        let mut lines: Vec<Logical> = vec![];
        let mut cur = Logical { cells: vec![], cursor: None, fixed: false, layout: false };
        for (i, mut row) in rows_all.into_iter().enumerate() {
            let wrapped = row.last().map_or(false, |c| c.attrs & WRAPF != 0);
            if let Some(l) = row.last_mut() {
                l.attrs &= !WRAPF;
            }
            // Padding before a wide glyph is not an actual space in the text.
            if wrapped && row.last().map_or(false, |c| c.wide == 3) { row.pop(); }
            let layout = self.layout_lines.contains(&i);
            if layout || image_rows.contains(&i) {
                if !cur.cells.is_empty() || cur.cursor.is_some() {
                    lines.push(std::mem::replace(&mut cur,
                        Logical { cells: vec![], cursor: None, fixed: false, layout: false }));
                }
                if map_images { anchors.push((lines.len(), 0)); }
                lines.push(Logical { cells: row, cursor: (i == cur_abs).then_some(cx), fixed: true, layout });
                continue;
            }
            if i == cur_abs {
                cur.cursor = Some(cur.cells.len() + cx);
            }
            if map_images { anchors.push((lines.len(), cur.cells.len())); }
            cur.cells.extend(row);
            if !wrapped {
                let keep = cur.cursor.map_or(0, |c| c + usize::from(!self.wrap_pending));
                while cur.cells.len() > keep && cur.cells.last().map_or(false, |c| is_blank(c)) {
                    cur.cells.pop();
                }
                lines.push(std::mem::replace(&mut cur, Logical { cells: vec![], cursor: None, fixed: false, layout: false }));
            }
        }
        if !cur.cells.is_empty() || cur.cursor.is_some() {
            lines.push(cur);
        }

        let mut out: Vec<Vec<Cell>> = vec![];
        let mut cpos = (0usize, 0usize);
        let mut spatial_cursor = false;
        let mut mapped = vec![];
        let mut layouts = HashSet::new();
        for l in lines {
            if l.fixed {
                if l.layout { layouts.insert(out.len()); }
                if let Some(cursor) = l.cursor {
                    spatial_cursor = l.layout && self.layout_context;
                    cpos = (out.len(), cursor.min(if spatial_cursor { nc.max(1024) } else { nc - 1 }));
                }
                if map_images {
                    mapped.push((0..=l.cells.len()).map(|col| (out.len(), col)).collect::<Vec<_>>());
                }
                let mut row = l.cells;
                if row.len() < nc { row.resize(nc, blank); }
                out.push(row);
                continue;
            }
            let mut positions = if map_images { vec![(out.len(), 0); l.cells.len()+1] } else { vec![] };
            let n = l.cells.len();
            if n == 0 {
                if l.cursor.is_some() {
                    cpos = (out.len(), 0);
                }
                out.push(vec![blank; nc]);
                if map_images { mapped.push(positions); }
                continue;
            }
            let mut row: Vec<Cell> = Vec::with_capacity(nc);
            let mut i = 0;
            while i < n {
                let c = l.cells[i];
                let pair = c.wide == 1 && i + 1 < n && l.cells[i + 1].wide == 2;
                if c.wide == 2 && !pair {
                    i += 1;
                    continue;
                }
                let need = if pair && nc >= 2 { 2 } else { 1 };
                if row.len() + need > nc {
                    while row.len() < nc {
                        let mut padding = blank;
                        padding.wide = 3;
                        row.push(padding);
                    }
                    row.last_mut().unwrap().attrs |= WRAPF;
                    out.push(std::mem::replace(&mut row, Vec::with_capacity(nc)));
                }
                if map_images {
                    positions[i] = (out.len(), row.len());
                    if pair { positions[i+1] = positions[i]; }
                }
                if let Some(cc) = l.cursor {
                    if cc == i || (pair && cc == i + 1) {
                        cpos = (out.len(), row.len());
                    }
                }
                if need == 2 {
                    row.push(c);
                    row.push(l.cells[i + 1]);
                    i += 2;
                } else {
                    let mut c = c;
                    c.wide = 0;
                    row.push(c);
                    i += if pair { 2 } else { 1 };
                }
            }
            if map_images { positions[n] = (out.len(), row.len()); }
            if l.cursor == Some(n) {
                cpos = (out.len(), row.len());
            }
            if map_images { mapped.push(positions); }
            while row.len() < nc {
                row.push(blank);
            }
            out.push(row);
        }
        let cur_row = cpos.0;
        while out.len() > cur_row + 1 && out.last().map_or(false, |r| r.iter().all(|c| is_blank(c))) {
            out.pop();
        }
        layouts.retain(|row| *row < out.len());
        for p in &mut self.placements {
            if !p.alt && p.abs >= 0 {
                if let Some(&(line, offset)) = anchors.get(p.abs as usize) {
                    if let Some(pos) = mapped.get(line) {
                        let (r,c) = pos[(offset+p.col).min(pos.len()-1)];
                        p.abs = r as isize; p.col = c;
                    }
                }
            }
        }
        let total = out.len();
        let top = total.saturating_sub(nr);
        let mut grid: Vec<Vec<Cell>> = out.split_off(top);
        while grid.len() < nr {
            grid.push(vec![blank; nc]);
        }
        self.scrollback = VecDeque::from(out);
        self.layout_lines = layouts;
        self.trim_scrollback();
        self.grid = grid;
        self.alt_grid = vec![vec![blank; nc]; nr];
        self.cy = cpos.0.saturating_sub(top).min(nr - 1);
        let cursor_columns = if spatial_cursor { nc.max(1024) } else { nc };
        self.cx = cpos.1.min(cursor_columns - 1);
        self.cols = nc;
        self.rows = nr;
        self.top = 0;
        self.bottom = nr - 1;
        self.wrap_pending = cpos.1 == cursor_columns;
        self.saved.cx = self.saved.cx.min(nc - 1);
        self.saved.cy = self.saved.cy.min(nr - 1);
        self.reset_tabs();
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        self.resize_with_cell(cols, rows, self.cell_px);
    }

    #[cfg(test)]
    pub fn set_low_memory(&mut self) {
        self.max_scrollback_bytes = 2 << 20;
        self.max_image_bytes = 8 << 20;
    }

    fn trim_scrollback(&mut self) {
        // Virtual/retained rows can be wider than the visible pane. Count their
        // real allocations, not visible_cols * line_count.
        let row_bytes = |row: &Vec<Cell>| row.capacity() * std::mem::size_of::<Cell>()
            + std::mem::size_of::<Vec<Cell>>();
        let limited = self.max_scrollback_bytes != usize::MAX;
        let mut bytes = if limited { self.scrollback.iter().map(row_bytes).sum::<usize>() } else { 0 };
        let mut removed = 0;
        while self.scrollback.len() > self.max_scrollback || (limited && bytes > self.max_scrollback_bytes) {
            let Some(row) = self.scrollback.pop_front() else { break };
            if limited { bytes -= row_bytes(&row); }
            removed += 1;
            self.shift_main_placements();
        }
        if removed > 0 {
            if let Some((a,b)) = self.sel.as_mut() {
                if a.0 < removed || b.0 < removed { self.sel = None; }
                else { a.0 -= removed; b.0 -= removed; }
            }
            self.scroll_off = self.scroll_off.min(self.scrollback.len());
        }
    }

    fn mark_layout_rows(&mut self, from: usize, to: usize) {
        if self.alt { return; }
        let sb = self.sb_len();
        self.layout_lines.extend((from.min(to)..=from.max(to)).map(|r| sb + r));
    }

    pub fn layout_width(&self) -> usize {
        if self.alt { return 0; }
        let start = self.sb_len() - self.scroll_off.min(self.sb_len());
        self.layout_lines.iter().filter(|row| **row >= start && **row < start + self.rows)
            .filter_map(|row| self.abs_line(*row))
            .filter_map(|cells| cells.iter().rposition(|c| c.ch != ' ' || c.bg != Color::Default))
            .map(|col| col + 1).max().unwrap_or(0)
    }

    fn shift_layout_rows(&mut self, from: usize, delta: isize) {
        self.layout_lines = self.layout_lines.drain().filter_map(|row| {
            if delta < 0 && row >= (from as isize + delta).max(0) as usize && row < from { return None; }
            if row < from { Some(row) }
            else { (row as isize + delta).try_into().ok() }
        }).collect();
    }

    pub fn resize_with_cell(&mut self, cols: usize, rows: usize, cell: (u32, u32)) {
        let cols = cols.max(1);
        let rows = rows.max(1);
        let metrics_changed = cell != self.cell_px;
        self.cell_px = cell;
        if cols == self.cols && rows == self.rows && !metrics_changed {
            return;
        }
        self.sel = None;
        self.scroll_off = 0;
        self.placements.retain(|p| !p.alt);
        if !self.alt && cols == self.cols && !self.placements.iter().any(|p| p.reserved_rows > 0) {
            // Height-only and pixel-only changes must not reconstruct every history cell.
            let blank = Cell::blank(Color::Default);
            while self.grid.len() > rows {
                let last = self.grid.len() - 1;
                if self.cy == 0 || (self.cy < last && self.grid[last].iter().all(|c|
                    c.ch == ' ' && c.bg == Color::Default && c.attrs == 0)) {
                    self.layout_lines.remove(&(self.sb_len() + last));
                    self.grid.pop();
                } else {
                    self.scrollback.push_back(self.grid.remove(0));
                    self.cy -= 1;
                }
            }
            while self.grid.len() < rows {
                if let Some(line) = self.scrollback.pop_back() {
                    self.grid.insert(0, line);
                    self.cy += 1;
                } else { self.grid.push(vec![blank; cols]); }
            }
            self.trim_scrollback();
            self.alt_grid.resize(rows, vec![blank; cols]);
            self.rows = rows;
            self.top = 0;
            self.bottom = rows - 1;
            self.saved.cy = self.saved.cy.min(rows - 1);
            return;
        }
        if !self.alt {
            self.reflow(cols, rows);
            return;
        }
        // Full-screen applications redraw their alternate screen after SIGWINCH.
        // Reflow the hidden main screen instead of truncating shell/history lines.
        let mut alternate = std::mem::take(&mut self.grid);
        self.grid = std::mem::take(&mut self.alt_grid);
        let active = (self.cx, self.cy, self.wrap_pending);
        self.cx = self.saved_alt.cx;
        self.cy = self.saved_alt.cy;
        self.wrap_pending = self.saved_alt.wrap_pending;
        self.alt = false;
        self.reflow(cols, rows);
        self.saved_alt.cx = self.cx;
        self.saved_alt.cy = self.cy;
        self.saved_alt.wrap_pending = self.wrap_pending;
        let blank = Cell::blank(Color::Default);
        for row in &mut alternate { row.resize(cols, blank); }
        alternate.resize(rows, vec![blank; cols]);
        self.alt_grid = std::mem::replace(&mut self.grid, alternate);
        self.alt = true;
        self.cx = active.0.min(cols - 1);
        self.cy = active.1.min(rows - 1);
        self.wrap_pending = active.2 && active.0 == cols - 1;
    }

    // ---------- CSI ----------
    fn csi_dispatch(&mut self, f: u8) {
        let (p, i) = (self.private, self.inter);
        let n1 = self.arg(0, 1);
        match (p, i, f) {
            (0, 0, b'A') => {
                let lim = if self.cy >= self.top { self.top } else { 0 };
                if n1 >= 2 {
                    self.layout_context = !self.alt;
                    self.mark_layout_rows(self.cy.saturating_sub(n1).max(lim), self.cy);
                }
                self.cy = self.cy.saturating_sub(n1).max(lim);
                self.wrap_pending = false;
            }
            (0, 0, b'B') | (0, 0, b'e') => {
                let lim = if self.cy <= self.bottom { self.bottom } else { self.rows - 1 };
                self.cy = (self.cy + n1).min(lim);
                self.wrap_pending = false;
            }
            (0, 0, b'C') | (0, 0, b'a') => {
                if n1 >= 8 && self.layout_context { self.mark_layout_rows(self.cy, self.cy); }
                let columns = if !self.alt && self.layout_context { self.cols.max(1024) } else { self.cols };
                self.cx = (self.cx + n1).min(columns - 1);
                self.wrap_pending = false;
            }
            (0, 0, b'D') => {
                self.cx = self.cx.saturating_sub(n1);
                self.wrap_pending = false;
            }
            (0, 0, b'E') => {
                self.cy = (self.cy + n1).min(self.rows - 1);
                self.cx = 0;
                self.wrap_pending = false;
            }
            (0, 0, b'F') => {
                self.cy = self.cy.saturating_sub(n1);
                self.cx = 0;
                self.wrap_pending = false;
            }
            (0, 0, b'G') | (0, 0, b'`') => {
                if n1 >= 9 && self.layout_context { self.mark_layout_rows(self.cy, self.cy); }
                let columns = if !self.alt && self.layout_context { self.cols.max(1024) } else { self.cols };
                self.cx = (n1 - 1).min(columns - 1);
                self.wrap_pending = false;
            }
            (0, 0, b'H') | (0, 0, b'f') => {
                let r = self.arg(0, 1) - 1;
                let c = self.arg(1, 1) - 1;
                self.cy = if self.origin { (self.top + r).min(self.bottom) } else { r.min(self.rows - 1) };
                self.cx = c.min(self.cols - 1);
                self.wrap_pending = false;
            }
            (0, 0, b'd') => {
                self.cy = (n1 - 1).min(self.rows - 1);
                self.wrap_pending = false;
            }
            (0, 0, b'I') => {
                for _ in 0..n1 {
                    self.execute(0x09);
                }
            }
            (0, 0, b'Z') => {
                for _ in 0..n1 {
                    let mut x = self.cx.saturating_sub(1);
                    while x > 0 && !self.tabs.get(x).copied().unwrap_or(false) {
                        x -= 1;
                    }
                    self.cx = x;
                }
            }
            (0, 0, b'J') => {
                let (cx, cy, rows, cols) = (self.cx, self.cy, self.rows, self.cols);
                match self.arg(0, 0) {
                    0 => self.erase_placements(cy, rows - 1),
                    1 => self.erase_placements(0, cy),
                    2 => self.erase_placements(0, rows - 1),
                    3 => self.placements.retain(|p| p.alt),
                    _ => {}
                }
                match self.arg(0, 0) {
                    0 => {
                        self.erase_cells(cy, cx, cols);
                        for y in cy + 1..rows {
                            self.erase_cells(y, 0, cols);
                        }
                    }
                    1 => {
                        for y in 0..cy {
                            self.erase_cells(y, 0, cols);
                        }
                        self.erase_cells(cy, 0, cx + 1);
                    }
                    2 => {
                        for y in 0..rows {
                            self.erase_cells(y, 0, cols);
                        }
                    }
                    3 => {
                        let removed = self.sb_len();
                        self.layout_lines = self.layout_lines.drain().filter_map(|row| row.checked_sub(removed)).collect();
                        self.layout_context = false;
                        self.scrollback.clear();
                        self.scroll_off = 0;
                        self.sel = None;
                    }
                    _ => {}
                }
            }
            (0, 0, b'K') => {
                let (cx, cy, cols) = (self.cx, self.cy, self.cols);
                match self.arg(0, 0) {
                    0 => self.erase_cells(cy, cx, cols),
                    1 => self.erase_cells(cy, 0, cx + 1),
                    2 => self.erase_cells(cy, 0, cols),
                    _ => {}
                }
            }
            (0, 0, b'X') => {
                let (cx, cy) = (self.cx, self.cy);
                self.erase_cells(cy, cx, cx + n1);
            }
            (0, 0, b'@') => {
                let blank = self.blank();
                let (cx, cy) = (self.cx, self.cy);
                let row = &mut self.grid[cy];
                let wrap = row.last().unwrap().attrs & WRAPF;
                row.last_mut().unwrap().attrs &= !WRAPF;
                for _ in 0..n1.min(row.len() - cx) {
                    row.pop();
                    row.insert(cx, blank);
                }
                row.last_mut().unwrap().attrs |= wrap;
            }
            (0, 0, b'P') => {
                let blank = self.blank();
                let (cx, cy) = (self.cx, self.cy);
                let row = &mut self.grid[cy];
                let wrap = row.last().unwrap().attrs & WRAPF;
                row.last_mut().unwrap().attrs &= !WRAPF;
                for _ in 0..n1.min(row.len() - cx) {
                    row.remove(cx);
                    row.push(blank);
                }
                row.last_mut().unwrap().attrs |= wrap;
            }
            (0, 0, b'L') => {
                if self.cy >= self.top && self.cy <= self.bottom {
                    for _ in 0..n1.min(self.bottom + 1 - self.cy) {
                        self.grid.remove(self.bottom);
                        let b = self.blank_row();
                        self.grid.insert(self.cy, b);
                    }
                    self.cx = 0;
                }
            }
            (0, 0, b'M') => {
                if self.cy >= self.top && self.cy <= self.bottom {
                    for _ in 0..n1.min(self.bottom + 1 - self.cy) {
                        self.grid.remove(self.cy);
                        let b = self.blank_row();
                        self.grid.insert(self.bottom, b);
                    }
                    self.cx = 0;
                }
            }
            (0, 0, b'S') => self.scroll_up(n1),
            (0, 0, b'T') => self.scroll_down(n1),
            (0, 0, b'b') => {
                let c = self.last_char;
                for _ in 0..n1.min(65535) {
                    self.print(c);
                }
            }
            (0, 0, b'r') => {
                let top = self.arg(0, 1) - 1;
                let bot = self.arg(1, self.rows) - 1;
                if top < bot && bot < self.rows {
                    self.top = top;
                    self.bottom = bot;
                    self.cx = 0;
                    self.cy = if self.origin { top } else { 0 };
                    self.wrap_pending = false;
                }
            }
            (0, 0, b's') => self.save_cursor(),
            (0, 0, b'u') => self.restore_cursor(),
            (0, 0, b'g') => match self.arg(0, 0) {
                0 => {
                    if self.cx < self.tabs.len() {
                        self.tabs[self.cx] = false;
                    }
                }
                3 => self.tabs.iter_mut().for_each(|t| *t = false),
                _ => {}
            },
            (0, 0, b'm') => self.sgr(),
            (0, 0, b'n') => match self.arg(0, 0) {
                5 => self.replies.extend_from_slice(b"\x1b[0n"),
                6 => {
                    let r = if self.origin { self.cy.saturating_sub(self.top) } else { self.cy };
                    let s = format!("\x1b[{};{}R", r + 1, self.cx + 1);
                    self.replies.extend_from_slice(s.as_bytes());
                }
                _ => {}
            },
            (0, 0, b'c') => self.replies.extend_from_slice(b"\x1b[?62;22c"),
            (b'>', 0, b'c') => self.replies.extend_from_slice(b"\x1b[>1;10;0c"),
            (0, b' ', b'q') => {
                self.cursor_shape = match self.arg(0, 0) {
                    1 | 2 => Some(Shape::Block),
                    3 | 4 => Some(Shape::Underline),
                    5 | 6 => Some(Shape::Beam),
                    _ => None,
                };
            }
            (0, 0, b'h') | (0, 0, b'l') => {
                if self.arg(0, 0) == 4 {
                    self.insert = f == b'h';
                }
            }
            (b'?', 0, b'h') | (b'?', 0, b'l') => {
                let on = f == b'h';
                let modes: Vec<u32> = self.params.iter().map(|p| p.0).collect();
                for m in modes {
                    self.dec_mode(m, on);
                }
            }
            _ => {}
        }
    }

    fn dec_mode(&mut self, m: u32, on: bool) {
        match m {
            1 => self.app_cursor = on,
            6 => {
                self.origin = on;
                self.cx = 0;
                self.cy = if on { self.top } else { 0 };
            }
            7 => self.autowrap = on,
            25 => self.cursor_visible = on,
            47 | 1047 => self.set_alt(on, false),
            1049 => self.set_alt(on, true),
            2004 => self.bracketed_paste = on,
            1000 => self.mouse_mode = if on { 1 } else { 0 },
            1002 => self.mouse_mode = if on { 2 } else { 0 },
            1003 => self.mouse_mode = if on { 3 } else { 0 },
            1006 => self.sgr_mouse = on,
            _ => {}
        }
    }

    fn sgr(&mut self) {
        // agrupa "principal:sub:sub" em grupos
        let mut groups: Vec<Vec<u32>> = vec![];
        if self.params.is_empty() {
            groups.push(vec![0]);
        }
        for &(v, sub) in &self.params {
            if sub && !groups.is_empty() {
                groups.last_mut().unwrap().push(v);
            } else {
                groups.push(vec![v]);
            }
        }
        let mut i = 0;
        while i < groups.len() {
            let g = groups[i].clone();
            let code = g[0];
            match code {
                0 => self.pen = Pen::DEFAULT,
                1 => self.pen.attrs |= BOLD,
                2 => self.pen.attrs |= DIM,
                3 => self.pen.attrs |= ITALIC,
                4 => {
                    if g.len() > 1 && g[1] == 0 {
                        self.pen.attrs &= !UNDERLINE
                    } else {
                        self.pen.attrs |= UNDERLINE
                    }
                }
                7 => self.pen.attrs |= INVERSE,
                8 => self.pen.attrs |= HIDDEN,
                9 => self.pen.attrs |= STRIKE,
                21 => self.pen.attrs |= UNDERLINE,
                22 => self.pen.attrs &= !(BOLD | DIM),
                23 => self.pen.attrs &= !ITALIC,
                24 => self.pen.attrs &= !UNDERLINE,
                27 => self.pen.attrs &= !INVERSE,
                28 => self.pen.attrs &= !HIDDEN,
                29 => self.pen.attrs &= !STRIKE,
                30..=37 => self.pen.fg = Color::Idx((code - 30) as u8),
                39 => self.pen.fg = Color::Default,
                40..=47 => self.pen.bg = Color::Idx((code - 40) as u8),
                49 => self.pen.bg = Color::Default,
                90..=97 => self.pen.fg = Color::Idx((code - 90 + 8) as u8),
                100..=107 => self.pen.bg = Color::Idx((code - 100 + 8) as u8),
                38 | 48 => {
                    let mut vals: Vec<u32> = g[1..].to_vec();
                    let mut used = 0;
                    if vals.is_empty() {
                        // forma com ';' : pega os próximos grupos
                        let need = match groups.get(i + 1).map(|x| x[0]) {
                            Some(5) => 2,
                            Some(2) => 4,
                            _ => 0,
                        };
                        for k in 1..=need {
                            if let Some(x) = groups.get(i + k) {
                                vals.push(x[0]);
                            }
                        }
                        used = need;
                    }
                    let color = match vals.first() {
                        Some(5) if vals.len() >= 2 => Some(Color::Idx(vals[1] as u8)),
                        Some(2) if vals.len() >= 4 => {
                            let n = vals.len();
                            Some(Color::Rgb(vals[n - 3] as u8, vals[n - 2] as u8, vals[n - 1] as u8))
                        }
                        _ => None,
                    };
                    if let Some(c) = color {
                        if code == 38 { self.pen.fg = c } else { self.pen.bg = c }
                    }
                    i += used;
                }
                _ => {}
            }
            i += 1;
        }
    }
}

#[cfg(test)]
mod resize_tests {
 use super::*;
 #[test] fn roundtrip_ascii(){let mut t=Term::new(40,8,100);t.advance(b"abcdefghijklmnopqrstuvwxyz0123456789\r\nsecond line\r\n$ ");t.resize(10,8);t.resize(40,8);let lines:Vec<String>=t.grid.iter().map(|r|r.iter().map(|c|c.ch).collect::<String>()).collect();assert!(lines.iter().any(|s|s.starts_with("abcdefghijklmnopqrstuvwxyz0123456789")));assert!(lines.iter().any(|s|s.starts_with("second line")));}

 fn text(t: &Term) -> String {
     t.scrollback.iter().chain(t.grid.iter()).flat_map(|r| r.iter())
         .filter(|c| c.wide != 2 && c.ch != ' ').map(|c| c.ch).collect()
 }

 fn spatial_output() -> Vec<u8> {
     let mut bytes = vec![];
     for row in 0..6 {
         bytes.extend_from_slice(format!("LOGO-{row:02} ######################\r\n").as_bytes());
     }
     bytes.extend_from_slice(b"\x1b[6A");
     for row in 0..6 {
         bytes.extend_from_slice(format!("\x1b[34CField-{row:02}: a long value aligned beside the logo\r\n").as_bytes());
     }
     bytes.extend_from_slice(b"\r\n$ ");
     bytes
 }

 fn spatial_fixture(t: &mut Term) {
     t.advance(&spatial_output());
 }

 #[test]
 fn closing_panels_while_table_output_is_still_arriving_keeps_the_virtual_cursor() {
     let mut expected = Term::new(120,30,1000);
     spatial_fixture(&mut expected);
     let mut t = Term::new(36,18,1000);
     for (i, chunk) in spatial_output().chunks(7).enumerate() {
         t.advance(chunk);
         t.resize([36,60,44,80][i % 4],18);
     }
     t.resize(120,30);
     assert_eq!(t.grid, expected.grid);
     assert_eq!((t.cx,t.cy), (expected.cx,expected.cy));
 }

 #[test]
 fn starting_narrow_then_closing_panels_restores_the_complete_table() {
     let mut expected = Term::new(120, 30, 1000);
     spatial_fixture(&mut expected);
     for start in [36, 44, 55, 80] {
         let mut t = Term::new(start, 30, 1000);
         spatial_fixture(&mut t);
         for (cols, rows) in [(36,18), (60,24), (40,18), (95,30), (120,30)] {
             t.resize(cols, rows);
         }
         assert_eq!(t.grid, expected.grid, "panel started at {start} columns");
         assert_eq!((t.cx, t.cy), (expected.cx, expected.cy));
     }
 }

 #[test]
 fn spatial_output_beyond_visible_columns_does_not_overwrite_the_next_logo_row() {
     let mut t = Term::new(36, 30, 1000);
     spatial_fixture(&mut t);
     for row in 0..6 {
         let line: String = t.grid[row].iter().map(|c| c.ch).collect();
         assert!(line.starts_with(&format!("LOGO-{row:02}")), "{line:?}");
         assert!(line.contains("aligned beside the logo"), "{line:?}");
     }
     assert!(t.layout_width() > t.cols);
 }

 #[test]
 fn cursor_addressed_logo_and_table_keep_columns_when_resized() {
     let mut t = Term::new(100, 16, 100);
     // Fastfetch-style output: draw the logo first, then move up and overlay a table.
     for row in 0..6 {
         t.advance(format!("LOGO-{row:02} ######################\r\n").as_bytes());
     }
     t.advance(b"\x1b[6A");
     for row in 0..6 {
         t.advance(format!("\x1b[34CField-{row:02}: value aligned beside the logo\r\n").as_bytes());
     }
     t.advance(b"\r\n$ ");
     let original: Vec<String> = t.grid[..6].iter().map(|r| r.iter().map(|c| c.ch).collect::<String>().trim_end().to_string()).collect();
     t.resize(50, 16);
     for row in 0..6 {
         let visible: String = t.grid[row].iter().take(50).map(|c| c.ch).collect();
         assert_eq!(visible, original[row].chars().take(50).collect::<String>());
     }
     t.resize(100, 16);
     let restored: Vec<String> = t.grid[..6].iter().map(|r| r.iter().map(|c| c.ch).collect::<String>().trim_end().to_string()).collect();
     assert_eq!(restored, original);
     assert!(t.layout_width() > 50);
     t.advance(b"\r\nnormal paragraph abcdefghijklmnopqrstuvwxyz0123456789\r\n");
     assert!(!t.layout_context);
 }

 #[test]
 fn normal_shell_cursor_motion_does_not_lock_paragraphs() {
     let mut t = Term::new(80, 8, 100);
     t.advance(b"$ a long shell command\r\x1b[15C");
     assert!(t.layout_lines.is_empty());
 }

 #[test]
 fn clearing_a_table_row_discards_hidden_text() {
     let mut t = Term::new(100, 8, 100);
     t.advance(b"logo\r\nlogo\r\n\x1b[2A\x1b[34Ctext beside the logo\r\n\r\n$ ");
     t.resize(40, 8);
     t.advance(b"\x1b[1;1H\x1b[2KNEW");
     t.resize(100, 8);
     let row: String = t.grid[0].iter().map(|c| c.ch).collect();
     assert!(row.starts_with("NEW"));
     assert!(!row.contains("beside"));
 }

 #[test]
 #[ignore = "requires the external fastfetch program"]
 fn real_fastfetch_cursor_output_survives_resize_roundtrips() {
     let output = std::process::Command::new("fastfetch")
         .args(["--config", "none", "--pipe", "false"]).output().expect("fastfetch");
     assert!(output.status.success());
     let mut t = Term::new(180, 60, 1000);
     let bytes = String::from_utf8_lossy(&output.stdout).replace('\n', "\r\n");
     t.advance(bytes.as_bytes());
     t.advance(b"$ ");
     let before = t.grid.clone();
     for cols in [80, 55, 120, 70, 180] { t.resize(cols, 60); }
     assert_eq!(t.grid, before);
     assert!(!t.layout_context);
     for columns in [36,44,60] {
         let mut narrow = Term::new(columns,18,1000);
         narrow.advance(bytes.as_bytes());
         narrow.advance(b"$ ");
         for (cols,rows) in [(40,18),(60,24),(45,18),(90,35),(180,60)] { narrow.resize(cols,rows); }
         assert_eq!(narrow.grid, before, "fastfetch started inside a {columns}-column pane");
     }
 }

 #[test]
 fn low_memory_history_has_a_byte_limit_even_with_wide_rows() {
     let mut t = Term::new(300, 4, 10000);
     t.set_low_memory();
     for _ in 0..5000 { t.advance(b"history\r\n"); }
     assert!(t.scrollback.len() * 300 * std::mem::size_of::<Cell>() <= 2 << 20);
     t.resize(600, 4);
     assert!(t.scrollback.len() * 600 * std::mem::size_of::<Cell>() <= 2 << 20);
     t.advance(b"\x1bc");
     assert_eq!(t.max_scrollback_bytes, 2 << 20);
     assert_eq!(t.max_image_bytes, 8 << 20);
 }

 #[test]
 fn virtual_table_history_budget_counts_allocations_not_viewport_width() {
     let mut t = Term::new(36,18,10000);
     t.set_low_memory();
     let value = "X".repeat(512);
     let output = format!("logo\r\nlogo\r\n\x1b[2A\x1b[34C{value}\r\n\x1b[34C{value}\r\n");
     for _ in 0..300 { t.advance(output.as_bytes()); }
     let bytes: usize = t.scrollback.iter().map(|row| row.capacity()*std::mem::size_of::<Cell>()
         + std::mem::size_of::<Vec<Cell>>()).sum();
     assert!(bytes <= 2 << 20, "retained {bytes} bytes");
     assert!(t.scrollback.iter().any(|row| row.len() > t.cols));
 }

 #[test]
 fn oversized_spatial_value_is_clipped_without_spilling_into_following_rows() {
     let mut t = Term::new(36,18,100);
     t.advance(b"logo\r\nlogo\r\n\x1b[2A\x1b[34C");
     t.advance("X".repeat(2000).as_bytes());
     t.advance(b"\r\nNEXT");
     assert_eq!(t.cy,1);
     assert_eq!(t.grid[0].len(),1024);
     assert_eq!(t.grid[1][0].ch,'N');
 }

 #[test]
 fn overwriting_a_wrapped_edge_does_not_turn_it_into_a_hard_break() {
     let mut t = Term::new(8, 6, 100);
     t.advance(b"abcdefghijkl");
     t.advance(b"\x1b[1;8HX"); // shell/application edits the last column
     t.resize(20, 6);
     let row: String = t.grid[0].iter().map(|c| c.ch).collect();
     assert!(row.starts_with("abcdefgXijkl"), "{row:?}");
 }

 #[test]
 fn insert_delete_and_partial_erase_preserve_soft_wrap_metadata() {
     for operation in [b"\x1b[1@".as_slice(), b"\x1b[1P", b"\x1b[1X", b"\x1b[K"] {
         let mut t = Term::new(8, 6, 100);
         t.advance(b"abcdefghijkl");
         t.advance(b"\x1b[1;7H");
         t.advance(operation);
         assert_ne!(t.grid[0][7].attrs & WRAPF, 0);
         assert!(t.grid[0][..7].iter().all(|c| c.attrs & WRAPF == 0));
         t.resize(20, 6);
         let row: String = t.grid[0].iter().map(|c| c.ch).collect();
         assert!(row.contains("ijkl"), "{row:?}");
     }
 }

 #[test]
 fn height_only_resize_keeps_full_wrapped_history_and_pending_cursor() {
     let mut t = Term::new(8, 5, 100);
     t.advance(b"abcdefghijklmnopqrstuvwxyz0123456789ABCD");
     let original = text(&t);
     for rows in [2, 8, 3, 5] { t.resize(8, rows); }
     assert_eq!(text(&t), original);
     t.advance(b"X");
     assert_eq!(text(&t), original + "X");
     t.resize(50, 8);
     assert!(t.grid.iter().any(|row| row.iter().map(|c| c.ch).collect::<String>()
         .starts_with("abcdefghijklmnopqrstuvwxyz0123456789ABCDX")));
 }

 #[test]
 fn copying_soft_wrapped_text_does_not_insert_newlines_or_remove_spaces() {
     let mut t = Term::new(8, 6, 100);
     t.advance(b"abcdefg hijkl\r\nsecond");
     t.sel = Some(((0, 0), (2, 5)));
     assert_eq!(t.selection_text().as_deref(), Some("abcdefg hijkl\nsecond"));
 }

 #[test]
 fn pending_wrap_survives_width_and_height_changes() {
     for width in [4, 8, 16] {
         let mut t = Term::new(8, 5, 100);
         t.advance(b"abcdefgh");
         t.resize(width, 3);
         t.advance(b"X");
         assert_eq!(text(&t), "abcdefghX", "new width {width}");
     }
 }

 #[test]
 fn repeated_tiling_preserves_text_and_explicit_newlines() {
     let mut t = Term::new(40, 8, 1000);
     t.advance(b"abcdefghijklmnopqrstuvwxyz0123456789\r\nsecond line\r\n$ ");
     for _ in 0..10 {
         for (c, r) in [(10, 4), (20, 12), (5, 6), (40, 8)] { t.resize(c, r); }
     }
     assert_eq!(text(&t), "abcdefghijklmnopqrstuvwxyz0123456789secondline$");
     assert!(t.grid.iter().any(|r| r.iter().map(|c| c.ch).collect::<String>().starts_with("second line")));
     t.advance(b"echo");
     assert!(text(&t).ends_with("$echo"));
 }

 #[test]
 fn wide_characters_survive_repeated_reflow() {
     let mut t = Term::new(20, 8, 100);
     t.advance("abcd日本語efgh\r\n$ ".as_bytes());
     for c in [5, 7, 6, 12, 4, 20] { t.resize(c, 8); }
     assert_eq!(text(&t), "abcd日本語efgh$");
     assert!(t.grid.iter().any(|r| r.iter().filter(|c| c.wide != 2)
         .map(|c| c.ch).collect::<String>().starts_with("abcd日本語efgh")));
     for row in &t.grid {
         for (i, c) in row.iter().enumerate() {
             if c.wide == 1 { assert!(i + 1 < row.len() && row[i + 1].wide == 2); }
             if c.wide == 2 { assert!(i > 0 && row[i - 1].wide == 1); }
         }
     }
 }

 #[test]
 fn resizing_alternate_screen_does_not_truncate_main_text() {
     let mut t = Term::new(40, 8, 100);
     t.advance(b"abcdefghijklmnopqrstuvwxyz0123456789\r\n$ ");
     t.advance(b"\x1b[?1049h");
     t.resize(10, 5);
     t.resize(40, 8);
     t.advance(b"\x1b[?1049l");
     assert_eq!(text(&t), "abcdefghijklmnopqrstuvwxyz0123456789$");
     t.advance(b"ok");
     assert!(text(&t).ends_with("$ok"));
 }
}
