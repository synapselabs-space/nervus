//! Averages, the live graph, details of the connection and how it behaves over the day.

use super::*;
use crate::store::{HourSum, Rhythm};
use crate::texts::Texts;
use nervus_core::Sample;

/// What a line of the live graph shows.
type Value = fn(&Sample) -> Option<u32>;

const HOURS: u32 = PAGE_VALUES + 0x3_0000;
/// Answers an hour needs before it is compared with others, about ten minutes.
const ENOUGH: u64 = 300;

/// A bar of a chart. The text shows up while the mouse is on it.
pub(super) struct Bar {
    pub value: f64,
    pub ink: u32,
    pub tip: String,
}

/// Names of the colours of a chart between `x` and `x + w`, right of the title or below it.
pub(super) fn legend(g: &Gfx, x: f32, y: f32, w: f32, below: bool, items: &[(u32, &str)]) {
    let wide: f32 = items.iter().map(|i| g.text_width(i.1, 13.0, Font::Text) + 34.0).sum();
    let mut x = if below { x } else { x + w - wide + 20.0 };
    let line = y + if below { 42.0 } else { 18.0 };
    for (ink, label) in items {
        let w = g.text_width(label, 13.0, Font::Text);
        g.dot(x + 4.0, line + 9.0, 4.0, *ink);
        g.text(x + 14.0, line, w + 4.0, label, 13.0, Font::Text, DIM, Align::Left);
        x += w + 34.0;
    }
}

impl View {
    pub(super) fn network(&mut self, g: &Gfx, s: &Snapshot) -> f32 {
        let (cw, t) = (self.layout.content, s.texts);
        let sum = &s.totals[self.period];
        let cells = [
            (0xE9D9, MINT, t.pick("Average latency", "Latenz Ø"), t.average(sum.latency_sum, sum.rounds - sum.unreachable), format!("{} {}", t.count(sum.rounds), t.pick("tests", "Tests"))),
            (0xE839, BLUE, t.pick("Router average", "Router-Ping Ø"), t.average(sum.router_sum, sum.router_count), format!("{} {}", t.count(sum.router_count), t.pick("replies", "Antworten"))),
            (0xE7BA, LILAC, t.pick("Packet loss", "Paketverlust"), t.percent(sum.lost, sum.sent), format!("{} {} {} {}", t.count(sum.lost), t.pick("of", "von"), t.count(sum.sent), t.pick("tests", "Tests"))),
            (0xE8AB, GOLD, t.pick("Transferred", "Übertragen"), t.bytes(sum.down + sum.up), format!("↓ {}   ↑ {}", t.bytes(sum.down), t.bytes(sum.up))),
        ];
        let top = self.stat_cards(g, cells);

        let live = [
            format!("{} {}", method(s), t.ms(s.latency)),
            format!("Router {}", t.ms(s.router)),
            format!("Jitter {} ms", t.decimal(s.jitter, 1)),
            format!("{} % {}", t.decimal(s.loss, 1), t.pick("loss", "Verlust")),
            format!("↓ {} Mbit/s", t.decimal(s.down_mbit, 2)),
            format!("↑ {} Mbit/s", t.decimal(s.up_mbit, 2)),
        ]
        .join("   ·   ");
        let about = format!("{}. {} {}", t.status(s), t.status_detail(s), s.link.adapter);
        let (a, b) = (g.paragraph(0.0, 0.0, cw - 36.0, &live, 14.0, None), g.paragraph(0.0, 0.0, cw - 36.0, &about, 14.0, None));
        let side = cw >= 700.0;
        let detail = 16.0 + if side { 28.0 } else { 52.0 } + a + 9.0 + b + 16.0;
        let slow = slowest(&s.rhythm[self.period]).map(|slow| slow.sentence(t));
        let rhythm = if cw < 600.0 { 262.0 } else { 240.0 } + slow.as_ref().map_or(0.0, |slow| g.paragraph(0.0, 0.0, cw - 36.0, slow, 14.0, None) + 14.0);
        // A large window shows everything at once. In a smaller one the graph comes first.
        let room = self.layout.body - top - GAP - detail;
        let height = (room - GAP - rhythm).max(room.min(315.0)).max(240.0);
        self.graph(g, s, top, height);

        let y = top + height + GAP;
        g.card(0.0, y, cw, detail, CARD, 18.0);
        let times = format!("LAN  {}   ·   {}  {}", t.duration(sum.lan), t.link(LinkKind::Wifi), t.duration(sum.wifi));
        g.text(18.0, y + 14.0, cw - 36.0, &times, 14.0, Font::Bold, MINT, Align::Left);
        let signal = s.wifi_signal.map_or(String::new(), |v| format!("   ·   {v} %"));
        let link = format!("{}   ·   {}{signal}", if s.link.kind == LinkKind::Offline { t.link(s.link.kind) } else { t.way(s.link.kind) }, t.rate(s.link.mbit));
        g.text(18.0, y + if side { 14.0 } else { 38.0 }, cw - 36.0, &link, 14.0, Font::Bold, BLUE, if side { Align::Right } else { Align::Left });
        let line = y + 16.0 + if side { 28.0 } else { 52.0 };
        g.paragraph(18.0, line, cw - 36.0, &live, 14.0, Some(WHITE));
        g.paragraph(18.0, line + a + 9.0, cw - 36.0, &about, 14.0, Some(DIM));
        let y = y + detail + GAP;
        self.answer_hours(g, s, y, rhythm, slow);
        y + rhythm
    }

