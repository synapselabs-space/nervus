//! The speed test: what arrives, what was promised and how the ping behaves on a full line.

use super::*;
use crate::speed::{Live, Speed, Stage};
use crate::texts::Texts;
use nervus_core::LinkKind;

const NUMBERS: u32 = PAGE_VALUES + 0x4_0000;
const PROGRESS: u32 = NUMBERS + 3;
const TOP: u32 = NUMBERS + 4;
const ROW: f32 = 39.0;

impl View {
    pub(super) fn speed(&mut self, g: &Gfx, s: &Snapshot) -> f32 {
        let cw = self.layout.content;
        // Before the first test of this start the last saved one is shown.
        let shown = if s.speed.stage == Stage::Rest && s.speed.share == 0.0 { s.speeds.first().cloned().unwrap_or_default() } else { s.speed.now.clone() };
        let top = self.speed_card(g, s, &shown) + GAP;

        let two = cw >= 700.0;
        let w = if two { (cw - GAP) / 2.0 } else { cw };
        // Only a finished test is judged.
        let done = if s.speed.stage == Stage::Rest { shown } else { s.speeds.first().cloned().unwrap_or_default() };
        let (plan, load) = (plan_text(s.texts, &done, s.options.plan), load_text(s.texts, &done));
        let tall = |text: &str| g.paragraph(0.0, 0.0, w - 40.0, text, 14.0, None);
        let (a, b) = (112.0 + tall(&plan.0) + 18.0, 56.0 + tall(&load.0) + 18.0);
        let (a, b) = if two { (a.max(b), a.max(b)) } else { (a, b) };
        self.plan_card(g, s, top, w, a, &plan);
        let (x, y) = if two { (w + GAP, top) } else { (0.0, top + a + GAP) };
        g.card(x, y, w, b, CARD, 18.0);
        g.text(x + 20.0, y + 15.0, w - 40.0, s.texts.pick("Ping on a full line", "Ping bei voller Leitung"), 17.0, Font::Bold, WHITE, Align::Left);
        g.paragraph(x + 20.0, y + 52.0, w - 40.0, &load.0, 14.0, Some(load.1));
        self.past_speeds(g, s, y + b + GAP)
    }

