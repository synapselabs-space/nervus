# German is the source language of the interface. English is looked up here.
import re

EN = {
    # Navigation and frame
    'Übersicht': 'Overview', 'Tastatur': 'Keyboard', 'Apps & Spiele': 'Apps & games', 'Netzwerk': 'Network', 'Verlauf': 'History',
    'Einstellungen': 'Settings', 'Maus': 'Mouse', 'Berichte': 'Reports', 'Pro': 'Pro', 'Heute': 'Today', 'Diese Woche': 'This week',
    'Dieser Monat': 'This month', 'Insgesamt': 'All time', 'Fortsetzen': 'Resume', 'Pausieren': 'Pause', 'Pausiert': 'Paused',
    'Fortgesetzt': 'Resumed', 'Aktiv': 'Active', 'STATISTIK': 'STATISTICS', 'Öffnen': 'Open', 'Beenden': 'Quit',
    'Deinstallieren …': 'Uninstall …', 'Verlauf öffnen': 'Open history', 'Netzwerk öffnen': 'Open network', 'Warnung': 'Warning',
    'Tasten an': 'Keys on', 'Tasten aus': 'Keys off', 'Maus an': 'Mouse on', 'Maus aus': 'Mouse off', 'Apps an': 'Apps on',
    'Apps aus': 'Apps off', 'Version verfügbar': 'Update available',
    # Overview
    'LIVE-PING': 'LIVE PING', 'LIVE-LATENZ': 'LIVE LATENCY', 'Paketverlust': 'Packet loss', 'Störungen': 'Outages',
    'PC-Wachzeit': 'PC uptime', 'Übertragen': 'Transferred', 'Tastendrücke': 'Key presses', 'Mausklicks': 'Mouse clicks',
    'Häufigste Tasten': 'Top keys', 'Letzte Ereignisse': 'Recent events', 'Letzte Spielrunden': 'Recent game sessions',
    'Noch keine Daten in diesem Zeitraum.': 'No data for this period yet.', 'Noch keine Ereignisse.': 'No events yet.',
    'Spiel mindestens drei Minuten, dann steht es hier.': 'Play for at least three minutes to see it here.',
    'Ohne Standby': 'Without standby', 'Aktive App-Zeit': 'Active app time', 'Alle anzeigen': 'Show all',
    # Status
    'Messung startet': 'Starting', 'Verbindung wird aufgebaut': 'Connecting', 'Netz getrennt': 'Network disconnected',
    'LAN unter der Grenze': 'LAN below limit', 'Schwaches WLAN': 'Weak Wi-Fi', 'Externe Tests fehlgeschlagen': 'External tests failed',
    'Router prüfen': 'Check router', 'Hohe Latenz': 'High latency', 'Fehltests erhöht': 'Packet loss elevated',
    'Internet erreichbar': 'Internet reachable', 'Ein Ziel ohne Antwort': 'One target not responding', 'Verbindung stabil': 'Connection stable',
    'Nach Start oder Standby wartet die App bis zu 45 Sekunden auf das Netz.': 'After startup or standby the app waits up to 45 seconds for the network.',
    'Kein aktiver LAN- oder WLAN-Adapter.': 'No active LAN or Wi-Fi adapter.',
    'Prüfe Stecker, Kabel und Router-Port.': 'Check the plug, cable and router port.',
    'Prüfe Abstand zum Router und Hindernisse.': 'Check the distance to the router and obstacles.',
    'Router antwortet. Andere Internetdienste können funktionieren.': 'The router responds. Other internet services may still work.',
    'Auch der Router antwortet nicht. Prüfe die lokale Verbindung.': 'The router does not respond either. Check your local connection.',
    'Der Router reagiert spät oder gar nicht. Das kann auch an einer Ping-Begrenzung liegen.': 'The router responds late or not at all. It may also limit pings.',
    'Der Router reagiert schnell. Prüfe Auslastung und Anbieter.': 'The router responds quickly. Check line usage and provider.',
    'Ping ohne Antwort. Angezeigt wird die Zeit für den TCP-Verbindungsaufbau auf Port 443.': 'No ping reply. Showing the TCP connection time on port 443.',
    'Nur ein Internetziel reagiert. Das allein belegt keinen Ausfall.': 'Only one internet target responds. That alone is not an outage.',
    'Router und beide Internetziele antworten.': 'Router and both internet targets respond.',
    # Events and warnings
    'Mausstatistik nicht verfügbar': 'Mouse statistics unavailable', 'Tastenzähler nicht verfügbar': 'Key counter unavailable',
    'Messung über TCP': 'Measuring via TCP', 'Ping-Ziele antworten nicht': 'ping targets do not respond',
    'Ping wieder verfügbar': 'Ping available again', 'LAN/WLAN getrennt': 'LAN/Wi-Fi disconnected',
    'Kein externer Verbindungsaufbau möglich': 'No external connection possible',
    'Externe Verbindung wieder möglich': 'External connection restored', 'Erinnerung': 'Reminder', 'Weiterhin': 'Still',
    'Lokale Netzverbindung getrennt.': 'Local network disconnected.', 'Testmeldung': 'Test notification', 'Benachrichtigung': 'Notification',
    'Verbindung': 'Connection', 'Latenz': 'Latency', 'Fehltests': 'Packet loss', 'WLAN': 'Wi-Fi',
    'Wird gesendet …': 'Sending …', 'An Windows gesendet. Mit Win + N prüfen.': 'Sent to Windows. Press Win + N to check.',
    'Windows konnte die Meldung nicht senden.': 'Windows could not send the notification.',
    'Hier erscheinen deine Netzwerkwarnungen.': 'Your network warnings will appear here.',
    'Einstellungen war beschädigt': 'Settings file was damaged',
    # Keyboard, mouse, apps
    'Klicks und zurückgelegte Strecke': 'Clicks and distance travelled', 'Alle fünf Tasten': 'All five buttons', 'Mausstrecke': 'Mouse distance',
    'Geschätzt aus Sensordaten': 'Estimated from sensor data', 'Linksklicks': 'Left clicks', 'Primäre Maustaste': 'Primary button',
    'Rechtsklicks': 'Right clicks', 'Sekundäre Maustaste': 'Secondary button', 'Maus kalibrieren': 'Calibrate mouse',
    'Empfindlichkeit': 'Sensitivity', 'Klicke auf die Zahl und trage die DPI deiner': 'Click the number and enter the DPI of',
    'Maus ein. Der Startwert ist 800 DPI.': 'your mouse. The default is 800 DPI.',
    'Die Schätzung wird für alle Zeiträume': 'The estimate is recalculated for all',
    'neu berechnet. Bei wechselnden DPI kann': 'periods. If you switch DPI, the actual',
    'die tatsächliche Strecke abweichen.': 'distance may differ.', 'Mausstatistik': 'Mouse statistics',
    'Es werden keine Mauspositionen gespeichert.': 'Mouse positions are never stored.', 'Aktivität nach Uhrzeit': 'Activity by hour',
    'Klicks': 'Clicks', 'Strecke': 'Distance', 'Noch keine Messwerte im Zeitraum': 'No data for this period yet',
    'Tasten im Vergleich': 'Buttons compared', 'Links': 'Left', 'Rechts': 'Right', 'Mitte': 'Middle', 'Seitentaste 1': 'Side button 1',
    'Seitentaste 2': 'Side button 2', 'RANG': 'RANK', 'TASTE': 'KEY', 'PROGRAMM': 'PROGRAM', 'ANTEIL': 'SHARE', 'ANZAHL': 'COUNT',
    'AKTIVE ZEIT': 'ACTIVE TIME', 'Noch keine Einträge in diesem Zeitraum.': 'No entries for this period yet.',
    'Gedrückthalten zählt einmal.': 'Holding a key counts once.', 'Erfasst wird die Zeit im aktiven Fenster.': 'Counts time in the active window.',
    'Zurück': 'Back', 'Weiter': 'Next', 'Ausgeschaltet. Du kannst es in den Einstellungen aktivieren.': 'Turned off. You can enable it in Settings.',
    # Network and history
    'Router-Ping Ø': 'Router ping Ø', 'Latenz Ø': 'Latency Ø', 'LAN': 'LAN', 'Externe Fehltests': 'Failed tests', 'Extern': 'External', 'Router': 'Router', 'Fehltest': 'Failed test',
    'Live-Latenz': 'Live latency', 'letzte 2 Minuten': 'last 2 minutes', '−2 min': '−2 min', '−1 min': '−1 min', 'Jetzt': 'Now',
    'Netzwerkereignisse und Warnungen': 'Network events and warnings', 'ZEITPUNKT': 'TIME', 'EREIGNIS': 'EVENT',
    'Keine Ereignisse in diesem Zeitraum.': 'No events in this period.', 'Datenordner öffnen': 'Open data folder',
    # Settings
    'Zahl anklicken und mit Enter bestätigen.': 'Click a number and confirm with Enter.', 'Warnschwellen': 'Warning limits',
    'LAN langsamer als': 'LAN slower than', 'Externe Latenz ab': 'Latency from', 'Paketverlust ab': 'Packet loss from', 'Wartezeit': 'Delay',
    'WLAN-Qualität unter': 'Wi-Fi quality below', 'sofort': 'instant', 'aus': 'off', 'Erfassung & System': 'Tracking & system',
    'App-Zeiten': 'App times', 'Tastendrücke zählen': 'Count key presses', 'Maus zählen': 'Count mouse', 'Spiele-Berichte': 'Game reports',
    'Benachrichtigungen': 'Notifications', 'Windows-Autostart': 'Start with Windows', 'Sprache': 'Language', 'Design': 'Theme',
    'Klassik': 'Classic', 'Windows-Optionen': 'Windows options', 'Test auch bei einer LAN-Verbindung möglich.': 'Sends a sample notification.',
    'WLAN-Warnungen gelten nur bei WLAN.': 'Wi-Fi warnings only apply on Wi-Fi.',
    'Paketverlust über 60 Sekunden. Die Wartezeit gilt auch bei Ausfällen.': 'Packet loss over 60 seconds. The delay also applies to outages.',
    'Erlaubt sind 1 bis 100.000 DPI.': 'Allowed: 1 to 100,000 DPI.', 'Autostart ließ sich nicht ändern.': 'Could not change autostart.',
    # Reports
    'Nachweis für den Anbieter und Spielrunden': 'Proof for your provider and game sessions', 'Provider-Bericht': 'Provider report',
    'Erreichbarkeit': 'Availability', 'Latenz im Schnitt': 'Average latency', 'PDF erstellen': 'Create PDF',
    'PDF wird erstellt …': 'Creating PDF …', 'Keine Messwerte im Zeitraum.': 'No measurements in this period.',
    'PDF konnte nicht erstellt werden.': 'The PDF could not be created.', 'PDF liegt unter Dokumente.': 'PDF saved in Documents.',
    'Ausfälle, Ping und Verlust als PDF für den Support.': 'Outages, ping and loss as a PDF for support.', 'Latenz pro Tag': 'Latency per day',
    'Rot: Tag mit Störung': 'Red: day with an outage', 'Spielrunden': 'Game sessions', 'SPIEL': 'GAME', 'START': 'START', 'DAUER': 'LENGTH',
    'PING Ø': 'PING Ø', 'SPITZEN': 'SPIKES', 'VERLUST': 'LOSS', 'VERMUTLICH': 'LIKELY CAUSE', 'Alle Runden ansehen mit Pro': 'See all sessions with Pro',
    'Gemessen wird der Weg ins Internet, nicht der Spielserver.': 'Measures your route to the internet, not the game server.',
    'Alles ruhig': 'All good', 'Verlust ohne Spitzen': 'Loss, no spikes', 'WLAN oder Router': 'Wi-Fi or router', 'Heimnetz': 'Home network',
    'Leitung ausgelastet': 'Line busy', 'Internetweg': 'Internet route',
    # Pro and donation
    'Mehr Verlauf, mehr Nachweise': 'More history, more proof', 'Kostenlos': 'Free', 'Überwachung und Warnungen': 'Monitoring and warnings',
    '14 Tage Messwerte': '14 days of measurements', 'Letzte Spielrunde': 'Latest game session', 'Alle Statistiken': 'All statistics',
    'Keine Werbung': 'No ads', 'Alles aus der kostenlosen Version': 'Everything in the free version', 'Provider-Bericht als PDF': 'Provider report as PDF',
    '12 Monate Messwerte': '12 months of measurements', 'Alle Spielrunden': 'All game sessions', 'Unterstützt ein kleines Studio': 'Supports a small studio',
    'Pro holen': 'Get Pro', 'Schlüssel einfügen': 'Paste key', 'Schlüssel kopieren, dann hier klicken.': 'Copy your key, then click here.',
    'Pro ist aktiv. Danke!': 'Pro is active. Thank you!', 'Dauerhaft freigeschaltet': 'Lifetime licence', 'In der Zwischenablage ist kein gültiger Schlüssel.': 'No valid key on the clipboard.',
    'Dieser Schlüssel ist abgelaufen.': 'This key has expired.', 'Pro ist abgelaufen. Deine Daten bleiben erhalten.': 'Pro has expired. Your data is kept.',
    'Der Verkauf startet bald.': 'Sales open soon.', 'Buy us a coffee': 'Buy us a coffee', 'Gefällt dir die App? Eine kleine Spende hilft uns.': 'Enjoying the app? A small tip helps us.',
    'Spenden schalten kein Pro frei.': 'Tips do not unlock Pro.',
    'Schätzwert': 'Estimate',
    # Discord
    'Discord-Status': 'Discord status', 'Messung pausiert': 'Monitoring paused', 'Keine Spitzen': 'No spikes', '1 Spitze': '1 spike', 'Anpassen': 'Customize',
    'Was andere in deinem Discord-Profil sehen.': 'What others see in your Discord profile.', 'Im Profil zeigen': 'Show in profile', 'Vorschau': 'Preview',
    'Bald verfügbar': 'Coming soon', 'Ausgeschaltet': 'Turned off', 'Verbunden': 'Connected', 'Wartet auf Discord': 'Waiting for Discord',
    'Schaltet alle 15 Sekunden um, wenn nicht alles passt.': 'Takes turns every 15 seconds if not everything fits.',
    'Statistiken zeigen für': 'Show statistics for', 'Woche': 'Week', 'Monat': 'Month', 'Laufzeit anzeigen': 'Show elapsed time', 'Knopf zu unserer Webseite': 'Button to our website',
    'Was wird angezeigt?': 'What is shown?', 'Aus': 'Off', 'Zeile 1': 'Line 1', 'Zeile 2': 'Line 2', 'Aktuelles Spiel': 'Current game',
    'Verbindungsstatus': 'Connection status', 'Anschluss': 'Link speed', 'Ping-Spitzen im Spiel': 'Ping spikes in game', 'PC-Laufzeit': 'PC runtime', 'Häufigste Taste': 'Most used key',
    'Meistgenutzte App': 'Most used app',
    'Das Dreieck heißt: Dafür ist die Erfassung in den Einstellungen aus. IP-Adresse, Anbieter und Gerätenamen werden nie gesendet.': 'The triangle means tracking for this is off in Settings. Your IP address, provider and device names are never sent.',
    'Klicke auf die Zahl und trage die DPI deiner Maus ein. Der Startwert ist 800 DPI. Die Schätzung wird für alle Zeiträume neu berechnet. Bei wechselnden DPI kann die tatsächliche Strecke abweichen.': 'Click the number and enter the DPI of your mouse. The default is 800 DPI. The estimate is recalculated for all periods. If you switch DPI, the actual distance may differ.',
    'Datenschutz': 'Privacy', 'Impressum': 'Legal notice',
    # First start
    'Prüft alle zwei Sekunden, ob deine Verbindung sauber läuft.': 'Checks every two seconds whether your connection is healthy.',
    'Alle Daten bleiben auf deinem PC. Was zusätzlich erfasst wird, entscheidest du:': 'All data stays on your PC. You decide what else is recorded:',
    'Zeigt nach dem Spielen Ping, Spitzen und die vermutliche Ursache.': 'Shows ping, spikes and the likely cause after you play.',
    'Zählt, wie lange welches Programm im Vordergrund ist.': 'Counts how long each program is in the foreground.',
    'Zählt, wie oft jede Taste gedrückt wird. Reihenfolge und Text werden nie erfasst.': 'Counts how often each key is pressed. Order and text are never recorded.',
    'Zählt Klicks und schätzt die Strecke. Positionen werden nie gespeichert.': 'Counts clicks and estimates distance. Positions are never stored.',
    'Startet im Hintergrund neben der Uhr.': 'Starts in the background next to the clock.', 'Loslegen': 'Get started',
    'Alles lässt sich später in den Einstellungen ändern.': 'You can change everything later in Settings.',
}
PATTERNS = [(re.compile('^' + a + '$', re.S), b) for a, b in [
    (r'Willkommen bei (.+)', r'Welcome to \1'), (r'erfasst seit (.+)', r'recorded since \1'), (r'(.+) wieder im Normalbereich', r'\1 back to normal'),
    (r'Nur (\d+) Mbit/s am LAN-Port\. Prüfe Kabel und Anschluss\.', r'Only \1 Mbit/s on the LAN port. Check cable and socket.'),
    (r'WLAN-Signal bei (\d+) %\.', r'Wi-Fi signal at \1%.'), (r'(\w+) bei (\d+) ms\. Router: (.+)\.', r'\1 at \2 ms. Router: \3.'),
    (r'(\d+) von (\d+) Testpaketen in der letzten Minute verloren\.', r'\1 of \2 test packets lost in the last minute.'),
    (r'Beide externen Verbindungstests fehlgeschlagen\. Router: (.+)', r'Both external connection tests failed. Router: \1'),
    (r'Router-Spitze', 'Router spike'), (r'Latenzspitze', 'Latency spike'), (r'WLAN (\d+ Mbit/s)', r'Wi-Fi \1'),
    (r'Windows blockiert Meldungen für (.+)\.', r'Windows blocks notifications for \1.'),
    (r'(.+) aus der letzten Sicherung geladen', r'\1 restored from the last backup'), (r'(.+) war beschädigt und wurde neu angelegt', r'\1 was damaged and has been recreated'),
    (r'(.+) verschiedene Tasten', r'\1 different keys'), (r'(.+) Programme', r'\1 programs'), (r'Strecke   ≈ (.+)', r'Distance   ≈ \1'),
    (r'Deine Aktivität seit (.+)', r'Your activity since \1'), (r'(.+) von (.+) Tests', r'\1 of \2 tests'),
    (r'(.+) Tests', r'\1 tests'), (r'(.+) Antworten', r'\1 replies'), (r'(.+) Störungen', r'\1 outages'), (r'(.+) Störung', r'\1 outage'), (r'(.+ %) Verlust', r'\1 loss'), (r'(.+) Spitzen', r'\1 spikes'), (r'(.+) Tastendrücke', r'\1 key presses'), (r'Häufigste Taste (.+)', r'Most used key \1'), (r'Maus (≈? ?[\d.,]+ k?m)', r'Mouse \1'), (r'Meistens in (.+)', r'Mostly in \1'), (r'(.+) übertragen', r'\1 transferred'), (r'(.+) holen', r'Get \1'),
    (r'(.+ %) Signal', r'\1 signal'), (r'(.+) Anschläge', r'\1 key presses'), (r'(.+) im Vordergrund', r'\1 in the foreground'),
    (r'Spitze    (\d\d)–(\d\d) Uhr', r'Peak    \1–\2 h'), (r'(\d\d)–(\d\d) Uhr', r'\1–\2 h'), (r'(.+) Klicks', r'\1 clicks'), (r'(.+) Klick', r'\1 click'),
    (r'(.+) – (.+) von (.+)', r'\1 – \2 of \3'), (r'WLAN   (.+)', r'Wi-Fi   \1'), (r'Live    WLAN   (.+)', r'Live    Wi-Fi   \1'),
    (r'Fehltests 60 s   (.+)', r'Loss 60 s   \1'), (r'Verlust   (.+)', r'Loss   \1'), (r'Wach seit Systemstart   (.+)', r'PC awake for   \1'),
    (r'Bitte eine ganze Zahl von 0 bis (\d+) eingeben\.', r'Enter a whole number from 0 to \1.'),
    (r'LAN erkannt: (.+)\. Fällt der Wert, bekommst du eine Warnung\.', r'LAN detected: \1. You get a warning if it drops.'),
    (r'Gültig bis (.+)', r'Valid until \1'), (r'Version (.+) ist verfügbar', r'Version \1 is available'),
    (r'(.+) entfernen\? Messdaten und Statistiken bleiben erhalten\.', r'Remove \1? Measurements and statistics are kept.'),
    (r'(.+) konnte nicht starten\. Details stehen in errors\.txt im Datenordner\.', r'\1 could not start. See errors.txt in the data folder.'),
]]
SEPARATORS = ('      ·      ', '     ·     ', '    ·    ', '   ·   ', '  ·  ', ' · ', '    /    ', '   /   ')
missing = set()
_cache = {}


def english(s):
    if s in _cache:
        return _cache[s]
    out = _find(s)
    if len(_cache) > 3000:
        _cache.clear()
    _cache[s] = out
    return out


def _find(s):
    if s in EN:
        return EN[s]
    for sep in SEPARATORS:
        if sep in s:
            return sep.join(english(p) for p in s.split(sep))
    for pattern, repl in PATTERNS:
        m = pattern.match(s)
        if m:
            return re.sub(r'\\(\d)', lambda g: english(m[int(g[1])]), repl)
    if s.strip() != s and s.strip():
        return s.replace(s.strip(), english(s.strip()))
    if re.search(r'[A-Za-zÄÖÜäöüß]{3}', s):
        missing.add(s)
    return s