    /// Response time by hour of the day.
    fn answer_hours(&mut self, g: &Gfx, s: &Snapshot, y: f32, h: f32, slow: Option<String>) {
        let (cw, t, rhythm) = (self.layout.content, s.texts, &s.rhythm[self.period]);
        g.card(0.0, y, cw, h, CARD, 18.0);
        g.text(18.0, y + 15.0, cw - 36.0, t.pick("Response time by hour of day", "Antwortzeit nach Uhrzeit"), 17.0, Font::Bold, WHITE, Align::Left);
        if rhythm.0.iter().all(|hour| hour.rounds == 0) {
            g.text(18.0, y + 58.0, cw - 36.0, t.pick("No data for this period yet.", "Noch keine Daten in diesem Zeitraum."), 14.0, Font::Text, DIM, Align::Left);
            return;
        }
        let small = cw < 600.0;
        legend(g, 18.0, y, cw - 36.0, small, &[(BLUE, t.pick("Usual", "Wie üblich")), (GOLD, t.pick("Slower", "Langsamer")), (RED, t.pick("Over 1% failed", "Über 1 % Fehltests"))]);
        let slower = slow_hours(rhythm);
        let bars: [Option<Bar>; 24] = std::array::from_fn(|i| {
            let hour = &rhythm.0[i];
            let ink = if hour.failed * 100 >= hour.rounds { RED } else if slower[i] { GOLD } else { BLUE };
            (hour.rounds > 0).then(|| Bar { value: hour.average().unwrap_or(0.0), ink, tip: hour_text(t, i, hour) })
        });
        let top = if small { 100.0 } else { 78.0 };
        let bottom = y + top + 120.0;
        let (left, step) = self.bars(g, (18.0, y + top, cw - 36.0, 120.0), &bars, HOURS);
        for i in (0..24).step_by(if step < 26.0 { 3 } else { 1 }) {
            g.text(left + step * (i as f32 + 0.5) - 15.0, bottom + 8.0, 30.0, &format!("{i:02}"), 12.0, Font::Text, DIM, Align::Center);
        }
        if let Some(slow) = slow {
            g.paragraph(18.0, bottom + 36.0, cw - 36.0, &slow, 14.0, Some(WHITE));
        }
    }

