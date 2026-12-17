# Nervus: Regeln und Aufbau für KI-Assistenten

Diese Datei ist die Arbeitsgrundlage für jede KI, die an Nervus arbeitet (`CLAUDE.md` verweist nur hierher). Sie wird bei jeder Änderung mitgepflegt: neue Seite, neue Regel, neuer Messwert heißt auch neuer Satz hier.

## Worum es geht

Nervus ist eine Windows-App von Synapse Labs. Sie prüft alle zwei Sekunden die Internetverbindung und zeigt Ping, Paketverlust, Störungen, Spielrunden, Speedtests und auf Wunsch die PC-Nutzung.

- **Seit Version 2.0 ist alles in Rust geschrieben**, ohne Browser, ohne Python, ohne Grafiktreiber: eine einzige `nervus.exe` mit rund 2 MB. Die Python-Version (bis 1.3.1) liegt nur noch in der Git-Geschichte (letzter Stand: Commit `a903aad`). Nichts davon zurückholen.
- **Die Besitzer können nicht programmieren.** Antworten auf Deutsch, kurz, ohne Fachbegriffe. Entscheidungen selbst treffen und in einem Satz begründen, statt technische Fragen zu stellen.
- **Das Repo ist absichtlich privat.** Nie öffentlich schalten, nie ein Release veröffentlichen, außer Elias sagt es ausdrücklich. Open Source ist geplant, aber noch nicht entschieden.

## Was nie passieren darf

1. **Messdaten bleiben auf dem PC.** Kein Konto, keine Statistik an uns, keine Fehlerberichte übers Netz. Die einzigen Verbindungen sind: Pings an Router, `1.1.1.1` und `8.8.8.8` (ersatzweise Verbindungen zu Port 443), der Speedtest zu `speed.cloudflare.com` nur nach Klick, und Discord nur über das Programm auf demselben PC und nur mit eingeschaltetem Schalter.
2. **Tasten:** gezählt wird nur, wie oft welche Taste gedrückt wurde. Reihenfolge, Uhrzeit einzelner Tasten und Text werden nie gespeichert, auch nicht kurz zum Testen.
3. **Maus:** nie Positionen speichern, nur Klicks und Strecke.
4. **WLAN-Namen** werden nie ausgelesen.
5. **Discord** bekommt nie IP-Adresse, Anbieter, Netzwerk- oder Gerätenamen.
6. **Alles, was etwas über den Nutzer aufzeichnet, ist am Anfang aus** (Spiele, Apps, Tasten, Maus, Discord, Autostart).
7. **Private Schlüssel** aus der früheren Pro-Version (`Lizenz-PRIVAT`, `private-key*`) gehören nie ins Repo. Die `.gitignore` sperrt sie, den Eintrag nicht entfernen.

## Ordner

| Pfad | Inhalt |
|---|---|
| `app/core` | Die Logik: wann ist etwas eine Störung, ein Ausreißer, eine Spielrunde. Reine Rechnung ohne Netz, Festplatte und Uhr, deshalb komplett testbar. |
| `app/nervus` | Das Programm: Messen, Speichern, Fenster, Symbol neben der Uhr. |
| `Logo` | Logos. `Logo/Discord` sind die vier Bilder im Discord-Developer-Portal, die Namen `nervus`, `good`, `warn`, `paused` müssen bleiben. |
| `Vorschau` | Bildschirmfotos, Beispiel-Bericht, Loop-Video der Wellen. |
| `Build.ps1` | Testet, baut und installiert auf diesem PC. |

### `app/core/src`

| Datei | Aufgabe |
|---|---|
| `lib.rs` | `Monitor`: bekommt jede Messrunde und meldet Ereignisse (Ausreißer, Warnung, Störung, wieder normal), Grenzwerte, Summen pro Tag |
| `journal.rs` | Stundenwerte und Liste der Ausfälle für den Bericht |
| `games.rs` | Spiele erkennen, Runden auswerten, vermutliche Ursache (Heimnetz oder Internetweg) |
| `activity.rs` | Summen für Tasten, Klicks, Strecke, App-Zeiten |

