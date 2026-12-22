//! Independent shell/layout groups in one window, unrelated to desktop workspaces.
use crate::layout::Node;

pub struct Tab {
    pub layout: Node,
    pub active: usize,
    pub number: usize,
}

pub struct Tabs {
    pub items: Vec<Tab>,
    pub current: usize,
    next_number: usize,
}

impl Tabs {
    pub fn new(pane: usize) -> Self {
        Self {
            items: vec![Tab { layout: Node::Leaf(pane), active: pane, number: 1 }],
            current: 0,
            next_number: 2,
        }
    }

    pub fn selected(&self) -> &Tab { &self.items[self.current] }
    pub fn selected_mut(&mut self) -> &mut Tab { &mut self.items[self.current] }
    pub fn active(&self) -> usize { self.selected().active }

    pub fn add(&mut self, pane: usize) {
        self.items.push(Tab { layout: Node::Leaf(pane), active: pane, number: self.next_number });
        self.next_number += 1;
        self.current = self.items.len() - 1;
    }

    pub fn select(&mut self, index: usize) -> bool {
        if index >= self.items.len() || index == self.current { return false; }
        self.current = index;
        true
    }

    /// Handles exits from visible AND hidden shells without touching other tabs.
    pub fn remove_pane(&mut self, pane: usize) -> bool {
        let Some(index) = self.items.iter().position(|t| t.layout.contains(pane)) else { return false };
        let tab = &mut self.items[index];
        let old = std::mem::replace(&mut tab.layout, Node::Leaf(usize::MAX));
        match old.remove(pane) {
            Some(layout) => {
                if tab.active == pane { tab.active = layout.first_leaf(); }
                tab.layout = layout;
            }
            None => { self.remove_tab(index); }
        }
        true
    }

