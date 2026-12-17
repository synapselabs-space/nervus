//! Connection report for the provider as a PDF, written without any library.

use crate::speed::Speed;
use crate::store::Store;
use crate::texts::Texts;
use chrono::Local;
use nervus_core::journal::{Hour, Outage};
use std::fmt::Write;

const INK: u32 = 0x1C2628;
const SOFT: u32 = 0x5E6E73;
const TEXT: u32 = 0x44545A;
const TEAL: u32 = 0x0A7F7B;
const LIGHT: u32 = 0xEEF6F4;
const RED: u32 = 0xC8443A;
const GREY: u32 = 0xC9D5D4;

/// Widths of the characters from space to tilde in Helvetica, in thousandths.
const WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556,
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556,
    333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

fn width(text: &str, size: f64, bold: bool) -> f64 {
    let sum: f64 = text.chars().map(|c| f64::from((c as usize).checked_sub(32).and_then(|i| WIDTHS.get(i)).copied().unwrap_or(556))).sum();
    sum * size / 1000.0 * if bold { 1.07 } else { 1.0 }
}

/// The character set of the fonts every PDF reader brings along.
fn windows_1252(c: char) -> u8 {
    match c {
        ' '..='~' | '\u{A0}'..='\u{FF}' => c as u8,
        '€' => 0x80,
        '…' => 0x85,
        '–' => 0x96,
        '—' => 0x97,
        _ => b'?',
    }
}

const W: f64 = 595.0;
const H: f64 = 842.0;
/// Newest speed tests in the report.
const MOST_SPEEDS: usize = 15;
/// More outages than this are only counted.
const MOST_OUTAGES: usize = 400;

struct Pdf {
    pages: Vec<Vec<u8>>,
}

#[derive(Clone, Copy)]
struct Style(f64, u32, bool);

impl Pdf {
    fn put(&mut self, line: &str) {
        if let Some(page) = self.pages.last_mut() {
            page.extend(line.as_bytes());
            page.push(b'\n');
        }
    }

    fn rgb(c: u32) -> String {
        let part = |shift: u32| f64::from(c >> shift & 255) / 255.0;
        format!("{:.3} {:.3} {:.3}", part(16), part(8), part(0))
    }

    fn text(&mut self, x: f64, y: f64, text: &str, Style(size, c, bold): Style) {
        let font = if bold { 2 } else { 1 };
        let Some(page) = self.pages.last_mut() else { return };
        page.extend(format!("BT /F{font} {size} Tf {} rg {x:.1} {:.1} Td (", Self::rgb(c), H - y).as_bytes());
        for c in text.chars().map(windows_1252) {
            if matches!(c, b'\\' | b'(' | b')') {
                page.push(b'\\');
            }
            page.push(c);
        }
        page.extend(b") Tj ET\n");
    }

    fn right(&mut self, x: f64, y: f64, text: &str, style: Style) {
        self.text(x - width(text, style.0, style.2), y, text, style);
    }

