//! What Nervus concludes from its measurements. Pure logic: time and results come in from outside,
//! nothing here touches the network, the disk or the clock.

pub mod activity;
pub mod games;
pub mod journal;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, VecDeque};

/// After start or standby the adapter may still be connecting. Failed rounds do not count until then.
pub const SETTLE: f64 = 45.0;
/// A warning that stays active is repeated after this time.
const REMIND: f64 = 300.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkKind {
    #[default]
    Offline,
    Lan,
    Wifi,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Method {
    #[default]
    Ping,
    Tcp,
}

/// The adapter in use. `received` and `sent` are its byte counters since it was connected.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Link {
    pub kind: LinkKind,
    pub adapter: String,
    pub mbit: u32,
    pub received: u64,
    pub sent: u64,
}

/// One round of tests. `None` is an unanswered or skipped test, times are milliseconds.
#[derive(Clone, Debug, Default)]
pub struct Round {
    pub link: Link,
    pub router: Option<u32>,
    pub targets: [Option<u32>; 2],
    pub wifi_signal: Option<u32>,
    pub method: Method,
    /// The raw ping pair of this round, `None` while ICMP is suspended.
    pub pings: Option<[Option<u32>; 2]>,
}

impl Round {
    pub fn latency(&self) -> Option<u32> {
        self.targets.iter().flatten().min().copied()
    }
}

/// Limits for warnings, 0 switches a limit off.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Limits {
    pub lan_mbit: u32,
    pub latency_ms: u32,
    pub loss_percent: u32,
    pub wait_seconds: u32,
    pub wifi_percent: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self { lan_mbit: 0, latency_ms: 90, loss_percent: 5, wait_seconds: 6, wifi_percent: 25 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rule {
    Connection,
    Lan,
    Wifi,
    Latency,
    Loss,
}

/// Something worth a line in the history. The texts live in the interface, in both languages.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    LinkLost,
    InternetLost,
    InternetBack,
    RouterSpike { ms: u32 },
    LatencySpike { ms: u32, router: Option<u32> },
    TcpFallback,
    PingBack,
    Warning { rule: Rule, value: u32 },
    Recovered { rule: Rule },
    Paused,
    Resumed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Starting,
    Connecting,
    NoLink,
    LanSlow,
    WifiWeak,
    TestsFailed,
    CheckRouter,
    LatencyHigh,
    LossHigh,
    PingFiltered,
    OneTargetSilent,
    Stable,
}

/// Counters of one day. Periods are sums of days.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Totals {
    pub awake: f64,
    pub rounds: u64,
    pub unreachable: u64,
    pub latency_sum: u64,
    pub router_sum: u64,
    pub router_count: u64,
    pub lost: u64,
    pub sent: u64,
    pub outages: u64,
    pub down: u64,
    pub up: u64,
    pub lan: f64,
    pub wifi: f64,
}

