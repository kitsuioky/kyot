//! Árvore de divisões (painéis) da janela.
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> Rect { Rect { x: 10., y: 20., w: 808., h: 608. } }

    #[test]
    fn whole_divider_gap_is_draggable_without_initial_jump() {
        let mut node = Node::Leaf(0);
        node.split(0, 1, true);
        for x in [410., 411., 414., 417.] {
            let divider = node.divider_at(area(), 8., x, 100.).unwrap();
            assert!(divider.vertical);
            assert!(!node.drag_divider(&divider, 8., x, 100., (80., 60.)));
        }
        assert!(node.divider_at(area(), 8., 100., 100.).is_none());
    }

    #[test]
    fn drag_clamps_both_panes_and_ignores_repeated_pixel() {
        let mut node = Node::Leaf(0);
        node.split(0, 1, true);
        let divider = node.divider_at(area(), 8., 414., 100.).unwrap();
        assert!(node.drag_divider(&divider, 8., -100., 100., (80., 60.)));
        assert!(!node.drag_divider(&divider, 8., -100., 100., (80., 60.)));
        let mut rects = vec![];
        node.layout(area(), 8., 1., &mut rects, &mut vec![]);
        assert!(rects.iter().all(|(_, r)| r.w >= 80.));
        assert!(node.drag_divider(&divider, 8., 2000., 100., (80., 60.)));
        rects.clear();
        node.layout(area(), 8., 1., &mut rects, &mut vec![]);
        assert!(rects.iter().all(|(_, r)| r.w >= 80.));
    }

    #[test]
    fn nested_horizontal_divider_does_not_resize_its_parent() {
        let mut node = Node::Leaf(0);
        node.split(0, 1, true);
        node.split(1, 2, false);
        let divider = node.divider_at(area(), 8., 600., 324.).unwrap();
        assert!(!divider.vertical);
        assert!(node.drag_divider(&divider, 8., 600., 420., (80., 60.)));
        let mut rects = vec![];
        node.layout(area(), 8., 1., &mut rects, &mut vec![]);
        assert_eq!(rects[0].1.w, 400.);
        assert_eq!(rects[0].1.h, 608.);
        assert!(rects[1].1.h > rects[2].1.h);
    }
}
impl Rect {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

pub enum Node {
    Leaf(usize),
    /// vertical = painéis lado a lado (corte vertical); senão um em cima do outro
    Split { vertical: bool, ratio: f32, a: Box<Node>, b: Box<Node> },
}

#[derive(Clone, Debug)]
pub struct Divider {
    path: Vec<bool>,
    pub area: Rect,
    pub vertical: bool,
    offset: f32,
}

fn split_areas(r: Rect, vertical: bool, ratio: f32, gap: f32) -> (Rect, Rect, Rect) {
    let extent = if vertical { r.w } else { r.h };
    let first = ((extent - gap).max(0.0) * ratio).floor().max(1.0);
    let second = (extent - gap - first).max(1.0);
    if vertical {
        (Rect { w: first, ..r }, Rect { x: r.x + first + gap, w: second, ..r },
            Rect { x: r.x + first, w: gap, ..r })
    } else {
        (Rect { h: first, ..r }, Rect { y: r.y + first + gap, h: second, ..r },
            Rect { y: r.y + first, h: gap, ..r })
    }
}

impl Node {
    /// The entire gap is clickable, not just the one-pixel divider.
    pub fn divider_at(&self, area: Rect, gap: f32, x: f32, y: f32) -> Option<Divider> {
        let Node::Split { vertical, ratio, a, b } = self else { return None };
        let (ra, rb, hit) = split_areas(area, *vertical, *ratio, gap);
        if hit.contains(x, y) {
            let offset = if *vertical { x - hit.x - gap / 2.0 } else { y - hit.y - gap / 2.0 };
            return Some(Divider { path: vec![], area, vertical: *vertical, offset });
        }
        for (right, node, rect) in [(false, a, ra), (true, b, rb)] {
            if rect.contains(x, y) {
                if let Some(mut divider) = node.divider_at(rect, gap, x, y) {
                    divider.path.insert(0, right);
                    return Some(divider);
                }
            }
        }
        None
    }

