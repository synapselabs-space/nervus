//! The page of the very first start.

use super::*;

const LOGO: f32 = 56.0;

impl View {
    pub(super) fn setup(&mut self, g: &Gfx, s: &Snapshot) -> f32 {
        let (cw, t) = (self.layout.content, s.texts);
        let small = cw < 600.0;
        let pad = if small { 18.0 } else { 30.0 };
        let w = cw - 2.0 * pad;
        let rows = [
            (Switch::Games, t.pick("Game reports", "Spiele-Berichte"), t.pick("Shows ping, spikes and the likely cause after you play.", "Zeigt nach dem Spielen Ping, Spitzen und die vermutliche Ursache.")),
            (Switch::Apps, t.pick("App times", "App-Zeiten"), t.pick("Counts how long each program is in the foreground.", "Zählt, wie lange welches Programm im Vordergrund ist.")),
            (
                Switch::Keys,
                t.pick("Count key presses", "Tastendrücke zählen"),
                t.pick("Counts how often each key is pressed. Order and text are never recorded.", "Zählt, wie oft jede Taste gedrückt wird. Reihenfolge und Text werden nie erfasst."),
            ),
            (
                Switch::Mouse,
                t.pick("Count mouse", "Maus zählen"),
                t.pick("Counts clicks and estimates the distance. Positions are never stored.", "Zählt Klicks und schätzt die Strecke. Positionen werden nie gespeichert."),
            ),
            (Switch::Autostart, t.pick("Start with Windows", "Mit Windows starten"), t.pick("Starts in the background next to the clock.", "Startet im Hintergrund neben der Uhr.")),
        ];
        let intro = t.pick("Nervus checks every two seconds whether your connection is healthy.", "Nervus prüft alle zwei Sekunden, ob deine Verbindung sauber läuft.");
        let local = t.pick("All data stays on this PC. You decide what else is recorded:", "Alle Daten bleiben auf diesem PC. Was zusätzlich erfasst wird, entscheidest du:");
        let speed = (s.link.kind == LinkKind::Lan && s.link.mbit > 0).then(|| {
            let rate = t.rate(s.link.mbit);
            if t.german { format!("LAN mit {rate} erkannt. Wird es langsamer, bekommst du eine Warnung.") } else { format!("LAN at {rate} detected. You get a warning if it becomes slower.") }
        });
        let (last, ink) = if self.failed {
            (t.pick("This could not be saved. Please try again.", "Das konnte nicht gespeichert werden. Bitte versuch es noch einmal."), RED)
        } else {
            (t.pick("New versions come by themselves from GitHub. You can change everything later in the settings.", "Neue Versionen kommen von selbst über GitHub. Alles lässt sich später in den Einstellungen ändern."), DIM)
        };

        let tall = |text: &str, size: f32, w: f32| g.paragraph(0.0, 0.0, w, text, size, None);
        let texts = w - 62.0;
        let head = if small { 150.0 } else { 98.0 };
        let intros = tall(intro, 15.0, w) + 4.0 + tall(local, 14.0, w) + 12.0;
        let list: f32 = rows.iter().map(|r| 40.0 + tall(r.2, 13.0, texts)).sum();
        let ends = speed.as_ref().map_or(0.0, |text| tall(text, 14.0, w) + 4.0) + tall(last, 13.0, w);
        let height = head + intros + list + 13.0 + ends + 16.0 + 40.0 + 24.0;
        let top = ((self.layout.body - height) / 2.0).max(GAP);
        g.card(0.0, top, cw, height, CARD, 22.0);

        // The opening animation moves the logo to this place.
        self.logo = (g.origin.0 + pad, g.origin.1 + top + 24.0, LOGO);
        if !self.logo_flies {
            g.emblem(pad + LOGO / 2.0, top + 24.0 + LOGO / 2.0, LOGO, 1.0, (1.0, 1.0), 1.0, 1.0);
        }
        let names = ["English", "Deutsch"];
        let widths = names.map(|n| g.text_width(n, 13.0, Font::Bold) + 32.0);
        let pill = widths.iter().sum::<f32>() + 10.0;
        let x = pad + LOGO + 16.0;
        let room = cw - x - pad - if small { 0.0 } else { pill + 12.0 };
        let size = if small { 24.0 } else { 28.0 };
        g.text(x, top + 23.0 + (28.0 - size) / 2.0, room, t.pick("Welcome to Nervus", "Willkommen bei Nervus"), size, Font::Bold, WHITE, Align::Left);
        g.text(x + 1.0, top + 61.0, room, "Made by Synapse Labs", 13.0, Font::Bold, FAINT, Align::Left);
        let (x, y) = if small { (pad, top + 94.0) } else { (cw - pad - pill, top + 30.0) };
        self.choices(g, x, y, &names, &widths, usize::from(t.german), LANGUAGE, (LANGUAGE_LEFT, LANGUAGE_WIDTH), |i| Action::Language(i == 1));

        let mut y = top + head;
        y += g.paragraph(pad, y, w, intro, 15.0, Some(WHITE)) + 4.0;
        y += g.paragraph(pad, y, w, local, 14.0, Some(DIM)) + 12.0;
        for (which, label, about) in rows {
            let key = SWITCH + which as u32;
            let lit = self.lit(key);
            g.fill(pad, y, w, 1.0, LINE, 0.0);
            g.text(pad, y + 8.0, texts, label, 15.0, Font::Bold, blend(blend(WHITE, DIM, 0.25), WHITE, lit), Align::Left);
            let row = 40.0 + g.paragraph(pad, y + 30.0, texts, about, 13.0, Some(DIM));
            self.switch(g, which, pad + w - 42.0, y + row / 2.0 - 12.0, which.is_on(s));
            self.hit(g, key, pad, y + 1.0, w, row - 1.0, Action::Switch(which));
            y += row;
        }
        g.fill(pad, y, w, 1.0, LINE, 0.0);
        y += 13.0;
        if let Some(text) = speed {
            y += g.paragraph(pad, y, w, &text, 14.0, Some(MINT)) + 4.0;
        }
        y += g.paragraph(pad, y, w, last, 13.0, Some(ink)) + 16.0;
        let wide = if small { w } else { 200.0 };
        self.button(g, 30, (cw - wide) / 2.0, y, wide, t.pick("Get started", "Loslegen"), true, Action::Begin);
        top + height + GAP
    }
}
