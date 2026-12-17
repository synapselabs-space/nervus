//! All texts of the interface, English and German side by side.

use crate::state::Snapshot;
use nervus_core::games::{Cause, Session};
use nervus_core::{Event, LinkKind, Rule, Status};

#[derive(Clone, Copy, PartialEq)]
pub struct Texts {
    pub german: bool,
}

impl Texts {
    pub fn pick<'a>(self, english: &'a str, german: &'a str) -> &'a str {
        if self.german { german } else { english }
    }

    // ---- Numbers ----

    /// Digits in groups of three.
    pub fn count(self, n: u64) -> String {
        let digits = n.to_string();
        let mut out = String::new();
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push(if self.german { '.' } else { ',' });
            }
            out.push(c);
        }
        out
    }

    pub fn decimal(self, n: f64, digits: usize) -> String {
        let text = format!("{n:.digits$}");
        if self.german { text.replace('.', ",") } else { text }
    }

    pub fn ms(self, n: Option<u32>) -> String {
        n.map_or("–".into(), |n| format!("{n} ms"))
    }

    pub fn rate(self, mbit: u32) -> String {
        if mbit < 1000 {
            return format!("{mbit} Mbit/s");
        }
        let gbit = (f64::from(mbit) / 1000.0).to_string();
        format!("{} Gbit/s", if self.german { gbit.replace('.', ",") } else { gbit })
    }

    pub fn percent(self, part: u64, all: u64) -> String {
        if all == 0 { "–".into() } else { format!("{} %", self.decimal(100.0 * part as f64 / all as f64, 2)) }
    }

    pub fn bytes(self, n: u64) -> String {
        let n = n as f64;
        if n >= 1e9 { format!("{} GB", self.decimal(n / 1e9, 2)) } else { format!("{} MB", self.decimal(n / 1e6, 1)) }
    }

    /// Steps of the mouse sensor as a distance.
    pub fn distance(self, travel: f64, dpi: u32) -> String {
        let meters = travel * 0.0254 / f64::from(dpi.max(1));
        if meters >= 1000.0 { format!("{} km", self.decimal(meters / 1000.0, 2)) } else { format!("{} m", self.decimal(meters, 2)) }
    }

    /// `2026-12-17` as a short label.
    pub fn short_day(self, day: &str) -> String {
        match (day.get(5..7), day.get(8..10)) {
            (Some(month), Some(day)) if self.german => format!("{day}.{month}."),
            (Some(month), Some(day)) => format!("{month}-{day}"),
            _ => day.into(),
        }
    }

    pub fn average(self, sum: u64, n: u64) -> String {
        if n == 0 { "–".into() } else { format!("{} ms", self.decimal(sum as f64 / n as f64, 1)) }
    }

    pub fn duration(self, seconds: f64) -> String {
        let n = seconds.max(0.0) as u64;
        if n >= 3600 { format!("{} h  {:02} min", self.count(n / 3600), n / 60 % 60) } else { format!("{} min  {:02} s", n / 60, n % 60) }
    }

    pub fn outages(self, n: u64) -> String {
        match n {
            1 => self.pick("1 outage", "1 Störung").into(),
            _ => format!("{} {}", self.count(n), self.pick("outages", "Störungen")),
        }
    }

    /// `2026-12-17 14:03:09` as shown in the history.
    pub fn moment(self, at: &str) -> String {
        match (at.get(..4), at.get(5..7), at.get(8..10), at.get(11..)) {
            (Some(year), Some(month), Some(day), Some(time)) if self.german => format!("{day}.{month}.{year}  {time}"),
            (Some(year), Some(month), Some(day), None) if self.german => format!("{day}.{month}.{year}"),
            _ => at.replace(' ', "  "),
        }
    }

    // ---- States ----

    pub fn period(self, i: usize) -> &'static str {
        let names = if self.german { ["Heute", "Diese Woche", "Dieser Monat", "Insgesamt"] } else { ["Today", "This week", "This month", "All time"] };
        names[i.min(3)]
    }

    pub fn cause(self, cause: Cause) -> &'static str {
        let (english, german) = match cause {
            Cause::AllGood => ("All good", "Alles ruhig"),
            Cause::LossOnly => ("Loss, no spikes", "Verlust ohne Spitzen"),
            Cause::Wifi => ("Wi-Fi or router", "WLAN oder Router"),
            Cause::Home => ("Home network", "Heimnetz"),
            Cause::Busy => ("Line busy", "Leitung ausgelastet"),
            Cause::Route => ("Internet route", "Internetweg"),
        };
        if self.german { german } else { english }
    }

    /// Title and text of the notification after a game.
    pub fn played(self, s: &Session) -> (String, String) {
        let spikes = match s.spikes {
            0 => self.pick("no spikes", "keine Spitzen").to_string(),
            1 => self.pick("1 spike", "1 Spitze").into(),
            n => format!("{n} {}", self.pick("spikes", "Spitzen")),
        };
        let average = s.average().map_or("–".into(), |ms| format!("{ms} ms"));
        let cause = match s.cause() {
            Cause::AllGood => self.pick("Your connection was fine.", "Deine Verbindung war sauber.").into(),
            cause => format!("{}: {}.", self.pick("Likely cause", "Vermutlich"), self.cause(cause)),
        };
        (format!("{} · {}", s.game, self.duration(s.seconds).replace("  ", " ")), format!("{} {average}, {spikes}. {cause}", self.pick("Average ping", "Ping im Schnitt")))
    }

    /// Windows only knows the speed up to the router, not that of the internet line.
    pub fn way(self, kind: LinkKind) -> &'static str {
        match kind {
            LinkKind::Wifi => self.pick("Wi-Fi to the router", "WLAN zum Router"),
            _ => self.pick("Cable to the router", "Kabel zum Router"),
        }
    }

    pub fn link(self, kind: LinkKind) -> &'static str {
        match kind {
            LinkKind::Offline => "Offline",
            LinkKind::Lan => "LAN",
            LinkKind::Wifi if self.german => "WLAN",
            LinkKind::Wifi => "Wi-Fi",
        }
    }

    pub fn status(self, s: &Snapshot) -> &'static str {
        let (english, german) = match s.status {
            _ if s.paused => ("Paused", "Pausiert"),
            Status::Starting => ("Starting", "Messung startet"),
            Status::Connecting => ("Connecting", "Verbindung wird aufgebaut"),
            Status::NoLink => ("Network disconnected", "Netz getrennt"),
            Status::LanSlow => ("LAN below limit", "LAN unter der Grenze"),
            Status::WifiWeak => ("Weak Wi-Fi", "Schwaches WLAN"),
            Status::TestsFailed => ("External tests failed", "Externe Tests fehlgeschlagen"),
            Status::CheckRouter => ("Check router", "Router prüfen"),
            Status::LatencyHigh => ("High latency", "Hohe Latenz"),
            Status::LossHigh => ("Packet loss elevated", "Paketverlust erhöht"),
            Status::PingFiltered => ("Internet reachable", "Internet erreichbar"),
            Status::OneTargetSilent => ("One target not responding", "Ein Ziel ohne Antwort"),
            Status::Stable => ("Connection stable", "Verbindung stabil"),
        };
        if self.german { german } else { english }
    }

    pub fn status_detail(self, s: &Snapshot) -> &'static str {
        let (english, german) = match s.status {
            _ if s.paused => ("", ""),
            Status::Starting => ("", ""),
            Status::Connecting => ("After startup or standby Nervus waits up to 45 seconds for the network.", "Nach Start oder Standby wartet Nervus bis zu 45 Sekunden auf das Netz."),
            Status::NoLink => ("No active LAN or Wi-Fi adapter.", "Kein aktiver LAN- oder WLAN-Adapter."),
            Status::LanSlow => ("Check the plug, cable and router port.", "Prüfe Stecker, Kabel und Router-Port."),
            Status::WifiWeak => ("Check the distance to the router and obstacles.", "Prüfe Abstand zum Router und Hindernisse."),
            Status::TestsFailed if s.router.is_some() => ("The router responds. Other internet services may still work.", "Der Router antwortet. Andere Internetdienste können funktionieren."),
            Status::TestsFailed => ("The router does not respond either. Check your local connection.", "Auch der Router antwortet nicht. Prüfe die lokale Verbindung."),
            Status::CheckRouter => ("The router responds late or not at all. It may also limit pings.", "Der Router reagiert spät oder gar nicht. Das kann auch an einer Ping-Begrenzung liegen."),
            Status::LatencyHigh | Status::LossHigh => ("The router responds quickly. Check line usage and provider.", "Der Router reagiert schnell. Prüfe Auslastung und Anbieter."),
            Status::PingFiltered => ("No ping reply. Showing the TCP connection time on port 443.", "Ping ohne Antwort. Angezeigt wird die Zeit für den TCP-Verbindungsaufbau auf Port 443."),
            Status::OneTargetSilent => ("That alone is not an outage.", "Das allein belegt keinen Ausfall."),
            Status::Stable => ("Router and both internet targets respond.", "Router und beide Internetziele antworten."),
        };
        if self.german { german } else { english }
    }

    fn rule(self, rule: Rule) -> &'static str {
        match rule {
            Rule::Connection if self.german => "Verbindung",
            Rule::Connection => "Connection",
            Rule::Lan => "LAN",
            Rule::Wifi => self.link(LinkKind::Wifi),
            Rule::Latency if self.german => "Latenz",
            Rule::Latency => "Latency",
            Rule::Loss if self.german => "Paketverlust",
            Rule::Loss => "Packet loss",
        }
    }

    pub fn event(self, event: &Event) -> String {
        let pick = |english: &str, german: &str| self.pick(english, german).to_string();
        match event {
            Event::LinkLost => pick("LAN/Wi-Fi disconnected", "LAN/WLAN getrennt"),
            Event::InternetLost => pick("No external connection possible", "Kein externer Verbindungsaufbau möglich"),
            Event::InternetBack => pick("External connection restored", "Externe Verbindung wieder möglich"),
            Event::RouterSpike { ms } => format!("{} · {ms} ms", self.pick("Router spike", "Router-Spitze")),
            Event::LatencySpike { ms, router } => format!("{} · {ms} ms · Router {}", self.pick("Latency spike", "Latenzspitze"), self.ms(*router)),
            Event::TcpFallback => pick("Measuring via TCP · ping targets do not respond", "Messung über TCP · Ping-Ziele antworten nicht"),
            Event::PingBack => pick("Ping available again", "Ping wieder verfügbar"),
            Event::Warning { rule, value } => format!("{} · {}", self.pick("Warning", "Warnung"), self.warning(*rule, *value)),
            Event::Recovered { rule } => format!("{} {}", self.rule(*rule), self.pick("back to normal", "wieder normal")),
            Event::Paused => pick("Paused", "Pausiert"),
            Event::Resumed => pick("Resumed", "Fortgesetzt"),
        }
    }

    pub fn warning(self, rule: Rule, value: u32) -> String {
        match rule {
            Rule::Connection => self.pick("both external tests failed", "beide externen Tests fehlgeschlagen").into(),
            Rule::Lan => format!("{} {}", self.pick("LAN at only", "LAN nur mit"), self.rate(value)),
            Rule::Wifi => format!("{} {value} %", self.pick("Wi-Fi signal at", "WLAN-Signal bei")),
            Rule::Latency => format!("{} {value} ms", self.pick("latency at", "Latenz bei")),
            Rule::Loss => format!("{value} % {}", self.pick("packet loss", "Paketverlust")),
        }
    }

    /// Title and text of a Windows notification.
    pub fn notice(self, rule: Rule, value: u32) -> (String, String) {
        let hint = match rule {
            Rule::Connection => self.pick("The internet cannot be reached.", "Das Internet ist nicht erreichbar.").into(),
            Rule::Lan => format!("{}. {}", self.warning(rule, value), self.pick("Check the cable and the port.", "Prüfe Kabel und Anschluss.")),
            Rule::Wifi => format!("{}.", self.warning(rule, value)),
            Rule::Latency => format!("{} {value} ms.", self.pick("Latency is at", "Die Latenz liegt bei")),
            Rule::Loss => format!("{value} % {}", self.pick("of the test packets were lost in the last minute.", "der Testpakete gingen in der letzten Minute verloren.")),
        };
        (format!("Nervus · {}", self.rule(rule)), hint)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_follow_the_language() {
        let (en, de) = (Texts { german: false }, Texts { german: true });
        assert_eq!([en.count(1_234_567), de.count(1_234_567), en.count(999)], ["1,234,567", "1.234.567", "999"]);
        assert_eq!([en.percent(9, 5400), de.percent(9, 5400), de.percent(0, 0)], ["0.17 %", "0,17 %", "–"]);
        assert_eq!([de.rate(2500), en.rate(1000), en.rate(866)], ["2,5 Gbit/s", "1 Gbit/s", "866 Mbit/s"]);
        assert_eq!([en.duration(81_234.0), en.duration(61.0)], ["22 h  33 min", "1 min  01 s"]);
        assert_eq!([de.moment("2026-12-17 14:03:09"), en.moment("2026-12-17 14:03:09")], ["17.12.2026  14:03:09", "2026-12-17  14:03:09"]);
    }
}
