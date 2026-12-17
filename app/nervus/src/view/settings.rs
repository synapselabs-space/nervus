//! Limits, switches, language and notifications.

use super::*;

/// Where the rows of the second card start and the space below them.
const TOP: f32 = 44.0;
const FRAME: f32 = TOP + 8.0;
/// The switches, and the language that needs a little more than one row.
const ROWS: f32 = 8.0;
const LAST: f32 = 1.3;

impl View {
    pub(super) fn settings(&mut self, g: &Gfx, s: &Snapshot) -> f32 {
        let (cw, t) = (self.layout.content, s.texts);
        let two = cw >= 720.0;
        let side = if two { (cw * 0.38).clamp(318.0, 470.0) } else { cw };
        let w = if two { cw - side - GAP } else { cw };

        let about = if self.tested {
            t.pick("Nothing appeared? Look in the notification centre next to the clock or in the Windows options.", "Nichts erschienen? Schau in der Mitteilungszentrale neben der Uhr oder in den Windows-Optionen nach.")
        } else {
            t.pick("Warnings and game reports appear as Windows notifications. Try it out here.", "Warnungen und Spiele-Berichte kommen als Windows-Meldung. Hier kannst du es ausprobieren.")
        };
        let notices = 46.0 + g.paragraph(0.0, 0.0, side - 44.0, about, 14.0, None) + 14.0 + 40.0 + 20.0;
        let error = t.pick("This could not be saved. Please try again.", "Das konnte nicht gespeichert werden. Bitte versuch es noch einmal.");
        let failed = if self.failed { GAP + g.paragraph(0.0, 0.0, side - 8.0, error, 14.0, None) } else { 0.0 };
        let switches = FRAME + (ROWS + LAST) * 34.0;

        // Next to each other both columns end at the same height.
        let limits = self.limits_height(g, s, w);
        let height = if two { limits.max(switches + GAP + notices + failed).max(self.layout.body.min(640.0)) } else { limits };
        self.limits_card(g, s, w, height);
        let (x, y) = if two { (w + GAP, 0.0) } else { (0.0, height + GAP) };
        let switches = if two { height - GAP - notices - failed } else { switches };
        self.switches_card(g, s, x, y, side, switches);

        let y = y + switches + GAP;
        g.card(x, y, side, notices, CARD, 18.0);
        g.text(x + 22.0, y + 16.0, side - 44.0, t.pick("Notifications", "Benachrichtigungen"), 18.0, Font::Bold, WHITE, Align::Left);
        g.paragraph(x + 22.0, y + 46.0, side - 44.0, about, 14.0, Some(DIM));
        let (test, options) = (t.pick("Send a test", "Testmeldung"), t.pick("Windows options", "Windows-Optionen"));
        let wide = [test, options].map(|n| g.text_width(n, 14.0, Font::Bold));
        // Both get the same space around their text.
        let space = ((side - 54.0 - wide[0] - wide[1]) / 2.0).min(56.0);
        let line = y + notices - 60.0;
        self.button(g, 11, x + 22.0, line, wide[0] + space, test, false, Action::TestNotice);
        self.button(g, 12, x + 32.0 + wide[0] + space, line, wide[1] + space, options, false, Action::NoticeSettings);
        if self.failed {
            g.paragraph(x + 4.0, y + notices + GAP, side - 8.0, error, 14.0, Some(RED));
        }
        y + notices + failed
    }