impl Totals {
    pub fn add(&mut self, other: &Totals) {
        self.awake += other.awake;
        self.rounds += other.rounds;
        self.unreachable += other.unreachable;
        self.latency_sum += other.latency_sum;
        self.router_sum += other.router_sum;
        self.router_count += other.router_count;
        self.lost += other.lost;
        self.sent += other.sent;
        self.outages += other.outages;
        self.down += other.down;
        self.up += other.up;
        self.lan += other.lan;
        self.wifi += other.wifi;
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Sample {
    pub at: f64,
    pub latency: Option<u32>,
    pub router: Option<u32>,
}

/// Cloudflare, Google, TCP. `None` means not tested.
#[derive(Clone, Copy, Debug)]
struct Probe {
    at: f64,
    target: [Option<bool>; 2],
    tcp: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loss {
    pub lost: u32,
    pub tested: u32,
    pub rounds: u32,
}

impl Loss {
    pub fn percent(&self) -> f64 {
        100.0 * f64::from(self.lost) / f64::from(self.tested.max(1))
    }
}

#[derive(Debug, Default)]
pub struct Monitor {
    pub limits: Limits,
    pub totals: Totals,
    pub status: Status,
    pub last: Round,
    pub loss: f64,
    pub jitter: f64,
    pub down_mbit: f64,
    pub up_mbit: f64,
    pub samples: VecDeque<Sample>,
    /// New events since the last call of `take_events`.
    events: Vec<Event>,
    /// Rules that should notify the user now and the measured value, filled by `update`.
    notices: Vec<(Rule, u32)>,
    probes: VecDeque<Probe>,
    silent: [bool; 2],
    tcp_mode: bool,
    offline: bool,
    fail_streak: u32,
    settling_until: f64,
    counters: Option<(f64, LinkKind, u64, u64)>,
    first_seen: HashMap<Rule, f64>,
    last_notice: HashMap<Rule, f64>,
    /// Exceeded limits and the value that was measured last.
    active: BTreeMap<Rule, u32>,
}

impl Monitor {
    pub fn new(limits: Limits, now: f64) -> Self {
        Self { limits, settling_until: now + SETTLE, ..Self::default() }
    }

    /// After standby or a pause old measurements say nothing about the line any more.
    pub fn resume(&mut self, now: f64) {
        self.settling_until = now + SETTLE;
        self.samples.clear();
        self.probes.clear();
        self.first_seen.clear();
        self.counters = None;
        self.fail_streak = 0;
        self.silent = [false; 2];
        self.loss = 0.0;
        self.jitter = 0.0;
        self.status = Status::Starting;
    }

    /// The most important limit that is exceeded at the moment.
    pub fn warning(&self) -> Option<(Rule, u32)> {
        self.active.first_key_value().map(|(rule, value)| (*rule, *value))
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn take_notices(&mut self) -> Vec<(Rule, u32)> {
        std::mem::take(&mut self.notices)
    }

    pub fn update(&mut self, round: Round, now: f64) {
        self.count_traffic(&round.link, now);
        let latency = round.latency();
        let fail = latency.is_none();
        if !fail {
            self.settling_until = 0.0;
        }
        let waiting = fail && now < self.settling_until;
        if !waiting {
            self.totals.rounds += 1;
            match latency {
                Some(ms) => self.totals.latency_sum += u64::from(ms),
                None => self.totals.unreachable += 1,
            }
            if let Some(ms) = round.router {
                self.totals.router_sum += u64::from(ms);
                self.totals.router_count += 1;
            }
            self.note_probe(round.pings, !fail, now);
        }
        let before = self.samples.back().copied();
        push(&mut self.samples, Sample { at: now, latency, router: round.router });
        let recent: Vec<Option<u32>> = last_minute(&self.samples, now, |s| s.at).map(|s| s.latency).collect();
        let loss = self.packet_loss(now);
        self.loss = loss.percent();
        self.jitter = jitter(&recent);

        let Link { kind, mbit, .. } = round.link;
        let limits = self.limits.clone();
        let slow = kind == LinkKind::Lan && mbit > 0 && mbit < limits.lan_mbit;
        let is_high = |ms: Option<u32>| limits.latency_ms > 0 && ms.is_some_and(|ms| ms >= limits.latency_ms);
        let high = is_high(latency);
        let weak = kind == LinkKind::Wifi && round.wifi_signal.is_some_and(|s| s < limits.wifi_percent);
        // Single lost packets need half a minute of data before they mean anything.
        let lossy = limits.loss_percent > 0
            && self.loss >= f64::from(limits.loss_percent)
            && (loss.rounds >= 15 || loss.rounds >= 5 && recent.contains(&None));

        self.fail_streak = if fail && !waiting { self.fail_streak + 1 } else { 0 };
        if self.fail_streak >= 2 && !self.offline {
            self.offline = true;
            self.totals.outages += 1;
            self.events.push(if kind == LinkKind::Offline { Event::LinkLost } else { Event::InternetLost });
        } else if !fail && self.offline {
            self.offline = false;
            self.events.push(Event::InternetBack);
        }
        let router_slow = |ms: Option<u32>| ms.filter(|&ms| ms > 20);
        if let Some(ms) = router_slow(round.router)
            && before.is_none_or(|s| router_slow(s.router).is_none())
        {
            self.events.push(Event::RouterSpike { ms });
        }
        if high && before.is_none_or(|s| !is_high(s.latency)) {
            self.events.push(Event::LatencySpike { ms: latency.unwrap_or(0), router: round.router });
        }

        self.rule(Rule::Connection, fail && !waiting, 0, now);
        self.rule(Rule::Lan, slow, mbit, now);
        self.rule(Rule::Wifi, weak, round.wifi_signal.unwrap_or(0), now);
        self.rule(Rule::Latency, high, latency.unwrap_or(0), now);
        self.rule(Rule::Loss, lossy && !fail, self.loss.round() as u32, now);

        self.status = match () {
            _ if waiting => Status::Connecting,
            _ if kind == LinkKind::Offline => Status::NoLink,
            _ if slow => Status::LanSlow,
            _ if weak => Status::WifiWeak,
            _ if fail => Status::TestsFailed,
            _ if round.router.is_none_or(|ms| ms > 20) => Status::CheckRouter,
            _ if high => Status::LatencyHigh,
            _ if lossy => Status::LossHigh,
            _ if round.method == Method::Tcp => Status::PingFiltered,
            _ if round.targets.contains(&None) => Status::OneTargetSilent,
            _ => Status::Stable,
        };
        self.last = round;
    }

    fn count_traffic(&mut self, link: &Link, now: f64) {
        if let Some((at, kind, received, sent)) = self.counters {
            let passed = now - at;
            if kind == link.kind && passed > 0.0 && passed < 6.0 {
                let down = link.received.saturating_sub(received);
                let up = link.sent.saturating_sub(sent);
                self.totals.down += down;
                self.totals.up += up;
                self.down_mbit = down as f64 * 8e-6 / passed;
                self.up_mbit = up as f64 * 8e-6 / passed;
                match kind {
                    LinkKind::Lan => self.totals.lan += passed,
                    LinkKind::Wifi => self.totals.wifi += passed,
                    LinkKind::Offline => {}
                }
            } else {
                self.down_mbit = 0.0;
                self.up_mbit = 0.0;
            }
        }
        self.counters = Some((now, link.kind, link.received, link.sent));
    }

    fn forget(&mut self, lost: u64, sent: u64) {
        self.totals.lost = self.totals.lost.saturating_sub(lost);
        self.totals.sent = self.totals.sent.saturating_sub(sent);
    }

    fn note_probe(&mut self, pings: Option<[Option<u32>; 2]>, reachable: bool, now: f64) {
        let answered = pings.is_some_and(|pair| pair.iter().any(Option::is_some));
        if reachable && (pings.is_none() || self.tcp_mode && !answered) {
            // ICMP is filtered: the unanswered pings just before were not lost on this line.
            while let Some(p) = self.probes.pop_back_if(|p| p.tcp.is_none() && !p.target.contains(&Some(true))) {
                let n = p.target.iter().filter(|t| **t == Some(false)).count() as u64;
                self.forget(n, n);
            }
            if !self.tcp_mode {
                self.tcp_mode = true;
                self.events.push(Event::TcpFallback);
            }
            push(&mut self.probes, Probe { at: now, target: [None; 2], tcp: Some(true) });
            self.totals.sent += 1;
            return;
        }
        let Some(pair) = pings else {
            push(&mut self.probes, Probe { at: now, target: [None; 2], tcp: Some(false) });
            self.totals.sent += 1;
            self.totals.lost += 1;
            return;
        };
        if self.tcp_mode && answered {
            self.tcp_mode = false;
            self.events.push(Event::PingBack);
        }
        // A target that stays silent while the other one answers is not our line.
        // Its failed tests are blanked for good, so they cannot count as loss later on.
        let mut target = pair.map(|p| Some(p.is_some()));
        for i in 0..2 {
            let from = self.probes.len().saturating_sub(2);
            let silent_twice = self.probes.len() >= 2
                && self.probes.range(from..).all(|p| p.target[i] == Some(false) && p.target[1 - i] == Some(true));
            if pair[i].is_some() {
                self.silent[i] = false;
            } else if !self.silent[i] && pair[1 - i].is_some() && silent_twice {
                self.silent[i] = true;
                self.probes.range_mut(from..).for_each(|p| p.target[i] = None);
                self.forget(2, 2);
            }
            if self.silent[i] {
                target[i] = None;
            } else {
                self.totals.sent += 1;
                self.totals.lost += u64::from(pair[i].is_none());
            }
        }
        push(&mut self.probes, Probe { at: now, target, tcp: None });
    }

    pub fn packet_loss(&self, now: f64) -> Loss {
        let mut loss = Loss::default();
        for p in last_minute(&self.probes, now, |p| p.at) {
            loss.rounds += 1;
            for ok in p.target.iter().chain([&p.tcp]).flatten() {
                loss.tested += 1;
                loss.lost += u32::from(!ok);
            }
        }
        loss
    }

    fn rule(&mut self, rule: Rule, bad: bool, value: u32, now: f64) {
        if !bad {
            self.first_seen.remove(&rule);
            self.last_notice.remove(&rule);
            if self.active.remove(&rule).is_some() {
                self.events.push(Event::Recovered { rule });
            }
            return;
        }
        let since = *self.first_seen.entry(rule).or_insert(now);
        if now - since < f64::from(self.limits.wait_seconds) - 0.08 {
            return;
        }
        let new = self.active.insert(rule, value).is_none();
        if new {
            self.events.push(Event::Warning { rule, value });
        }
        if new || self.last_notice.get(&rule).is_none_or(|at| now - at >= REMIND) {
            self.last_notice.insert(rule, now);
            self.notices.push((rule, value));
        }
    }
}

/// Two minutes of rounds are enough for the live graph and all rules.
fn push<T>(list: &mut VecDeque<T>, item: T) {
    if list.len() == 61 {
        list.pop_front();
    }
    list.push_back(item);
}

fn last_minute<T>(list: &VecDeque<T>, now: f64, at: impl Fn(&T) -> f64) -> impl Iterator<Item = &T> {
    let skip = list.len().saturating_sub(30);
    list.iter().skip(skip).filter(move |item| now - at(item) < 60.0)
}

fn jitter(recent: &[Option<u32>]) -> f64 {
    let steps: Vec<f64> = recent
        .windows(2)
        .filter_map(|w| Some(f64::from(w[0]?.abs_diff(w[1]?))))
        .collect();
    steps.iter().sum::<f64>() / steps.len().max(1) as f64
}

#[cfg(test)]
mod tests;