    /// The three numbers, the course of the test and the button. Returns its height.
    fn speed_card(&mut self, g: &Gfx, s: &Snapshot, shown: &Speed) -> f32 {
        let (cw, t, live) = (self.layout.content, s.texts, &s.speed);
        let narrow = cw < 560.0;
        let note = t.pick(
            "Only runs when you start it and uses the test server of Cloudflare, which sees your IP address like any website does. Takes 16 seconds and transfers 100 MB to 2 GB, depending on your line. For an exact result, close other downloads first.",
            "Läuft nur, wenn du ihn startest, über den Testserver von Cloudflare. Der sieht dabei deine IP-Adresse, wie jede Webseite. Dauert 16 Sekunden und überträgt je nach Leitung 100 MB bis 2 GB. Beende für ein genaues Ergebnis vorher andere Downloads.",
        );
        let note_height = g.paragraph(0.0, 0.0, cw - 40.0, note, 13.0, None);
        let numbers = if narrow { 108.0 } else { 62.0 };
        let curve = (self.layout.body - 560.0).clamp(110.0, 240.0);
        let height = numbers + 92.0 + curve + 34.0 + note_height + 18.0;
        g.glow_card(0.0, 0.0, cw, height, 22.0);

        let (label, ink) = match live.stage {
            Stage::Rest if live.share > 0.0 => (t.pick("Done", "Fertig"), MINT),
            Stage::Rest => (if shown.down > 0.0 { t.pick("Last test", "Letzter Test") } else { t.pick("Not tested yet", "Noch nicht getestet") }, DIM),
            Stage::Ping => (t.pick("Measuring the ping", "Ping wird gemessen"), GOLD),
            Stage::Down => (t.pick("Download running", "Download läuft"), MINT),
            Stage::Up => (t.pick("Upload running", "Upload läuft"), BLUE),
            Stage::Failed => (t.pick("The test server cannot be reached", "Testserver nicht erreichbar"), RED),
        };
        g.dot(25.0, 38.0, 4.0, ink);
        g.text(38.0, 28.0, cw - 60.0 - if narrow { 0.0 } else { 190.0 }, label, 15.0, Font::Bold, ink, Align::Left);
        let button = if live.runs() { t.pick("Running", "Läuft") } else if shown.down > 0.0 { t.pick("Test again", "Noch mal testen") } else { t.pick("Start test", "Test starten") };
        let (x, y, w) = if narrow { (20.0, 60.0, cw - 40.0) } else { (cw - 190.0, 18.0, 170.0) };
        self.button(g, 40, x, y, w, button, !live.runs(), if live.runs() { Action::Look } else { Action::Speed });

        let w = (cw - 40.0) / 3.0;
        let busy = if live.runs() { None } else { shown.busy };
        let cells = [
            (0xE896, "Download", shown.down, "Mbit/s", MINT),
            (0xE898, "Upload", shown.up, "Mbit/s", BLUE),
            (0xE9D9, t.pick("Ping on load", "Ping unter Last"), f64::from(busy.unwrap_or(0)), "ms", GOLD),
        ];
        let size = if cw >= 700.0 { 42.0 } else if narrow { 24.0 } else { 32.0 };
        for (i, (icon, label, value, unit, ink)) in cells.into_iter().enumerate() {
            let (x, y) = (20.0 + w * i as f32, numbers + 8.0);
            g.icon(x + 8.0, y + 10.0, icon, 14.0, ink);
            g.text(x + 24.0, y, w - 26.0, label, 14.0, Font::Bold, DIM, Align::Left);
            let now = f64::from(self.motion.to(NUMBERS + i as u32, value as f32, 14.0));
            let text = if value > 0.0 { t.decimal(now, if now < 10.0 && i < 2 { 1 } else { 0 }) } else { "–".into() };
            g.text(x, y + 24.0, w, &text, size, Font::Bold, WHITE, Align::Left);
            let wide = g.text_width(&text, size, Font::Bold);
            if value > 0.0 && wide + 58.0 < w {
                g.text(x + wide + 9.0, y + 24.0 + size * 0.69, 60.0, unit, 14.0, Font::Text, DIM, Align::Left);
            }
        }
        self.course(g, live, numbers + 92.0, curve);
        g.paragraph(20.0, height - note_height - 16.0, cw - 40.0, note, 13.0, Some(DIM));
        height
    }

    /// Download and upload over time, side by side on one line.
    fn course(&mut self, g: &Gfx, live: &Live, y: f32, h: f32) {
        let (x, w) = (20.0, self.layout.content - 40.0);
        let bottom = y + h;
        for i in 0..3 {
            g.fill(x, (y + h * i as f32 / 2.0).round(), w, 1.0, LINE, 0.0);
        }
        let most = live.down.iter().chain(&live.up).copied().fold(1.0, f32::max);
        let most = self.motion.to(TOP, most * 1.08, 10.0);
        let half = w / 2.0;
        for (part, (list, ink)) in [(&live.down, MINT), (&live.up, BLUE)].into_iter().enumerate() {
            let left = x + half * part as f32;
            let points: Vec<_> = list.iter().enumerate().map(|(i, v)| (left + (half - 6.0) * (i as f32 / 34.0).min(1.0), bottom - (h - 6.0) * (v / most).min(1.0))).collect();
            if points.len() > 1 {
                g.line(&points, ink, 1.0, 2.4);
                if let Some(last) = points.last().filter(|_| live.runs()) {
                    g.dot(last.0, last.1, 4.5, ink);
                }
            }
        }
        let share = self.motion.to(PROGRESS, live.share, 9.0);
        let shown = self.chosen(PROGRESS - NUMBERS + BAR + 0x70, live.runs());
        g.fill_faded(x, bottom + 10.0, w, 4.0, LINE, 2.0, shown);
        g.fill_faded(x, bottom + 10.0, w * share, 4.0, MINT, 2.0, shown);
    }

