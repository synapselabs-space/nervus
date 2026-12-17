//! How the connection was during a game. Only the name of the program and numbers are kept.

use crate::{LinkKind, Round};
use serde::{Deserialize, Serialize};

const NAMES: [(&str, &str); 22] = [
    ("robloxplayerbeta", "Roblox"),
    ("cs2", "Counter-Strike 2"),
    ("valorant-win64-shipping", "VALORANT"),
    ("fortniteclient-win64-shipping", "Fortnite"),
    ("league of legends", "League of Legends"),
    ("r5apex", "Apex Legends"),
    ("r5apex_dx12", "Apex Legends"),
    ("rocketleague", "Rocket League"),
    ("overwatch", "Overwatch 2"),
    ("gta5", "GTA V"),
    ("gta5_enhanced", "GTA V"),
    ("minecraft.windows", "Minecraft"),
    ("rainbowsix", "Rainbow Six Siege"),
    ("dota2", "Dota 2"),
    ("cod", "Call of Duty"),
    ("tslgame", "PUBG"),
    ("rustclient", "Rust"),
    ("escapefromtarkov", "Escape from Tarkov"),
    ("genshinimpact", "Genshin Impact"),
    ("wow", "World of Warcraft"),
    ("fc26", "EA SPORTS FC 26"),
    ("fc25", "EA SPORTS FC 25"),
];
const FOLDERS: [&str; 9] = [
    "\\steamapps\\common\\",
    "\\xboxgames\\",
    "\\riot games\\",
    "\\epic games\\",
    "\\roblox\\versions\\",
    "\\ea games\\",
    "\\ubisoft game launcher\\games\\",
    "\\gog galaxy\\games\\",
    "\\fivem\\",
];
const TOOLS: [&str; 15] = [
    "launcher",
    "riotclient",
    "steamwebhelper",
    "crash",
    "studio",
    "overlay",
    "setup",
    "install",
    "update",
    "easyanticheat",
    "wallpaper",
    "unrealeditor",
    "blender",
    "obs64",
    "soundpad",
];
/// Shorter rounds are not kept.
const SHORTEST: f64 = 180.0;
/// The game may be in the background for this long without ending the session.
const PAUSE: f64 = 120.0;

/// Name to show if the program looks like a game.
pub fn game_name(path: &str) -> Option<String> {
    let file = path.rsplit('\\').next().unwrap_or(path);
    let name = file.get(..file.len().saturating_sub(4)).filter(|_| file.to_lowercase().ends_with(".exe")).unwrap_or(file);
    let (low, exe) = (path.to_lowercase(), name.to_lowercase());
    if let Some((_, known)) = NAMES.iter().find(|(n, _)| *n == exe) {
        return Some((*known).into());
    }
    if exe == "javaw" && low.contains("minecraft") {
        return Some("Minecraft".into());
    }
    if exe.starts_with("fivem") && exe.contains("gtaprocess") {
        return Some("FiveM".into());
    }
    let game = !TOOLS.iter().any(|t| exe.contains(t)) && FOLDERS.iter().any(|f| low.contains(f));
    game.then(|| name.into())
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub game: String,
    /// Local time, `2026-12-17 14:03:09`.
    pub start: String,
    pub seconds: f64,
    pub link: LinkKind,
    pub rounds: u64,
    pub latency_sum: u64,
    pub latency_max: u32,
    pub spikes: u32,
    /// Where the spikes probably came from: home network, busy line, internet.
    pub home: u32,
    pub busy: u32,
    pub route: u32,
    pub lost: u64,
    pub sent: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    AllGood,
    LossOnly,
    Wifi,
    Home,
    Busy,
    Route,
}

impl Session {
    pub fn average(&self) -> Option<u64> {
        (self.rounds > 0).then(|| (self.latency_sum + self.rounds / 2) / self.rounds)
    }

    pub fn cause(&self) -> Cause {
        if self.spikes == 0 {
            return if self.sent > 0 && self.lost * 50 >= self.sent { Cause::LossOnly } else { Cause::AllGood };
        }
        match self.home.max(self.busy).max(self.route) {
            most if most == self.home && self.link == LinkKind::Wifi => Cause::Wifi,
            most if most == self.home => Cause::Home,
            most if most == self.busy => Cause::Busy,
            _ => Cause::Route,
        }
    }
}

#[derive(Debug, Default)]
pub struct Tracker {
    current: Option<Session>,
    seen: f64,
    bad: bool,
    router_answered: bool,
}

impl Tracker {
    /// The game that is being played right now.
    pub fn playing(&self, now: f64) -> Option<&Session> {
        self.current.as_ref().filter(|_| now - self.seen < 30.0)
    }

