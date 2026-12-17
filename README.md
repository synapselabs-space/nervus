# Nervus

**Made by [Synapse Labs](https://synapselabs.studio)**

Nervus behält unter Windows deine Internetverbindung im Blick: Ping, Paketverlust, Störungen, Speedtests, Spielrunden und auf Wunsch deine PC-Nutzung. Deutsch und Englisch. Deine Messdaten bleiben auf deinem PC.

![Nervus](Vorschau/Nervus-Deutsch.png)

## Was Nervus kann

| Seite | Inhalt |
|---|---|
| Übersicht | Live-Ping und das Wichtigste auf einen Blick |
| Netzwerk | Verlauf der letzten zwei Minuten und zu welcher Uhrzeit die Leitung langsam ist |
| Speedtest | Download, Upload und Ping bei voller Leitung, verglichen mit deinem Vertrag |
| Verlauf | Jede Störung mit Uhrzeit |
| Berichte | PDF für den Support deines Anbieters, Verbindung während jeder Spielrunde |
| Apps & Spiele, Tastatur, Maus | Was du wie viel benutzt. Aus, bis du es einschaltest. |
| Einstellungen | Warnungen, Discord-Status, Autostart, Sprache |

Nervus ist eine einzige kleine Datei mit rund 2 MB und läuft unauffällig neben der Uhr weiter, wenn du das Fenster schließt.

## Datenschutz

- Alle Messwerte liegen nur auf deinem PC, in `%LOCALAPPDATA%\studio.synapselabs.nervus`. Es gibt kein Konto und keine Statistik an uns.
- Bei Tasten wird nur gezählt, wie oft jede gedrückt wurde. Reihenfolge und Text werden nie erfasst, Mauspositionen nie gespeichert.
- Für die Messung schickt Nervus Pings an deinen Router, Cloudflare (`1.1.1.1`) und Google (`8.8.8.8`). Der Speedtest läuft über Cloudflare und nur, wenn du ihn startest. Beide sehen dabei deine IP-Adresse, wie jede Webseite.
- Der Discord-Status sendet nie IP-Adresse, Anbieter oder Gerätenamen und ist am Anfang aus.

## Selbst bauen

Einmalig [Rust](https://rustup.rs) und die Visual Studio Build Tools mit „Desktopentwicklung mit C++“ installieren. Danach in diesem Ordner:

```powershell
powershell -ExecutionPolicy Bypass -File .\Build.ps1
```

Das testet, baut, installiert Nervus auf deinem PC und legt eine Verknüpfung auf den Desktop. Dasselbe noch einmal ausführen aktualisiert die App.

## Mitarbeiten

Aufbau, Regeln und offene Punkte stehen in [AGENTS.md](AGENTS.md). KI-Assistenten lesen die Datei automatisch.
