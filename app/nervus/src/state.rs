//! What Nervus knows right now, and the thread that keeps measuring.

use crate::discord::Choice;
use crate::net;
use crate::speed::{Live, Speed, Stage};
use crate::store::{Entry, Point, Rhythm, Store};
use crate::system::{self, Counts};
use crate::texts::Texts;
use crate::update::Update;
use chrono::{Datelike, Days, Local, NaiveDate, Timelike};
use nervus_core::activity::Activity;
use nervus_core::games::{Session, Tracker, game_name};
use nervus_core::journal::Journal;
use nervus_core::{Event, LinkKind, Limits, Link, Method, Monitor, Rule, Sample, Status, Totals};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

const ROUND: f64 = 1.95;
const SAVE_EVERY: f64 = 30.0;
const EVENTS: usize = 1000;
/// Seconds until Nervus looks for a new version: after the start, after that, and when it did not work.
const FIRST_LOOK: f64 = 60.0;
const NEXT_LOOK: f64 = 12.0 * 3600.0;
const LOOK_AGAIN: f64 = 3600.0;
/// Measurements for the report are kept for a little more than a year.
const KEEP_DAYS: u64 = 400;

/// Everything that can be switched. Whatever records something is off until the user wants it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub alerts: bool,
    pub updates: bool,
    pub games: bool,
    pub apps: bool,
    pub keys: bool,
    pub mouse: bool,
    pub discord: bool,
    pub discord_card: Choice,
    pub dpi: u32,
    /// Download the contract promises in Mbit/s, 0 is unknown.
    pub plan: u32,
    /// The first page was answered.
    pub ready: bool,
    pub period: usize,
    /// Size of the window and whether it fills the screen.
    pub window: Option<(i32, i32, bool)>,
}

impl Default for Options {
    fn default() -> Self {
        let discord_card = Choice::default();
        Self { alerts: true, updates: true, games: false, apps: false, keys: false, mouse: false, discord: false, discord_card, dpi: 800, plan: 0, ready: false, period: 3, window: None }
    }
}

/// Something for a Windows notification.
pub enum Notice {
    Warning(Rule, u32),
    Played(Session),
}

pub struct Nervus {
    monitor: Monitor,
    journal: Journal,
    tracker: Tracker,
    activity: Activity,
    store: Store,
    /// The day `monitor.totals` and `activity` belong to, and the hour of the journal.
    day: String,
    hour: u32,
    /// Finished days of this week, this month and all time.
    past: [Past; 3],
    /// Today, by hour.
    rhythm: Rhythm,
    /// One point per finished day.
    days: Arc<Vec<Point>>,
    /// Newest first. Shared with the window instead of copied for every picture.
    events: Arc<Vec<Entry>>,
    sessions: Arc<Vec<Session>>,
    speeds: Arc<Vec<Speed>>,
    speed: Live,
    update: Update,
    next_look: f64,
    options: Options,
    german: bool,
    paused: bool,
    last_save: f64,
    clock: (f64, f64),
    opened: i64,
}

#[derive(Default)]
struct Past {
    totals: Totals,
    activity: Activity,
    rhythm: Rhythm,
}

/// Everything the window shows.
#[derive(Clone)]
pub struct Snapshot {
    pub texts: Texts,
    /// Seconds the PC was awake, for everything that takes turns.
    pub now: f64,
    /// Unix time Nervus was started.
    pub opened: i64,
    pub paused: bool,
    pub status: Status,
    pub method: Method,
    pub latency: Option<u32>,
    pub router: Option<u32>,
    pub link: Link,
    pub wifi_signal: Option<u32>,
    pub loss: f64,
    pub jitter: f64,
    pub down_mbit: f64,
    pub up_mbit: f64,
    pub samples: Vec<Sample>,
    /// A limit that is exceeded at the moment.
    pub warning: Option<(Rule, u32)>,
    /// Today, this week, this month, all time.
    pub totals: [Totals; 4],
    pub activity: [Arc<Activity>; 4],
    pub rhythm: [Rhythm; 4],
    /// First day of each of these periods.
    pub starts: [String; 4],
    pub days: Arc<Vec<Point>>,
    pub events: Arc<Vec<Entry>>,
    pub sessions: Arc<Vec<Session>>,
    pub speeds: Arc<Vec<Speed>>,
    /// The speed test that is running, or the last one since the start.
    pub speed: Live,
    pub update: Update,
    pub playing: Option<Session>,
    pub limits: Limits,
    pub options: Options,
    pub autostart: bool,
    pub uptime: f64,
}

