# Connection report as PDF, written without external libraries.
import gzip, re, zlib
from collections import Counter, defaultdict
from datetime import datetime, timedelta

DAY = re.compile(r'Connection-(\d{4}-\d\d-\d\d)\.csv(\.gz)?$')


def read_rows(folder, first, last):
    for path in sorted(folder.glob('Connection-*')):
        m = DAY.search(path.name)
        if not m or not first <= m[1] <= last:
            continue
        opener = gzip.open if m[2] else open
        with opener(path, 'rt', encoding='utf-8-sig', errors='replace') as f:
            next(f, None)
            for line in f:
                c = line.rstrip('\n').split(';')
                try:
                    yield (datetime.fromisoformat(c[0]), c[1], int(c[2]), int(c[3]), int(c[5]),
                           int(c[9]) if len(c) > 10 else 0, int(c[10]) if len(c) > 10 else 0)
                except (ValueError, IndexError):
                    continue


def percentile(hist, q):
    total = sum(hist.values())
    if not total:
        return None
    goal, seen = q * total, 0
    for value in sorted(hist):
        seen += hist[value]
        if seen >= goal:
            return value


def analyse(rows):
    r = {'n': 0, 'fail': 0, 'lost': 0, 'sent': 0, 'seconds': 0.0, 'latency': Counter(), 'router': Counter(),
         'speeds': Counter(), 'outages': [], 'first': None, 'last': None,
         'hours': defaultdict(lambda: [0, 0, 0, 0]), 'days': set()}
    bad, prev = None, None

    def close(end):
        if bad and bad['n'] >= 2:
            r['outages'].append((bad['start'], max(end, bad['start']), bad['home'] * 2 > bad['n']))

    for t, kind, speed, router, net, lost, sent in rows:
        gap = (t - prev).total_seconds() if prev else 0
        if gap > 30 or gap < 0:
            # Standby or a closed app is unmeasured time, not an outage.
            close(prev)
            bad = None
        else:
            r['seconds'] += gap
        r['n'] += 1
        r['first'] = r['first'] or t
        r['last'] = t
        r['days'].add(t.date())
        r['lost'] += lost
        r['sent'] += sent
        if kind != 'Offline':
            r['speeds'][kind, speed] += 1
        hour = r['hours'][t.hour]
        if net < 0:
            r['fail'] += 1
            hour[2] += 1
            if not bad:
                bad = {'start': t, 'n': 0, 'home': 0}
            bad['n'] += 1
            bad['home'] += kind == 'Offline' or router < 0
        else:
            r['latency'][net] += 1
            hour[0] += net
            hour[1] += 1
            close(t)
            bad = None
        if router >= 0:
            r['router'][router] += 1
        hour[3] += 1
        prev = t
    close(prev)
    return r


WIDTHS = [278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278] + [556] * 10 + \
    [278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667,
     778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556,
     556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584]


def width(text, size, bold=False):
    w = sum(WIDTHS[ord(c) - 32] if 32 <= ord(c) < 127 else 556 for c in text)
    return w * size / 1000 * (1.07 if bold else 1)


