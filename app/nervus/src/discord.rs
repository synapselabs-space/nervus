//! Shows the connection in the user's Discord profile, only if the switch is on. Talks to the Discord app
//! on this PC through its local pipe. Addresses, provider, network and device names are never part of it.

use crate::state::{Nervus, Snapshot, lock};
use crate::system::key_name;
use chrono::{Local, NaiveDateTime, TimeZone};
use nervus_core::{LinkKind, Status};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::os::windows::io::AsRawHandle;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread::{JoinHandle, Thread};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Pipes::PeekNamedPipe;

/// The Nervus application at Discord. Not a secret.
const CLIENT: &str = "1485782091957407794";

// ---- What is shown ------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    Game,
    Ping,
    Loss,
    Status,
    Link,
    Spikes,
    Awake,
    Keys,
    TopKey,
    Clicks,
    Travel,
    TopApp,
    Traffic,
    Outages,
}

pub const PARTS: [Part; 14] = [
    Part::Game,
    Part::Ping,
    Part::Loss,
    Part::Status,
    Part::Link,
    Part::Spikes,
    Part::Awake,
    Part::Keys,
    Part::TopKey,
    Part::Clicks,
    Part::Travel,
    Part::TopApp,
    Part::Traffic,
    Part::Outages,
];

impl Part {
    /// Sums of a period, not values of this moment.
    fn is_sum(self) -> bool {
        !matches!(self, Part::Game | Part::Ping | Part::Loss | Part::Status | Part::Link | Part::Spikes)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    /// Line of every part, 0 hides it.
    pub lines: [u8; PARTS.len()],
    pub period: usize,
    pub timer: bool,
    pub button: bool,
}

impl Default for Choice {
    fn default() -> Self {
        Self { lines: [1, 1, 1, 2, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0], period: 3, timer: true, button: true }
    }
}

/// The card in the profile. The preview in the window is drawn from the same one that is sent.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub lines: Vec<String>,
    pub image: &'static str,
    pub mood: String,
    /// Unix time the counter starts at.
    pub since: Option<i64>,
    pub button: Option<&'static str>,
    /// Not everything fits at once, so the values take turns.
    pub turns: bool,
}

fn value(s: &Snapshot, part: Part) -> Option<String> {
    let t = s.texts;
    let period = s.options.discord_card.period.min(3);
    let (sum, activity) = (&s.totals[period], &s.activity[period]);
    let join = |text: &str, word: &str| format!("{text} {word}");
    match part {
        Part::Game => s.playing.as_ref().map(|p| p.game.chars().take(60).collect()),
        Part::Spikes => s.playing.as_ref().map(|p| match p.spikes {
            0 => t.pick("No spikes", "Keine Spitzen").into(),
            1 => t.pick("1 spike", "1 Spitze").into(),
            n => join(&t.count(n.into()), t.pick("spikes", "Spitzen")),
        }),
        Part::Ping => {
            let last = s.samples.last()?.at;
            let recent: Vec<u32> = s.samples.iter().filter(|x| last - x.at < 30.0).filter_map(|x| x.latency).collect();
            Some(format!("Ping {}", t.ms((!recent.is_empty()).then(|| (recent.iter().sum::<u32>() as f64 / recent.len() as f64).round() as u32))))
        }
        Part::Loss => {
            let digits = usize::from(s.loss < 10.0 && s.loss >= 0.05);
            (!s.samples.is_empty()).then(|| format!("{} % {}", t.decimal(s.loss, digits), t.pick("loss", "Verlust")))
        }
        Part::Status => Some(t.status(s).into()),
        Part::Link => (s.link.kind != LinkKind::Offline && s.link.mbit > 0).then(|| join(t.link(s.link.kind), &t.rate(s.link.mbit))),
        Part::Awake => (sum.awake >= 60.0).then(|| {
            let minutes = sum.awake as u64 / 60;
            match minutes {
                0..60 => format!("PC {minutes} min"),
                60..600 => format!("PC {} h {} min", minutes / 60, minutes % 60),
                _ => format!("PC {} h", t.count(minutes / 60)),
            }
        }),
        Part::Keys => (!activity.keys.is_empty()).then(|| join(&t.count(activity.presses()), t.pick("key presses", "Tastendrücke"))),
        Part::TopKey => activity.top_keys().first().map(|(key, _)| join(t.pick("Most used key", "Häufigste Taste"), &key_name(*key, t))),
        Part::Clicks => (activity.all_clicks() > 0).then(|| join(&t.count(activity.all_clicks()), t.pick("clicks", "Klicks"))),
        Part::Travel => (activity.travel > 0.0).then(|| join(t.pick("Mouse", "Maus"), &t.distance(activity.travel, s.options.dpi))),
        Part::TopApp => activity.top_apps().first().map(|(app, _)| format!("{} {}", t.pick("Mostly in", "Meistens in"), app.chars().take(40).collect::<String>())),
        Part::Traffic => (sum.down + sum.up > 0).then(|| join(&t.bytes(sum.down + sum.up), t.pick("transferred", "übertragen"))),
        Part::Outages => Some(t.outages(sum.outages)),
    }
}