    /// Bars with their scale in a rectangle, they need 34 free above it. Where nothing was measured, a gap
    /// stays. Returns where the first bar begins and how far it is to the next one.
    pub(super) fn bars(&mut self, g: &Gfx, (x, y, w, h): (f32, f32, f32, f32), bars: &[Option<Bar>], motion: u32) -> (f32, f32) {
        let peak = bars.iter().flatten().map(|b| b.value).fold(0.0, f64::max);
        let most = ((peak / 20.0).ceil() * 20.0).max(40.0);
        let scale = g.text_width(&most.to_string(), 12.0, Font::Text) + 2.0;
        let left = x + scale + 10.0;
        for i in 0..=2 {
            let line = y + h * i as f32 / 2.0;
            g.fill(left, line, x + w - left, 1.0, LINE, 0.0);
            g.text(x, line - 9.0, scale, &(most * f64::from(2 - i) / 2.0).to_string(), 12.0, Font::Text, DIM, Align::Right);
        }
        let step = (x + w - left) / bars.len().max(1) as f32;
        let thick = (step * 0.72).min(36.0);
        let mut tips = Vec::new();
        for (i, bar) in (0u32..).zip(bars) {
            let Some(bar) = bar else { continue };
            let lit = self.lit(BAR + i);
            // A new bar grows from the ground.
            self.motion.to(motion + i, 0.0, 12.0);
            let high = (self.motion.to(motion + i, (bar.value / most) as f32, 12.0) * h).max(4.0);
            let middle = left + step * (i as f32 + 0.5);
            g.fill(middle - thick / 2.0, y + h - high, thick, high, blend(bar.ink, WHITE, lit * 0.55), (thick / 2.0).min(5.0));
            self.hit(g, BAR + i, left + step * i as f32, y, step, h, Action::Look);
            if lit > 0.0 {
                tips.push((middle, lit, &bar.tip));
            }
        }
        // Above the chart, so they never hide a bar.
        for (middle, lit, tip) in tips {
            let wide = g.text_width(tip, 13.0, Font::Bold) + 26.0;
            let at = (middle - wide / 2.0).min(x + w - wide).max(x);
            g.fill_faded(at, y - 34.0, wide, 28.0, PANEL, 14.0, lit);
            g.outline(at, y - 34.0, wide, 28.0, LINE, lit, 14.0, 1.0);
            g.text_faded(at, y - 29.0, wide, tip, 13.0, Font::Bold, WHITE, Align::Center, lit);
        }
        (left, step)
    }

