//! All events of the chosen period.

use super::*;
use nervus_core::Event;

impl View {
    pub(super) fn history(&mut self, g: &Gfx, s: &Snapshot) -> f32 {
        let (l, t) = (self.layout, s.texts);
        let cw = l.content;
        let events: Vec<&Entry> = self.events(s).collect();
        let wide = cw >= 600.0;
        let at = if wide { 222.0 } else { 130.0 };
        // Narrow rows have room for a second line.
        let row = if wide { 39.0 } else { 54.0 };
        // The button stands above the list, so a long one does not hide it.
        let rows = if wide { 62.0 } else { 100.0 };
        let height = (rows + row * events.len() as f32 + 10.0).max(l.body);
        g.card(0.0, 0.0, cw, height, CARD, 18.0);
        let folder = t.pick("Open data folder", "Datenordner öffnen");
        let button = if wide { g.text_width(folder, 14.0, Font::Bold) + 40.0 } else { cw - 28.0 };
        self.button(g, 1, cw - 14.0 - button, if wide { 11.0 } else { 14.0 }, button, folder, false, Action::Folder);
        let head = rows - if wide { 39.0 } else { 30.0 };
        g.text(23.0, head, 150.0, t.pick("TIME", "ZEITPUNKT"), 12.0, Font::Bold, DIM, Align::Left);
        g.text(at, head, 200.0, t.pick("EVENT", "EREIGNIS"), 12.0, Font::Bold, DIM, Align::Left);
        if events.is_empty() {
            g.fill(22.0, rows, cw - 44.0, 1.0, LINE, 0.0);
            g.text(23.0, rows + 20.0, cw - 46.0, t.pick("No events in this period.", "Keine Ereignisse in diesem Zeitraum."), 14.0, Font::Text, DIM, Align::Left);
        }
        // Only the rows in sight are drawn.
        let first = ((l.head - g.origin.1 - rows) / row).max(0.0) as usize;
        let many = (l.body / row) as usize + 2;
        for (i, e) in events.iter().enumerate().skip(first).take(many) {
            let y = rows + row * i as f32;
            g.fill(22.0, y, cw - 44.0, 1.0, LINE, 0.0);
            let time = if wide { t.moment(&e.at) } else { format!("{} {}", t.short_day(&e.at), e.at.get(11..16).unwrap_or("")) };
            g.text(23.0, y + row / 2.0 - 9.5, at - 42.0, &time, 14.0, Font::Text, DIM, Align::Left);
            let good = matches!(e.event, Event::InternetBack | Event::PingBack | Event::Recovered { .. } | Event::Resumed);
            g.dot(at - 14.0, y + row / 2.0 + 0.5, 4.0, if good { MINT } else { GOLD });
            let event = t.event(&e.event);
            if wide {
                g.text(at, y + 10.0, cw - at - 20.0, &event, 14.0, Font::Text, WHITE, Align::Left);
            } else {
                let high = g.paragraph(0.0, 0.0, cw - at - 20.0, &event, 14.0, None);
                g.paragraph(at, y + (row - high) / 2.0, cw - at - 20.0, &event, 14.0, Some(WHITE));
            }
        }
        height
    }
}
