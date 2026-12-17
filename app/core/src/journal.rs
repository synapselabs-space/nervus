//! The measurements behind the report: one small record per hour and a list of outages, instead of a
//! line for every round.

use crate::{Link, LinkKind, Round};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Without a round for this long nothing was measured: the PC was off, asleep or Nervus was closed.
const GAP: f64 = 30.0;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hour {
    pub rounds: u64,
    pub failed: u64,
    pub lost: u64,
    pub sent: u64,
    pub seconds: f64,
    /// Rounds in which the router answered.
    pub router: u64,
    /// How often each time in milliseconds was measured.
    pub latency: BTreeMap<u32, u64>,
    pub lan: BTreeMap<u32, u64>,
    pub wifi: BTreeMap<u32, u64>,
}

impl Hour {
    pub fn add(&mut self, other: &Hour) {
        self.rounds += other.rounds;
        self.failed += other.failed;
        self.lost += other.lost;
        self.sent += other.sent;
        self.seconds += other.seconds;
        self.router += other.router;
        for (sum, part) in [(&mut self.latency, &other.latency), (&mut self.lan, &other.lan), (&mut self.wifi, &other.wifi)] {
            for (value, n) in part {
                *sum.entry(*value).or_default() += n;
            }
        }
    }

    pub fn average(&self) -> Option<f64> {
        let n: u64 = self.latency.values().sum();
        (n > 0).then(|| self.latency.iter().map(|(ms, n)| f64::from(*ms) * *n as f64).sum::<f64>() / n as f64)
    }

    /// The time below which `share` of all answers were.
    pub fn percentile(&self, share: f64) -> Option<u32> {
        let goal = share * self.latency.values().sum::<u64>() as f64;
        let mut seen = 0;
        self.latency.iter().find(|(_, n)| {
            seen += **n;
            seen as f64 >= goal
        })
        .map(|(ms, _)| *ms)
    }

    /// The three most common connections.
    pub fn links(&self) -> Vec<(LinkKind, u32)> {
        let mut all: Vec<_> = self.lan.iter().map(|(mbit, n)| (*n, LinkKind::Lan, *mbit)).chain(self.wifi.iter().map(|(mbit, n)| (*n, LinkKind::Wifi, *mbit))).collect();
        all.sort_by_key(|(n, ..)| std::cmp::Reverse(*n));
        all.into_iter().take(3).map(|(_, kind, mbit)| (kind, mbit)).collect()
    }
}

/// At least two rounds in a row without any answer from the internet. Times in local time.
#[derive(Clone, Debug, PartialEq)]
pub struct Outage {
    pub start: String,
    pub end: String,
    pub seconds: f64,
    /// The router did not answer either, so the problem was probably at home.
    pub home: bool,
}

#[derive(Debug)]
struct Open {
    start: String,
    since: f64,
    rounds: u32,
    home: u32,
}

#[derive(Debug, Default)]
pub struct Journal {
    /// The hour that is being filled.
    pub hour: Hour,
    last: Option<(f64, String)>,
    open: Option<Open>,
}

impl Journal {
    /// Adds a round. `lost` and `sent` can be negative when earlier rounds are judged differently.
    /// Returns an outage once it is over.
    pub fn add(&mut self, round: &Round, lost: i64, sent: i64, now: f64, stamp: &str) -> Option<Outage> {
        let mut done = None;
        if let Some((at, _)) = &self.last {
            let gap = now - at;
            if (0.0..=GAP).contains(&gap) {
                self.hour.seconds += gap;
            } else {
                done = self.outage();
                self.open = None;
            }
        }
        let hour = &mut self.hour;
        hour.rounds += 1;
        hour.lost = hour.lost.saturating_add_signed(lost);
        hour.sent = hour.sent.saturating_add_signed(sent);
        hour.router += u64::from(round.router.is_some());
        let Link { kind, mbit, .. } = round.link;
        match kind {
            LinkKind::Lan => *hour.lan.entry(mbit).or_default() += 1,
            LinkKind::Wifi => *hour.wifi.entry(mbit).or_default() += 1,
            LinkKind::Offline => {}
        }
        match round.latency() {
            Some(ms) => *hour.latency.entry(ms).or_default() += 1,
            None => {
                hour.failed += 1;
                let open = self.open.get_or_insert_with(|| Open { start: stamp.into(), since: now, rounds: 0, home: 0 });
                open.rounds += 1;
                open.home += u32::from(kind == LinkKind::Offline || round.router.is_none());
            }
        }
        self.last = Some((now, stamp.into()));
        if round.latency().is_some() {
            done = done.or_else(|| self.outage());
            self.open = None;
        }
        done
    }

    /// The outage that is going on, up to the last round.
    pub fn outage(&self) -> Option<Outage> {
        let (open, (at, end)) = (self.open.as_ref().filter(|o| o.rounds >= 2)?, self.last.as_ref()?);
        Some(Outage { start: open.start.clone(), end: end.clone(), seconds: (at - open.since).max(0.0), home: open.home * 2 > open.rounds })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round(latency: Option<u32>, router: Option<u32>) -> Round {
        Round { link: Link { kind: LinkKind::Lan, mbit: 1000, ..Link::default() }, router, targets: [latency, None], ..Round::default() }
    }

    #[test]
    fn outages_end_with_an_answer_or_a_gap() {
        let mut j = Journal::default();
        let (good, bad, home) = (round(Some(20), Some(1)), round(None, Some(1)), round(None, None));
        assert_eq!(j.add(&good, 0, 2, 0.0, "a"), None);
        // A single failed round is no outage.
        assert_eq!(j.add(&bad, 2, 2, 2.0, "b"), None);
        assert_eq!(j.add(&good, 0, 2, 4.0, "c"), None);
        j.add(&bad, 2, 2, 6.0, "d");
        j.add(&bad, 2, 2, 8.0, "e");
        assert_eq!(j.outage().unwrap().end, "e");
        assert_eq!(j.add(&good, 0, 2, 10.0, "f"), Some(Outage { start: "d".into(), end: "f".into(), seconds: 4.0, home: false }));
        j.add(&home, 2, 2, 12.0, "g");
        j.add(&home, 2, 2, 14.0, "h");
        // Standby in between is not part of the outage.
        assert_eq!(j.add(&good, 0, 2, 5000.0, "i"), Some(Outage { start: "g".into(), end: "h".into(), seconds: 2.0, home: true }));
        assert_eq!((j.hour.rounds, j.hour.failed, j.hour.seconds, j.hour.router), (9, 5, 14.0, 7));
    }

    #[test]
    fn hours_add_up() {
        let mut a = Hour::default();
        let b = Hour { latency: [(10, 90), (50, 10)].into(), lan: [(1000, 5)].into(), wifi: [(866, 9)].into(), ..Hour::default() };
        a.add(&b);
        a.add(&b);
        assert_eq!((a.average(), a.percentile(0.9), a.percentile(0.95)), (Some(14.0), Some(10), Some(50)));
        assert_eq!(a.links(), [(LinkKind::Wifi, 866), (LinkKind::Lan, 1000)]);
        assert_eq!((Hour::default().average(), Hour::default().percentile(0.95)), (None, None));
    }
}