    fn paragraph(&mut self, x: f64, mut y: f64, text: &str, w: f64, Style(size, c, _): Style, lead: f64) -> f64 {
        let mut line = String::new();
        for word in text.split_whitespace() {
            if !line.is_empty() && width(&format!("{line} {word}"), size, false) > w {
                self.text(x, y, &line, Style(size, c, false));
                y += lead;
                line.clear();
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        self.text(x, y, &line, Style(size, c, false));
        y + lead
    }

    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, c: u32, r: f64) {
        let (k, b, t, e) = (r * 0.5523, H - y - h, H - y, x + w);
        let mut out = format!("{} rg ", Self::rgb(c));
        let _ = if r == 0.0 {
            write!(out, "{x:.1} {b:.1} {w:.1} {h:.1} re f")
        } else {
            write!(
                out,
                "{:.2} {b:.2} m {:.2} {b:.2} l {:.2} {b:.2} {e:.2} {:.2} {e:.2} {:.2} c {e:.2} {:.2} l {e:.2} {:.2} {:.2} {t:.2} {:.2} {t:.2} c {:.2} {t:.2} l {:.2} {t:.2} {x:.2} {:.2} {x:.2} {:.2} c {x:.2} {:.2} l {x:.2} {:.2} {:.2} {b:.2} {:.2} {b:.2} c f",
                x + r, e - r, e - r + k, b + r - k, b + r, t - r, t - r + k, e - r + k, e - r, x + r, x + r - k, t - r + k, t - r, b + r, b + r - k, x + r - k, x + r
            )
        };
        self.put(&out);
    }

    fn line(&mut self, from: (f64, f64), to: (f64, f64), c: u32, w: f64) {
        self.put(&format!("1 J {} RG {w} w {:.2} {:.2} m {:.2} {:.2} l S", Self::rgb(c), from.0, H - from.1, to.0, H - to.1));
    }

    fn logo(&mut self, x: f64, y: f64, size: f64) {
        let u = size / 512.0;
        let p = |a: f64, b: f64| (x + a * u, y + b * u);
        self.rect(x, y, size, size, 0x14A08F, 118.0 * u);
        self.line(p(165.0, 205.0), p(165.0, 365.0), 0xA3DDD3, 76.0 * u);
        self.line(p(347.0, 147.0), p(347.0, 307.0), 0xA3DDD3, 76.0 * u);
        self.line(p(160.0, 160.0), p(352.0, 352.0), 0x14A08F, 108.0 * u);
        self.line(p(160.0, 160.0), p(352.0, 352.0), 0xFFFFFF, 64.0 * u);
        for n in [160.0, 352.0] {
            let at = p(n, n);
            self.line(at, (at.0 + 0.01, at.1), 0xFFFFFF, 112.0 * u);
        }
    }

    fn bytes(self, title: &str) -> Vec<u8> {
        let mut out = b"%PDF-1.5\n%\xe2\xe3\xcf\xd3\n".to_vec();
        let mut places = Vec::new();
        let mut object = |out: &mut Vec<u8>, body: &[u8]| {
            places.push(out.len());
            out.extend(format!("{} 0 obj\n", places.len()).as_bytes());
            out.extend(body);
            out.extend(b"\nendobj\n");
        };
        let pages: Vec<String> = (0..self.pages.len()).map(|i| format!("{} 0 R", 6 + 2 * i)).collect();
        object(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>");
        object(&mut out, format!("<< /Type /Pages /Count {} /Kids [{}] >>", pages.len(), pages.join(" ")).as_bytes());
        for font in ["Helvetica", "Helvetica-Bold"] {
            object(&mut out, format!("<< /Type /Font /Subtype /Type1 /Encoding /WinAnsiEncoding /BaseFont /{font} >>").as_bytes());
        }
        object(&mut out, format!("<< /Title ({title}) /Creator (Synapse Labs) >>").as_bytes());
        for (i, page) in self.pages.iter().enumerate() {
            let fonts = "/Resources << /Font << /F1 3 0 R /F2 4 0 R >> >>";
            object(&mut out, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] /Contents {} 0 R {fonts} >>", 7 + 2 * i).as_bytes());
            let mut stream = format!("<< /Length {} >>\nstream\n", page.len()).into_bytes();
            stream.extend(page);
            stream.extend(b"\nendstream");
            object(&mut out, &stream);
        }
        let start = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", places.len() + 1).as_bytes());
        for place in &places {
            out.extend(format!("{place:010} 00000 n \n").as_bytes());
        }
        out.extend(format!("trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{start}\n%%EOF\n", places.len() + 1).as_bytes());
        out
    }
}

/// Everything measured in a period.
pub struct Data {
    pub days: Vec<String>,
    pub all: Hour,
    /// Per hour of the day.
    pub hours: Vec<Hour>,
    pub outages: Vec<Outage>,
    /// Newest first.
    pub speeds: Vec<Speed>,
}

impl Data {
    pub fn read(store: &Store, first: &str, last: &str) -> rusqlite::Result<Self> {
        let mut data = Self { days: Vec::new(), all: Hour::default(), hours: vec![Hour::default(); 24], outages: store.outages(first, last)?, speeds: store.speeds(first, last)? };
        store.hours(first, last, |day, hour, part| {
            if data.days.last() != Some(&day) {
                data.days.push(day);
            }
            data.all.add(&part);
            if let Some(sum) = data.hours.get_mut(hour) {
                sum.add(&part);
            }
        })?;
        Ok(data)
    }
}

fn span(seconds: f64) -> String {
    let n = seconds as u64;
    match n {
        0..60 => format!("{n} s"),
        60..3600 => format!("{} min {:02} s", n / 60, n % 60),
        _ => format!("{} h {:02} min", n / 3600, n / 60 % 60),
    }
}

/// Date and time with a single space, the columns are narrow.
fn moment(t: Texts, at: &str) -> String {
    t.moment(at).replace("  ", " ")
}

/// The finished file, or nothing if there are no measurements.
pub fn pdf(data: &Data, t: Texts) -> Option<Vec<u8>> {
    let all = &data.all;
    let (first, last) = (data.days.first()?, data.days.last()?);
    let outages = &data.outages;
    let home = outages.iter().filter(|o| o.home).count();
    let provider = outages.len() - home;
    let mut pdf = Pdf { pages: vec![Vec::new()] };

    pdf.rect(0.0, 0.0, W, 96.0, LIGHT, 0.0);
    pdf.logo(42.0, 26.0, 44.0);
    pdf.text(100.0, 47.0, t.pick("Connection report", "Verbindungsbericht"), Style(21.0, INK, true));
    pdf.text(100.0, 66.0, &format!("{} {} {}", t.moment(first), t.pick("to", "bis"), t.moment(last)), Style(11.0, SOFT, false));
    pdf.right(553.0, 47.0, "Nervus", Style(12.0, TEAL, true));
    pdf.right(553.0, 63.0, "Made by Synapse Labs", Style(9.0, SOFT, false));
    pdf.text(42.0, 120.0, t.pick("Name / customer number:", "Name / Kundennummer:"), Style(9.0, SOFT, false));
    pdf.line((158.0, 122.0), (553.0, 122.0), GREY, 0.6);

    let loss = if all.sent > 0 { 100.0 * all.lost as f64 / all.sent as f64 } else { 0.0 };
    let reached = 100.0 * (all.rounds - all.failed) as f64 / all.rounds.max(1) as f64;
    let down: f64 = outages.iter().map(|o| o.seconds).sum();
    let cards = [
        (t.pick("Availability", "Erreichbarkeit"), format!("{} %", t.decimal(reached, 2)), t.pick("of tests answered", "der Tests beantwortet").to_string()),
        (t.pick("Outages", "Ausfälle"), outages.len().to_string(), format!("{} {}", t.pick("total", "gesamt"), span(down))),
        (t.pick("Packet loss", "Paketverlust"), t.percent(all.lost, all.sent), format!("{} {} {}", t.count(all.lost), t.pick("of", "von"), t.count(all.sent))),
        (
            t.pick("Response time", "Antwortzeit"),
            all.average().map_or("–".into(), |ms| format!("{} ms", t.decimal(ms, 0))),
            all.percentile(0.95).map_or(String::new(), |ms| format!("{} {ms} ms", t.pick("95% below", "95 % unter"))),
        ),
    ];
    for (i, (label, value, below)) in cards.iter().enumerate() {
        let x = 42.0 + i as f64 * 130.0;
        pdf.rect(x, 140.0, 121.0, 72.0, LIGHT, 9.0);
        pdf.text(x + 12.0, 158.0, label, Style(9.0, SOFT, false));
        pdf.text(x + 12.0, 181.0, value, Style(18.0, INK, true));
        pdf.text(x + 12.0, 199.0, below, Style(8.0, SOFT, false));
    }

    pdf.text(42.0, 240.0, t.pick("Assessment", "Einordnung"), Style(13.0, INK, true));
    let mut y = pdf.paragraph(42.0, 258.0, &assessment(t, all, outages.len(), provider, loss), 511.0, Style(10.0, TEXT, false), 14.0) + 12.0;

    pdf.text(42.0, y, t.pick("Response time by hour of day", "Antwortzeit nach Uhrzeit"), Style(13.0, INK, true));
    pdf.right(553.0, y, t.pick("average in ms, red: at least 1% failed tests", "Durchschnitt in ms, rot: mindestens 1 % Fehltests"), Style(8.0, SOFT, false));
    let peak = data.hours.iter().filter_map(Hour::average).fold(1.0, f64::max);
    let base = y + 96.0;
    for (i, hour) in data.hours.iter().enumerate() {
        let x = 42.0 + i as f64 * 21.4;
        pdf.rect(x, base, 17.0, 0.8, GREY, 0.0);
        if hour.average().is_none() && hour.failed > 0 {
            pdf.rect(x, base - 2.0, 17.0, 2.0, RED, 0.0);
        }
        if let Some(ms) = hour.average() {
            let height = (62.0 * ms / peak).max(2.0);
            pdf.rect(x, base - height, 17.0, height, if hour.failed * 100 >= hour.rounds { RED } else { 0x35B9A3 }, 0.0);
            let label = t.decimal(ms, 0);
            pdf.text(x + 8.5 - width(&label, 7.0, false) / 2.0, base - height - 3.0, &label, Style(7.0, SOFT, false));
        }
        pdf.text(x + 4.5, base + 11.0, &format!("{i:02}"), Style(7.0, SOFT, false));
    }
    y = base + 36.0;

    pdf.text(42.0, y, t.pick("Measured outages", "Gemessene Ausfälle"), Style(13.0, INK, true));
    y += 18.0;
    let head = |pdf: &mut Pdf, y: f64| {
        for (x, label) in [(42.0, t.pick("Start", "Beginn")), (190.0, t.pick("End", "Ende")), (338.0, t.pick("Duration", "Dauer")), (420.0, "Router")] {
            pdf.text(x, y, label, Style(8.0, SOFT, true));
        }
        pdf.line((42.0, y + 5.0), (553.0, y + 5.0), GREY, 0.6);
        y + 18.0
    };
    if outages.is_empty() {
        pdf.text(42.0, y, t.pick("None", "Keine"), Style(10.0, SOFT, false));
        y += 15.0;
    } else {
        y = head(&mut pdf, y);
    }
    for o in outages.iter().take(MOST_OUTAGES) {
        if y > 780.0 {
            pdf.pages.push(Vec::new());
            y = head(&mut pdf, 54.0);
        }
        let router = if o.home { (t.pick("no response", "antwortete nicht"), SOFT) } else { (t.pick("kept responding", "antwortete weiter"), TEAL) };
        for (x, text, c) in [(42.0, moment(t, &o.start), INK), (190.0, moment(t, &o.end), INK), (338.0, span(o.seconds), INK), (420.0, router.0.into(), router.1)] {
            pdf.text(x, y, &text, Style(9.0, c, false));
        }
        y += 15.0;
    }
    if outages.len() > MOST_OUTAGES {
        let more = format!("{} {}", t.count((outages.len() - MOST_OUTAGES) as u64), t.pick("more outages are not listed here", "weitere Ausfälle sind hier nicht aufgeführt"));
        pdf.text(42.0, y, &more, Style(9.0, SOFT, false));
        y += 15.0;
    }
    if !data.speeds.is_empty() {
        y = speeds(&mut pdf, t, &data.speeds, y + 16.0);
    }
    if y > 680.0 {
        pdf.pages.push(Vec::new());
        y = 40.0;
    }
    pdf.text(42.0, y + 16.0, t.pick("How this was measured", "So wurde gemessen"), Style(13.0, INK, true));
    pdf.paragraph(42.0, y + 34.0, &method(t, data), 511.0, Style(9.0, SOFT, false), 13.0);

    let count = pdf.pages.len();
    let footer = format!("{} {}  ·  Nervus {}  ·  synapselabs.studio", t.pick("Created on", "Erstellt am"), moment(t, &Local::now().format("%Y-%m-%d %H:%M:%S").to_string()), crate::view::VERSION);
    let mut pages = std::mem::take(&mut pdf.pages);
    for (i, page) in pages.drain(..).enumerate() {
        pdf.pages.push(page);
        pdf.text(42.0, 818.0, &footer, Style(8.0, SOFT, false));
        pdf.right(553.0, 818.0, &format!("{} / {count}", i + 1), Style(8.0, SOFT, false));
    }
    Some(pdf.bytes(t.pick("Connection report", "Verbindungsbericht")))
}

/// A table of the speed tests, returns where it ends.
fn speeds(pdf: &mut Pdf, t: Texts, list: &[Speed], mut y: f64) -> f64 {
    let rows = list.len().min(MOST_SPEEDS);
    if y + 60.0 + 15.0 * rows as f64 > 790.0 {
        pdf.pages.push(Vec::new());
        y = 54.0;
    }
    pdf.text(42.0, y, t.pick("Speed tests", "Speedtests"), Style(13.0, INK, true));
    pdf.right(553.0, y, t.pick("against speed.cloudflare.com, started by the user", "gegen speed.cloudflare.com, vom Nutzer gestartet"), Style(8.0, SOFT, false));
    y += 18.0;
    let columns = [42.0, 190.0, 290.0, 390.0, 490.0];
    let heads = [t.pick("Time", "Zeitpunkt"), "Download", "Upload", t.pick("Ping / on load", "Ping / unter Last"), t.pick("Via", "Über")];
    columns.iter().zip(heads).for_each(|(x, head)| pdf.text(*x, y, head, Style(8.0, SOFT, true)));
    pdf.line((42.0, y + 5.0), (553.0, y + 5.0), GREY, 0.6);
    y += 18.0;
    for speed in &list[..rows] {
        let ping = |ms: Option<u32>| ms.map_or("–".into(), |ms| ms.to_string());
        let cells = [moment(t, &speed.at), format!("{} Mbit/s", t.decimal(speed.down, 1)), format!("{} Mbit/s", t.decimal(speed.up, 1)), format!("{} / {} ms", ping(speed.idle), ping(speed.busy)), t.link(speed.link).into()];
        columns.iter().zip(cells).for_each(|(x, cell)| pdf.text(*x, y, &cell, Style(9.0, INK, false)));
        y += 15.0;
    }
    y
}

fn assessment(t: Texts, all: &Hour, outages: usize, provider: usize, loss: f64) -> String {
    let home = outages - provider;
    let mut text: String = if outages > 0 && all.router == 0 {
        t.pick(
            "The router never responds to pings. It is therefore not possible to say whether the outages were in the home network or at the provider.",
            "Der Router beantwortet grundsätzlich keine Pings. Deshalb lässt sich nicht sagen, ob die Ausfälle im Heimnetz oder beim Anbieter lagen.",
        )
        .into()
    } else if provider > 0 && t.german {
        format!("Bei {provider} von {outages} Ausfällen antwortete der Router im Heimnetz weiter, während beide Internetziele nicht erreichbar waren. Das spricht für eine Störung hinter dem Router, also beim Anschluss oder Anbieter.")
    } else if provider > 0 {
        format!("In {provider} of {outages} outages the home router kept responding while both internet targets were unreachable. This points to a fault beyond the router, at the line or the provider.")
    } else if outages > 0 {
        t.pick(
            "The router did not respond during any of the outages. This points to the home network rather than the provider.",
            "Bei allen Ausfällen antwortete auch der Router nicht. Das spricht eher für ein Problem im Heimnetz als beim Anbieter.",
        )
        .into()
    } else {
        t.pick("No outage was measured in this period.", "Im Zeitraum wurde kein Ausfall gemessen.").into()
    };
    if home > 0 && provider > 0 && all.router > 0 {
        let _ = if t.german { write!(text, " Bei {home} weiteren antwortete auch der Router nicht.") } else { write!(text, " In {home} more the router did not respond either.") };
    }
    if loss >= 1.0 {
        text += t.pick(
            " Packet loss is elevated. From about 1% upwards it becomes noticeable in games and calls.",
            " Der Paketverlust ist erhöht. Ab etwa 1 % machen sich Aussetzer in Spielen und Anrufen bemerkbar.",
        );
    }
    text
}

fn method(t: Texts, data: &Data) -> String {
    let all = &data.all;
    let links: Vec<String> = all.links().into_iter().map(|(kind, mbit)| format!("{} {mbit} Mbit/s", t.link(kind))).collect();
    let days = match data.days.len() {
        1 => t.pick("1 day", "1 Tag").into(),
        n => format!("{n} {}", t.pick("days", "Tagen")),
    };
    let (rounds, time, links) = (t.count(all.rounds), span(all.seconds), links.join(", "));
    if t.german {
        format!("{rounds} Tests in {time} Messzeit an {days}, etwa alle 2 Sekunden. Verbindung: {links}. Geprüft werden der Router und zwei unabhängige Internetziele (1.1.1.1 und 8.8.8.8) per Ping, bei fehlender Antwort zusätzlich per TCP-Verbindung. Als Ausfall zählt, wenn mindestens zwei Tests hintereinander bei allen Zielen scheitern. Zeiten, in denen der PC aus oder im Standby war, sind nicht enthalten. Der Bericht beruht auf Messungen an einem einzelnen PC und ersetzt keine offizielle Breitbandmessung.")
    } else {
        format!("{rounds} tests in {time} of measuring time on {days}, about every 2 seconds. Connection: {links}. The router and two independent internet targets (1.1.1.1 and 8.8.8.8) are tested by ping, and additionally by TCP connection if they do not respond. An outage is counted when at least two consecutive tests fail for all targets. Periods in which the PC was off or asleep are not included. The report is based on measurements from a single PC and does not replace an official broadband test.")
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn example() -> Data {
        let mut hours: Vec<Hour> = (0..24).map(|h| Hour { rounds: 1800, sent: 3600, seconds: 3600.0, router: 1800, latency: [(18 + h % 7, 1500), (60, 300)].into(), lan: [(1000, 1800)].into(), ..Hour::default() }).collect();
        hours[20].failed = 30;
        hours[20].lost = 60;
        let mut all = Hour::default();
        hours.iter().for_each(|h| all.add(h));
        let outage = |i: usize| Outage { start: format!("2026-12-16 20:{:02}:04", i % 60), end: format!("2026-12-16 20:{:02}:40", i % 60), seconds: 36.0, home: i.is_multiple_of(5) };
        Data { days: vec!["2026-12-15".into(), "2026-12-16".into()], all, hours, outages: (0..60).map(outage).collect(), speeds: vec![Speed { at: "2026-12-16 18:20:11".into(), link: nervus_core::LinkKind::Lan, down: 61.4, up: 48.2, idle: Some(21), busy: Some(64) }] }
    }

    #[test]
    fn the_file_is_complete() {
        for german in [false, true] {
            let file = pdf(&example(), Texts { german }).unwrap();
            let text: String = file.iter().map(|b| char::from(*b)).collect();
            assert!(text.starts_with("%PDF-1.5") && text.ends_with("%%EOF\n"));
            // Every entry of the table at the end points to its object.
            let table = text.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse::<usize>().unwrap();
            for (i, line) in text[table..].lines().skip(3).take_while(|l| l.ends_with("n ")).enumerate() {
                let place: usize = line[..10].parse().unwrap();
                let place = text.char_indices().nth(place).unwrap().0;
                assert!(text[place..].starts_with(&format!("{} 0 obj", i + 1)));
            }
            assert!(text.contains(if german { "Gemessene Ausf\u{e4}lle" } else { "Measured outages" }));
            assert!(text.contains(if german { "61,4 Mbit/s" } else { "61.4 Mbit/s" }));
            if let Some(folder) = std::env::var_os("NERVUS_PICTURES") {
                std::fs::write(std::path::Path::new(&folder).join(format!("report-{german}.pdf")), &file).unwrap();
            }
        }
        let empty = Data { days: Vec::new(), all: Hour::default(), hours: Vec::new(), outages: Vec::new(), speeds: Vec::new() };
        assert!(pdf(&empty, Texts { german: true }).is_none());
    }
}