    fn limits_hint(s: &Snapshot) -> &'static str {
        if s.texts.german {
            "Nervus meldet sich über Windows, wenn ein Wert länger über der Grenze liegt. 0 schaltet die Grenze aus."
        } else {
            "Nervus sends a Windows notification when a value stays beyond its limit. 0 switches the limit off."
        }
    }

    /// Where the first limit starts.
    fn limits_top(g: &Gfx, s: &Snapshot, w: f32) -> f32 {
        66.0 + g.paragraph(0.0, 0.0, w - 44.0, Self::limits_hint(s), 14.0, None)
    }

    fn limits_height(&self, g: &Gfx, s: &Snapshot, w: f32) -> f32 {
        Self::limits_top(g, s, w) + 5.0 * 78.0 + 8.0
    }

    fn limits_card(&mut self, g: &Gfx, s: &Snapshot, w: f32, height: f32) {
        let t = s.texts;
        let top = Self::limits_top(g, s, w);
        g.card(0.0, 0.0, w, height, CARD, 18.0);
        g.text(22.0, 16.0, w - 44.0, t.pick("Warnings", "Warnungen"), 18.0, Font::Bold, WHITE, Align::Left);
        g.paragraph(22.0, 46.0, w - 44.0, Self::limits_hint(s), 14.0, Some(DIM));
        let names = [
            (t.pick("External latency from", "Externe Latenz ab"), "ms", MINT),
            (t.pick("Packet loss from", "Paketverlust ab"), "%", LILAC),
            (t.pick("LAN slower than", "LAN langsamer als"), "Mbit/s", BLUE),
            (t.pick("Wi-Fi signal below", "WLAN-Signal unter"), "%", BLUE),
            (t.pick("Wait before warning", "Wartezeit vor der Meldung"), "s", GOLD),
        ];
        let pitch = (height - top - 8.0) / names.len() as f32;
        for (i, (label, unit, ink)) in names.into_iter().enumerate() {
            let y = top + pitch * i as f32;
            g.text(22.0, y + 5.0, w - 190.0, label, 15.0, Font::Bold, WHITE, Align::Left);
            self.value_box(g, s, i, w - 161.0, y, unit, ink);
            self.slider(g, s, i, 31.0, y + 50.0, w - 62.0, ink);
        }
    }

    fn switches_card(&mut self, g: &Gfx, s: &Snapshot, x: f32, y: f32, w: f32, height: f32) {
        let t = s.texts;
        g.card(x, y, w, height, CARD, 18.0);
        g.text(x + 22.0, y + 16.0, w - 44.0, t.pick("Tracking & system", "Erfassung & System"), 18.0, Font::Bold, WHITE, Align::Left);
        let rows = [
            (Switch::Games, t.pick("Game reports", "Spiele-Berichte")),
            (Switch::Apps, t.pick("App times", "App-Zeiten")),
            (Switch::Keys, t.pick("Count key presses", "Tastendrücke zählen")),
            (Switch::Mouse, t.pick("Count mouse", "Maus zählen")),
            (Switch::Alerts, t.pick("Notifications", "Benachrichtigungen")),
            (Switch::Discord, t.pick("Discord status", "Discord-Status")),
            (Switch::Autostart, t.pick("Start with Windows", "Mit Windows starten")),
            (Switch::Updates, t.pick("Updates", "Updates")),
        ];
        let (left, inner) = (x + 22.0, w - 44.0);
        let pitch = (height - FRAME) / (ROWS + LAST);
        for (i, (which, label)) in rows.into_iter().enumerate() {
            let y = y + TOP + pitch * i as f32 + (pitch - 34.0) / 2.0;
            self.switch_row(g, s, which, left, y, inner, label);
            if which == Switch::Discord {
                self.row_button(g, 10, left + inner - 54.0, y + 3.0, t.pick("Customize", "Anpassen"), Action::Page(Page::Discord));
            }
            if which == Switch::Updates {
                let (label, action) = match s.update {
                    Update::Unknown => (t.pick("Check now", "Jetzt suchen"), Action::Update),
                    Update::Checking => (t.pick("Checking …", "Sucht …"), Action::Look),
                    Update::Newest => (t.pick("Up to date", "Aktuell"), Action::Update),
                    Update::Failed => (t.pick("Not reachable", "Nicht erreichbar"), Action::Update),
                    Update::Ready(_) => (t.pick("Restart", "Neu starten"), Action::Restart),
                };
                self.row_button(g, 13, left + inner - 54.0, y + 3.0, label, action);
            }
        }
        let y = y + TOP + pitch * ROWS + (pitch * LAST - 43.0) / 2.0;
        let names = ["English", "Deutsch"];
        let widths = names.map(|n| g.text_width(n, 13.0, Font::Bold) + 32.0);
        let pill = widths.iter().sum::<f32>() + 10.0;
        g.text(left, y + 11.0, inner - pill - 12.0, t.pick("Language", "Sprache"), 15.0, Font::Text, blend(WHITE, DIM, 0.25), Align::Left);
        self.choices(g, left + inner - pill, y, &names, &widths, usize::from(t.german), LANGUAGE, (LANGUAGE_LEFT, LANGUAGE_WIDTH), |i| Action::Language(i == 1));
    }

    /// A small button inside a row, it ends at `right`. Its place comes after the one of the row, so it wins.
    fn row_button(&mut self, g: &Gfx, index: u32, right: f32, y: f32, label: &str, action: Action) {
        let key = BUTTON + index;
        let lit = self.lit(key);
        let w = g.text_width(label, 13.0, Font::Bold) + 24.0;
        g.fill(right - w, y, w, 28.0, blend(SIDE, PANEL, lit), 14.0);
        g.outline(right - w, y, w, 28.0, blend(LINE, MINT, lit * 0.35), 1.0, 14.0, 1.0);
        g.text(right - w, y + 5.0, w, label, 13.0, Font::Bold, blend(DIM, WHITE, lit), Align::Center);
        self.hit(g, key, right - w, y, w, 28.0, action);
    }
}
