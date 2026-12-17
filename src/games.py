# Summarises connection quality per game session. Only the program name and numbers are stored.
import os

NAMES = {
    'robloxplayerbeta': 'Roblox', 'cs2': 'Counter-Strike 2', 'valorant-win64-shipping': 'VALORANT',
    'fortniteclient-win64-shipping': 'Fortnite', 'league of legends': 'League of Legends', 'r5apex': 'Apex Legends',
    'r5apex_dx12': 'Apex Legends', 'rocketleague': 'Rocket League', 'overwatch': 'Overwatch 2', 'gta5': 'GTA V',
    'gta5_enhanced': 'GTA V', 'minecraft.windows': 'Minecraft', 'rainbowsix': 'Rainbow Six Siege', 'dota2': 'Dota 2',
    'cod': 'Call of Duty', 'tslgame': 'PUBG', 'rustclient': 'Rust', 'escapefromtarkov': 'Escape from Tarkov',
    'genshinimpact': 'Genshin Impact', 'wow': 'World of Warcraft', 'fc26': 'EA SPORTS FC 26', 'fc25': 'EA SPORTS FC 25',
}
FOLDERS = ('\\steamapps\\common\\', '\\xboxgames\\', '\\riot games\\', '\\epic games\\', '\\roblox\\versions\\',
           '\\ea games\\', '\\ubisoft game launcher\\games\\', '\\gog galaxy\\games\\', '\\fivem\\')
TOOLS = ('launcher', 'riotclient', 'steamwebhelper', 'crash', 'studio', 'overlay', 'setup', 'install', 'update',
         'easyanticheat', 'wallpaper', 'unrealeditor', 'blender', 'obs64', 'soundpad')
MIN_SECONDS = 180
PAUSE = 120


def game_name(path):
    """Display name if the program looks like a game, otherwise ''."""
    low = path.lower()
    exe = os.path.basename(low)
    exe = exe[:-4] if exe.endswith('.exe') else exe
    if exe in NAMES:
        return NAMES[exe]
    if exe == 'javaw' and 'minecraft' in low:
        return 'Minecraft'
    if exe.startswith('fivem') and 'gtaprocess' in exe:
        return 'FiveM'
    if any(t in exe for t in TOOLS) or not any(f in low for f in FOLDERS):
        return ''
    return os.path.basename(path)[:-4]


class Tracker:
    def __init__(self, sessions=None):
        self.sessions = sessions or []
        self.current = None
        self.seen = 0

    def sample(self, now, stamp, game, kind, net, router, down, up, lost, sent):
        """One measurement. Returns a session once it is finished."""
        done = None
        if self.current and (game and game != self.current['game'] or now - self.seen > PAUSE):
            done = self.finish()
        if not game:
            return done
        s = self.current
        if not s:
            s = self.current = {'game': game, 'start': stamp, 'kind': kind, 'n': 0, 'sum': 0, 'max': 0, 'spikes': 0,
                                'home': 0, 'load': 0, 'path': 0, 'lost': 0, 'sent': 0, 'seconds': 0.0,
                                '_bad': False, '_router': False}
            self.seen = now
        s['seconds'] += min(10, max(0, now - self.seen))
        self.seen = now
        s['end'] = stamp
        s['lost'] += lost
        s['sent'] += sent
        average = s['sum'] / s['n'] if s['n'] >= 10 else None
        bad = net < 0 or average is not None and net >= max(50, average + 30)
        if bad and not s['_bad']:
            s['spikes'] += 1
            # A router that never answered says nothing, so only a change counts as a home problem.
            if router > 20 or router < 0 and s['_router'] or kind == 'Offline':
                s['home'] += 1
            elif down > 25 or up > 8:
                s['load'] += 1
            else:
                s['path'] += 1
        s['_bad'] = bad
        s['_router'] = s['_router'] or router >= 0
        if net >= 0:
            s['n'] += 1
            s['sum'] += net
            s['max'] = max(s['max'], net)
        return done

    def finish(self):
        s, self.current = self.current, None
        if not s or s['seconds'] < MIN_SECONDS:
            return None
        s = {k: v for k, v in s.items() if not k.startswith('_')}
        s['seconds'] = round(s['seconds'])
        self.sessions.insert(0, s)
        del self.sessions[300:]
        return s


def cause(s):
    """Most likely reason. Uses German source texts, translated when shown."""
    if not s['spikes']:
        return 'Verlust ohne Spitzen' if s['sent'] and s['lost'] / s['sent'] >= .02 else 'Alles ruhig'
    best = max(('home', 'load', 'path'), key=lambda k: s[k])
    return {'home': 'WLAN oder Router' if s['kind'] == 'WLAN' else 'Heimnetz', 'load': 'Leitung ausgelastet',
            'path': 'Internetweg'}[best]