### `app/nervus/src`

| Datei | Aufgabe |
|---|---|
| `main.rs` | Start, Fenster, Symbol neben der Uhr, Nachrichten von Windows, führt Wünsche der Oberfläche aus (`grant`) |
| `state.rs` | Aktueller Stand (`Nervus`), Messfaden, Einstellungen (`Options`), und `Snapshot`: das Einzige, was die Oberfläche zu sehen bekommt |
| `store.rs` | Die SQLite-Datei mit allen Tabellen |
| `net.rs` | Eine Messrunde: Pings, Adapter, WLAN-Signal |
| `speed.rs` | Speedtest (WinHTTP, 8 Verbindungen, je 7 Sekunden Download und Upload) |
| `report.rs` | PDF für den Anbieter, ohne Bibliothek geschrieben |
| `discord.rs` | Discord-Status über die lokale Leitung zum Discord-Programm |
| `system.rs` | Programm im Vordergrund, Tastennamen, Autostart, Eingaben zählen |
| `texts.rs` | Gemeinsame Texte und Formate, Deutsch und Englisch |
| `gfx.rs`, `waves.rs`, `motion.rs`, `splash.rs` | Zeichnen, Wellen, weiche Bewegung, Startanimation |
| `view/mod.rs` | Aufbau des Fensters, Seitenleiste, Klicks, Scrollen, Nummern der Elemente |
| `view/parts.rs` | Gemeinsame Bedienelemente: Schalter, Knopf, Regler, Zahlenfeld, Auswahl, Kennzahlen |
| `view/<seite>.rs` | Je eine Seite: `overview`, `network`, `speed`, `history`, `reports`, `ranking` (Apps und Tastatur), `mouse`, `settings`, `discord`, `setup` (erster Start) |

## Wie Daten fließen

1. Ein eigener Faden in `state.rs` misst alle zwei Sekunden (`net.rs`) und gibt das Ergebnis an `core`.
2. `core` entscheidet, was passiert ist. `state.rs` zählt und speichert alle 30 Sekunden.
3. Das Fenster bekommt einen `Snapshot` und zeichnet. Es ändert nie selbst etwas, sondern schickt einen `Wish` (zum Beispiel `Wish::Options`, `Wish::Speed`), den `main.rs` ausführt.
4. Während eines Speedtests ruht die normale Messung, sonst gäbe es falsche Warnungen.

**Gespeichert** wird in `%LOCALAPPDATA%\studio.synapselabs.nervus\nervus.db`, Fehler stehen daneben in `errors.txt`. Berichte liegen in `Dokumente\Nervus`. Messwerte werden rund 400 Tage behalten (`KEEP_DAYS`), dann gelöscht. Eine neue Tabelle braucht deshalb auch eine Zeile beim Löschen in `store.rs`. Neue Felder in `Options` brauchen einen Standardwert, damit alte Einstellungen lesbar bleiben. Daten der Python-Version werden nicht übernommen.

## Sparsamkeit ist Pflicht

Nervus läuft den ganzen Tag im Hintergrund. Deshalb:

- **Kein Browser, kein Tauri, kein Electron.** Ein Versuch mit Tauri brauchte 400 MB Arbeitsspeicher.
- **Direct2D läuft absichtlich per Software** und zeichnet in ein Bild im Speicher (`gfx.rs`). Ein Grafiktreiber allein braucht mehr Speicher als ganz Nervus.
- **Es wird nur neu gezeichnet, was sich bewegt.** Das ganze Fenster zu malen kostet bei 60 Bildern pro Sekunde rund 45 % eines Prozessorkerns. Auf der Übersicht werden deshalb nur Wellen und Ping-Zahl gemalt (`draw_waves`), auf der Netzwerkseite nur der Graph (`plot` und `Gfx::limit`), sonst nichts. Wer etwas Neues dauerhaft bewegt, braucht denselben Weg. Der Test `a_partial_picture_equals_a_whole_one` prüft, dass beides gleich aussieht.
- **Richtwerte (17.12.2026, PC von Elias, Prozent eines Kerns):** Übersicht 11 %, Netzwerk 23 %, ruhige Seiten unter 1 %, verdeckt oder nur neben der Uhr unter 1 %. Arbeitsspeicher offen rund 45 MB, neben der Uhr rund 15 MB (Python-Version: 58 und 46 MB). Nach größeren Änderungen nachmessen, ohne laufende Spiele.
- Ist das Fenster zu, gibt es kein Fenster mehr im Speicher, nur das Symbol neben der Uhr.
- Neue Bibliotheken nur, wenn es mit Windows selbst nicht geht.