class Pdf:
    W, H = 595, 842

    def __init__(self):
        self.pages = []
        self.add()

    def add(self):
        self.ops = []
        self.pages.append(self.ops)

    @staticmethod
    def rgb(c):
        return f'{(c >> 16) / 255:.3f} {(c >> 8 & 255) / 255:.3f} {(c & 255) / 255:.3f}'

    def text(self, x, y, s, size=10, c=0x1C2628, bold=False, right=False):
        if right:
            x -= width(s, size, bold)
        raw = s.encode('cp1252', 'replace').decode('latin-1')
        raw = raw.replace('\\', '\\\\').replace('(', '\\(').replace(')', '\\)')
        self.ops.append(f'BT /F{2 if bold else 1} {size} Tf {self.rgb(c)} rg {x:.1f} {self.H - y:.1f} Td ({raw}) Tj ET')

    def paragraph(self, x, y, s, w, size=10, c=0x44545A, lead=14):
        line = ''
        for word in s.split():
            if width(line + ' ' + word, size) > w and line:
                self.text(x, y, line, size, c)
                y += lead
                line = word
            else:
                line = (line + ' ' + word).strip()
        if line:
            self.text(x, y, line, size, c)
            y += lead
        return y

    def rect(self, x, y, w, h, c, r=0):
        if not r:
            self.ops.append(f'{self.rgb(c)} rg {x:.1f} {self.H - y - h:.1f} {w:.1f} {h:.1f} re f')
            return
        k, b, t = r * .5523, self.H - y - h, self.H - y
        e = x + w
        self.ops.append(
            f'{self.rgb(c)} rg {x + r:.2f} {b:.2f} m {e - r:.2f} {b:.2f} l {e - r + k:.2f} {b:.2f} {e:.2f} {b + r - k:.2f} {e:.2f} {b + r:.2f} c '
            f'{e:.2f} {t - r:.2f} l {e:.2f} {t - r + k:.2f} {e - r + k:.2f} {t:.2f} {e - r:.2f} {t:.2f} c {x + r:.2f} {t:.2f} l '
            f'{x + r - k:.2f} {t:.2f} {x:.2f} {t - r + k:.2f} {x:.2f} {t - r:.2f} c {x:.2f} {b + r:.2f} l '
            f'{x:.2f} {b + r - k:.2f} {x + r - k:.2f} {b:.2f} {x + r:.2f} {b:.2f} c f')

    def line(self, x1, y1, x2, y2, c, w=1):
        self.ops.append(f'1 J {self.rgb(c)} RG {w} w {x1:.2f} {self.H - y1:.2f} m {x2:.2f} {self.H - y2:.2f} l S')

    def logo(self, x, y, s):
        u = s / 512
        p = lambda n, o: o + n * u
        self.rect(x, y, s, s, 0x14A08F, 118 * u)
        self.line(p(165, x), p(205, y), p(165, x), p(365, y), 0xA3DDD3, 76 * u)
        self.line(p(347, x), p(147, y), p(347, x), p(307, y), 0xA3DDD3, 76 * u)
        self.line(p(160, x), p(160, y), p(352, x), p(352, y), 0x14A08F, 108 * u)
        self.line(p(160, x), p(160, y), p(352, x), p(352, y), 0xFFFFFF, 64 * u)
        for n in (160, 352):
            self.line(p(n, x), p(n, y), p(n, x) + .01, p(n, y), 0xFFFFFF, 112 * u)

    def save(self, path, title):
        out = bytearray(b'%PDF-1.5\n%\xe2\xe3\xcf\xd3\n')
        offsets = []

        def obj(body):
            offsets.append(len(out))
            out.extend(b'%d 0 obj\n' % len(offsets) + body + b'\nendobj\n')

        n = len(self.pages)
        kids = ' '.join(f'{6 + 2 * i} 0 R' for i in range(n))
        obj(b'<< /Type /Catalog /Pages 2 0 R >>')
        obj(f'<< /Type /Pages /Count {n} /Kids [{kids}] >>'.encode())
        for font in (b'Helvetica', b'Helvetica-Bold'):
            obj(b'<< /Type /Font /Subtype /Type1 /Encoding /WinAnsiEncoding /BaseFont /' + font + b' >>')
        obj(b'<< /Title (' + title.encode('cp1252', 'replace') + b') /Creator (Synapse Labs) >>')
        for i, ops in enumerate(self.pages):
            obj(f'<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {self.W} {self.H}] /Contents {7 + 2 * i} 0 R '
                f'/Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> >>'.encode())
            data = zlib.compress('\n'.join(ops).encode('latin-1'))
            obj(f'<< /Length {len(data)} /Filter /FlateDecode >>\nstream\n'.encode() + data + b'\nendstream')
        start = len(out)
        out.extend(b'xref\n0 %d\n0000000000 65535 f \n' % (len(offsets) + 1))
        for o in offsets:
            out.extend(b'%010d 00000 n \n' % o)
        out.extend(b'trailer\n<< /Size %d /Root 1 0 R /Info 5 0 R >>\nstartxref\n%d\n%%%%EOF\n' % (len(offsets) + 1, start))
        path.write_bytes(out)


INK, SOFT, TEAL, LIGHT, RED = 0x1C2628, 0x5E6E73, 0x0A7F7B, 0xEEF6F4, 0xC8443A


