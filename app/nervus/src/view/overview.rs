//! The first page: live ping, the most important numbers, what happened last.

use super::*;
use crate::system::key_name;

/// Height of a row in the two cards.
const ROW: f32 = 30.4;
/// Moving bars of the two cards, after those of the ranking pages.
const KEY_BARS: u32 = PAGE_VALUES + 0x2000;
const APP_BARS: u32 = PAGE_VALUES + 0x2100;

/// The card a list is drawn into.
#[derive(Clone, Copy)]
struct Place {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Place {
    /// How many rows fit.
    fn room(self) -> usize {
        ((self.h - 66.0) / ROW).max(1.0) as usize
    }

    fn row(self, i: usize) -> f32 {
        self.y + 55.0 + ROW * i as f32
    }
}

/// One line with a bar: name, amount as text and the length of the bar from 0 to 1.
struct Line {
    name: String,
    amount: String,
    share: f64,
}

impl View {
    pub(super) fn overview(&mut self, g: &Gfx, s: &Snapshot) -> f32 {
        let (cw, t) = (self.layout.content, s.texts);
        let (two, four) = (cw >= 680.0, cw >= 700.0);
        let facts = if four { 72.0 } else { 154.0 };
        let pairs = if two { 1.0 } else { 2.0 };
        // Spare height goes to the live ping first, then to the cards.
        let extra = self.layout.body - (178.0 + GAP + facts + GAP + 218.0 * pairs + GAP * (pairs - 1.0) + GAP + 48.0);
        let hero = if (-28.0..0.0).contains(&extra) { 178.0 + extra } else { 178.0 + (extra.max(0.0) * 0.35).min(110.0) };
        let card = 218.0 + ((extra.max(0.0) - (hero - 178.0).max(0.0)) / pairs).clamp(0.0, 172.0);

        g.glow_card(0.0, 0.0, cw, hero, 22.0);
        self.prepare_hero(g, cw, hero);

        let sum = &s.totals[self.period];
        let last = if s.options.keys {
            (0xE765, t.pick("Key presses", "Tastendrücke"), t.count(s.activity[self.period].presses()), Page::Keyboard)
        } else {
            (0xE8AB, t.pick("Transferred", "Übertragen"), t.bytes(sum.down + sum.up), Page::Network)
        };
        let cells = [
            (0xE9D9, t.pick("Packet loss", "Paketverlust"), t.percent(sum.lost, sum.sent), Page::Network),
            (0xE7BA, t.pick("Outages", "Störungen"), t.count(sum.outages), Page::History),
            (0xE823, t.pick("PC uptime", "PC-Wachzeit"), t.duration(sum.awake), Page::Network),
            last,
        ];
        let columns = if four { 4 } else { 2 };
        let w = cw / columns as f32;
        for (i, (icon, label, value, page)) in cells.into_iter().enumerate() {
            let key = FACT + i as u32;
            let lit = self.lit(key);
            let (x, y) = ((i % columns) as f32 * w, hero + GAP + (i / columns) as f32 * 82.0);
            if i % columns > 0 {
                g.fill(x, y + 2.0, 1.0, 68.0, LINE, 0.0);
            }
            g.icon(x + 23.0, y + 16.0, icon, 15.0, blend(DIM, MINT, lit));
            g.text(x + 41.0, y + 6.0, w - 50.0, label, 14.0, Font::Bold, DIM, Align::Left);
            g.text(x + 13.0, y + 31.0, w - 24.0, &value, 25.0, Font::Bold, blend(WHITE, MINT, lit), Align::Left);
            self.hit(g, key, x + 4.0, y, w - 8.0, 72.0, Action::Page(page));
        }

        let top = hero + GAP + facts + GAP;
        let w = if two { (cw - GAP) / 2.0 } else { cw };
        let left = Place { x: 0.0, y: top, w, h: card };
        let right = if two { Place { x: w + GAP, ..left } } else { Place { y: top + card + GAP, ..left } };
        if s.options.keys {
            self.top_keys(g, s, left);
        } else {
            self.recent_events(g, s, left);
        }
        if s.options.apps {
            self.top_apps(g, s, right);
        } else if !s.sessions.is_empty() {
            self.recent_games(g, s, right);
        } else {
            self.connection(g, s, right);
        }

        let y = top + card * pairs + GAP * pairs;
        let lit = self.lit(STRIP);
        g.card(0.0, y, cw, 48.0, blend(CARD, PANEL, lit), 24.0);
        g.dot(25.0, y + 24.0, 4.0, tone(s));
        g.text(40.0, y + 14.5, 260.0, t.status(s), 14.0, Font::Bold, WHITE, Align::Left);
        if cw >= 660.0 {
            let loss = format!("{} % {}", t.decimal(s.loss, 1), t.pick("loss", "Verlust"));
            let parts = [t.link(s.link.kind).to_string(), format!("{} {}", method(s), t.ms(s.latency)), loss, t.outages(sum.outages)];
            g.text(290.0, y + 14.5, cw - 342.0, &parts.join("   /   "), 14.0, Font::Text, DIM, Align::Right);
        }
        g.icon(cw - 28.0 + 3.0 * lit, y + 24.0, 0xE72A, 14.0, MINT);
        self.hit(g, STRIP, 0.0, y, cw, 48.0, Action::Page(Page::Network));
        y + 48.0
    }