/// Whether there is something to show for this part right now.
pub fn has_value(s: &Snapshot, part: Part) -> bool {
    value(s, part).is_some()
}

/// Parts of a line in groups that fit next to each other.
fn groups(s: &Snapshot, line: u8) -> Vec<(bool, String)> {
    let mut groups: Vec<(bool, String)> = Vec::new();
    for (part, place) in PARTS.into_iter().zip(s.options.discord_card.lines) {
        let Some(text) = value(s, part).filter(|_| place == line) else { continue };
        match groups.last_mut() {
            Some((sum, list)) if *sum == part.is_sum() && list.chars().count() + text.chars().count() + 5 <= 40 => {
                list.push_str("  ·  ");
                list.push_str(&text);
            }
            _ => groups.push((part.is_sum(), text)),
        }
    }
    groups
}

pub fn card(s: &Snapshot) -> Card {
    let (t, choice) = (s.texts, &s.options.discord_card);
    let mut turns = false;
    let mut lines = Vec::new();
    if s.paused {
        lines.push(t.pick("Monitoring paused", "Messung pausiert").into());
    } else {
        for line in [1, 2] {
            let groups = groups(s, line);
            turns |= groups.len() > 1;
            // The groups take turns every 15 seconds.
            if let Some((sum, text)) = groups.get((s.now / 15.0) as usize % groups.len().max(1)) {
                let period = if *sum { format!("  ·  {}", t.period(choice.period)) } else { String::new() };
                lines.push(format!("{text}{period}").chars().take(128).collect());
            }
        }
    }
    let calm = s.samples.is_empty() || matches!(s.status, Status::Stable | Status::PingFiltered | Status::OneTargetSilent);
    let game = s.playing.as_ref().filter(|_| choice.lines[0] != 0);
    let start = game.and_then(|p| NaiveDateTime::parse_from_str(&p.start, "%Y-%m-%d %H:%M:%S").ok()).and_then(|at| Local.from_local_datetime(&at).earliest());
    Card {
        lines,
        image: if s.paused { "paused" } else if calm { "good" } else { "warn" },
        mood: t.status(s).into(),
        since: choice.timer.then(|| start.map_or(s.opened, |at| at.timestamp())),
        button: choice.button.then(|| t.pick("Get Nervus", "Nervus holen")),
        turns,
    }
}

impl Card {
    /// The message for Discord. Older versions do not know the newer fields, `plain` leaves them out.
    fn message(&self, plain: bool) -> Value {
        let mut card = json!({"assets": {
            "large_image": "nervus", "large_text": "Nervus · Made by Synapse Labs",
            "small_image": self.image, "small_text": self.mood,
        }});
        if !plain {
            card["name"] = "Nervus".into();
            card["type"] = 3.into();
        }
        if let Some(line) = self.lines.first() {
            card["details"] = line.as_str().into();
            if !plain {
                card["status_display_type"] = 2.into();
            }
        }
        if let Some(line) = self.lines.get(1) {
            card["state"] = line.as_str().into();
        }
        if let Some(since) = self.since {
            card["timestamps"] = json!({ "start": since });
        }
        if let Some(label) = self.button {
            card["buttons"] = json!([{"label": label, "url": crate::WEBSITE}]);
        }
        card
    }
}

// ---- Connection to the Discord app --------------------------------------------------------------

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;

fn lost(why: &str) -> Error {
    Error::new(ErrorKind::ConnectionAborted, why)
}

struct Pipe {
    file: File,
    plain: bool,
    count: u64,
}

impl Pipe {
    fn connect(pipe: &str) -> Option<Self> {
        (0..10).find_map(|i| {
            let file = File::options().read(true).write(true).open(format!("{pipe}{i}")).ok()?;
            let mut pipe = Self { file, plain: false, count: 0 };
            pipe.send(HANDSHAKE, &json!({"v": 1, "client_id": CLIENT})).ok()?;
            let answer = pipe.answer(None).ok()?;
            (answer["evt"] == "READY").then_some(pipe)
        })
    }