    fn plan_card(&mut self, g: &Gfx, s: &Snapshot, y: f32, w: f32, h: f32, text: &(String, u32)) {
        let t = s.texts;
        g.card(0.0, y, w, h, CARD, 18.0);
        g.text(20.0, y + 15.0, w - 40.0, t.pick("Your contract", "Dein Vertrag"), 17.0, Font::Bold, WHITE, Align::Left);
        g.text(20.0, y + 62.0, w - 190.0, t.pick("Booked download", "Gebuchter Download"), 15.0, Font::Text, DIM, Align::Left);
        self.value_box(g, s, PLAN, w - 159.0, y + 56.0, "Mbit/s", MINT);
        g.paragraph(20.0, y + 108.0, w - 40.0, &text.0, 14.0, Some(text.1));
    }

    /// All earlier tests, newest first.
    fn past_speeds(&mut self, g: &Gfx, s: &Snapshot, y: f32) -> f32 {
        let (l, t) = (self.layout, s.texts);
        let cw = l.content;
        let height = (92.0 + ROW * s.speeds.len() as f32).max(150.0);
        g.card(0.0, y, cw, height, CARD, 18.0);
        g.text(20.0, y + 15.0, cw - 40.0, t.pick("Earlier tests", "Bisherige Tests"), 17.0, Font::Bold, WHITE, Align::Left);
        if s.speeds.is_empty() {
            g.text(20.0, y + 56.0, cw - 40.0, t.pick("Your results will be listed here.", "Hier stehen später deine Ergebnisse."), 14.0, Font::Text, DIM, Align::Left);
            return y + height;
        }
        let wide = cw >= 640.0;
        // Right edges of the columns.
        let edges: &[f32] = if wide { &[0.46, 0.62, 0.76, 0.9, 1.0] } else { &[0.62, 0.82, 1.0] };
        let heads = ["DOWNLOAD", "UPLOAD", if wide { "PING" } else { "LAST" }, t.pick("ON LOAD", "UNTER LAST"), t.pick("VIA", "ÜBER")];
        let heads = if wide { heads } else { ["DOWN", "UP", t.pick("LOAD", "LAST"), "", ""] };
        let column = |i: usize, y: f32, text: &str, size: f32, font, ink| g.text(20.0 + (cw - 40.0) * edges[i] - 130.0, y, 130.0, text, size, font, ink, Align::Right);
        g.text(20.0, y + 52.0, 160.0, t.pick("TIME", "ZEITPUNKT"), 12.0, Font::Bold, DIM, Align::Left);
        (0..edges.len()).for_each(|i| column(i, y + 52.0, heads[i], 12.0, Font::Bold, DIM));
        let first = ((l.head - g.origin.1 - y - 78.0) / ROW).max(0.0) as usize;
        let many = (l.body / ROW) as usize + 2;
        for (i, speed) in s.speeds.iter().enumerate().skip(first).take(many) {
            let y = y + 78.0 + ROW * i as f32;
            g.fill(20.0, y, cw - 40.0, 1.0, LINE, 0.0);
            let at = if wide { t.moment(speed.at.get(..16).unwrap_or(&speed.at)) } else { format!("{} {}", t.short_day(&speed.at), speed.at.get(11..16).unwrap_or("")) };
            g.text(20.0, y + 10.0, cw * 0.36, &at, 14.0, Font::Text, DIM, Align::Left);
            let mbit = |v: f64| if wide { format!("{} Mbit/s", t.decimal(v, 0)) } else { t.decimal(v, 0) };
            let cells = [(mbit(speed.down), WHITE), (mbit(speed.up), WHITE), (t.ms(speed.idle), DIM), (t.ms(speed.busy), DIM), (t.link(speed.link).into(), DIM)];
            let cells: Vec<_> = if wide { cells.into() } else { cells.into_iter().enumerate().filter(|(i, _)| matches!(i, 0 | 1 | 3)).map(|c| c.1).collect() };
            for (i, (text, ink)) in cells.iter().enumerate() {
                column(i, y + 10.0, text, 14.0, if *ink == WHITE { Font::Bold } else { Font::Text }, *ink);
            }
        }
        y + height
    }
}