    fn top_keys(&mut self, g: &Gfx, s: &Snapshot, p: Place) {
        let t = s.texts;
        self.linked_card(g, p.x, p.y, p.w, p.h, t.pick("Top keys", "Häufigste Tasten"), 0, Page::Keyboard);
        let keys = s.activity[self.period].top_keys();
        let most = keys.first().map_or(1, |k| k.1) as f64;
        let lines = keys.iter().take(p.room()).map(|(code, n)| Line { name: key_name(*code, t), amount: t.count(*n), share: *n as f64 / most });
        self.lines(g, s, p, lines, KEY_BARS, LILAC);
    }

    fn top_apps(&mut self, g: &Gfx, s: &Snapshot, p: Place) {
        let t = s.texts;
        self.linked_card(g, p.x, p.y, p.w, p.h, t.pick("Apps & games", "Apps & Spiele"), 1, Page::Apps);
        let apps = s.activity[self.period].top_apps();
        let most = apps.first().map_or(1.0, |a| a.1.max(0.001));
        let lines = apps.iter().take(p.room()).map(|(app, seconds)| Line { name: app.to_string(), amount: t.duration(*seconds), share: seconds / most });
        self.lines(g, s, p, lines, APP_BARS, BLUE);
    }

    /// Rows with a bar. Keys look like the caps of a keyboard.
    fn lines(&mut self, g: &Gfx, s: &Snapshot, p: Place, lines: impl Iterator<Item = Line>, bars: u32, ink: u32) {
        let caps = bars == KEY_BARS;
        let (bar, amount) = (p.w * 0.42, if caps { 76.0 } else { 96.0 });
        let mut empty = true;
        for (i, line) in lines.enumerate() {
            empty = false;
            let y = p.row(i);
            let space = bar - 32.0;
            if caps {
                let wide = (g.text_width(&line.name, 12.0, Font::Bold) + 16.0).clamp(26.0, space);
                g.card(p.x + 20.0, y - 1.0, wide, 23.0, PANEL, 6.0);
                g.text(p.x + 24.0, y + 2.0, wide - 8.0, &line.name, 12.0, Font::Bold, WHITE, Align::Center);
            } else {
                g.text(p.x + 20.0, y, space, &line.name, 14.0, Font::Text, WHITE, Align::Left);
            }
            self.share_bar(g, bars + i as u32, p.x + bar, y + 7.5, p.w - bar - amount - 20.0, line.share, ink);
            g.text(p.x + p.w - amount - 20.0, y, amount, &line.amount, 14.0, Font::Bold, WHITE, Align::Right);
        }
        if empty {
            g.text(p.x + 20.0, p.y + 58.0, p.w - 40.0, s.texts.pick("No data in this period yet.", "Noch keine Daten in diesem Zeitraum."), 14.0, Font::Text, DIM, Align::Left);
        }
    }

    fn recent_events(&mut self, g: &Gfx, s: &Snapshot, p: Place) {
        let t = s.texts;
        self.linked_card(g, p.x, p.y, p.w, p.h, t.pick("Recent events", "Letzte Ereignisse"), 0, Page::History);
        let events: Vec<&Entry> = self.events(s).take(p.room()).collect();
        if events.is_empty() {
            g.text(p.x + 20.0, p.y + 58.0, p.w - 40.0, t.pick("No events yet.", "Noch keine Ereignisse."), 14.0, Font::Text, DIM, Align::Left);
        }
        for (i, e) in events.iter().enumerate() {
            g.text(p.x + 20.0, p.row(i), p.w - 100.0, &t.event(&e.event), 14.0, Font::Text, WHITE, Align::Left);
            g.text(p.x + p.w - 80.0, p.row(i), 60.0, e.at.get(11..16).unwrap_or(""), 14.0, Font::Text, DIM, Align::Right);
        }
    }

    /// Game, what the connection suffered from and the average ping.
    fn recent_games(&mut self, g: &Gfx, s: &Snapshot, p: Place) {
        let t = s.texts;
        self.linked_card(g, p.x, p.y, p.w, p.h, t.pick("Recent game sessions", "Letzte Spielrunden"), 1, Page::Reports);
        for (i, game) in s.sessions.iter().take(p.room()).enumerate() {
            let (y, cause, right) = (p.row(i), t.cause(game.cause()), p.x + p.w - 20.0);
            let wide = g.text_width(cause, 13.0, Font::Text) + 4.0;
            let ping = game.average().map_or("–".into(), |ms| format!("{ms} ms"));
            g.text(p.x + 20.0, y, p.w - 112.0 - wide, &game.game, 14.0, Font::Text, WHITE, Align::Left);
            g.text(right - 62.0 - wide, y + 0.5, wide, cause, 13.0, Font::Text, DIM, Align::Right);
            g.text(right - 60.0, y, 60.0, &ping, 14.0, Font::Bold, WHITE, Align::Right);
        }
    }