    /// Shows a card, `None` removes it.
    fn set(&mut self, card: Option<&Card>) -> Result<()> {
        loop {
            self.count += 1;
            let nonce = self.count.to_string();
            let activity = card.map_or(Value::Null, |c| c.message(self.plain));
            self.send(FRAME, &json!({"cmd": "SET_ACTIVITY", "args": {"pid": std::process::id(), "activity": activity}, "nonce": nonce}))?;
            if self.answer(Some(&nonce))?["evt"] != "ERROR" {
                return Ok(());
            }
            if self.plain || card.is_none() {
                return Err(lost("rejected"));
            }
            self.plain = true;
        }
    }

    fn send(&mut self, kind: u32, body: &Value) -> Result<()> {
        let body = body.to_string();
        let mut frame = Vec::with_capacity(8 + body.len());
        frame.extend(kind.to_le_bytes());
        frame.extend((body.len() as u32).to_le_bytes());
        frame.extend(body.as_bytes());
        self.file.write_all(&frame)
    }

    fn waiting(&self) -> Result<u32> {
        let mut size = 0;
        unsafe { PeekNamedPipe(HANDLE(self.file.as_raw_handle()), None, 0, None, Some(&mut size), None) }.map_err(|_| lost("closed"))?;
        Ok(size)
    }