    fn graph(&mut self, g: &Gfx, s: &Snapshot, y: f32, h: f32) {
        let (cw, t) = (self.layout.content, s.texts);
        let small = cw < 600.0;
        g.card(0.0, y, cw, h, CARD, 18.0);
        g.text(18.0, y + 15.0, cw - 36.0, t.pick("Live latency  ·  last 2 minutes", "Live-Latenz  ·  letzte 2 Minuten"), 17.0, Font::Bold, WHITE, Align::Left);
        let colours = [(MINT, t.pick("External", "Extern")), (BLUE, "Router"), (RED, t.pick("Failed test", "Fehltest"))];
        legend(g, 18.0, y, cw - 36.0, small, &colours);

        let (left, right) = (62.0, cw - 24.0);
        let (top, bottom) = (y + if small { 78.0 } else { 62.0 }, y + h - 38.0);
        let peak = s.samples.iter().flat_map(|s| [s.latency, s.router]).flatten().max().unwrap_or(0);
        let wanted = (peak.div_ceil(20) * 20).max(40);
        let most = self.motion.to(GRAPH_TOP, wanted as f32, 9.0);
        for i in 0..=4 {
            let line = top + (bottom - top) * i as f32 / 4.0;
            g.fill(left, line, right - left, 1.0, LINE, 0.0);
            g.text(0.0, line - 9.0, left - 12.0, &(wanted * (4 - i) / 4).to_string(), 12.0, Font::Text, DIM, Align::Right);
        }
        // New rounds slide in from the right instead of jumping.
        let shift = self.motion.to(GRAPH_SHIFT, 0.0, 7.0);
        let now = s.samples.last().map_or(0.0, |s| s.at) - f64::from(shift);
        let place = |at: f64| right - (now - at) as f32 * (right - left) / 120.0;
        let rise = |v: f32| bottom - v * (bottom - top) / most;
        let l = self.layout;
        let body = g.pixels_of(-g.origin.0, l.head - g.origin.1, l.width, l.body);
        self.plot = Some(g.pixels_of(left, top - 6.0, right - left + 6.0, bottom - top + 12.0).cut(body)).filter(|plot| plot.height() > 0);
        g.clip(left, top - 6.0, right - left, bottom - top + 12.0);
        for lost in s.samples.iter().filter(|s| s.latency.is_none()) {
            g.line(&[(place(lost.at), top), (place(lost.at), bottom)], RED, 0.9, 1.5);
        }
        let series: [(Value, u32); 2] = [(|s| s.router, BLUE), (|s| s.latency, MINT)];
        for (value, ink) in series {
            for part in s.samples.split(|s| value(s).is_none()) {
                let points: Vec<_> = part.iter().map(|s| (place(s.at), rise(value(s).unwrap_or(0) as f32))).collect();
                g.line(&points, ink, 1.0, 2.0);
            }
        }
        g.unclip();
        // The dots ride along the right edge, on the line.
        for (value, ink) in series {
            let pair = s.samples.windows(2).find(|w| now >= w[0].at && now <= w[1].at);
            if let Some([a, b]) = pair
                && let (Some(from), Some(to)) = (value(a), value(b))
            {
                let part = ((now - a.at) / (b.at - a.at).max(0.001)) as f32;
                g.dot(right, rise(from as f32 + (to as f32 - from as f32) * part), 4.0, ink);
            }
        }
        for (x, label, align) in [(left, "−2 min", Align::Left), ((left + right) / 2.0 - 50.0, "−1 min", Align::Center), (right - 100.0, t.pick("Now", "Jetzt"), Align::Right)] {
            g.text(x, bottom + 8.0, 100.0, label, 12.0, Font::Text, DIM, align);
        }
    }
}

/// One hour in words, for example `20 bis 21 Uhr  ·  40 ms  ·  12 Fehltests`.
fn hour_text(t: Texts, i: usize, hour: &HourSum) -> String {
    let mut text = clock(t, i, i + 1, t.pick("to", "bis"));
    if let Some(ms) = hour.average() {
        text += &format!("  ·  {} ms", t.decimal(ms, 0));
    }
    match hour.failed {
        0 => {}
        1 => text += t.pick("  ·  1 failed test", "  ·  1 Fehltest"),
        n => text += &format!("  ·  {} {}", t.count(n), t.pick("failed tests", "Fehltests")),
    }
    text
}

/// From one hour of the day to another.
fn clock(t: Texts, from: usize, to: usize, word: &str) -> String {
    if t.german { format!("{from} {word} {to} Uhr") } else { format!("{from:02}:00 {word} {:02}:00", to % 24) }
}

/// At least a quarter and 5 ms more.
fn clearly_slower(ms: f64, usual: f64) -> bool {
    ms >= usual * 1.25 && ms >= usual + 5.0
}

/// Hours that are clearly slower than the usual one, which is the one in the middle.
fn slow_hours(rhythm: &Rhythm) -> [bool; 24] {
    let known = rhythm.0.map(|hour| hour.average().filter(|_| hour.rounds - hour.failed >= ENOUGH));
    let mut sorted: Vec<f64> = known.into_iter().flatten().collect();
    if sorted.len() < 4 {
        return [false; 24];
    }
    sorted.sort_by(f64::total_cmp);
    let usual = sorted[(sorted.len() - 1) / 2];
    known.map(|ms| ms.is_some_and(|ms| clearly_slower(ms, usual)))
}

