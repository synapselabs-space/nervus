<p align="center">
  <img src="brand/nervus-banner.png" alt="Nervus" width="680">
</p>

<p align="center">
  <b>Liegt es am WLAN, am Router oder am Anbieter? Nervus weiß es.</b><br>
  Behält unter Windows leise deine Internetverbindung im Blick. Alle Messwerte bleiben auf deinem PC.
</p>

<p align="center"><b><a href="https://github.com/synapselabs-space/nervus/releases/latest/download/Nervus-Setup.exe">Download für Windows</a></b></p>

<p align="center"><a href="README.md">English</a> · Deutsch</p>

![Die Übersicht mit Live-Ping, Paketverlust und Störungen](docs/overview-de.png)

## Installieren

[Nervus-Setup.exe](https://github.com/synapselabs-space/nervus/releases/latest/download/Nervus-Setup.exe) herunterladen und öffnen. Das war es schon: kein Administrator, keine Fragen. Nervus hält sich selbst aktuell und lässt sich wie jede App in den Windows-Einstellungen entfernen.

Nötig ist Windows 11 (Windows 10 sollte gehen, ist aber nicht getestet). Nervus hat noch kein bezahltes Zertifikat, deshalb zeigt Windows vielleicht „Der Computer wurde durch Windows geschützt“. Dann auf **Weitere Informationen** und **Trotzdem ausführen** klicken.

## Was Nervus kann

Nervus prüft deine Verbindung alle zwei Sekunden und merkt sich, was passiert ist. So kannst du nachsehen, was an dem Abend los war, als dein Spiel geruckelt hat.

- **Findet den Schuldigen.** Router und zwei Server im Internet werden getrennt geprüft. So lässt sich erkennen, ob es zu Hause oder beim Anbieter hakt.
- **Bericht für deinen Anbieter.** Ein Klick macht aus Störungen, Paketverlust und Antwortzeiten ein PDF für den Support. [Beispiel ansehen](docs/sample-report.pdf) (Englisch).
- **Speedtest.** Download, Upload und wie stark dein Ping bei voller Leitung leidet, verglichen mit deinem Vertrag.
- **Langsame Uhrzeiten.** Zeigt, wann am Tag deine Leitung schlechter wird.
- **Spielrunden.** Ping, Ausreißer und die vermutliche Ursache für jede Runde.
- **Warnungen**, wenn Ping, Paketverlust, WLAN-Signal oder Kabeltempo deine Grenzen überschreiten.
- **PC-Nutzung**, wenn du willst: App-Zeiten, Tastendrücke, Mausklicks und Mausstrecke.
- **Discord-Status**, wenn du willst: Du entscheidest, was andere sehen.

## Schont deinen PC

Nervus läuft den ganzen Tag und muss deshalb klein sein: eine einzige Datei mit 2 MB, ohne eingebauten Browser. Neben der Uhr braucht es rund 15 MB Arbeitsspeicher, mit offenem Fenster rund 45 MB. Neu gezeichnet wird nur, was sich bewegt.

## Datenschutz

- **Kein Konto, keine Statistik an uns.** Messwerte liegen nur auf deinem PC, in `%LOCALAPPDATA%\studio.synapselabs.nervus`.
- **Tasten werden nur gezählt.** Gespeichert wird, wie oft jede Taste gedrückt wurde, nie Reihenfolge oder Text. Mauspositionen und WLAN-Namen werden nie gespeichert.
- **Aufgezeichnet wird erst, wenn du es einschaltest.** Das gilt für Spiele, App-Zeiten, Tasten und Maus und auch für den Discord-Status.
- **Was ins Internet geht:** Pings an deinen Router, Cloudflare (`1.1.1.1`) und Google (`8.8.8.8`). Kommt keine Antwort, versucht Nervus stattdessen eine einfache Verbindung. Der Speedtest läuft über Cloudflare und nur, wenn du ihn startest. Zweimal am Tag sucht Nervus bei GitHub nach einer neuen Version, das lässt sich abschalten. Diese Server sehen deine IP-Adresse, wie jede Webseite.
- **Der Discord-Status** enthält nie IP-Adresse, Anbieter oder Gerätenamen.

## Selbst bauen

Du brauchst [Rust](https://rustup.rs) und die [Visual Studio Build Tools](https://visualstudio.microsoft.com/de/visual-cpp-build-tools/) mit „Desktopentwicklung mit C++“. Danach im Projektordner:

```powershell
powershell -ExecutionPolicy Bypass -File .\Build.ps1
```

Das testet, baut und installiert Nervus. Mit `-BuildOnly` wird nichts installiert.

## Mitmachen

Fehler gefunden oder eine Idee? Mach ein Issue auf, gern auf Deutsch. Code ist als Pull Request willkommen, wir prüfen jeden, bevor er reinkommt. Wie das geht, steht in [CONTRIBUTING.md](CONTRIBUTING.md), Aufbau und Regeln in [AGENTS.md](AGENTS.md) (beide Englisch).

## Lizenz

Nervus ist freie Software unter der [GPL-3.0](LICENSE): benutzen, verändern und weitergeben ist erlaubt. Wer eine veränderte Version weitergibt, muss auch deren Code offenlegen. Namen und Logos von Nervus und Synapse Labs darf man nicht als eigene Marke verwenden.

## Dank

Made by [Synapse Labs](https://synapselabs.studio). Die Schrift ist [Manrope](https://github.com/sharanda/manrope) unter der [SIL Open Font License](app/nervus/assets/Manrope-OFL.txt).

Nervus gehört nicht zu Cloudflare, Google, Discord oder Microsoft.
