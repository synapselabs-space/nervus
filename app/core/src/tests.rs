//! The rules of the first version, case by case.

use super::*;

fn wire() -> Link {
    Link { kind: LinkKind::Lan, adapter: "Test".into(), mbit: 1000, ..Link::default() }
}

/// Feeds rounds two seconds apart into a monitor that has already settled.
struct Line {
    m: Monitor,
    now: f64,
}

impl Line {
    fn new(limits: Limits) -> Self {
        let mut m = Monitor::new(limits, 0.0);
        m.settling_until = 0.0;
        Self { m, now: 1000.0 }
    }

    fn feed(&mut self, round: Round) {
        self.now += 2.0;
        self.m.update(round, self.now);
    }

    /// `tcp` answers when both pings stay silent, as in the real measurement.
    fn ping(&mut self, a: Option<u32>, b: Option<u32>) {
        let answered = a.or(b).is_some();
        self.feed(Round {
            link: wire(),
            router: Some(0),
            targets: if answered { [a, b] } else { [Some(20), None] },
            method: if answered { Method::Ping } else { Method::Tcp },
            pings: Some([a, b]),
            ..Round::default()
        });
    }

    fn tcp(&mut self, router: u32, ms: Option<u32>) {
        self.feed(Round { link: wire(), router: Some(router), targets: [ms, None], method: Method::Tcp, ..Round::default() });
    }

    fn unplugged(&mut self) {
        self.feed(Round::default());
    }

    fn warned(&self, rule: Rule) -> bool {
        self.m.active.contains_key(&rule)
    }
}

fn limits(latency_ms: u32, wait_seconds: u32) -> Limits {
    Limits { lan_mbit: 700, latency_ms, loss_percent: 5, wait_seconds, wifi_percent: 25 }
}

#[test]
fn tcp_fallback_incident_reminder_and_recovery() {
    let mut l = Line::new(limits(70, 0));
    (0..10).for_each(|_| l.tcp(0, Some(21)));
    assert!(l.m.active.is_empty() && !l.m.offline && l.m.loss == 0.0);

    l.tcp(0, None);
    assert!(l.warned(Rule::Connection) && l.m.loss > 5.0);
    assert_eq!(l.m.take_notices(), [(Rule::Connection, 0)]);
    l.tcp(0, None);
    assert!(l.m.take_notices().is_empty(), "no second notice right away");
    l.now += REMIND;
    l.tcp(0, None);
    assert_eq!(l.m.take_notices(), [(Rule::Connection, 0)], "reminder after five minutes");

    l.tcp(0, Some(18));
    assert!(!l.warned(Rule::Connection));
    (0..31).for_each(|_| l.tcp(0, Some(20)));
    assert!(l.m.active.is_empty() && l.m.loss == 0.0);
    l.tcp(25, Some(210));
    assert!(l.warned(Rule::Latency));
    assert!(l.m.take_events().contains(&Event::RouterSpike { ms: 25 }));
}

#[test]
fn loss_spread_over_both_targets_is_visible() {
    let mut l = Line::new(limits(0, 0));
    (0..30).for_each(|j| l.ping((j % 10 != 3).then_some(15), (j % 10 != 7).then_some(16)));
    assert_eq!(l.m.loss, 10.0);
    assert!(l.warned(Rule::Loss) && !l.m.offline);
}

#[test]
fn one_lost_packet_is_no_warning() {
    let mut l = Line::new(limits(0, 0));
    (0..30).for_each(|j| l.ping((j != 4).then_some(15), Some(16)));
    assert!(l.m.loss > 0.0 && l.m.loss < 5.0 && !l.warned(Rule::Loss));
}

#[test]
fn one_lost_pair_is_loss_but_no_outage() {
    let mut l = Line::new(limits(0, 0));
    (0..20).for_each(|j| l.ping((j != 10).then_some(15), (j != 10).then_some(16)));
    assert_eq!(l.m.loss, 5.0);
    assert!(!l.m.tcp_mode && !l.m.offline);
}

#[test]
fn a_silent_target_is_no_loss() {
    let mut l = Line::new(limits(0, 0));
    (0..40).for_each(|j| l.ping(Some(15), (j < 10).then_some(16)));
    assert!(l.m.loss == 0.0 && !l.warned(Rule::Loss));

    let mut l = Line::new(limits(0, 0));
    (0..60).for_each(|j| l.ping(Some(12), (!(10..30).contains(&j)).then_some(14)));
    assert_eq!((l.m.packet_loss(l.now).lost, l.m.totals.lost, l.m.silent), (0, 0, [false; 2]));
    // Single lost packets still count.
    (0..20).for_each(|j| l.ping(Some(12), (j % 5 != 0).then_some(14)));
    assert_eq!((l.m.packet_loss(l.now).lost, l.m.totals.lost), (4, 4));
}