    /// Reads without ever waiting longer than `until`, Discord may hang.
    fn bytes(&mut self, n: usize, until: Instant) -> Result<Vec<u8>> {
        let mut data = vec![0; n];
        let mut at = 0;
        while at < n {
            let ready = self.waiting()? as usize;
            if ready > 0 {
                at += self.file.read(&mut data[at..n.min(at + ready)])?;
            } else if Instant::now() > until {
                return Err(lost("timeout"));
            } else {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        Ok(data)
    }

    fn read(&mut self, until: Instant) -> Result<Option<Value>> {
        let head = self.bytes(8, until)?;
        let number = |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
        let (kind, size) = (number(0), number(4));
        if size > 1 << 20 {
            return Err(lost("bad frame"));
        }
        let body = serde_json::from_slice(&self.bytes(size as usize, until)?).unwrap_or(Value::Null);
        match kind {
            CLOSE => Err(lost("closed by Discord")),
            PING => self.send(PONG, &body).map(|()| None),
            FRAME => Ok(Some(body)),
            _ => Ok(None),
        }
    }

    fn answer(&mut self, nonce: Option<&str>) -> Result<Value> {
        let until = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some(body) = self.read(until)?
                && nonce.is_none_or(|n| body["nonce"] == n)
            {
                return Ok(body);
            }
        }
    }

    /// Answers what Discord sent in the meantime and notices if it was closed.
    fn listen(&mut self) -> Result<()> {
        while self.waiting()? > 0 {
            self.read(Instant::now() + Duration::from_secs(1))?;
        }
        Ok(())
    }
}

static CONNECTED: AtomicBool = AtomicBool::new(false);
static WORKER: Mutex<Option<Thread>> = Mutex::new(None);
/// Counts changes of the choice, so a change made while a card is on its way is not missed.
static CHANGES: AtomicU32 = AtomicU32::new(0);
static LEAVING: OnceLock<()> = OnceLock::new();

pub fn connected() -> bool {
    CONNECTED.load(Ordering::Relaxed)
}

/// Call after every change of the options. The thread only exists while the switch is on.
pub fn sync(shared: &'static Mutex<Nervus>) -> Option<JoinHandle<()>> {
    let on = lock(shared).options().discord;
    CHANGES.fetch_add(1, Ordering::Relaxed);
    let mut worker = WORKER.lock().ok()?;
    if let Some(thread) = worker.as_ref() {
        thread.unpark();
        return None;
    }
    if !on {
        return None;
    }
    let handle = std::thread::Builder::new().name("discord".into()).stack_size(256 * 1024).spawn(|| work(shared)).ok()?;
    *worker = Some(handle.thread().clone());
    Some(handle)
}

/// Takes the card away before Nervus ends.
pub fn leave() {
    let _ = LEAVING.set(());
    let Some(thread) = WORKER.lock().ok().and_then(|w| w.clone()) else { return };
    thread.unpark();
    let start = Instant::now();
    while connected() && start.elapsed() < Duration::from_millis(400) {
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn work(shared: &Mutex<Nervus>) {
    let mut pipe: Option<Pipe> = None;
    let mut shown = None;
    loop {
        let snapshot = lock(shared).snapshot();
        let changes = CHANGES.load(Ordering::Relaxed);
        if !snapshot.options.discord || LEAVING.get().is_some() {
            if let Some(pipe) = &mut pipe {
                let _ = pipe.set(None);
            }
            CONNECTED.store(false, Ordering::Relaxed);
            let Ok(mut worker) = WORKER.lock() else { return };
            // Switched on again in this very moment: keep going.
            if LEAVING.get().is_none() && lock(shared).options().discord {
                continue;
            }
            *worker = None;
            return;
        }
        let card = card(&snapshot);
        match &mut pipe {
            None => {
                pipe = Pipe::connect(r"\\.\pipe\discord-ipc-");
                shown = None;
            }
            Some(p) => {
                if p.listen().is_err() {
                    pipe = None;
                }
            }
        }
        if let Some(p) = &mut pipe
            && shown.as_ref() != Some(&card)
        {
            match p.set(Some(&card)) {
                Ok(()) => shown = Some(card),
                Err(_) => pipe = None,
            }
        }
        CONNECTED.store(pipe.is_some(), Ordering::Relaxed);
        // Discord allows five updates in 20 seconds. A changed choice shows up after four of them.
        let sent = Instant::now();
        let next = Duration::from_secs_f64(15.2 - snapshot.now % 15.0);
        loop {
            let hurry = LEAVING.get().is_some() || CHANGES.load(Ordering::Relaxed) != changes;
            let wait = if LEAVING.get().is_some() { Duration::ZERO } else if hurry { next.min(Duration::from_millis(4200)) } else { next };
            let Some(left) = wait.checked_sub(sent.elapsed()).filter(|d| !d.is_zero()) else { break };
            std::thread::park_timeout(left);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::example;

    #[test]
    fn the_card_shows_what_was_chosen() {
        let mut s = example(false);
        let c = card(&s);
        assert_eq!(c.lines, ["Ping 24 ms  ·  0 % loss", "Connection stable  ·  LAN 1 Gbit/s"]);
        assert_eq!((c.image, c.button, c.turns, c.since), ("good", Some("Get Nervus"), false, Some(s.opened)));
        s.options.discord_card.lines = [0, 2, 0, 0, 0, 0, 1, 1, 0, 1, 1, 0, 0, 0];
        s.now = 0.0;
        let first = card(&s);
        assert!(first.turns && first.lines[0].ends_with("All time"), "{first:?}");
        s.now = 15.0;
        assert_ne!(card(&s).lines[0], first.lines[0]);
        assert!(card(&s).message(true).get("type").is_none());
        s.paused = true;
        assert_eq!((card(&s).lines.len(), card(&s).image), (1, "paused"));
    }

    /// A stand-in for the Discord app at the other end of the pipe.
    #[test]
    fn talks_to_the_pipe() {
        use windows::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
        use windows::Win32::System::Pipes::*;
        use windows::core::HSTRING;
        use std::os::windows::io::FromRawHandle;
        let name = format!(r"\\.\pipe\nervus-test-{}-", std::process::id());
        let server = unsafe { CreateNamedPipeW(&HSTRING::from(format!("{name}0")), PIPE_ACCESS_DUPLEX, PIPE_TYPE_BYTE, 1, 65536, 65536, 0, None) };
        assert!(!server.is_invalid());
        let file = unsafe { File::from_raw_handle(server.0) };
        let discord = std::thread::spawn(move || {
            unsafe {
                let _ = ConnectNamedPipe(HANDLE(file.as_raw_handle()), None);
            }
            let mut d = Pipe { file, plain: false, count: 0 };
            let soon = || Instant::now() + Duration::from_secs(5);
            let head = d.bytes(8, soon()).unwrap();
            let hello: Value = serde_json::from_slice(&d.bytes(head[4] as usize, soon()).unwrap()).unwrap();
            d.send(FRAME, &json!({"evt": "READY"})).unwrap();
            let refused = d.read(soon()).unwrap().unwrap();
            d.send(FRAME, &json!({"evt": "ERROR", "nonce": refused["nonce"]})).unwrap();
            let taken = d.read(soon()).unwrap().unwrap();
            d.send(PING, &json!({"x": 1})).unwrap();
            d.send(FRAME, &json!({"evt": null, "nonce": taken["nonce"]})).unwrap();
            let pong = d.bytes(8, soon()).unwrap()[0];
            (hello, refused, taken, pong)
        });
        let mut pipe = Pipe::connect(&name).expect("connection");
        pipe.set(Some(&card(&example(false)))).unwrap();
        let (hello, refused, taken, pong) = discord.join().unwrap();
        assert_eq!(hello["client_id"], CLIENT);
        assert_eq!(refused["args"]["activity"]["type"], 3);
        assert!(taken["args"]["activity"].get("type").is_none());
        assert_eq!(taken["args"]["activity"]["details"], "Ping 24 ms  ·  0 % loss");
        assert_eq!(u32::from(pong), PONG);
        assert!(pipe.set(None).is_err(), "Discord is gone");
    }
}
