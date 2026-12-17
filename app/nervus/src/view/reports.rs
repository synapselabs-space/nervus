//! The report for the provider, latency per day and game sessions.

use super::network::{Bar, legend};
use super::*;
use crate::store::Point;
use crate::texts::Texts;
use nervus_core::games::{Cause, Session};

/// More days than this are put together, so the bars stay wide enough to hit.
const MOST_BARS: usize = 60;
const DAYS: u32 = PAGE_VALUES + 0x2_0000;
const ROW: f32 = 39.0;

struct Column {
    /// Share of the width.
    share: f32,
    /// The column is left out if the page is narrower.
    from: f32,
    name: (&'static str, &'static str),
    value: fn(&Session, Texts) -> String,
}

const COLUMNS: [Column; 7] = [
    Column { share: 2.1, from: 0.0, name: ("GAME", "SPIEL"), value: |s, _| s.game.clone() },
    Column { share: 1.4, from: 600.0, name: ("START", "START"), value: |s, t| format!("{} {}", t.short_day(&s.start), s.start.get(11..16).unwrap_or("")) },
    Column { share: 1.25, from: 760.0, name: ("LENGTH", "DAUER"), value: |s, t| t.duration(s.seconds) },
    Column { share: 0.9, from: 0.0, name: ("PING Ø", "PING Ø"), value: |s, _| s.average().map_or("–".into(), |ms| format!("{ms} ms")) },
    Column { share: 0.95, from: 640.0, name: ("SPIKES", "SPITZEN"), value: |s, t| t.count(s.spikes.into()) },
    Column { share: 1.0, from: 480.0, name: ("LOSS", "VERLUST"), value: |s, t| t.percent(s.lost, s.sent) },
    Column { share: 2.4, from: 0.0, name: ("LIKELY CAUSE", "VERMUTLICH"), value: |s, t| t.cause(s.cause()).into() },
];

impl View {
    pub(super) fn reports(&mut self, g: &Gfx, s: &Snapshot) -> f32 {
        let cw = self.layout.content;
        let two = cw >= 700.0;
        let w = if two { (cw - GAP) / 2.0 } else { cw };
        let least = self.provider(g, s, w, None);
        // A tall window gives some of its spare height to the upper cards.
        let list = 100.0 + ROW * s.sessions.len().max(1) as f32;
        let high = if two { least.max((self.layout.body - GAP - list).min(least + 140.0)) } else { least };
        self.provider(g, s, w, Some(high));
        let top = if two {
            self.days(g, s, w + GAP, 0.0, w, high);
            high + GAP
        } else {
            self.days(g, s, 0.0, high + GAP, w, 260.0);
            high + 260.0 + 2.0 * GAP
        };
        top + self.sessions(g, s, top)
    }