static LOG: OnceLock<PathBuf> = OnceLock::new();

/// Problems end up in errors.txt next to the data.
pub fn log_into(folder: &Path) {
    let _ = LOG.set(folder.join("errors.txt"));
    std::panic::set_hook(Box::new(|info| report("panic", info)));
}

pub fn report(what: &str, error: impl std::fmt::Display) {
    use std::io::Write;
    let Some(path) = LOG.get() else { return };
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{}  {what}: {error}", stamp());
    }
}

/// A panic in one thread must not stop the others from working.
pub fn lock(shared: &Mutex<Nervus>) -> MutexGuard<'_, Nervus> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

fn stamp() -> String {
    Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// First day of the week, the month and of everything.
fn period_starts(today: NaiveDate) -> [String; 3] {
    let week = today - Days::new(u64::from(today.weekday().num_days_from_monday()));
    let month = today.with_day(1).unwrap_or(today);
    [week.to_string(), month.to_string(), String::new()]
}

impl Nervus {
    pub fn open(store: Store) -> rusqlite::Result<Self> {
        let limits = store.setting("limits")?.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let options = store.setting("options")?.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let german = match store.setting("language")? {
            Some(language) => language == "de",
            None => net::windows_is_german(),
        };
        let now = net::awake();
        let mut nervus = Self {
            monitor: Monitor::new(limits, now),
            journal: Journal::default(),
            tracker: Tracker::default(),
            activity: Activity::default(),
            events: Arc::new(store.events(EVENTS as u32)?),
            sessions: Arc::new(store.sessions()?),
            speeds: Arc::new(store.speeds("", "9")?),
            speed: Live::default(),
            update: Update::default(),
            next_look: now + FIRST_LOOK,
            store,
            day: String::new(),
            hour: 0,
            past: Default::default(),
            rhythm: Rhythm::default(),
            days: Arc::default(),
            options,
            german,
            paused: false,
            last_save: now,
            clock: (now, net::uptime()),
            opened: Local::now().timestamp(),
        };
        nervus.change_day()?;
        Ok(nervus)
    }

    pub fn save(&mut self) {
        let saved = self
            .store
            .save_day(&self.day, &self.monitor.totals, &self.activity)
            .and_then(|()| self.store.save_hour(&self.day, self.hour, &self.journal.hour))
            .and_then(|()| self.store.rhythm(&self.day, &self.day))
            .map(|rhythm| self.rhythm = rhythm);
        if let Err(e) = saved {
            report("saving the day", e);
        }
        self.last_save = net::awake();
    }

    fn change_day(&mut self) -> rusqlite::Result<()> {
        let now = Local::now();
        let today = now.date_naive();
        self.day = today.to_string();
        self.hour = now.hour();
        self.store.forget_before(&(today - Days::new(KEEP_DAYS)).to_string())?;
        (self.monitor.totals, self.activity) = self.store.day(&self.day)?;
        self.journal.hour = self.store.hour(&self.day, self.hour)?;
        self.rhythm = self.store.rhythm(&self.day, &self.day)?;
        self.days = Arc::new(self.store.points(&self.day)?);
        let yesterday = (today - Days::new(1)).to_string();
        for (past, first) in self.past.iter_mut().zip(period_starts(today)) {
            let (totals, activity) = self.store.sum(&first, &self.day)?;
            *past = Past { totals, activity, rhythm: self.store.rhythm(&first, &yesterday)? };
        }
        Ok(())
    }

    /// Runs before every round: new day, standby, time awake, the program in front.
    /// Returns the game that is being played.
    fn tick(&mut self) -> Option<String> {
        let now = Local::now();
        if now.date_naive().to_string() != self.day {
            self.save();
            if let Err(e) = self.change_day() {
                report("reading the new day", e);
            }
        } else if now.hour() != self.hour {
            self.save();
            self.hour = now.hour();
            self.journal.hour = self.store.hour(&self.day, self.hour).unwrap_or_default();
        }
        let (awake, uptime) = (net::awake(), net::uptime());
        let passed = awake - self.clock.0;
        let standby = (uptime - self.clock.1) - passed;
        self.clock = (awake, uptime);
        self.monitor.totals.awake += passed.clamp(0.0, 60.0);
        if standby > 5.0 {
            self.monitor.resume(awake);
        }
        if awake - self.last_save >= SAVE_EVERY {
            self.save();
        }
        if self.paused || !(self.options.games || self.options.apps) {
            return None;
        }
        let path = system::foreground()?;
        if self.options.apps && passed < 10.0 {
            let name = system::program_name(&path);
            match self.activity.apps.get_mut(name) {
                Some(seconds) => *seconds += passed,
                None => drop(self.activity.apps.insert(name.into(), passed)),
            }
        }
        game_name(&path).filter(|_| self.options.games)
    }

    /// Takes over the results of a round.
    fn learn(&mut self, round: nervus_core::Round, game: Option<String>) -> Vec<Notice> {
        let (now, at) = (net::awake(), stamp());
        let numbers = |t: &Totals| (t.rounds, t.lost as i64, t.sent as i64);
        let before = numbers(&self.monitor.totals);
        self.monitor.update(round, now);
        let after = numbers(&self.monitor.totals);
        for event in self.monitor.take_events() {
            self.log(event);
        }
        let warnings = self.monitor.take_notices().into_iter().map(|(rule, value)| Notice::Warning(rule, value));
        let mut notices: Vec<_> = warnings.filter(|_| self.options.alerts).collect();
        // Rounds while the network is still starting do not count.
        if after.0 > before.0 {
            let (lost, sent) = (after.1 - before.1, after.2 - before.2);
            let m = &self.monitor;
            if let Some(outage) = self.journal.add(&m.last, lost, sent, now, &at)
                && let Err(e) = self.store.add_outage(&outage)
            {
                report("saving an outage", e);
            }
            let traffic = (m.down_mbit, m.up_mbit);
            if let Some(session) = self.tracker.sample(now, &at, game, &m.last, traffic, lost.max(0) as u64, sent.max(0) as u64) {
                self.keep_session(&session);
                if self.options.alerts {
                    notices.push(Notice::Played(session));
                }
            }
        }
        notices
    }

    fn keep_session(&mut self, session: &Session) {
        if let Err(e) = self.store.add_session(session) {
            report("saving a game session", e);
        }
        Arc::make_mut(&mut self.sessions).insert(0, session.clone());
    }

    /// The outage that is going on right now, it is not saved yet.
    pub fn open_outage(&self) -> Option<nervus_core::journal::Outage> {
        self.journal.outage()
    }

    /// Ends what is going on, before Nervus closes.
    pub fn close(&mut self) {
        if let Some(session) = self.tracker.finish() {
            self.keep_session(&session);
        }
        if let Some(outage) = self.journal.outage()
            && let Err(e) = self.store.add_outage(&outage)
        {
            report("saving an outage", e);
        }
        self.save();
    }

    /// Adds what was pressed since the last time.
    pub fn count(&mut self, counts: Counts) {
        for (key, n) in counts.keys {
            *self.activity.keys.entry(key).or_default() += n;
        }
        for (sum, n) in self.activity.clicks.iter_mut().zip(counts.clicks) {
            *sum += n;
        }
        self.activity.travel += counts.travel;
        let hour = &mut self.activity.hours[Local::now().hour() as usize % 24];
        hour.0 += counts.clicks.iter().sum::<u64>();
        hour.1 += counts.travel;
    }

    fn log(&mut self, event: Event) {
        let entry = Entry { at: stamp(), event };
        if let Err(e) = self.store.add_event(&entry) {
            report("saving an event", e);
        }
        let events = Arc::make_mut(&mut self.events);
        events.insert(0, entry);
        events.truncate(EVENTS);
    }

    pub fn texts(&self) -> Texts {
        Texts { german: self.german }
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    pub fn options(&self) -> &Options {
        &self.options
    }

    pub fn tooltip(&self) -> String {
        let t = self.texts();
        match (self.paused, self.monitor.last.latency()) {
            (true, _) => format!("Nervus  •  {}", t.pick("Paused", "Pausiert")),
            (false, Some(ms)) => format!("Nervus  •  {ms} ms"),
            (false, None) => format!("Nervus  •  {}", t.pick("No connection", "Keine Verbindung")),
        }
    }

    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
        self.log(if self.paused { Event::Paused } else { Event::Resumed });
        self.monitor.resume(net::awake());
        self.save();
    }

    /// Starts a speed test unless one is running. The usual tests rest meanwhile, a full line would
    /// only cause false alarms.
    pub fn start_speed(&mut self) -> Option<(LinkKind, String)> {
        if self.speed.runs() {
            return None;
        }
        self.speed = Live { stage: Stage::Ping, ..Live::default() };
        Some((self.monitor.last.link.kind, stamp()))
    }

    pub fn show_speed(&mut self, live: Live) {
        self.speed = live;
    }

    /// Keeps the result of a finished test.
    pub fn end_speed(&mut self, live: Live) {
        if live.stage == Stage::Rest {
            if let Err(e) = self.store.add_speed(&live.now) {
                report("saving the speed test", e);
            }
            Arc::make_mut(&mut self.speeds).insert(0, live.now.clone());
        }
        self.speed = live;
        self.monitor.resume(net::awake());
    }

    /// Whether it is time to look for a new version. Never during a game or a speed test.
    pub fn update_due(&self) -> bool {
        self.options.updates && net::awake() >= self.next_look && !self.paused && !self.busy()
    }

    /// Returns whether a search may start now, only one runs at a time.
    pub fn start_update(&mut self) -> bool {
        let free = !matches!(self.update, Update::Checking | Update::Ready(_));
        if free {
            self.update = Update::Checking;
        }
        free
    }

    pub fn end_update(&mut self, update: Update) {
        self.next_look = net::awake() + if update == Update::Failed { LOOK_AGAIN } else { NEXT_LOOK };
        self.update = update;
    }

    /// Whether Nervus may restart without anybody noticing.
    pub fn may_restart(&self) -> bool {
        matches!(self.update, Update::Ready(_)) && self.options.updates && !self.paused && !self.busy() && self.journal.outage().is_none()
    }

    fn busy(&self) -> bool {
        self.speed.runs() || self.tracker.playing(net::awake()).is_some()
    }

    /// Returns whether the choice could be saved.
    pub fn set_language(&mut self, german: bool) -> bool {
        self.german = german;
        self.keep("language", if german { "de" } else { "en" })
    }

    pub fn set_limits(&mut self, limits: Limits) -> bool {
        self.monitor.limits = limits;
        let text = serde_json::to_string(&self.monitor.limits).unwrap_or_default();
        self.keep("limits", &text)
    }

    pub fn set_options(&mut self, options: Options) -> bool {
        let first = options.ready && !self.options.ready;
        if self.options.games && !options.games {
            self.tracker = Tracker::default();
        }
        self.options = options;
        let text = serde_json::to_string(&self.options).unwrap_or_default();
        let saved = self.keep("options", &text);
        // Less than the speed the cable has right now is worth a warning.
        let link = &self.monitor.last.link;
        if first && link.kind == LinkKind::Lan && self.monitor.limits.lan_mbit == 0 {
            let limits = Limits { lan_mbit: link.mbit.min(2500), ..self.monitor.limits.clone() };
            return self.set_limits(limits) && saved;
        }
        saved
    }

    fn keep(&self, name: &str, value: &str) -> bool {
        self.store.set(name, value).inspect_err(|e| report("saving a setting", e)).is_ok()
    }

    /// First and last day of a period.
    pub fn range(&self, period: usize) -> (String, String) {
        let [week, month, all] = period_starts(Local::now().date_naive());
        ([self.day.clone(), week, month, all][period.min(3)].clone(), self.day.clone())
    }

    pub fn snapshot(&self) -> Snapshot {
        let m = &self.monitor;
        let today = Past { totals: m.totals.clone(), activity: self.activity.clone(), rhythm: self.rhythm };
        let nothing = Past::default();
        let past = |i: usize| if i == 0 { &nothing } else { &self.past[i - 1] };
        let totals = std::array::from_fn(|i| {
            let mut sum = past(i).totals.clone();
            sum.add(&today.totals);
            sum
        });
        let activity = std::array::from_fn(|i| {
            let mut sum = past(i).activity.clone();
            sum.add(&today.activity);
            Arc::new(sum)
        });
        let rhythm = std::array::from_fn(|i| past(i).rhythm.plus(&today.rhythm));
        let mut days = self.days.clone();
        if m.totals.rounds > m.totals.unreachable {
            Arc::make_mut(&mut days).push(Point::of(&self.day, &m.totals));
        }
        let now = net::awake();
        let [week, month, all] = period_starts(Local::now().date_naive());
        Snapshot {
            texts: self.texts(),
            now,
            opened: self.opened,
            paused: self.paused,
            status: m.status,
            method: m.last.method,
            latency: m.last.latency(),
            router: m.last.router,
            link: m.last.link.clone(),
            wifi_signal: m.last.wifi_signal,
            loss: m.loss,
            jitter: m.jitter,
            down_mbit: m.down_mbit,
            up_mbit: m.up_mbit,
            samples: m.samples.iter().copied().collect(),
            warning: m.warning().filter(|_| !self.paused),
            totals,
            activity,
            rhythm,
            starts: [self.day.clone(), week, month, all],
            days,
            events: self.events.clone(),
            sessions: self.sessions.clone(),
            speeds: self.speeds.clone(),
            speed: self.speed.clone(),
            update: self.update.clone(),
            playing: self.tracker.playing(now).filter(|_| !self.paused).cloned(),
            limits: m.limits.clone(),
            options: self.options.clone(),
            autostart: system::autostart(),
            uptime: net::uptime(),
        }
    }
}

/// Measures forever. `changed` runs after every round with what is worth a notification.
pub fn measure(shared: &Mutex<Nervus>, changed: impl Fn(Vec<Notice>)) -> ! {
    let mut tester = net::Tester::default();
    loop {
        let started = net::awake();
        let (game, paused, limit) = {
            let mut nervus = lock(shared);
            (nervus.tick(), nervus.paused || nervus.speed.runs(), nervus.monitor.limits.latency_ms)
        };
        let mut notices = Vec::new();
        if !paused {
            // The lock is free while the tests wait for their answers.
            let round = tester.round(limit);
            let mut nervus = lock(shared);
            if !nervus.paused && !nervus.speed.runs() {
                notices = nervus.learn(round, game);
            }
        }
        changed(notices);
        std::thread::sleep(Duration::from_secs_f64((ROUND - (net::awake() - started)).clamp(0.05, ROUND)));
    }
}

/// Made-up values for tests and pictures of every page.
#[cfg(test)]
pub fn example(german: bool) -> Snapshot {
    let latency = |i: usize| [22, 24, 23, 26, 24, 25, 24][i % 7] + if (30..33).contains(&i) { 46 } else { 0 };
    let samples: Vec<Sample> = (0..61).map(|i| Sample { at: 1000.0 + 2.0 * i as f64, latency: (i != 44).then(|| latency(i)), router: Some(2 + i as u32 % 2) }).collect();
    let mut activity = Activity { clicks: [18_204, 3_911, 212, 96, 41], travel: 48_000_000.0, ..Activity::default() };
    for (i, key) in [57, 30, 18, 32, 17, 31, 14, 28, 46, 23, 49, 38, 331, 24].into_iter().enumerate() {
        activity.keys.insert(key, 9_400 / (i as u64 + 1));
    }
    for (i, app) in ["FiveM_GTAProcess", "chrome", "Discord", "Code", "Blender", "WindowsTerminal"].into_iter().enumerate() {
        activity.apps.insert(app.into(), 52_000.0 / (i as f64 + 1.0));
    }
    for (i, hour) in activity.hours.iter_mut().enumerate() {
        let swing = ((i as f64 - 8.0) / 5.0).sin().max(0.0);
        *hour = ((2_400.0 * swing) as u64, 5_000_000.0 * swing);
    }
    let totals = Totals { awake: 81_234.0, rounds: 41_020, unreachable: 12, latency_sum: 984_480, router_sum: 82_000, router_count: 41_000, lost: 139, sent: 82_040, outages: 2, down: 48_210_000_000, up: 5_300_000_000, lan: 80_000.0, wifi: 0.0 };
    let mut rhythm = Rhythm::default();
    for (i, hour) in rhythm.0.iter_mut().enumerate() {
        *hour = nervus_core::journal::Hour { rounds: 1800, failed: if i == 20 { 12 } else { 0 }, latency: [(if (18..23).contains(&i) { 38 + i as u32 % 4 } else { 21 + i as u32 % 5 }, 1788)].into(), ..nervus_core::journal::Hour::default() }.into();
    }
    let session = |game: &str, at: &str, seconds: f64, spikes: u32, home: u32| Session { game: game.into(), start: at.into(), seconds, spikes, home, route: spikes - home, rounds: 1000, latency_sum: 24_400, sent: 2000, lost: 3, ..Session::default() };
    let at = |time: &str| format!("2026-12-17 {time}");
    let events = [
        ("14:03:09", Event::Recovered { rule: Rule::Latency }),
        ("14:01:40", Event::Warning { rule: Rule::Latency, value: 128 }),
        ("14:01:32", Event::LatencySpike { ms: 128, router: Some(2) }),
        ("09:12:55", Event::InternetBack),
        ("09:12:01", Event::InternetLost),
    ];
    Snapshot {
        texts: Texts { german },
        now: 1120.0,
        opened: 1_797_500_000,
        paused: false,
        status: Status::Stable,
        method: Method::Ping,
        latency: Some(24),
        router: Some(2),
        link: Link { kind: LinkKind::Lan, adapter: "Realtek PCIe GbE Family Controller".into(), mbit: 1000, received: 0, sent: 0 },
        wifi_signal: None,
        loss: 0.0,
        jitter: 1.7,
        down_mbit: 3.04,
        up_mbit: 0.61,
        samples,
        warning: None,
        totals: std::array::from_fn(|_| totals.clone()),
        activity: std::array::from_fn(|_| Arc::new(activity.clone())),
        rhythm: [rhythm; 4],
        starts: ["2026-12-17", "2026-12-14", "2026-12-01", ""].map(Into::into),
        days: Arc::new((1..=17).map(|d| Point { day: format!("2026-12-{d:02}"), average: 21.0 + f64::from(d * 7 % 11), outages: u64::from(d % 8 == 5) }).collect()),
        events: Arc::new(events.into_iter().map(|(time, event)| Entry { at: at(time), event }).collect()),
        sessions: Arc::new(vec![session("FiveM", &at("19:30:00"), 5400.0, 0, 0), session("Fortnite", &at("17:10:00"), 4800.0, 2, 2), session("Counter-Strike 2", &at("15:00:00"), 2700.0, 5, 1)]),
        speeds: Arc::new(vec![
            Speed { at: at("14:01:02"), link: LinkKind::Lan, down: 238.4, up: 41.7, idle: Some(21), busy: Some(64) },
            Speed { at: "2026-12-12 21:15:40".into(), link: LinkKind::Wifi, down: 131.0, up: 38.2, idle: Some(24), busy: Some(141) },
        ]),
        speed: Live {
            share: 1.0,
            now: Speed { at: at("14:01:02"), link: LinkKind::Lan, down: 238.4, up: 41.7, idle: Some(21), busy: Some(64) },
            down: (0..35).map(|i| 240.0 * (1.0 - (-(i as f32) / 5.0).exp()) + [3.0, -6.0, 5.0, -2.0][i % 4]).map(|v: f32| v.max(0.0)).collect(),
            up: (0..35).map(|i| 42.0 * (1.0 - (-(i as f32) / 4.0).exp()) + [1.0, -2.0, 2.0][i % 3]).map(|v: f32| v.max(0.0)).collect(),
            ..Live::default()
        },
        update: Update::Newest,
        playing: None,
        limits: Limits::default(),
        options: Options { plan: 250, games: true, apps: true, keys: true, mouse: true, ready: true, ..Options::default() },
        autostart: false,
        uptime: 12_345.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nervus_core::Round;

    #[test]
    fn periods_start_on_monday_and_on_the_first() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap();
        assert_eq!(period_starts(day), ["2026-11-30", "2026-12-01", ""]);
    }

    #[test]
    fn rounds_and_counts_end_up_everywhere() {
        let mut n = Nervus::open(Store::memory()).unwrap();
        assert!(n.set_options(Options { games: true, ..Options::default() }));
        let round = |ms| Round { link: Link { kind: LinkKind::Lan, mbit: 2500, ..Link::default() }, targets: [ms, ms], router: Some(1), pings: Some([ms, ms]), ..Round::default() };
        n.learn(round(Some(20)), Some("Rust".into()));
        n.learn(round(None), Some("Rust".into()));
        n.learn(round(Some(30)), Some("Rust".into()));
        n.count(Counts { keys: [(30, 4)].into(), clicks: [1, 2, 0, 0, 0], travel: 9.0 });
        n.save();
        let s = n.snapshot();
        assert_eq!(s.playing.as_ref().map(|p| p.game.as_str()), Some("Rust"));
        for i in 0..4 {
            assert_eq!((s.totals[i].rounds, s.totals[i].lost, s.activity[i].presses(), s.activity[i].all_clicks()), (3, 2, 4, 3));
            assert_eq!(s.rhythm[i].0.iter().map(|h| (h.rounds, h.failed)).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1)), (3, 1));
        }
        assert_eq!(s.days.last().map(|d| d.average), Some(25.0));
        // The first start takes over the speed of the cable as limit.
        assert!(n.set_options(Options { ready: true, games: false, ..s.options }));
        assert_eq!(n.snapshot().limits.lan_mbit, 2500);
        assert!(n.snapshot().playing.is_none(), "switched off");
    }

    #[test]
    fn updates_wait_for_a_quiet_moment() {
        let mut n = Nervus::open(Store::memory()).unwrap();
        assert!(!n.update_due(), "not right after the start");
        n.next_look = 0.0;
        assert!(n.update_due() && n.start_update() && !n.start_update());
        n.end_update(Update::Ready("9.0.0".into()));
        assert!(!n.start_update() && n.may_restart());
        n.options.games = true;
        n.learn(Round::default(), None);
        let round = Round { link: Link { kind: LinkKind::Lan, ..Link::default() }, targets: [Some(20); 2], router: Some(1), pings: Some([Some(20); 2]), ..Round::default() };
        n.learn(round, Some("Rust".into()));
        assert!(!n.may_restart(), "somebody plays");
        n.tracker = Tracker::default();
        assert!(n.may_restart());
        n.options.updates = false;
        assert!(!n.may_restart() && !n.update_due(), "switched off");
    }
}
