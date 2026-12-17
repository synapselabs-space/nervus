//! Keys and programs, most used first.

use super::*;
use crate::system::key_name;
use crate::texts::Texts;

/// Height of a row.
const ROW: f32 = 39.0;
/// Where the first row starts.
const ROWS: f32 = 92.0;
/// Moving bars, 0x1000 numbers for each list.
const KEY_BARS: u32 = PAGE_VALUES;
const APP_BARS: u32 = PAGE_VALUES + 0x1000;

/// What differs between the two lists.
struct List<'a> {
    switch: Switch,
    bars: u32,
    ink: u32,
    icon: u16,
    /// All rows together, as a number and as text.
    sum: f64,
    total: String,
    kinds: String,
    /// Headings of the name and the amount.
    columns: [&'a str; 2],
    note: &'a str,
    /// Shown while the switch is off: title, explanation and the text of the switch.
    off: [&'a str; 3],
}

impl View {
    pub(super) fn keyboard(&mut self, g: &Gfx, s: &Snapshot) -> f32 {
        let t = s.texts;
        let keys = s.activity[self.period].top_keys();
        let sum = s.activity[self.period].presses();
        let list = List {
            switch: Switch::Keys,
            bars: KEY_BARS,
            ink: LILAC,
            icon: 0xE765,
            sum: sum as f64,
            total: amount(t, sum, ["key press", "key presses"], ["Anschlag", "Anschläge"]),
            kinds: amount(t, keys.len() as u64, ["key", "different keys"], ["Taste", "verschiedene Tasten"]),
            columns: [t.pick("KEY", "TASTE"), t.pick("COUNT", "ANZAHL")],
            note: t.pick("Holding a key counts once. Order and text are never recorded.", "Gedrückthalten zählt einmal. Reihenfolge und Text werden nie erfasst."),
            off: [
                t.pick("Key presses are not counted", "Tastendrücke werden nicht gezählt"),
                t.pick("Nervus can count how often each key is pressed. Order and text are never recorded.", "Nervus kann zählen, wie oft jede Taste gedrückt wird. Reihenfolge und Text werden nie erfasst."),
                t.pick("Count key presses", "Tastendrücke zählen"),
            ],
        };
        self.ranking(g, s, &list, &keys, |(code, n)| (key_name(*code, t), *n as f64, t.count(*n)))
    }

    pub(super) fn apps(&mut self, g: &Gfx, s: &Snapshot) -> f32 {
        let t = s.texts;
        let apps = s.activity[self.period].top_apps();
        let sum = s.activity[self.period].app_seconds();
        let list = List {
            switch: Switch::Apps,
            bars: APP_BARS,
            ink: BLUE,
            icon: 0xE71D,
            sum,
            total: format!("{} {}", t.duration(sum).replace("  ", " "), t.pick("in the foreground", "im Vordergrund")),
            kinds: amount(t, apps.len() as u64, ["program", "programs"], ["Programm", "Programme"]),
            columns: [t.pick("PROGRAM", "PROGRAMM"), t.pick("ACTIVE TIME", "AKTIVE ZEIT")],
            note: t.pick("Only the time in the active window counts.", "Gezählt wird nur die Zeit im aktiven Fenster."),
            off: [
                t.pick("App times are not recorded", "App-Zeiten werden nicht erfasst"),
                t.pick("Nervus can count how long each program is in the foreground. Only its name and the time are kept.", "Nervus kann zählen, wie lange welches Programm im Vordergrund ist. Gespeichert werden nur Name und Zeit."),
                t.pick("Record app times", "App-Zeiten erfassen"),
            ],
        };
        self.ranking(g, s, &list, &apps, |(app, seconds)| (app.to_string(), *seconds, t.duration(*seconds)))
    }

    /// `row` turns an item into its name, its amount and the amount as text.
    fn ranking<T>(&mut self, g: &Gfx, s: &Snapshot, list: &List, items: &[T], row: impl Fn(&T) -> (String, f64, String)) -> f32 {
        let (l, t) = (self.layout, s.texts);
        let cw = l.content;
        if items.is_empty() {
            return self.no_ranking(g, s, list);
        }
        let note = g.paragraph(0.0, 0.0, cw - 46.0, list.note, 13.0, None);
        let height = (ROWS + ROW * items.len() as f32 + note + 34.0).max(l.body);
        g.card(0.0, 0.0, cw, height, CARD, 18.0);
        g.text(23.0, 17.0, cw - 46.0, &list.total, 20.0, Font::Bold, WHITE, Align::Left);
        if cw >= 500.0 {
            g.text(cw - 203.0, 23.0, 180.0, &list.kinds, 13.0, Font::Text, DIM, Align::Right);
        }

        let share = cw >= 600.0;
        let name = if cw >= 500.0 { 92.0 } else { 78.0 };
        let (bar, bar_width) = (cw * 0.43, cw * 0.24);
        let head = |x: f32, w: f32, text: &str, align| g.text(x, 62.0, w, text, 12.0, Font::Bold, DIM, align);
        head(23.0, 50.0, t.pick("RANK", "RANG"), Align::Left);
        head(name, 150.0, list.columns[0], Align::Left);
        if share {
            head(bar, 100.0, t.pick("SHARE", "ANTEIL"), Align::Left);
        }
        head(cw - 173.0, 150.0, list.columns[1], Align::Right);

        // Only the rows in sight are drawn.
        let above = (l.head - g.origin.1 - ROWS) / ROW;
        let first = above.max(0.0) as usize;
        let many = (l.body / ROW) as usize + 2;
        for (i, item) in items.iter().enumerate().skip(first).take(many) {
            let y = ROWS + ROW * i as f32;
            let (label, part, value) = row(item);
            g.fill(22.0, y, cw - 44.0, 1.0, LINE, 0.0);
            g.text(23.0, y + 10.0, name - 27.0, &format!("#{}", i + 1), 14.0, Font::Bold, if i < 3 { GOLD } else { FAINT }, Align::Left);
            let end = if share { bar } else { cw - 130.0 };
            g.text(name, y + 10.0, end - name - 12.0, &label, 14.0, Font::Bold, WHITE, Align::Left);
            if share {
                self.share_bar(g, list.bars + i as u32, bar, y + 17.5, bar_width, part / list.sum, list.ink);
                g.text(bar + bar_width + 14.0, y + 10.0, 70.0, &share_text(t, part, list.sum), 14.0, Font::Text, DIM, Align::Left);
            }
            g.text(cw - 143.0, y + 10.0, 120.0, &value, 14.0, Font::Bold, WHITE, Align::Right);
        }
        g.paragraph(23.0, height - note - 18.0, cw - 46.0, list.note, 13.0, Some(DIM));
        height
    }

    /// Nothing recorded yet. If that is because of the switch, it can be turned on right here.
    fn no_ranking(&mut self, g: &Gfx, s: &Snapshot, list: &List) -> f32 {
        let (cw, body) = (self.layout.content, self.layout.body);
        let off = !list.switch.is_on(s);
        let nothing = s.texts.pick("No entries in this period yet.", "Noch keine Einträge in diesem Zeitraum.");
        let w = (cw - 46.0).min(if off { 440.0 } else { g.text_width(nothing, 15.0, Font::Text) + 4.0 });
        let [title, about, switch] = list.off;
        let about_height = g.paragraph(0.0, 0.0, w, about, 14.0, None);
        let block = if off { 86.0 + about_height + 16.0 + 34.0 } else { 80.0 };
        let height = body.max(block + 40.0);
        let (x, y) = ((cw - w) / 2.0, (height - block) / 2.0);
        g.card(0.0, 0.0, cw, height, CARD, 18.0);
        g.dot(x + 20.0, y + 20.0, 20.0, PANEL);
        g.icon(x + 20.0, y + 20.0, list.icon, 17.0, list.ink);
        if off {
            g.text(x, y + 54.0, w, title, 17.0, Font::Bold, WHITE, Align::Left);
            g.paragraph(x, y + 86.0, w, about, 14.0, Some(DIM));
            self.switch_row(g, s, list.switch, x, y + block - 34.0, w, switch);
        } else {
            g.text(x, y + 54.0, w, nothing, 15.0, Font::Text, DIM, Align::Left);
        }
        height
    }

    /// A thin bar that grows to `share`, from 0 to 1. `id` is the number of its moving value.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn share_bar(&mut self, g: &Gfx, id: u32, x: f32, y: f32, w: f32, share: f64, ink: u32) {
        let share = self.motion.to(id, share as f32, SOFT);
        g.fill(x, y, w, 5.0, LINE, 2.5);
        if share > 0.0 {
            g.fill(x, y, (w * share).max(5.0), 5.0, ink, 2.5);
        }
    }
}

/// A number with the right word for one or many, in English and German.
pub(super) fn amount(t: Texts, n: u64, english: [&str; 2], german: [&str; 2]) -> String {
    let many = usize::from(n != 1);
    format!("{} {}", t.count(n), t.pick(english[many], german[many]))
}

pub(super) fn share_text(t: Texts, part: f64, all: f64) -> String {
    format!("{} %", t.decimal(100.0 * part / all.max(0.001), 1))
}