    /// The report for the provider. Returns the height it needs, without a height it is only measured.
    fn provider(&mut self, g: &Gfx, s: &Snapshot, w: f32, h: Option<f32>) -> f32 {
        let t = s.texts;
        let about = t.pick("Outages, latency and packet loss as a PDF for your provider's support.", "Ausfälle, Latenz und Paketverlust als PDF für den Support deines Anbieters.");
        let rows = 44.0 + g.paragraph(0.0, 0.0, w - 40.0, about, 14.0, None) + 13.0;
        // The state stands next to the button or below it.
        let side = w >= 430.0;
        let least = rows + 4.0 * 37.0 + 14.0 + if side { 40.0 } else { 68.0 } + 20.0;
        let Some(h) = h else { return least };

        g.card(0.0, 0.0, w, h, CARD, 18.0);
        let period = t.period(self.period);
        let taken = g.text_width(period, 14.0, Font::Text) + 4.0;
        g.text(20.0, 15.0, w - 54.0 - taken, t.pick("Provider report", "Provider-Bericht"), 17.0, Font::Bold, WHITE, Align::Left);
        g.text(w - 20.0 - taken, 18.0, taken, period, 14.0, Font::Text, DIM, Align::Right);
        g.paragraph(20.0, 44.0, w - 40.0, about, 14.0, Some(DIM));

        let sum = &s.totals[self.period];
        let answered = sum.rounds.saturating_sub(sum.unreachable);
        let numbers = [
            (t.pick("Availability", "Erreichbarkeit"), t.percent(answered, sum.rounds)),
            (t.pick("Outages", "Störungen"), t.count(sum.outages)),
            (t.pick("Packet loss", "Paketverlust"), t.percent(sum.lost, sum.sent)),
            (t.pick("Average latency", "Latenz im Schnitt"), t.average(sum.latency_sum, answered)),
        ];
        let pitch = 37.0 + (h - least) / 4.0;
        for (i, (label, value)) in numbers.into_iter().enumerate() {
            let y = rows + pitch * i as f32;
            g.fill(20.0, y, w - 40.0, 1.0, LINE, 0.0);
            g.text(20.0, y + pitch / 2.0 - 9.0, w * 0.6 - 20.0, label, 14.0, Font::Text, DIM, Align::Left);
            g.text(w * 0.5, y + pitch / 2.0 - 11.0, w * 0.5 - 20.0, &value, 16.0, Font::Bold, WHITE, Align::Right);
        }

        let y = h - if side { 60.0 } else { 88.0 };
        self.button(g, 0, 20.0, y, if side { 160.0 } else { w - 40.0 }, t.pick("Create PDF", "PDF erstellen"), true, Action::Report);
        let (state, ink) = match self.pdf {
            Pdf::None => (t.pick("Location: Documents\\Nervus", "Speicherort: Dokumente\\Nervus"), DIM),
            Pdf::Working => (t.pick("Creating the PDF …", "PDF wird erstellt …"), DIM),
            Pdf::Done => (t.pick("Saved in Documents\\Nervus", "Liegt unter Dokumente\\Nervus"), MINT),
            Pdf::Empty => (t.pick("No measurements in this period", "Keine Messwerte im Zeitraum"), GOLD),
            Pdf::Failed => (t.pick("The PDF could not be created", "PDF konnte nicht erstellt werden"), RED),
        };
        let (x, y) = if side { (194.0, y + 11.0) } else { (20.0, y + 50.0) };
        g.text(x, y, w - x - 20.0, state, 13.0, Font::Text, ink, Align::Left);
        least
    }

    fn days(&mut self, g: &Gfx, s: &Snapshot, x: f32, y: f32, w: f32, h: f32) {
        let t = s.texts;
        g.card(x, y, w, h, CARD, 18.0);
        g.text(x + 20.0, y + 15.0, w - 40.0, t.pick("Latency per day", "Latenz pro Tag"), 17.0, Font::Bold, WHITE, Align::Left);
        if s.days.is_empty() {
            g.text(x + 20.0, y + h / 2.0 - 10.0, w - 40.0, t.pick("No data yet.", "Noch keine Daten."), 14.0, Font::Text, DIM, Align::Center);
            return;
        }
        let below = w < 430.0;
        legend(g, x + 20.0, y, w - 40.0, below, &[(BLUE, t.pick("No outage", "Ohne Störung")), (RED, t.pick("With outage", "Mit Störung"))]);
        let groups: Vec<&[Point]> = s.days.chunks(s.days.len().div_ceil(MOST_BARS)).collect();
        let bars: Vec<_> = groups
            .iter()
            .map(|days| {
                let value = days.iter().map(|d| d.average).sum::<f64>() / days.len() as f64;
                let outages = days.iter().map(|d| d.outages).sum();
                let mut tip = span(t, days);
                tip += &format!("  ·  {} ms", t.decimal(value, 1));
                if outages > 0 {
                    tip += &format!("  ·  {}", t.outages(outages));
                }
                Some(Bar { value, ink: if outages > 0 { RED } else { BLUE }, tip })
            })
            .collect();
        let top = if below { 100.0 } else { 78.0 };
        let (left, step) = self.bars(g, (x + 20.0, y + top, w - 40.0, h - top - 42.0), &bars, DAYS);
        let date = |middle: f32, day: &Point| {
            let at = (middle - 35.0).clamp(x + 10.0, x + w - 80.0);
            g.text(at, y + h - 34.0, 70.0, &t.short_day(&day.day), 12.0, Font::Text, DIM, Align::Center);
        };
        date(left + step / 2.0, &s.days[0]);
        let way = step * (bars.len() - 1) as f32;
        if way >= 60.0 {
            date(left + step / 2.0 + way, &s.days[s.days.len() - 1]);
        }
    }

