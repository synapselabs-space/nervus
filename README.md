# Nervus

**Made by [Synapse Labs](https://synapselabs.studio)**

Nervus ist eine Windows-App, die deine Internetverbindung im Blick behält: Ping, Paketverlust, Störungen, Spielrunden und auf Wunsch PC-Nutzung. Englisch und Deutsch, beim ersten Start ist Englisch eingestellt. Die Messdaten bleiben auf dem eigenen PC.

![Nervus](Vorschau/Nervus-Deutsch.png)

## Ausprobieren
In PowerShell in diesem Ordner, nacheinander:

```powershell
powershell -ExecutionPolicy Bypass -File .\Build.ps1
```

```powershell
powershell -ExecutionPolicy Bypass -File .\Update-hier.ps1
```

Der erste Befehl baut die App nach `dist`, der zweite installiert oder aktualisiert sie auf diesem PC. Python muss nicht installiert sein, es liegt in `runtime`.

## Ordner

| Ordner | Inhalt |
|---|---|
| `src` | Die App. Hauptdatei ist `nervus.pyw`, Texte stehen in `lang.py`. |
| `runtime` | Mitgeliefertes Python für Windows |
| `installer` | Installieren und Deinstallieren |
| `store` | Vorlage für den Microsoft Store |
| `Logo`, `Vorschau` | Logos, Screenshots, Beispiel-Bericht |

## Animationen
Die Wellen auf der Übersicht und die Startanimation sind in `src\nervus.pyw` gezeichnet (`waves`, `splash_draw`), es gibt keine Videodateien. Die Wellen laufen nur, wenn man sie sieht. Sind in Windows die Animationseffekte ausgeschaltet, bleiben beide aus.

Ein fertiges Loop-Video der Wellen liegt in `Vorschau\Nervus-Waves-Loop-1080p.mp4` (20 Sekunden, ohne Schnittstelle).

## Discord-Status
Nervus kann im Discord-Profil zeigen, wie die Verbindung läuft. Der Schalter ist am Anfang aus. Unter Einstellungen > Discord-Status > Anpassen wählt man für jeden Wert Aus, Zeile 1 oder Zeile 2: Spiel, Ping, Paketverlust, Laufzeit, Tastendrücke, häufigste Taste, Mausklicks und mehr. IP-Adresse, Anbieter und Gerätenamen werden nie gesendet. Der Code steht in `src\discord.py`.

Einmal einrichten:

1. Auf https://discord.com/developers/applications eine Anwendung mit dem Namen „Nervus“ anlegen.
2. Unter „Rich Presence“ die vier Bilder aus `Logo\Discord` hochladen. Die Namen müssen `nervus`, `good`, `warn` und `paused` bleiben.
3. Unter „General Information“ die „Application ID“ kopieren und in `src\brand.json` bei `discord_id` eintragen. Sie ist nicht geheim.
4. Neu bauen und installieren.

Solange `discord_id` leer ist, steht in der App „Bald verfügbar“ und es wird nichts gesendet.

## Links eintragen
Alles steht in `src\brand.json`. Links müssen mit `https://` anfangen.

| Feld | Wofür |
|---|---|
| `donate_url` | Knopf „Buy us a coffee“. Leer: öffnet unsere Webseite. |
| `buy_url` | Knopf „Pro holen“. Leer: zeigt „Der Verkauf startet bald“. |
| `privacy_url`, `imprint_url` | Datenschutz und Impressum. Die Knöpfe erscheinen erst mit Link. |
| `update_url` | Kleine Datei auf unserer Webseite, siehe unten. Leer: keine Update-Suche. |
| `discord_id` | Kennung für den Discord-Status, siehe oben. |
| `version` | Vor jeder neuen Ausgabe erhöhen. |
| `public_key` | Nicht ändern. Sonst gelten alle verkauften Schlüssel nicht mehr. |

Danach `Build.ps1` ausführen. In `dist` liegen dann:

- **ZIP**: entpacken und `Install.cmd` starten.
- **MSIX**: für den Microsoft Store. Es ist nicht signiert, das macht der Store. Wird nur gebaut, wenn das Windows SDK installiert ist.

## Pro-Schlüssel
Der private Schlüssel und das Programm zum Ausstellen gehören **niemals in dieses Repo**. Wer den privaten Schlüssel hat, kann unbegrenzt Pro-Schlüssel machen. Der Ordner `Lizenz-PRIVAT` ist deshalb in `.gitignore` gesperrt.

## Microsoft Store
Nach dem Anlegen der App im Partner Center die Werte von der Seite „Produktidentität“ einsetzen:

```powershell
.\Build.ps1 -IdentityName 'WERT' -Publisher 'CN=WERT' -PublisherName 'Synapse Labs'
```

## Updates für die ZIP-Version
`update_url` zeigt auf eine Datei mit diesem Inhalt. Beide Adressen müssen auf derselben Domain liegen:

```json
{"version": "1.3.1", "url": "https://synapselabs.studio/nervus"}
```

Die App zeigt dann unten rechts einen Hinweis. Sie lädt nichts von selbst herunter.