#[test]
fn filtered_icmp_is_no_loss() {
    let mut l = Line::new(limits(0, 0));
    (0..10).for_each(|_| l.ping(Some(15), Some(16)));
    l.ping(None, None);
    l.ping(None, None);
    (0..5).for_each(|_| l.tcp(0, Some(20)));
    l.ping(None, None);
    assert!(l.m.tcp_mode && l.m.loss == 0.0 && l.m.active.is_empty() && l.m.totals.lost == 0);
    l.ping(Some(15), Some(16));
    assert!(!l.m.tcp_mode && l.m.loss == 0.0);
    let events = l.m.take_events();
    assert_eq!(events, [Event::TcpFallback, Event::PingBack]);
}

#[test]
fn filtered_icmp_while_one_target_was_silent() {
    let mut l = Line::new(limits(0, 0));
    (0..4).for_each(|_| l.ping(Some(12), None));
    (0..3).for_each(|_| {
        l.now += 2.0;
        l.m.note_probe(Some([None, None]), false, l.now);
    });
    l.m.note_probe(None, true, l.now);
    assert_eq!((l.m.totals.lost, l.m.packet_loss(l.now).lost), (0, 0));
}

#[test]
fn outages_need_two_failed_rounds() {
    let mut l = Line::new(limits(0, 0));
    l.ping(Some(15), Some(16));
    l.unplugged();
    assert!(l.m.totals.outages == 0 && !l.m.offline);
    l.unplugged();
    assert!(l.m.totals.outages == 1 && l.m.offline);
    assert_eq!(l.m.status, Status::NoLink);
    l.ping(Some(15), Some(16));
    assert!(!l.m.offline);
}

#[test]
fn failures_while_connecting_do_not_count() {
    let mut l = Line::new(limits(0, 0));
    l.m.resume(l.now);
    (0..5).for_each(|_| l.unplugged());
    assert_eq!((l.m.totals.outages, l.m.totals.rounds, l.m.status), (0, 0, Status::Connecting));
    assert!(l.m.active.is_empty());
    l.ping(Some(15), Some(16));
    l.unplugged();
    l.unplugged();
    assert_eq!(l.m.totals.outages, 1, "the wait ends with the first answer");
}

#[test]
fn warnings_wait_for_the_configured_time() {
    let mut l = Line::new(limits(70, 6));
    (0..3).for_each(|_| l.ping(Some(90), Some(95)));
    assert!(!l.warned(Rule::Latency));
    l.ping(Some(90), Some(95));
    assert!(l.warned(Rule::Latency));
    l.ping(Some(15), Some(16));
    assert!(l.m.take_events().contains(&Event::Recovered { rule: Rule::Latency }));
}

#[test]
fn slow_lan_and_weak_wifi() {
    let mut l = Line::new(limits(0, 0));
    let ok = Round { router: Some(1), targets: [Some(9), Some(9)], pings: Some([Some(9), Some(9)]), ..Round::default() };
    l.feed(Round { link: Link { mbit: 100, ..wire() }, ..ok.clone() });
    assert_eq!(l.m.status, Status::LanSlow);
    let air = Link { kind: LinkKind::Wifi, mbit: 400, ..Link::default() };
    l.feed(Round { link: air.clone(), wifi_signal: Some(20), ..ok.clone() });
    assert_eq!(l.m.status, Status::WifiWeak);
    l.feed(Round { link: air, wifi_signal: Some(80), ..ok });
    assert_eq!(l.m.status, Status::Stable);
}

#[test]
fn traffic_survives_a_counter_reset() {
    let mut l = Line::new(limits(0, 0));
    let at = |received, sent| Round { link: Link { received, sent, ..wire() }, router: Some(1), targets: [Some(9); 2], pings: Some([Some(9); 2]), ..Round::default() };
    l.feed(at(1_000_000, 0));
    l.feed(at(3_500_000, 250_000));
    assert_eq!((l.m.totals.down, l.m.totals.up), (2_500_000, 250_000));
    assert!((l.m.down_mbit - 10.0).abs() < 1e-9 && (l.m.up_mbit - 1.0).abs() < 1e-9);
    l.feed(at(10, 10));
    assert_eq!(l.m.totals.down, 2_500_000);
}

#[test]
fn jitter_ignores_gaps() {
    assert_eq!(jitter(&[Some(10), Some(14), None, Some(50), Some(52)]), 3.0);
    assert_eq!(jitter(&[]), 0.0);
}