/// The slowest hour and the slow ones right before and after it.
#[derive(Debug, PartialEq)]
struct Slowest {
    from: usize,
    to: usize,
    ms: f64,
    /// Average of all other hours.
    otherwise: f64,
}

/// Only if the difference is clear and enough was measured.
fn slowest(rhythm: &Rhythm) -> Option<Slowest> {
    let slow = slow_hours(rhythm);
    let average = |i: &usize| rhythm.0[*i].average().unwrap_or(0.0);
    let peak = (0..24).filter(|i| slow[*i]).max_by(|a, b| average(a).total_cmp(&average(b)))?;
    // Both ends stop, because the usual hour is not a slow one.
    let before = (1..24).take_while(|n| slow[(peak + 24 - n) % 24]).count();
    let after = (1..24).take_while(|n| slow[(peak + n) % 24]).count();
    let from = (peak + 24 - before) % 24;
    let (mut inside, mut outside) = (HourSum::default(), HourSum::default());
    for (i, hour) in rhythm.0.iter().enumerate() {
        let sum = if (i + 24 - from) % 24 <= before + after { &mut inside } else { &mut outside };
        sum.rounds += hour.rounds;
        sum.failed += hour.failed;
        sum.latency_sum += hour.latency_sum;
    }
    let (ms, otherwise) = (inside.average()?, outside.average()?);
    clearly_slower(ms, otherwise).then_some(Slowest { from, to: (peak + after) % 24 + 1, ms, otherwise })
}

impl Slowest {
    fn sentence(&self, t: Texts) -> String {
        let when = clock(t, self.from, self.to, t.pick("and", "und"));
        let (ms, otherwise) = (t.decimal(self.ms, 0), t.decimal(self.otherwise, 0));
        if t.german { format!("Am langsamsten zwischen {when}: {ms} ms statt sonst {otherwise} ms.") } else { format!("Slowest between {when}: {ms} ms instead of the usual {otherwise} ms.") }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(rounds: u64, ms: impl Fn(usize) -> u64) -> Rhythm {
        Rhythm(std::array::from_fn(|i| HourSum { rounds, failed: 0, latency_sum: rounds * ms(i) }))
    }

    #[test]
    fn slow_hours_are_named_only_if_they_are_clear() {
        let evening = day(1800, |i| if (20..23).contains(&i) { 41 } else { 23 });
        let found = slowest(&evening).unwrap();
        assert_eq!(found, Slowest { from: 20, to: 23, ms: 41.0, otherwise: 23.0 });
        assert_eq!(found.sentence(Texts { german: true }), "Am langsamsten zwischen 20 und 23 Uhr: 41 ms statt sonst 23 ms.");
        assert_eq!(found.sentence(Texts { german: false }), "Slowest between 20:00 and 23:00: 41 ms instead of the usual 23 ms.");
        let hours = |rhythm| slowest(&rhythm).map(|s| (s.from, s.to));
        assert_eq!(hours(day(1800, |i| if !(2..23).contains(&i) { 60 } else { 20 })), Some((23, 2)), "over midnight");
        assert_eq!(hours(day(1800, |i| if i >= 22 { 60 } else { 20 })), Some((22, 24)), "until midnight");
        assert_eq!(hours(day(1800, |i| if i == 3 { 40 } else if i == 12 { 80 } else { 20 })), Some((12, 13)), "only the slowest");
        assert_eq!(hours(day(1800, |i| if i == 20 { 27 } else { 23 })), None, "hardly a difference");
        assert_eq!(hours(day(100, |i| if i == 20 { 90 } else { 23 })), None, "too few rounds");
        assert_eq!(hours(Rhythm::default()), None);
        let mut short = Rhythm::default();
        short.0[10] = HourSum { rounds: 1800, failed: 0, latency_sum: 1800 * 20 };
        short.0[11] = HourSum { rounds: 1800, failed: 0, latency_sum: 1800 * 90 };
        assert_eq!(hours(short), None, "two hours are no day");
    }
}