def build(folder, first, last, target, german, brand):
    """Creates the PDF. Returns False if nothing was measured in the period."""
    r = analyse(read_rows(folder, first, last))
    if not r['n']:
        return False
    L = lambda de, en: de if german else en

    def number(v, digits=1):
        s = f'{v:,.{digits}f}'
        return s.translate(str.maketrans(',.', '.,')) if german else s

    def span(sec):
        sec = int(sec)
        if sec >= 3600:
            return f'{sec // 3600} h {sec // 60 % 60:02} min'
        return f'{sec // 60} min {sec % 60:02} s' if sec >= 60 else f'{sec} s'

    when = lambda t: t.strftime('%d.%m.%Y %H:%M:%S' if german else '%Y-%m-%d %H:%M:%S')
    day = lambda t: t.strftime('%d.%m.%Y' if german else '%Y-%m-%d')
    outages, provider = r['outages'], [o for o in r['outages'] if not o[2]]
    down = sum((b - a).total_seconds() for a, b, _ in outages)
    reach = 100 * (1 - r['fail'] / r['n'])
    if r['sent'] < r['n']:  # older files did not record loss
        r['lost'] = r['sent'] = 0
    loss = 100 * r['lost'] / r['sent'] if r['sent'] else None
    mean = sum(k * v for k, v in r['latency'].items()) / max(1, sum(r['latency'].values()))
    p95 = percentile(r['latency'], .95)

    pdf = Pdf()
    pdf.rect(0, 0, 595, 96, LIGHT)
    pdf.logo(42, 26, 44)
    pdf.text(100, 47, L('Verbindungsbericht', 'Connection report'), 21, INK, True)
    pdf.text(100, 66, f"{day(r['first'])} {L('bis', 'to')} {day(r['last'])}", 11, SOFT)
    pdf.text(553, 47, brand['name'], 12, TEAL, True, True)
    pdf.text(553, 63, 'Made by Synapse Labs', 9, SOFT, False, True)
    pdf.text(42, 120, L('Name / Kundennummer:', 'Name / customer number:'), 9, SOFT)
    pdf.line(158, 122, 553, 122, 0xC9D5D4, .6)

    cards = [(L('Erreichbarkeit', 'Availability'), number(reach, 2) + ' %', L('der Tests beantwortet', 'of tests answered')),
             (L('Ausfälle', 'Outages'), str(len(outages)), L('gesamt ', 'total ') + span(down)),
             (L('Paketverlust', 'Packet loss'), number(loss, 2) + ' %' if loss is not None else '–',
              f"{number(r['lost'], 0)} {L('von', 'of')} {number(r['sent'], 0)}" if r['sent'] else L('nicht erfasst', 'not recorded')),
             (L('Antwortzeit', 'Response time'), number(mean, 0) + ' ms',
              (L('95 % unter ', '95% below ') + f'{p95} ms') if p95 is not None else '')]
    for i, (a, b, c) in enumerate(cards):
        x = 42 + i * 130
        pdf.rect(x, 140, 121, 72, LIGHT, 9)
        pdf.text(x + 12, 158, a, 9, SOFT)
        pdf.text(x + 12, 181, b, 18, INK, True)
        pdf.text(x + 12, 199, c, 8, SOFT)

    y = 240
    pdf.text(42, y, L('Einordnung', 'Assessment'), 13, INK, True)
    home = len(outages) - len(provider)
    if outages and not r['router']:
        sentence = L('Der Router beantwortet grundsätzlich keine Pings. Deshalb lässt sich nicht sagen, ob die Ausfälle im Heimnetz oder beim Anbieter lagen.',
                     'The router never responds to pings. It is therefore not possible to say whether the outages were in the home network or at the provider.')
        home = 0
    elif provider:
        sentence = L(f'Bei {len(provider)} von {len(outages)} Ausfällen antwortete der Router im Heimnetz weiter, während beide '
                     'Internetziele nicht erreichbar waren. Das spricht für eine Störung hinter dem Router, also beim Anschluss oder Anbieter.',
                     f'In {len(provider)} of {len(outages)} outages the home router kept responding while both internet targets were '
                     'unreachable. This points to a fault beyond the router, at the line or the provider.')
    elif outages:
        sentence = L('Bei allen Ausfällen antwortete auch der Router nicht. Das spricht eher für ein Problem im Heimnetz als beim Anbieter.',
                     'The router did not respond during any of the outages. This points to the home network rather than the provider.')
    else:
        sentence = L('Im Zeitraum wurde kein Ausfall gemessen.', 'No outage was measured in this period.')
    if home and provider:
        sentence += L(f' Bei {home} weiteren antwortete auch der Router nicht.', f' In {home} more the router did not respond either.')
    if loss is not None and loss >= 1:
        sentence += L(' Der Paketverlust ist erhöht. Ab etwa 1 % machen sich Aussetzer in Spielen und Anrufen bemerkbar.',
                      ' Packet loss is elevated. From about 1% upwards it becomes noticeable in games and calls.')
    y = pdf.paragraph(42, y + 18, sentence, 511) + 12

    pdf.text(42, y, L('Antwortzeit nach Uhrzeit', 'Response time by hour of day'), 13, INK, True)
    pdf.text(553, y, L('Durchschnitt in ms, rot: Stunde mit Fehltests', 'average in ms, red: hour with failed tests'), 8, SOFT, False, True)
    values = {h: v[0] / v[1] for h, v in r['hours'].items() if v[1]}
    peak = max(values.values(), default=1) or 1
    base = y + 96
    for h in range(24):
        x = 42 + h * 21.4
        pdf.rect(x, base, 17, .8, 0xC9D5D4)
        if h in values:
            height = max(2, 62 * values[h] / peak)
            pdf.rect(x, base - height, 17, height, RED if r['hours'][h][2] else 0x35B9A3)
            label = str(round(values[h]))
            pdf.text(x + 8.5 - width(label, 7) / 2, base - height - 3, label, 7, SOFT)
        pdf.text(x + 4.5, base + 11, f'{h:02}', 7, SOFT)
    y = base + 36

    pdf.text(42, y, L('Gemessene Ausfälle', 'Measured outages'), 13, INK, True)
    y += 18

    def table_head(y):
        for x, s in ((42, L('Beginn', 'Start')), (190, L('Ende', 'End')), (338, L('Dauer', 'Duration')), (420, L('Router', 'Router'))):
            pdf.text(x, y, s, 8, SOFT, True)
        pdf.line(42, y + 5, 553, y + 5, 0xC9D5D4, .6)
        return y + 18

    if outages:
        y = table_head(y)
        for a, b, local in outages[:400]:
            if y > 780:
                pdf.add()
                y = table_head(54)
            pdf.text(42, y, when(a), 9)
            pdf.text(190, y, when(b), 9)
            pdf.text(338, y, span((b - a).total_seconds()), 9)
            pdf.text(420, y, L('antwortete nicht', 'no response') if local else L('antwortete weiter', 'kept responding'), 9, SOFT if local else TEAL)
            y += 15
    else:
        pdf.text(42, y, L('Keine', 'None'), 10, SOFT)
        y += 15
    if y > 680:
        pdf.add()
        y = 40
    y += 16
    pdf.text(42, y, L('So wurde gemessen', 'How this was measured'), 13, INK, True)
    links = ', '.join(f"{L('WLAN', 'Wi-Fi') if k == 'WLAN' else k} {s} Mbit/s" for (k, s), _ in r['speeds'].most_common(3))
    method = L(f"{number(r['n'], 0)} Tests in {span(r['seconds'])} Messzeit an {len(r['days'])} Tag(en), etwa alle 2 Sekunden. Verbindung: {links}. "
               'Geprüft werden der Router und zwei unabhängige Internetziele (1.1.1.1 und 8.8.8.8) per Ping, bei fehlender Antwort zusätzlich '
               'per TCP-Verbindung. Als Ausfall zählt, wenn mindestens zwei Tests hintereinander bei allen Zielen scheitern. Zeiten, in denen '
               'der PC aus oder im Standby war, sind nicht enthalten. Der Bericht beruht auf Messungen an einem einzelnen PC und ersetzt keine '
               'offizielle Breitbandmessung.',
               f"{number(r['n'], 0)} tests in {span(r['seconds'])} of measuring time on {len(r['days'])} day(s), about every 2 seconds. Connection: {links}. "
               'The router and two independent internet targets (1.1.1.1 and 8.8.8.8) are tested by ping, and additionally by TCP connection if '
               'they do not respond. An outage is counted when at least two consecutive tests fail for all targets. Periods in which the PC was '
               'off or asleep are not included. The report is based on measurements from a single PC and does not replace an official broadband test.')
    pdf.paragraph(42, y + 18, method, 511, 9, SOFT, 13)
    for i, ops in enumerate(pdf.pages, 1):
        pdf.ops = ops
        pdf.text(42, 818, f"{L('Erstellt am', 'Created on')} {when(datetime.now())}  ·  {brand['name']} {brand['version']}  ·  synapselabs.studio", 8, SOFT)
        pdf.text(553, 818, f'{i} / {len(pdf.pages)}', 8, SOFT, False, True)
    pdf.save(target, L('Verbindungsbericht', 'Connection report'))
    return True
