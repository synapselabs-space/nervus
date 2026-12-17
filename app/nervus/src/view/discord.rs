//! What others see in the Discord profile.

use super::*;
use crate::discord::{Card, PARTS, Part, card, connected, has_value};

/// Smallest size of the logo in the preview.
const LOGO: f32 = 72.0;
/// Moving values of the small choices: left edge, width and colour of every mark.
const MARK: u32 = 0xA_0000;

fn part_name(part: Part, s: &Snapshot) -> &'static str {
    let (english, german) = match part {
        Part::Game => ("Current game", "Aktuelles Spiel"),
        Part::Ping => ("Ping", "Ping"),
        Part::Loss => ("Packet loss", "Paketverlust"),
        Part::Status => ("Connection status", "Verbindungsstatus"),
        Part::Link => ("Link speed", "Anschluss"),
        Part::Spikes => ("Ping spikes in game", "Ping-Spitzen im Spiel"),
        Part::Awake => ("PC runtime", "PC-Laufzeit"),
        Part::Keys => ("Key presses", "Tastendrücke"),
        Part::TopKey => ("Most used key", "Häufigste Taste"),
        Part::Clicks => ("Mouse clicks", "Mausklicks"),
        Part::Travel => ("Mouse distance", "Mausstrecke"),
        Part::TopApp => ("Most used app", "Meistgenutzte App"),
        Part::Traffic => ("Transferred", "Übertragen"),
        Part::Outages => ("Outages", "Störungen"),
    };
    if s.texts.german { german } else { english }
}

/// Whether what the value needs is being recorded.
fn recorded(part: Part, o: &Options) -> bool {
    match part {
        Part::Game | Part::Spikes => o.games,
        Part::Keys | Part::TopKey => o.keys,
        Part::Clicks | Part::Travel => o.mouse,
        Part::TopApp => o.apps,
        _ => true,
    }
}

/// `1:02:03` or `02:03`.
fn running(since: i64) -> String {
    let n = (chrono::Local::now().timestamp() - since).max(0);
    let hours = if n >= 3600 { format!("{}:", n / 3600) } else { String::new() };
    format!("{hours}{:02}:{:02}", n / 60 % 60, n % 60)
}

impl View {
    pub(super) fn discord(&mut self, g: &Gfx, s: &Snapshot) -> f32 {
        let (cw, t) = (self.layout.content, s.texts);
        let two = cw >= 740.0;
        let w = if two { (cw * 0.42).clamp(330.0, 480.0) } else { cw };
        let right = if two { cw - w - GAP } else { cw };

        let shown = card(s);
        // Room for lines that wrap. While values take turns it stays the same, so nothing jumps.
        let lines: f32 = shown.lines.iter().map(|l| g.paragraph(0.0, 0.0, w - LOGO - 62.0, l, 13.0, None) + 2.0).sum();
        let block = if shown.turns { 118.0 } else { (42.0 + lines).max(LOGO) };
        let preview = 78.0 + block + if shown.turns { 26.0 } else { 0.0 } + if shown.button.is_some() { 40.0 } else { 0.0 };
        let (head, options) = (40.0 + GAP + 66.0 + GAP, 180.0);
        let left = head + preview + GAP + options;
        let note = self.note(g, s, 0.0, 0.0, right - 44.0, false);
        let list = 52.0 + 33.0 * PARTS.len() as f32 + note + 24.0;
        let height = if two { left.max(list).max(self.layout.body.min(620.0)) } else { left };
        // Spare height makes the logo larger first, then the rows below it looser.
        let spare = height - left;
        let larger = spare.min(44.0);

        let back = t.pick("Back to the settings", "Zurück zu den Einstellungen");
        let wide = g.text_width(back, 14.0, Font::Bold) + 44.0;
        self.button(g, 20, 0.0, 0.0, wide, back, false, Action::Page(Page::Settings));
        self.main_switch(g, s, 40.0 + GAP, w);
        self.preview(g, s, &shown, head, w, (preview + larger, block + larger));
        let y = head + preview + larger + GAP;
        self.card_options(g, s, y, w, height - y);

        let (x, y) = if two { (w + GAP, 0.0) } else { (0.0, height + GAP) };
        let list = if two { height } else { 52.0 + 38.0 * PARTS.len() as f32 + note + 24.0 };
        self.parts(g, s, (x, y, right, list), note);
        y + list
    }