    fn connection(&mut self, g: &Gfx, s: &Snapshot, p: Place) {
        let t = s.texts;
        self.linked_card(g, p.x, p.y, p.w, p.h, t.pick("Connection", "Verbindung"), 1, Page::Network);
        let mut rows = vec![(t.pick("Connected via", "Verbunden über"), t.link(s.link.kind).to_string())];
        if s.link.kind != LinkKind::Offline {
            rows.push((t.way(s.link.kind), t.rate(s.link.mbit)));
        }
        if let Some(signal) = s.wifi_signal {
            rows.push((t.pick("Wi-Fi signal", "WLAN-Signal"), format!("{signal} %")));
        }
        rows.push(("Jitter", format!("{} ms", t.decimal(s.jitter, 1))));
        rows.push((t.pick("Traffic now", "Datenverkehr gerade"), format!("↓ {}   ↑ {} Mbit/s", t.decimal(s.down_mbit, 2), t.decimal(s.up_mbit, 2))));
        for (i, (label, value)) in rows.iter().enumerate() {
            g.text(p.x + 20.0, p.row(i), p.w * 0.5, label, 14.0, Font::Text, DIM, Align::Left);
            g.text(p.x + p.w * 0.4, p.row(i), p.w * 0.6 - 20.0, value, 14.0, Font::Bold, WHITE, Align::Right);
        }
    }

    fn prepare_hero(&mut self, g: &Gfx, w: f32, h: f32) {
        let l = self.layout;
        let whole = g.pixels_of(0.0, 0.0, w, h);
        let px = g.scale;
        let visible = Area { top: (l.head * px).round() as i32, bottom: ((l.head + l.body) * px).round() as i32, ..g.whole() };
        // One pixel less all around, so the border stays.
        let line = px.round().max(1.0) as i32;
        let bounds = Area { left: whole.left + line, top: whole.top + line, right: whole.right - line, bottom: whole.bottom - line };
        let start = w * if w >= 560.0 { 0.367 } else { 0.46 };
        let left = whole.left as f32 + start * px;
        let span = (w - start + 20.0) * px;
        let waves = Waves {
            lines: 40,
            opacity: (0.09, 0.7),
            width: 0.95 * px,
            left,
            span,
            middle: (whole.top + whole.bottom) as f32 / 2.0,
            grow: h / 178.0 * px,
            fade: (left, left + span * 0.33),
            corner: 21.0 * px,
            bounds,
        };
        let area = Area { left: left as i32, ..bounds }.cut(visible).cut(g.whole());
        self.hero = Some(Hero { height: h, origin: g.origin, waves, area, back: Vec::new(), side: Area { left: bounds.left, right: area.left, ..area }, side_back: Vec::new(), covered: true });
    }

    /// Returns whether the text reaches into the waves.
    pub(super) fn hero_text(&mut self, g: &Gfx, s: &Snapshot, h: f32) -> bool {
        let t = s.texts;
        let cw = self.layout.content;
        let middle = h / 2.0;
        let good = self.motion.to(TONE, f32::from(u8::from(tone(s) == MINT)), 12.0);
        let ink = blend(GOLD, MINT, good);
        g.dot(25.0, middle - 47.0, 4.0, ink);
        g.text(37.0, middle - 55.0, 200.0, if s.method == Method::Tcp { t.pick("LIVE LATENCY", "LIVE-LATENZ") } else { t.pick("LIVE PING", "LIVE-PING") }, 12.0, Font::Mono, ink, Align::Left);
        // The number counts to its new value.
        let value = match s.latency.filter(|_| !s.paused) {
            Some(ms) => format!("{} ms", self.motion.to(PING, ms as f32, 12.0).round()),
            None => {
                self.motion.forget(PING);
                "–".into()
            }
        };
        g.text(19.0, middle - 36.0, cw - 30.0, &value, 51.0, Font::Bold, WHITE, Align::Left);
        let line = format!("{}   ·   Router {}", t.status(s), t.ms(s.router));
        g.text(20.0, middle + 39.0, cw - 40.0, &line, 14.0, Font::Text, DIM, Align::Left);
        let wide = g.text_width(&line, 14.0, Font::Text).max(g.text_width(&value, 51.0, Font::Bold)) + 20.0;
        wide > cw * if cw >= 560.0 { 0.367 } else { 0.46 }
    }
}
