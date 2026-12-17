//! Controls every page uses. Each lights up only while the mouse is on it.

use super::*;

impl View {
    /// Several choices in one pill, the mark slides to the chosen one.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn choices(&mut self, g: &Gfx, x: f32, y: f32, names: &[&str], widths: &[f32], chosen: usize, key: u32, mark: (u32, u32), action: fn(usize) -> Action) {
        let total = widths.iter().sum::<f32>() + 10.0;
        g.card(x, y, total, 43.0, SIDE, 21.5);
        let left = |i: usize| x + 5.0 + widths[..i].iter().sum::<f32>();
        for (i, width) in widths.iter().enumerate() {
            let lit = self.lit(key + i as u32);
            g.fill_faded(left(i), y + 5.0, *width, 33.0, PANEL, 16.5, lit);
        }
        // Relative to the pill, so the mark does not move when the window changes its size.
        let mark_left = self.motion.to(mark.0, left(chosen) - x, SOFT);
        let mark_width = self.motion.to(mark.1, widths[chosen], SOFT);
        g.fill(x + mark_left, y + 5.0, mark_width, 33.0, MINT, 16.5);
        for (i, name) in names.iter().enumerate() {
            let k = key + i as u32;
            let on = self.chosen(k, i == chosen);
            let lit = self.lit(k);
            let ink = blend(blend(DIM, WHITE, lit), BG, on);
            g.text(left(i), y + 12.5, widths[i], name, 13.0, if i == chosen { Font::Bold } else { Font::Text }, ink, Align::Center);
            self.hit(g, k, left(i), y + 5.0, widths[i], 33.0, action(i));
        }
    }

    /// A card with a round button that leads to another page. Only the button reacts.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn linked_card(&mut self, g: &Gfx, x: f32, y: f32, w: f32, h: f32, title: &str, index: u32, page: Page) {
        g.card(x, y, w, h, CARD, 18.0);
        g.text(x + 20.0, y + 15.0, w - 90.0, title, 17.0, Font::Bold, WHITE, Align::Left);
        let key = MORE + index;
        let lit = self.lit(key);
        g.dot(x + w - 36.5, y + 27.5, 16.5, blend(PANEL, MINT, lit));
        g.icon(x + w - 36.5, y + 27.5, 0xE72A, 13.0, blend(WHITE, BG, lit));
        self.hit(g, key, x + w - 55.0, y + 9.0, 37.0, 37.0, Action::Page(page));
    }

    /// Four cards with a number each. Returns the height they take, including the gap below.
    pub(super) fn stat_cards(&mut self, g: &Gfx, cells: [(u16, u32, &str, String, String); 4]) -> f32 {
        let cw = self.layout.content;
        let columns = if cw >= 720.0 { 4 } else { 2 };
        let w = (cw - GAP * (columns - 1) as f32) / columns as f32;
        for (i, (icon, ink, label, value, below)) in cells.into_iter().enumerate() {
            let (x, y) = ((i % columns) as f32 * (w + GAP), (i / columns) as f32 * 129.0);
            g.card(x, y, w, 115.0, CARD, 18.0);
            g.icon(x + 27.0, y + 27.0, icon, 16.0, ink);
            g.text(x + 46.0, y + 17.0, w - 58.0, label, 14.0, Font::Bold, DIM, Align::Left);
            g.text(x + 18.0, y + 42.0, w - 30.0, &value, 27.0, Font::Bold, WHITE, Align::Left);
            g.text(x + 18.0, y + 82.0, w - 30.0, &below, 13.0, Font::Text, DIM, Align::Left);
        }
        if columns == 4 { 129.0 } else { 258.0 }
    }

    /// A switch, 42 wide and 24 high. The area that reacts belongs to the caller, see `switch_row`.
    pub(super) fn switch(&mut self, g: &Gfx, which: Switch, x: f32, y: f32, on: bool) {
        let key = SWITCH + which as u32;
        let lit = self.lit(key);
        let on = self.chosen(key, on);
        g.fill(x, y, 42.0, 24.0, blend(blend(PANEL, LINE, 0.4 + 0.6 * lit), MINT, on), 12.0);
        g.dot(x + 12.0 + 18.0 * on, y + 12.0, 7.5 + lit, blend(blend(DIM, WHITE, lit), BG, on));
    }

    /// A text with a switch at the right end, 34 high. The whole row reacts.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn switch_row(&mut self, g: &Gfx, s: &Snapshot, which: Switch, x: f32, y: f32, w: f32, label: &str) {
        let lit = self.lit(SWITCH + which as u32);
        g.text(x, y + 7.0, w - 54.0, label, 15.0, Font::Text, blend(blend(WHITE, DIM, 0.25), WHITE, lit), Align::Left);
        self.switch(g, which, x + w - 42.0, y + 5.0, which.is_on(s));
        self.hit(g, SWITCH + which as u32, x, y, w, 34.0, Action::Switch(which));
    }

    /// A button, 40 high. `index` has to be unique in the whole window, see the BUTTON numbers.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn button(&mut self, g: &Gfx, index: u32, x: f32, y: f32, w: f32, label: &str, main: bool, action: Action) {
        let key = BUTTON + index;
        let lit = self.lit(key);
        if main {
            g.fill(x, y, w, 40.0, blend(MINT, WHITE, lit * 0.3), 20.0);
        } else {
            g.fill(x, y, w, 40.0, blend(SIDE, PANEL, lit), 20.0);
            g.outline(x, y, w, 40.0, blend(LINE, MINT, lit * 0.35), 1.0, 20.0, 1.0);
        }
        g.text(x + 6.0, y + 10.0, w - 12.0, label, 14.0, Font::Bold, if main { BG } else { WHITE }, Align::Center);
        self.hit(g, key, x, y, w, 40.0, action);
    }

    /// The box for typing value `i`, 139 wide and 32 high.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn value_box(&mut self, g: &Gfx, s: &Snapshot, i: usize, x: f32, y: f32, unit: &str, ink: u32) {
        let value = self.shown_value(s, i);
        let editing = self.edit.as_ref().filter(|e| e.0 == i).map(|e| e.1.clone());
        let key = LIMIT + i as u32;
        let lit = self.lit(key).max(self.chosen(key, editing.is_some()));
        g.fill(x, y, 139.0, 32.0, BG, 9.0);
        g.outline(x, y, 139.0, 32.0, blend(LINE, ink, lit), 1.0, 9.0, 1.0);
        let shown = editing.clone().unwrap_or_else(|| value.to_string());
        g.text(x + 8.0, y + 5.0, 66.0, &shown, 16.0, Font::Bold, if editing.is_some() { WHITE } else { ink }, Align::Right);
        if editing.is_some() {
            g.fill(x + 76.0, y + 8.0, 1.5, 16.0, ink, 0.0);
        }
        g.text(x + 84.0, y + 7.0, 50.0, unit, 13.0, Font::Text, DIM, Align::Left);
        self.hit(g, key, x, y, 139.0, 32.0, Action::Edit(i));
    }

    /// The slider for value `i`. `y` is the middle of its line.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn slider(&mut self, g: &Gfx, s: &Snapshot, i: usize, x: f32, y: f32, w: f32, ink: u32) {
        let key = SLIDER + i as u32;
        let held = self.drag.as_ref().is_some_and(|d| d.value == i);
        let lit = self.lit(key).max(self.chosen(key, held));
        let share = self.motion.to(SHARE + i as u32, (self.shown_value(s, i) as f32 / slider_end(i) as f32).min(1.0), 45.0);
        g.fill(x, y - 2.5, w, 5.0, LINE, 2.5);
        g.fill(x, y - 2.5, w * share, 5.0, ink, 2.5);
        let at = x + w * share;
        g.dot(at, y, 9.0 + 5.0 * lit, blend(CARD, ink, 0.25 * lit));
        g.dot(at, y, 8.0, ink);
        g.dot(at, y, 3.5 + 0.8 * lit, BG);
        self.hit(g, key, x - SLIDER_EDGE, y - 13.0, w + 2.0 * SLIDER_EDGE, 26.0, Action::Slide(i));
    }

    /// What is saved, or what the slider shows while it is being moved.
    fn shown_value(&self, s: &Snapshot, i: usize) -> u32 {
        self.drag.as_ref().filter(|d| d.value == i).map_or_else(|| value(s, i), |d| d.now)
    }
}
