//! Clicks and distance of the mouse.

use super::ranking::{amount, share_text};
use super::*;
use crate::texts::Texts;
use nervus_core::activity::{Activity, BUTTONS};

/// Moving values: the bars of the hours, then those of the buttons.
const HOURS: u32 = PAGE_VALUES + 0x1_0000;
const SHARES: u32 = HOURS + 24;

impl View {
    pub(super) fn mouse_page(&mut self, g: &Gfx, s: &Snapshot) -> f32 {
        let (cw, t) = (self.layout.content, s.texts);
        let a = &*s.activity[self.period];
        let estimate = if cw >= 880.0 { t.pick("Estimated from sensor data", "Geschätzt aus Sensordaten") } else { t.pick("Estimate", "Schätzwert") };
        let top = self.stat_cards(
            g,
            [
                (0xE962, MINT, t.pick("Mouse clicks", "Mausklicks"), t.count(a.all_clicks()), t.pick("All five buttons", "Alle fünf Tasten").into()),
                (0xE7C2, GOLD, t.pick("Distance", "Mausstrecke"), format!("≈ {}", t.distance(a.travel, s.options.dpi)), estimate.into()),
                (0xE8B0, LILAC, t.pick("Left clicks", "Linksklicks"), t.count(a.clicks[0]), t.pick("Primary button", "Primäre Maustaste").into()),
                (0xE8B0, BLUE, t.pick("Right clicks", "Rechtsklicks"), t.count(a.clicks[1]), t.pick("Secondary button", "Sekundäre Maustaste").into()),
            ],
        );
        if cw < 740.0 {
            self.hours(g, s, a, top, cw, 240.0);
            self.buttons(g, s, a, 0.0, top + 254.0, cw, 196.0);
            let y = top + 254.0 + 196.0 + GAP;
            let height = calibration_height(g, s, cw);
            self.calibration(g, s, 0.0, y, cw, height);
            return y + height;
        }
        let side = (cw * 0.39).max(310.0);
        let (w, right) = (cw - side - GAP, cw - side);
        let needed = calibration_height(g, s, side);
        let height = needed.max(self.layout.body - top);
        let spare = height - needed - GAP - 196.0;
        if spare >= 0.0 {
            // Tall windows have room for two cards on the right.
            let upper = needed + spare * 0.4;
            self.hours(g, s, a, top, w, height);
            self.calibration(g, s, right, top, side, upper);
            self.buttons(g, s, a, right, top + upper + GAP, side, height - upper - GAP);
        } else {
            self.hours(g, s, a, top, w, height - 196.0 - GAP);
            self.buttons(g, s, a, 0.0, top + height - 196.0, w, 196.0);
            self.calibration(g, s, right, top, side, height);
        }
        top + height
    }

    /// Clicks per hour of the day. The bar under the mouse shows its number.
    fn hours(&mut self, g: &Gfx, s: &Snapshot, a: &Activity, y: f32, w: f32, h: f32) {
        let t = s.texts;
        g.card(0.0, y, w, h, CARD, 18.0);
        g.text(20.0, y + 15.0, w - 40.0, t.pick("Clicks by hour of the day", "Klicks nach Uhrzeit"), 17.0, Font::Bold, WHITE, Align::Left);
        let peak = a.hours.iter().map(|h| h.0).max().unwrap_or(0);
        let about = |hour: usize| format!("{hour:02}:00 {} {:02}:00   ·   {}", t.pick("to", "bis"), hour + 1, amount(t, a.hours[hour].0, ["click", "clicks"], ["Klick", "Klicks"]));
        let pointed = (0..24).find(|i| self.hover == Some(BAR + *i as u32));
        let (line, ink) = match pointed {
            _ if peak == 0 => (t.pick("No clicks in this period yet.", "Noch keine Klicks in diesem Zeitraum.").into(), DIM),
            Some(hour) => (about(hour), MINT),
            None => (format!("{}   {}", t.pick("Peak", "Spitze"), about(a.hours.iter().position(|h| h.0 == peak).unwrap_or(0))), DIM),
        };
        g.text(20.0, y + 41.0, w - 40.0, &line, 13.0, Font::Bold, ink, Align::Left);

        let (top, bottom, step) = (y + 76.0, y + h - 38.0, (w - 40.0) / 24.0);
        for line in [top, (top + bottom) / 2.0, bottom] {
            g.fill(20.0, line.round(), w - 40.0, 1.0, LINE, 0.0);
        }
        for (hour, (clicks, _)) in a.hours.iter().enumerate() {
            let key = BAR + hour as u32;
            let lit = self.lit(key);
            let x = 20.0 + step * hour as f32;
            let share = self.motion.to(HOURS + hour as u32, *clicks as f32 / peak.max(1) as f32, SOFT);
            let (tall, ink) = if share > 0.0 { (((bottom - top) * share).max(4.0), blend(blend(CARD, MINT, 0.42), MINT, lit)) } else { (3.0, blend(LINE, FAINT, lit)) };
            g.fill(x + step * 0.13, bottom - tall, step * 0.74, tall, ink, (step * 0.2).min(4.0).min(tall / 2.0));
            if hour % 4 == 0 {
                g.text(x, bottom + 8.0, step * 4.0, &format!("{hour:02}"), 12.0, Font::Text, DIM, Align::Left);
            }
            self.hit(g, key, x, top - 4.0, step, bottom - top + 8.0, Action::Look);
        }
        g.text(w - 60.0, bottom + 8.0, 40.0, "24", 12.0, Font::Text, DIM, Align::Right);
    }