## Regeln für die Oberfläche

- **Nur das Element unter der Maus leuchtet.** Jedes Element hat dafür eine eigene Nummer (Konstanten in `view/mod.rs`), ein Test findet doppelte. Eigene bewegte Werte einer Seite bekommen einen freien Bereich ab `PAGE_VALUES`, der Kommentar dort nennt die belegten.
- **Alles Bewegte läuft über `motion.rs`** (weich anfahren, weich bremsen, kein Überschwingen). Sind in Windows Animationen aus, springt alles direkt ans Ziel.
- **Jeder sichtbare Text in Deutsch und Englisch** über `t.pick("English", "Deutsch")`. Echte Umlaute, keine Gedankenstriche, einfache Wörter.
- **Kleinstes Fenster 480 x 620.** Jede Seite muss bei 480, 800, 1172 und 1700 Breite gut aussehen.
- Farben nur aus `gfx.rs`, Bedienelemente nur aus `view/parts.rs`.
- **„Kabel zum Router“ ist nicht das Internet-Tempo.** Windows kennt nur das Tempo bis zum Router. Nie so beschriften, dass es wie die Internetleitung klingt, dafür gibt es den Speedtest.

## Bauen und testen

Nötig sind einmalig [Rust](https://rustup.rs) und die Visual Studio Build Tools („Desktopentwicklung mit C++“).

```powershell
powershell -ExecutionPolicy Bypass -File .\Build.ps1
```

Einzeln, im Ordner `app`:

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets
cargo build --release
```

- `NERVUS_PICTURES=<Ordner>` beim Testen speichert Bilder aller Seiten in allen Größen und beide Beispiel-Berichte. **Nach jeder Änderung an der Oberfläche ansehen**, nicht nur auf grüne Tests verlassen.
- `NERVUS_HOME=<Ordner>` startet Nervus mit eigenen Daten neben dem echten, gut zum Ausprobieren.
- `cargo test -p nervus -- --ignored --nocapture real_line` misst die echte Leitung.
- `nervus.exe --tray` startet ohne Fenster, `nervus.exe --quit` beendet das laufende sauber (alles wird vorher gespeichert).

Fertig ist etwas erst, wenn Tests laufen, die Bilder stimmen und es in der echten App ausprobiert wurde. Was nicht geprüft wurde, ehrlich dazusagen.

## Git

- Commit-Texte auf Englisch. Committen und hochladen nur, wenn Elias oder Luiz es sagen.
- Die Version wird immer gemeinsam erhöht: `app/nervus/Cargo.toml`, `app/core/Cargo.toml` und `app/nervus/assets/nervus.rc` (vier Einträge). Die App selbst liest sie aus `Cargo.toml`.
- Das Copyright in den Dateieigenschaften steht in `app/nervus/assets/nervus.rc`.

## Stand und offene Punkte

Fertig: alle Funktionen der alten Version, dazu Speedtest, Antwortzeit nach Uhrzeit, Speedtests im PDF.

Bewusst weggelassen: Pro-Version und Lizenzschlüssel (alles ist kostenlos), altes helles Design, Spendenknopf (erst wenn es einen Link gibt).

Noch offen, jeweils erst nach Absprache:

- Installationsprogramm mit automatischen Updates. Eine Vorlage für den Microsoft Store liegt in der Git-Geschichte (`store/AppxManifest.xml` in `a903aad`).
- Bauen auf GitHub, Lizenz (Vorschlag GPL-3.0) und englische README vor einer Veröffentlichung.
- Die exe ist nicht signiert, Windows warnt deshalb beim ersten Start auf fremden PCs.