    fn main_switch(&mut self, g: &Gfx, s: &Snapshot, y: f32, w: f32) {
        let t = s.texts;
        let (state, ink) = match (s.options.discord, connected()) {
            (false, _) => (t.pick("Turned off", "Ausgeschaltet"), FAINT),
            (true, true) => (t.pick("Connected", "Verbunden"), MINT),
            (true, false) => (t.pick("Discord is not open", "Discord ist nicht offen"), GOLD),
        };
        let key = SWITCH + Switch::Discord as u32;
        let lit = self.lit(key);
        g.card(0.0, y, w, 66.0, CARD, 18.0);
        g.text(22.0, y + 11.0, w - 100.0, t.pick("Show in profile", "Im Profil zeigen"), 16.0, Font::Bold, blend(blend(WHITE, DIM, 0.25), WHITE, lit), Align::Left);
        g.dot(26.0, y + 44.5, 4.0, ink);
        g.text(38.0, y + 35.0, w - 116.0, state, 13.0, Font::Text, DIM, Align::Left);
        self.switch(g, Switch::Discord, w - 64.0, y + 21.0, s.options.discord);
        self.hit(g, key, 0.0, y, w, 66.0, Action::Switch(Switch::Discord));
    }

    /// Drawn from the same card that is sent to Discord. `block` is the height of the logo and the text next to it.
    fn preview(&self, g: &Gfx, s: &Snapshot, card: &Card, y: f32, w: f32, (height, block): (f32, f32)) {
        let t = s.texts;
        g.card(0.0, y, w, height, CARD, 18.0);
        g.text(22.0, y + 14.0, w - 44.0, t.pick("Preview", "Vorschau"), 16.0, Font::Bold, WHITE, Align::Left);
        let top = y + 50.0;
        // The logo only grows while the text keeps enough room.
        let logo = block.min(w - 300.0).max(LOGO);
        let low = top + (block + logo) / 2.0;
        g.emblem(22.0 + logo / 2.0, low - logo / 2.0, logo, 1.0, (1.0, 1.0), 1.0, 1.0);
        let mood = match card.image {
            "good" => MINT,
            "warn" => GOLD,
            _ => DIM,
        };
        g.dot(17.0 + logo, low - 5.0, 12.0, CARD);
        g.dot(17.0 + logo, low - 5.0, 8.0, mood);

        let x = 22.0 + logo + 18.0;
        let room = w - x - 22.0;
        let lines: f32 = card.lines.iter().map(|l| g.paragraph(0.0, 0.0, room, l, 13.0, None) + 2.0).sum();
        let mut line = top + (block - 22.0 - lines - if card.since.is_some() { 20.0 } else { 0.0 }) / 2.0;
        g.text(x, line, room, "Nervus", 15.0, Font::Bold, WHITE, Align::Left);
        line += 22.0;
        for text in &card.lines {
            line += g.paragraph(x, line, room, text, 13.0, Some(DIM)) + 2.0;
        }
        if let Some(since) = card.since {
            g.icon(x + 6.0, line + 9.0, 0xE823, 12.0, MINT);
            g.text(x + 18.0, line, room - 18.0, &running(since), 13.0, Font::Text, MINT, Align::Left);
        }

        let mut line = top + block + 10.0;
        if card.turns {
            let hint = t.pick("The values take turns every 15 seconds.", "Die Werte wechseln sich alle 15 Sekunden ab.");
            g.text(22.0, line, w - 44.0, hint, 12.0, Font::Text, FAINT, Align::Left);
            line += 26.0;
        }
        if let Some(label) = card.button {
            g.fill(22.0, line + 4.0, w - 44.0, 36.0, PANEL, 10.0);
            g.text(22.0, line + 12.0, w - 44.0, label, 14.0, Font::Bold, WHITE, Align::Center);
        }
    }

    /// The period of the sums, the running time and the button.
    fn card_options(&mut self, g: &Gfx, s: &Snapshot, y: f32, w: f32, height: f32) {
        let t = s.texts;
        g.card(0.0, y, w, height, CARD, 18.0);
        g.text(22.0, y + 14.0, w - 44.0, t.pick("Show statistics for", "Statistiken zeigen für"), 16.0, Font::Bold, WHITE, Align::Left);
        let names = if t.german { ["Heute", "Woche", "Monat", "Insgesamt"] } else { ["Today", "Week", "Month", "All time"] };
        let wide = names.map(|n| g.text_width(n, 13.0, Font::Bold));
        let space = ((w - 54.0 - wide.iter().sum::<f32>()) / 4.0).min(60.0);
        self.choices(g, 22.0, y + 46.0, &names, &wide.map(|n| n + space), s.options.discord_card.period.min(3), CARD_PERIOD, (CARD_PERIOD_LEFT, CARD_PERIOD_WIDTH), Action::CardPeriod);
        let pitch = (height - 106.0) / 2.0;
        let rows = [(Switch::CardTimer, t.pick("Show elapsed time", "Laufzeit anzeigen")), (Switch::CardButton, t.pick("Button to our website", "Knopf zu unserer Webseite"))];
        for (i, (which, label)) in rows.into_iter().enumerate() {
            self.switch_row(g, s, which, 22.0, y + 96.0 + pitch * i as f32 + (pitch - 34.0) / 2.0, w - 44.0, label);
        }
    }