/// How much of the booked speed arrives.
fn plan_text(t: Texts, speed: &Speed, plan: u32) -> (String, u32) {
    if plan == 0 {
        return (t.pick("Click the number and enter what your contract promises. Then you see how much of it arrives.", "Klicke auf die Zahl und trage ein, was in deinem Vertrag steht. Dann siehst du, wie viel davon ankommt.").into(), DIM);
    }
    if speed.down <= 0.0 {
        return (t.pick("Start a test, then you see how much of it arrives.", "Starte einen Test, dann siehst du, wie viel davon ankommt.").into(), DIM);
    }
    let share = speed.down / f64::from(plan);
    let arrives = if t.german { format!("{} % davon kommen an.", t.decimal(share * 100.0, 0)) } else { format!("{} % of it arrives.", t.decimal(share * 100.0, 0)) };
    let (rest, ink) = match share {
        0.9.. => (t.pick("That is what you pay for.", "Das ist, was du bezahlst."), MINT),
        _ if speed.link == LinkKind::Wifi => (t.pick("Test again with a cable, Wi-Fi is often the slower part.", "Teste noch mal mit Kabel, oft bremst nur das WLAN."), GOLD),
        0.7.. => (t.pick("A little less is normal, especially in the evening.", "Etwas weniger ist normal, vor allem abends."), DIM),
        _ => (
            t.pick("Test again at another time while nobody else is online. If it stays that low, the report helps you with your provider.", "Teste noch mal zu einer anderen Zeit, wenn sonst niemand online ist. Bleibt es so wenig, hilft dir der Bericht beim Anbieter."),
            GOLD,
        ),
    };
    (format!("{arrives} {rest}"), ink)
}

/// A line whose ping explodes while something loads feels slow, no matter how fast it is.
fn load_text(t: Texts, speed: &Speed) -> (String, u32) {
    let (Some(idle), Some(busy)) = (speed.idle, speed.busy) else {
        return (t.pick("Shows whether games and calls still work while somebody downloads something.", "Zeigt, ob Spiele und Anrufe noch sauber laufen, während jemand etwas herunterlädt.").into(), DIM);
    };
    let change = if t.german { format!("Dein Ping geht von {idle} auf {busy} ms, wenn die Leitung voll ist.") } else { format!("Your ping goes from {idle} to {busy} ms when the line is full.") };
    let (rest, ink) = match busy.saturating_sub(idle) {
        0..30 => (t.pick("Very good: you hardly notice downloads while playing.", "Sehr gut: Downloads merkst du beim Spielen kaum."), MINT),
        30..100 => (t.pick("Noticeable in fast games while somebody downloads something.", "In schnellen Spielen spürbar, wenn nebenbei jemand lädt."), GOLD),
        _ => (t.pick("Games will lag while somebody downloads something. It helps to prioritise your PC in the router.", "Wenn jemand lädt, ruckeln Spiele. Es hilft, deinen PC im Router zu priorisieren."), RED),
    };
    (format!("{change} {rest}"), ink)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_verdict_fits_the_numbers() {
        let t = Texts { german: false };
        let speed = |down, link| Speed { down, link, idle: Some(20), busy: Some(90), ..Speed::default() };
        assert!(plan_text(t, &speed(240.0, LinkKind::Lan), 250).0.starts_with("96 %"));
        assert_eq!([240.0, 190.0, 90.0].map(|v| plan_text(t, &speed(v, LinkKind::Lan), 250).1), [MINT, DIM, GOLD]);
        assert!(plan_text(t, &speed(90.0, LinkKind::Wifi), 250).0.contains("cable"));
        assert_eq!(load_text(t, &speed(1.0, LinkKind::Lan)).1, GOLD);
    }
}