    fn minimum_size(&self, gap: f32, leaf: (f32, f32)) -> (f32, f32) {
        match self {
            Node::Leaf(_) => leaf,
            Node::Split { vertical, a, b, .. } => {
                let (aw, ah) = a.minimum_size(gap, leaf);
                let (bw, bh) = b.minimum_size(gap, leaf);
                if *vertical { (aw + gap + bw, ah.max(bh)) }
                else { (aw.max(bw), ah + gap + bh) }
            }
        }
    }

    pub fn drag_divider(&mut self, divider: &Divider, gap: f32, x: f32, y: f32, minimum: (f32, f32)) -> bool {
        let mut node = self;
        for right in &divider.path {
            let Node::Split { a, b, .. } = node else { return false };
            node = if *right { b } else { a };
        }
        let Node::Split { vertical, ratio, a, b } = node else { return false };
        let area = divider.area;
        let (extent, coordinate) = if *vertical { (area.w, x - area.x) } else { (area.h, y - area.y) };
        let available = (extent - gap).max(1.0);
        let ma = a.minimum_size(gap, minimum);
        let mb = b.minimum_size(gap, minimum);
        let (amin, bmin) = if *vertical { (ma.0, mb.0) } else { (ma.1, mb.1) };
        let (low, high) = if amin + bmin <= available {
            (amin / available, 1.0 - bmin / available)
        } else { (0.1, 0.9) };
        let next = ((coordinate - divider.offset - gap / 2.0) / available).clamp(low, high);
        if (*ratio * available).floor() == (next * available).floor() { return false; }
        *ratio = next;
        true
    }

    pub fn split(&mut self, target: usize, new: usize, vertical: bool) -> bool {
        match self {
            Node::Leaf(id) if *id == target => {
                *self = Node::Split {
                    vertical,
                    ratio: 0.5,
                    a: Box::new(Node::Leaf(target)),
                    b: Box::new(Node::Leaf(new)),
                };
                true
            }
            Node::Leaf(_) => false,
            Node::Split { a, b, .. } => a.split(target, new, vertical) || b.split(target, new, vertical),
        }
    }

    pub fn remove(self, t: usize) -> Option<Node> {
        match self {
            Node::Leaf(id) => {
                if id == t { None } else { Some(Node::Leaf(id)) }
            }
            Node::Split { vertical, ratio, a, b } => match (a.remove(t), b.remove(t)) {
                (Some(x), Some(y)) => Some(Node::Split { vertical, ratio, a: Box::new(x), b: Box::new(y) }),
                (Some(x), None) | (None, Some(x)) => Some(x),
                (None, None) => None,
            },
        }
    }

    pub fn first_leaf(&self) -> usize {
        match self {
            Node::Leaf(id) => *id,
            Node::Split { a, .. } => a.first_leaf(),
        }
    }

    pub fn contains(&self, t: usize) -> bool {
        match self {
            Node::Leaf(id) => *id == t,
            Node::Split { a, b, .. } => a.contains(t) || b.contains(t),
        }
    }

    pub fn layout(&self, r: Rect, gap: f32, thick: f32, out: &mut Vec<(usize, Rect)>, div: &mut Vec<Rect>) {
        match self {
            Node::Leaf(id) => out.push((*id, r)),
            Node::Split { vertical, ratio, a, b } => {
                let (ra, rb, hit) = split_areas(r, *vertical, *ratio, gap);
                a.layout(ra, gap, thick, out, div);
                b.layout(rb, gap, thick, out, div);
                if *vertical {
                    div.push(Rect { x: (hit.x + (gap - thick) / 2.0).floor(), w: thick, ..hit });
                } else {
                    div.push(Rect { y: (hit.y + (gap - thick) / 2.0).floor(), h: thick, ..hit });
                }
            }
        }
    }

    /// Move o divisor mais próximo (do eixo pedido) que envolve o painel `target`.
    pub fn adjust(&mut self, target: usize, vertical: bool, delta: f32) -> bool {
        match self {
            Node::Leaf(_) => false,
            Node::Split { vertical: v, ratio, a, b } => {
                let in_a = a.contains(target);
                if !in_a && !b.contains(target) {
                    return false;
                }
                let done = if in_a { a.adjust(target, vertical, delta) } else { b.adjust(target, vertical, delta) };
                if done {
                    return true;
                }
                if *v == vertical {
                    *ratio = (*ratio + delta).clamp(0.1, 0.9);
                    true
                } else {
                    false
                }
            }
        }
    }
}