    /// All values, each hidden or in one of the two lines.
    fn parts(&mut self, g: &Gfx, s: &Snapshot, (x, y, w, height): (f32, f32, f32, f32), note: f32) {
        let t = s.texts;
        g.card(x, y, w, height, CARD, 18.0);
        g.text(x + 22.0, y + 14.0, w - 44.0, t.pick("What is shown?", "Was wird angezeigt?"), 16.0, Font::Bold, WHITE, Align::Left);
        let names = match (w >= 440.0, t.german) {
            (true, true) => ["Aus", "Zeile 1", "Zeile 2"],
            (true, false) => ["Off", "Line 1", "Line 2"],
            (false, true) => ["Aus", "1", "2"],
            (false, false) => ["Off", "1", "2"],
        };
        let widths = names.map(|n| g.text_width(n, 12.0, Font::Bold) + 24.0);
        let pill = widths.iter().sum::<f32>() + 6.0;
        let pitch = (height - 76.0 - note) / PARTS.len() as f32;
        for (i, part) in PARTS.into_iter().enumerate() {
            let y = y + 52.0 + pitch * i as f32 + (pitch - 28.0) / 2.0;
            let line = s.options.discord_card.lines[i].min(2);
            let missing = !recorded(part, &s.options);
            let name = part_name(part, s);
            let room = w - 44.0 - pill - 12.0 - if missing { 22.0 } else { 0.0 };
            g.text(x + 22.0, y + 4.0, room, name, 14.0, Font::Text, if line > 0 && has_value(s, part) { WHITE } else { DIM }, Align::Left);
            if missing {
                let end = g.text_width(name, 14.0, Font::Text).min(room);
                g.icon(x + 22.0 + end + 14.0, y + 14.0, 0xE7BA, 12.0, if line > 0 { GOLD } else { FAINT });
            }
            self.line_choice(g, i, x + w - 22.0 - pill, y, names, widths, usize::from(line));
        }
        self.note(g, s, x + 22.0, y + height - note - 18.0, w - 44.0, true);
    }

    /// Like `choices`, but small and quiet while the value is hidden.
    #[allow(clippy::too_many_arguments)]
    fn line_choice(&mut self, g: &Gfx, part: usize, x: f32, y: f32, names: [&str; 3], widths: [f32; 3], chosen: usize) {
        let (key, mark) = (CARD_LINE + 3 * part as u32, MARK + 3 * part as u32);
        let left = |i: usize| 3.0 + widths[..i].iter().sum::<f32>();
        g.card(x, y, left(3) + 3.0, 28.0, SIDE, 14.0);
        for (i, w) in widths.into_iter().enumerate() {
            let lit = self.lit(key + i as u32);
            g.fill_faded(x + left(i), y + 3.0, w, 22.0, PANEL, 11.0, lit);
        }
        let at = self.motion.to(mark, left(chosen), SOFT);
        let wide = self.motion.to(mark + 1, widths[chosen], SOFT);
        let used = self.motion.to(mark + 2, f32::from(u8::from(chosen > 0)), SOFT);
        g.fill(x + at, y + 3.0, wide, 22.0, blend(LINE, MINT, used), 11.0);
        for (i, name) in names.into_iter().enumerate() {
            let key = key + i as u32;
            let (on, lit) = (self.chosen(key, i == chosen), self.lit(key));
            let ink = blend(blend(FAINT, WHITE, lit), if i == 0 { WHITE } else { BG }, on);
            g.text(x + left(i), y + 6.0, widths[i], name, 12.0, Font::Bold, ink, Align::Center);
            self.hit(g, key, x + left(i), y, widths[i], 28.0, Action::CardLine(part, i as u8));
        }
    }

    /// What the sign means and what is never sent. Returns the height.
    fn note(&self, g: &Gfx, s: &Snapshot, x: f32, y: f32, w: f32, draw: bool) -> f32 {
        let t = s.texts;
        let ink = draw.then_some(FAINT);
        let mut height = 0.0;
        if PARTS.iter().any(|p| !recorded(*p, &s.options)) {
            if draw {
                g.icon(x + 6.0, y + 9.0, 0xE7BA, 12.0, GOLD);
            }
            let sign = t.pick("Tracking for this is off in the settings.", "Die Erfassung dafür ist in den Einstellungen aus.");
            height = g.paragraph(x + 20.0, y, w - 20.0, sign, 13.0, ink) + 4.0;
        }
        let never = t.pick("IP address, provider and device names are never sent.", "IP-Adresse, Anbieter und Gerätenamen werden nie gesendet.");
        height + g.paragraph(x, y + height, w, never, 13.0, ink)
    }
}