    /// One round of tests. Returns a session once it is over.
    #[allow(clippy::too_many_arguments)]
    pub fn sample(&mut self, now: f64, stamp: &str, game: Option<String>, round: &Round, mbit: (f64, f64), lost: u64, sent: u64) -> Option<Session> {
        let over = self.current.as_ref().is_some_and(|s| game.as_ref().is_some_and(|g| *g != s.game) || now - self.seen > PAUSE);
        let done = if over { self.finish() } else { None };
        let Some(game) = game else { return done };
        let s = self.current.get_or_insert_with(|| {
            self.seen = now;
            self.bad = false;
            self.router_answered = false;
            Session { game, start: stamp.into(), link: round.link.kind, ..Session::default() }
        });
        s.seconds += (now - self.seen).clamp(0.0, 10.0);
        self.seen = now;
        s.lost += lost;
        s.sent += sent;
        let latency = round.latency();
        let usual = if s.rounds >= 10 { Some(s.latency_sum as f64 / s.rounds as f64) } else { None };
        let bad = latency.is_none_or(|ms| usual.is_some_and(|usual| f64::from(ms) >= (usual + 30.0).max(50.0)));
        if bad && !self.bad {
            s.spikes += 1;
            // A router that never answered says nothing, so only a change counts as a problem at home.
            let silent = round.router.is_none() && self.router_answered;
            if round.router.is_some_and(|ms| ms > 20) || silent || round.link.kind == LinkKind::Offline {
                s.home += 1;
            } else if mbit.0 > 25.0 || mbit.1 > 8.0 {
                s.busy += 1;
            } else {
                s.route += 1;
            }
        }
        self.bad = bad;
        self.router_answered |= round.router.is_some();
        if let Some(ms) = latency {
            s.rounds += 1;
            s.latency_sum += u64::from(ms);
            s.latency_max = s.latency_max.max(ms);
        }
        done
    }

    pub fn finish(&mut self) -> Option<Session> {
        self.current.take().filter(|s| s.seconds >= SHORTEST)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Link;

    #[test]
    fn games_are_told_from_tools() {
        let name = |path: &str| game_name(path);
        assert_eq!(name(r"C:\Riot Games\VALORANT\live\VALORANT-Win64-Shipping.exe").as_deref(), Some("VALORANT"));
        assert_eq!(name(r"D:\SteamLibrary\steamapps\common\Hades\Hades.exe").as_deref(), Some("Hades"));
        assert_eq!(name(r"C:\Users\x\AppData\Local\FiveM\FiveM.app\data\FiveM_b3258_GTAProcess.exe").as_deref(), Some("FiveM"));
        assert_eq!(name(r"C:\Riot Games\Riot Client\RiotClientServices.exe"), None);
        assert_eq!(name(r"C:\Windows\notepad.exe"), None);
        assert_eq!(name(""), None);
        assert_eq!(name("ü.x"), None);
    }

    fn round(latency: Option<u32>, router: Option<u32>) -> Round {
        Round { link: Link { kind: LinkKind::Wifi, ..Link::default() }, router, targets: [latency, None], ..Round::default() }
    }

    fn play(t: &mut Tracker, from: f64, rounds: usize, r: &Round, mbit: (f64, f64)) -> f64 {
        (0..rounds).fold(from, |now, _| {
            assert_eq!(t.sample(now, "2026-12-17 20:00:00", Some("Rust".into()), r, mbit, 0, 2), None);
            now + 2.0
        })
    }

    #[test]
    fn a_session_knows_its_spikes_and_their_cause() {
        let mut t = Tracker::default();
        let calm = round(Some(20), Some(2));
        let mut now = play(&mut t, 0.0, 60, &calm, (1.0, 1.0));
        now = play(&mut t, now, 3, &round(Some(120), Some(60)), (1.0, 1.0));
        now = play(&mut t, now, 10, &calm, (1.0, 1.0));
        now = play(&mut t, now, 1, &round(Some(90), None), (1.0, 1.0));
        now = play(&mut t, now, 10, &calm, (1.0, 1.0));
        now = play(&mut t, now, 1, &round(None, Some(2)), (80.0, 1.0));
        now = play(&mut t, now, 10, &calm, (1.0, 1.0));
        assert!(t.playing(now).is_some());
        // A short look at another window does not end it, a long one does.
        assert_eq!(t.sample(now + 100.0, "", None, &calm, (0.0, 0.0), 0, 2), None);
        let s = t.sample(now + 130.0, "", None, &calm, (0.0, 0.0), 0, 2).unwrap();
        assert_eq!((s.spikes, s.home, s.busy, s.route), (3, 2, 1, 0));
        assert_eq!((s.cause(), s.latency_max, s.rounds), (Cause::Wifi, 120, 94));
        assert!(t.playing(now + 130.0).is_none());
    }

    #[test]
    fn short_sessions_are_dropped_and_another_game_starts_a_new_one() {
        let mut t = Tracker::default();
        let calm = round(Some(20), None);
        let now = play(&mut t, 0.0, 20, &calm, (0.0, 0.0));
        assert_eq!(t.sample(now, "", Some("Other".into()), &calm, (0.0, 0.0), 0, 2), None);
        assert_eq!(t.playing(now).unwrap().game, "Other");
        assert_eq!(Session { sent: 100, lost: 2, ..Session::default() }.cause(), Cause::LossOnly);
        assert_eq!(Session::default().cause(), Cause::AllGood);
    }
}