    #[allow(clippy::too_many_arguments)]
    fn buttons(&mut self, g: &Gfx, s: &Snapshot, a: &Activity, x: f32, y: f32, w: f32, h: f32) {
        let t = s.texts;
        let names = [t.pick("Left", "Links"), t.pick("Right", "Rechts"), t.pick("Middle", "Mitte"), t.pick("Side button 1", "Seitentaste 1"), t.pick("Side button 2", "Seitentaste 2")];
        let all = a.all_clicks() as f64;
        g.card(x, y, w, h, CARD, 18.0);
        g.text(x + 20.0, y + 15.0, w - 40.0, t.pick("Buttons compared", "Tasten im Vergleich"), 17.0, Font::Bold, WHITE, Align::Left);
        let pitch = (h - 62.0) / BUTTONS as f32;
        let bar = (w * 0.28).max(120.0);
        for (i, (name, ink)) in names.into_iter().zip([MINT, BLUE, LILAC, GOLD, RED]).enumerate() {
            let (y, n) = (y + 50.0 + pitch * (i as f32 + 0.5) - 9.5, a.clicks[i]);
            g.text(x + 20.0, y, bar - 28.0, name, 14.0, Font::Text, DIM, Align::Left);
            self.share_bar(g, SHARES + i as u32, x + bar, y + 7.5, w - bar - 168.0, n as f64 / all.max(1.0), ink);
            g.text(x + w - 162.0, y, 62.0, &share_text(t, n as f64, all), 14.0, Font::Text, DIM, Align::Right);
            g.text(x + w - 96.0, y, 76.0, &t.count(n), 14.0, Font::Bold, WHITE, Align::Right);
        }
    }

    /// The DPI of the mouse and the switch for counting.
    #[allow(clippy::too_many_arguments)]
    fn calibration(&mut self, g: &Gfx, s: &Snapshot, x: f32, y: f32, w: f32, h: f32) {
        let t = s.texts;
        // Spare height loosens the upper part a little, the switch stays at the bottom.
        let air = ((h - calibration_height(g, s, w)) / 4.0).clamp(0.0, 22.0);
        g.card(x, y, w, h, CARD, 18.0);
        let (x, w) = (x + 20.0, w - 40.0);
        g.text(x, y + 15.0, w, t.pick("Calibrate mouse", "Maus kalibrieren"), 17.0, Font::Bold, WHITE, Align::Left);
        g.text(x, y + 59.0 + air, w - 150.0, t.pick("Sensitivity", "Empfindlichkeit"), 15.0, Font::Text, DIM, Align::Left);
        self.value_box(g, s, DPI, x + w - 139.0, y + 53.0 + air, "DPI", GOLD);
        self.slider(g, s, DPI, x + 8.0, y + 108.0 + 2.0 * air, w - 16.0, GOLD);
        g.paragraph(x, y + 134.0 + 3.0 * air, w, guide(t), 14.0, Some(DIM));
        let foot = y + h - 84.0;
        g.fill(x, foot, w, 1.0, LINE, 0.0);
        self.switch_row(g, s, Switch::Mouse, x, foot + 10.0, w, t.pick("Count clicks and distance", "Klicks und Strecke zählen"));
        g.text(x, foot + 47.0, w, t.pick("Mouse positions are never stored.", "Mauspositionen werden nie gespeichert."), 13.0, Font::Text, DIM, Align::Left);
    }
}

fn guide(t: Texts) -> &'static str {
    t.pick(
        "Click the number and enter the DPI of your mouse, or move the slider. The default is 800 DPI. The estimate is recalculated for all periods. If you switch DPI, the actual distance may differ.",
        "Klicke auf die Zahl und trage die DPI deiner Maus ein oder bewege den Regler. Der Startwert ist 800 DPI. Die Schätzung wird für alle Zeiträume neu berechnet. Bei wechselnden DPI kann die tatsächliche Strecke abweichen.",
    )
}

/// The least height of the card, it depends on how the explanation wraps.
fn calibration_height(g: &Gfx, s: &Snapshot, w: f32) -> f32 {
    134.0 + g.paragraph(0.0, 0.0, w - 40.0, guide(s.texts), 14.0, None) + 18.0 + 84.0
}