    fn sessions(&mut self, g: &Gfx, s: &Snapshot, top: f32) -> f32 {
        let (l, t) = (self.layout, s.texts);
        let (cw, on, all) = (l.content, s.options.games, &s.sessions);
        let note = t.pick("Measures your route to the internet, not the game server.", "Gemessen wird der Weg ins Internet, nicht der Spielserver.");
        let off = t.pick("Switched off. Once it is on, Nervus notices running games and keeps the length and the connection of every session.", "Ausgeschaltet. Wenn du es einschaltest, erkennt Nervus laufende Spiele und merkt sich Dauer und Verbindung jeder Runde.");
        let wide = cw >= 640.0;
        let about = top + 44.0;
        let mut y = if wide { top + 52.0 } else { about + g.paragraph(0.0, 0.0, cw - 40.0, note, 13.0, None) + 12.0 };
        let switch = y;
        if !on {
            y += g.paragraph(0.0, 0.0, cw - 40.0, off, 14.0, None) + 8.0 + 34.0 + 16.0;
        }
        let rows = y + 28.0;
        let end = if !all.is_empty() { rows + ROW * all.len() as f32 + 6.0 } else if on { y + 38.0 } else { y };
        let height = (end - top).max(l.body - top);

        g.card(0.0, top, cw, height, CARD, 18.0);
        g.text(20.0, top + 15.0, 220.0, t.pick("Game sessions", "Spielrunden"), 17.0, Font::Bold, WHITE, Align::Left);
        if wide {
            g.text(240.0, top + 18.0, cw - 260.0, note, 13.0, Font::Text, DIM, Align::Right);
        } else {
            g.paragraph(20.0, about, cw - 40.0, note, 13.0, Some(DIM));
        }
        if !on {
            let below = switch + g.paragraph(20.0, switch, cw - 40.0, off, 14.0, Some(DIM)) + 8.0;
            self.switch_row(g, s, Switch::Games, 20.0, below, (cw - 40.0).min(360.0), t.pick("Record game sessions", "Spielrunden aufzeichnen"));
        }
        if all.is_empty() {
            if on {
                let empty = t.pick("Play for at least three minutes to see it here.", "Spiel mindestens drei Minuten, dann steht es hier.");
                g.text(20.0, y, cw - 40.0, empty, 14.0, Font::Text, DIM, Align::Left);
            }
            return height;
        }

        // Only the rows in sight are drawn.
        let first = ((l.head - g.origin.1 - rows) / ROW).max(0.0) as usize;
        let many = (l.body / ROW) as usize + 2;
        let shown: Vec<_> = all.iter().enumerate().skip(first).take(many).map(|(i, session)| (rows + ROW * i as f32, session)).collect();
        for (y, _) in &shown {
            g.fill(20.0, *y, cw - 40.0, 1.0, LINE, 0.0);
        }
        let columns = || COLUMNS.iter().filter(|c| cw >= c.from);
        let unit = (cw - 40.0) / columns().map(|c| c.share).sum::<f32>();
        let mut x = 20.0;
        for (i, column) in columns().enumerate() {
            let w = unit * column.share - 8.0;
            let (game, cause) = (i == 0, i + 1 == columns().count());
            g.text(x, y, w, t.pick(column.name.0, column.name.1), 12.0, Font::Bold, DIM, Align::Left);
            for (y, session) in &shown {
                let ink = match session.cause() {
                    _ if game => WHITE,
                    _ if !cause => DIM,
                    Cause::AllGood => MINT,
                    _ => GOLD,
                };
                g.text(x, y + 10.0, w, &(column.value)(session, t), 14.0, if game { Font::Bold } else { Font::Text }, ink, Align::Left);
            }
            x += unit * column.share;
        }
        height
    }
}

/// The days of one bar.
fn span(t: Texts, days: &[Point]) -> String {
    match days {
        [] => String::new(),
        [day] => t.short_day(&day.day),
        [first, .., last] => format!("{} {} {}", t.short_day(&first.day), t.pick("to", "bis"), t.short_day(&last.day)),
    }
}