    pub fn remove_tab(&mut self, index: usize) -> Option<Tab> {
        if index >= self.items.len() { return None; }
        let tab = self.items.remove(index);
        if index < self.current { self.current -= 1; }
        self.current = self.current.min(self.items.len().saturating_sub(1));
        Some(tab)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Select(usize),
    New,
}

pub struct Slot {
    pub index: usize,
    pub start: usize,
    pub width: usize,
}

/// Paging always keeps the selected tab visible; the + button is reserved.
pub fn bar_slots(columns: usize, count: usize, current: usize) -> (Vec<Slot>, usize) {
    let plus = columns.saturating_sub(3);
    if count <= 1 || plus < 6 { return (vec![], plus); }
    let visible = count.min((plus / 6).max(1));
    let width = (plus / visible).min(6);
    let first = current / visible * visible;
    let slots = (first..(first + visible).min(count))
        .enumerate().map(|(n, index)| Slot { index, start: n * width, width }).collect();
    (slots, plus)
}

pub fn bar_hit(columns: usize, count: usize, current: usize, column: usize) -> Option<Hit> {
    if column >= columns { return None; }
    let (slots, plus) = bar_slots(columns, count, current);
    if column >= plus { return Some(Hit::New); }
    slots.into_iter().find(|s| column >= s.start && column < s.start + s.width)
        .map(|s| Hit::Select(s.index))
}

pub fn bar_term(theme: &crate::config::Theme, columns: usize, numbers: &[usize], current: usize) -> crate::term::Term {
    let columns = columns.max(1);
    let mut term = crate::term::Term::new(columns, 1, 0);
    term.cursor_visible = false;
    term.theme_fg = crate::config::hex(&theme.foreground);
    term.theme_bg = crate::config::hex(&theme.background);
    let fg = term.theme_fg;
    let selected_fg = if theme.selection_foreground.trim().is_empty() { fg }
        else { crate::config::hex(&theme.selection_foreground) };
    let bg = crate::config::selection_highlight_background(theme);
    let plain = format!("\x1b[0m\x1b[38;2;{};{};{}m", fg[0], fg[1], fg[2]);
    let selected = format!("\x1b[0m\x1b[48;2;{};{};{}m\x1b[38;2;{};{};{}m",
        bg[0], bg[1], bg[2], selected_fg[0], selected_fg[1], selected_fg[2]);
    let (slots, plus) = bar_slots(columns, numbers.len(), current);
    let mut text = String::new();
    let mut used = 0;
    for slot in slots {
        let number = numbers[slot.index];
        let label = format!(" {number}");
        let mut label: String = label.chars().take(slot.width).collect();
        label.extend(std::iter::repeat(' ').take(slot.width.saturating_sub(label.len())));
        text.push_str(if slot.index == current { &selected } else { &plain });
        text.push_str(&label);
        used += slot.width;
    }
    text.push_str(&plain);
    text.extend(std::iter::repeat(' ').take(plus.saturating_sub(used)));
    text.push_str(&" + ".chars().take(columns - plus).collect::<String>());
    term.advance(text.as_bytes());
    term
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_tab_has_its_own_shell_layout_and_focus() {
        let mut tabs = Tabs::new(10);
        tabs.selected_mut().layout.split(10, 11, true);
        tabs.selected_mut().active = 11;
        tabs.add(20);
        assert_eq!(tabs.active(), 20);
        assert!(!tabs.selected().layout.contains(10));
        assert!(tabs.select(0));
        assert_eq!(tabs.active(), 11);
        assert!(tabs.selected().layout.contains(10));
    }

    #[test]
    fn hidden_exit_and_duplicate_exit_leave_selected_shell_alone() {
        let mut tabs = Tabs::new(10);
        tabs.add(20);
        tabs.add(30);
        assert!(tabs.remove_pane(10));
        assert_eq!(tabs.active(), 30);
        assert_eq!(tabs.current, 1);
        assert!(!tabs.remove_pane(10));
        tabs.remove_pane(30);
        assert_eq!(tabs.active(), 20);
        tabs.remove_pane(20);
        assert!(tabs.items.is_empty());
    }

    #[test]
    fn closing_a_split_preserves_its_tab_and_other_tabs() {
        let mut tabs = Tabs::new(10);
        tabs.selected_mut().layout.split(10, 11, false);
        tabs.selected_mut().active = 11;
        tabs.add(20);
        tabs.remove_pane(11);
        assert_eq!(tabs.items.len(), 2);
        tabs.select(0);
        assert_eq!(tabs.active(), 10);
        tabs.remove_tab(0);
        assert_eq!(tabs.active(), 20);
        tabs.add(30);
        assert_eq!(tabs.selected().number, 3);
    }

    #[test]
    fn paging_hit_testing_and_tiny_windows_are_bounded() {
        for columns in 1..150 {
            for current in 0..30 {
                let (slots, _) = bar_slots(columns, 30, current);
                if columns >= 9 { assert!(slots.iter().any(|s| s.index == current)); }
                for s in slots {
                    assert!(s.start + s.width <= columns);
                    assert_eq!(bar_hit(columns, 30, current, s.start), Some(Hit::Select(s.index)));
                    assert_eq!(bar_hit(columns, 30, current, s.start + s.width - 2), Some(Hit::Select(s.index)));
                }
                assert_eq!(bar_hit(columns, 30, current, columns - 1), Some(Hit::New));
                assert_eq!(bar_hit(columns, 30, current, columns), None);
            }
        }
    }

    #[test]
    fn multiple_tabs_show_only_numbers_and_highlight_the_current_one() {
        let term = bar_term(&crate::config::Theme::default(), 60, &[1, 2], 1);
        assert!(!term.cursor_visible);
        let row = term.display_row(0);
        assert_eq!(row.len(), 60);
        let (slots, plus) = bar_slots(60, 2, 1);
        for slot in slots {
            assert_eq!(row[slot.start + 1].ch, char::from_digit(slot.index as u32 + 1, 10).unwrap());
            assert_eq!(matches!(row[slot.start].bg, crate::term::Color::Rgb(..)), slot.index == 1);
            if slot.index == 1 {
                assert_eq!(row[slot.start + 1].fg, crate::term::Color::Rgb(229, 229, 229));
                assert_eq!(row[slot.start + 1].bg, crate::term::Color::Rgb(77, 77, 77));
            }
        }
        assert!(row.iter().all(|c| c.ch.is_ascii_digit() || c.ch == ' ' || c.ch == '+'));
        assert_eq!(row[plus + 1].ch, '+');
        assert_eq!((term.cols, term.rows), (60, 1));
    }

    #[test]
    fn single_tab_has_no_number_even_after_other_tabs_are_closed() {
        for number in [1, 2, 42] {
            let term = bar_term(&crate::config::Theme::default(), 60, &[number], 0);
            let text: String = term.display_row(0).iter().map(|c| c.ch).collect();
            assert_eq!(text.trim(), "+");
            assert!(bar_slots(60, 1, 0).0.is_empty());
            assert_eq!(bar_hit(60, 1, 0, 0), None);
        }
    }
}
