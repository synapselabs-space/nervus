//! Everything Nervus remembers, in one SQLite file on this PC.

use crate::speed::Speed;
use nervus_core::activity::Activity;
use nervus_core::games::Session;
use nervus_core::journal::{Hour, Outage};
use nervus_core::{Event, Totals};
use rusqlite::{Connection, OptionalExtension, Result, params};
use serde::de::DeserializeOwned;
use std::path::Path;

/// More game sessions are not kept.
const SESSIONS: u32 = 300;

pub struct Store(Connection);

#[derive(Clone)]
pub struct Entry {
    /// Local time, `2026-12-17 14:03:09`.
    pub at: String,
    pub event: Event,
}

/// Average latency and outages of one day.
#[derive(Clone)]
pub struct Point {
    pub day: String,
    pub average: f64,
    pub outages: u64,
}

impl Point {
    pub fn of(day: &str, totals: &Totals) -> Self {
        let answered = totals.rounds.saturating_sub(totals.unreachable).max(1);
        Self { day: day.into(), average: totals.latency_sum as f64 / answered as f64, outages: totals.outages }
    }
}

#[derive(Clone, Copy, Default)]
pub struct HourSum {
    pub rounds: u64,
    pub failed: u64,
    pub latency_sum: u64,
}

impl HourSum {
    pub fn average(&self) -> Option<f64> {
        let answered = self.rounds.saturating_sub(self.failed);
        (answered > 0).then(|| self.latency_sum as f64 / answered as f64)
    }
}

impl From<Hour> for HourSum {
    fn from(hour: Hour) -> Self {
        Self { rounds: hour.rounds, failed: hour.failed, latency_sum: hour.latency.iter().map(|(ms, n)| u64::from(*ms) * n).sum() }
    }
}

/// How the line behaves over the day, by hour.
#[derive(Clone, Copy, Default)]
pub struct Rhythm(pub [HourSum; 24]);

impl Rhythm {
    pub fn plus(mut self, other: &Rhythm) -> Self {
        for (sum, hour) in self.0.iter_mut().zip(other.0) {
            sum.rounds += hour.rounds;
            sum.failed += hour.failed;
            sum.latency_sum += hour.latency_sum;
        }
        self
    }
}

/// A damaged or newer record counts as empty instead of stopping everything.
fn read<T: DeserializeOwned + Default>(text: Option<String>) -> T {
    text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::prepare(Connection::open(path)?)
    }

    #[cfg(test)]
    pub fn memory() -> Self {
        Self::prepare(Connection::open_in_memory().unwrap()).unwrap()
    }

    fn prepare(db: Connection) -> Result<Self> {
        // WAL keeps the file intact if the PC loses power while writing.
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA cache_size = -512;
             CREATE TABLE IF NOT EXISTS days (day TEXT PRIMARY KEY, totals TEXT NOT NULL) STRICT;
             CREATE TABLE IF NOT EXISTS activity (day TEXT PRIMARY KEY, counts TEXT NOT NULL) STRICT;
             CREATE TABLE IF NOT EXISTS hours (day TEXT, hour INTEGER, rounds INTEGER NOT NULL, failed INTEGER NOT NULL,
               latency_sum INTEGER NOT NULL, data TEXT NOT NULL, PRIMARY KEY (day, hour)) STRICT;
             CREATE INDEX IF NOT EXISTS hour_sums ON hours (day, hour, rounds, failed, latency_sum);
             CREATE TABLE IF NOT EXISTS outages (id INTEGER PRIMARY KEY, start TEXT NOT NULL, end TEXT NOT NULL, seconds REAL NOT NULL, home INTEGER NOT NULL) STRICT;
             CREATE TABLE IF NOT EXISTS sessions (id INTEGER PRIMARY KEY, data TEXT NOT NULL) STRICT;
             CREATE TABLE IF NOT EXISTS speeds (id INTEGER PRIMARY KEY, at TEXT NOT NULL, data TEXT NOT NULL) STRICT;
             CREATE TABLE IF NOT EXISTS events (id INTEGER PRIMARY KEY, at TEXT NOT NULL, event TEXT NOT NULL) STRICT;
             CREATE TABLE IF NOT EXISTS settings (name TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;",
        )?;
        Ok(Self(db))
    }

    fn text(&self, query: &str, key: &str) -> Result<Option<String>> {
        self.0.query_row(query, [key], |r| r.get(0)).optional()
    }

    pub fn day(&self, day: &str) -> Result<(Totals, Activity)> {
        let totals = self.text("SELECT totals FROM days WHERE day = ?1", day)?;
        Ok((read(totals), read(self.text("SELECT counts FROM activity WHERE day = ?1", day)?)))
    }

    pub fn save_day(&self, day: &str, totals: &Totals, activity: &Activity) -> Result<()> {
        self.0.execute("INSERT INTO days VALUES (?1, ?2) ON CONFLICT (day) DO UPDATE SET totals = excluded.totals", params![day, write(totals)])?;
        if *activity != Activity::default() {
            self.0.execute("INSERT INTO activity VALUES (?1, ?2) ON CONFLICT (day) DO UPDATE SET counts = excluded.counts", params![day, write(activity)])?;
        }
        Ok(())
    }

    /// Sum of all days from `first` up to, but not including, `before`.
    pub fn sum(&self, first: &str, before: &str) -> Result<(Totals, Activity)> {
        let mut sum = (Totals::default(), Activity::default());
        let mut query = self.0.prepare("SELECT totals FROM days WHERE day >= ?1 AND day < ?2")?;
        for text in query.query_map([first, before], |r| r.get(0))? {
            sum.0.add(&read(Some(text?)));
        }
        let mut query = self.0.prepare("SELECT counts FROM activity WHERE day >= ?1 AND day < ?2")?;
        for text in query.query_map([first, before], |r| r.get(0))? {
            sum.1.add(&read(Some(text?)));
        }
        Ok(sum)
    }

    /// One point for each of the last 365 measured days before `before`, oldest first.
    pub fn points(&self, before: &str) -> Result<Vec<Point>> {
        let mut query = self.0.prepare("SELECT day, totals FROM days WHERE day < ?1 ORDER BY day DESC LIMIT 365")?;
        let mut points = Vec::new();
        for row in query.query_map([before], |r| Ok((r.get::<_, String>(0)?, r.get(1)?)))? {
            let (day, text) = row?;
            let totals: Totals = read(Some(text));
            if totals.rounds > totals.unreachable {
                points.push(Point::of(&day, &totals));
            }
        }
        points.reverse();
        Ok(points)
    }

    pub fn hour(&self, day: &str, hour: u32) -> Result<Hour> {
        Ok(read(self.0.query_row("SELECT data FROM hours WHERE day = ?1 AND hour = ?2", params![day, hour], |r| r.get(0)).optional()?))
    }

    pub fn save_hour(&self, day: &str, hour: u32, data: &Hour) -> Result<()> {
        if data.rounds == 0 {
            return Ok(());
        }
        let sum = HourSum::from(data.clone());
        self.0.execute(
            "INSERT INTO hours VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT (day, hour) DO UPDATE SET rounds = excluded.rounds, failed = excluded.failed, latency_sum = excluded.latency_sum, data = excluded.data",
            params![day, hour, sum.rounds as i64, sum.failed as i64, sum.latency_sum as i64, write(data)],
        )?;
        Ok(())
    }

    /// Passes on every hour from `first` to `last`, oldest first.
    pub fn hours(&self, first: &str, last: &str, mut each: impl FnMut(String, usize, Hour)) -> Result<()> {
        let mut query = self.0.prepare("SELECT day, hour, data FROM hours WHERE day >= ?1 AND day <= ?2 ORDER BY day, hour")?;
        for row in query.query_map([first, last], |r| Ok((r.get(0)?, r.get::<_, u8>(1)?, r.get(2)?)))? {
            let (day, hour, text) = row?;
            each(day, hour.into(), read(Some(text)));
        }
        Ok(())
    }

    pub fn rhythm(&self, first: &str, last: &str) -> Result<Rhythm> {
        let mut query = self.0.prepare("SELECT hour, sum(rounds), sum(failed), sum(latency_sum) FROM hours WHERE day >= ?1 AND day <= ?2 GROUP BY hour")?;
        let mut rhythm = Rhythm::default();
        for row in query.query_map([first, last], |r| Ok((r.get::<_, u8>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?)))? {
            let (hour, rounds, failed, latency_sum) = row?;
            if let Some(sum) = rhythm.0.get_mut(usize::from(hour)) {
                *sum = HourSum { rounds: rounds as u64, failed: failed as u64, latency_sum: latency_sum as u64 };
            }
        }
        Ok(rhythm)
    }

    pub fn add_outage(&self, o: &Outage) -> Result<()> {
        self.0.execute("INSERT INTO outages (start, end, seconds, home) VALUES (?1, ?2, ?3, ?4)", params![o.start, o.end, o.seconds, o.home])?;
        Ok(())
    }

    /// Outages that began on the days from `first` to `last`.
    pub fn outages(&self, first: &str, last: &str) -> Result<Vec<Outage>> {
        let mut query = self.0.prepare("SELECT start, end, seconds, home FROM outages WHERE start >= ?1 AND substr(start, 1, 10) <= ?2 ORDER BY id")?;
        query.query_map([first, last], |r| Ok(Outage { start: r.get(0)?, end: r.get(1)?, seconds: r.get(2)?, home: r.get(3)? }))?.collect()
    }

    pub fn add_session(&self, session: &Session) -> Result<()> {
        self.0.execute("INSERT INTO sessions (data) VALUES (?1)", [write(session)])?;
        self.0.execute("DELETE FROM sessions WHERE id <= (SELECT max(id) FROM sessions) - ?1", [SESSIONS])?;
        Ok(())
    }

    /// Newest first.
    pub fn sessions(&self) -> Result<Vec<Session>> {
        let mut query = self.0.prepare("SELECT data FROM sessions ORDER BY id DESC")?;
        query.query_map([], |r| Ok(read(Some(r.get(0)?))))?.collect()
    }

    pub fn add_speed(&self, speed: &Speed) -> Result<()> {
        self.0.execute("INSERT INTO speeds (at, data) VALUES (?1, ?2)", params![speed.at, write(speed)])?;
        Ok(())
    }

    /// Speed tests on the days from `first` to `last`, newest first.
    pub fn speeds(&self, first: &str, last: &str) -> Result<Vec<Speed>> {
        let mut query = self.0.prepare("SELECT data FROM speeds WHERE at >= ?1 AND substr(at, 1, 10) <= ?2 ORDER BY id DESC")?;
        query.query_map([first, last], |r| Ok(read(Some(r.get(0)?))))?.collect()
    }

    /// Deletes measurements and events from before a day. The sums of the days stay.
    pub fn forget_before(&self, day: &str) -> Result<()> {
        self.0.execute("DELETE FROM hours WHERE day < ?1", [day])?;
        self.0.execute("DELETE FROM outages WHERE start < ?1", [day])?;
        self.0.execute("DELETE FROM events WHERE at < ?1", [day])?;
        self.0.execute("DELETE FROM speeds WHERE at < ?1", [day])?;
        Ok(())
    }

    pub fn add_event(&self, entry: &Entry) -> Result<()> {
        self.0.execute("INSERT INTO events (at, event) VALUES (?1, ?2)", params![entry.at, write(&entry.event)])?;
        Ok(())
    }

    /// Newest first.
    pub fn events(&self, limit: u32) -> Result<Vec<Entry>> {
        let mut query = self.0.prepare("SELECT at, event FROM events ORDER BY id DESC LIMIT ?1")?;
        let rows = query.query_map([limit], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))?;
        let mut list = Vec::new();
        for row in rows {
            let (at, text) = row?;
            // Events of a newer version that this one does not know are skipped.
            if let Ok(event) = serde_json::from_str(&text) {
                list.push(Entry { at, event });
            }
        }
        Ok(list)
    }

    pub fn setting(&self, name: &str) -> Result<Option<String>> {
        self.text("SELECT value FROM settings WHERE name = ?1", name)
    }

    pub fn set(&self, name: &str, value: &str) -> Result<()> {
        self.0.execute("INSERT INTO settings VALUES (?1, ?2) ON CONFLICT (name) DO UPDATE SET value = excluded.value", [name, value])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nervus_core::Rule;

    #[test]
    fn days_add_up_to_periods() {
        let s = Store::memory();
        let activity = |n| Activity { clicks: [n, 0, 0, 0, 0], ..Activity::default() };
        for (day, sent) in [("2026-11-30", 1), ("2026-12-01", 10), ("2026-12-02", 100)] {
            s.save_day(day, &Totals { sent, rounds: 2, latency_sum: 50, ..Totals::default() }, &activity(sent)).unwrap();
        }
        s.save_day("2026-12-02", &Totals { sent: 200, ..Totals::default() }, &activity(200)).unwrap();
        let sum = |first: &str, before: &str| s.sum(first, before).map(|(t, a)| (t.sent, a.all_clicks())).unwrap();
        assert_eq!(sum("2026-12-01", "2026-12-03"), (210, 210));
        assert_eq!(sum("", "2026-12-02"), (11, 11));
        assert_eq!(s.day("2026-12-02").unwrap().0.sent, 200);
        assert_eq!(s.day("2027-01-01").unwrap(), Default::default());
        let points = s.points("2026-12-03").unwrap();
        assert_eq!(points.iter().map(|p| (p.day.as_str(), p.average)).collect::<Vec<_>>(), [("2026-11-30", 25.0), ("2026-12-01", 25.0)]);
    }

    #[test]
    fn hours_outages_and_sessions_come_back() {
        let s = Store::memory();
        let hour = |rounds| Hour { rounds, failed: 1, latency: [(20, rounds - 1)].into(), ..Hour::default() };
        s.save_hour("2026-12-01", 5, &hour(10)).unwrap();
        s.save_hour("2026-12-01", 5, &hour(11)).unwrap();
        s.save_hour("2026-12-02", 5, &hour(21)).unwrap();
        s.save_hour("2026-12-02", 6, &Hour::default()).unwrap();
        assert_eq!(s.hour("2026-12-01", 5).unwrap(), hour(11));
        let five = s.rhythm("", "2026-12-02").unwrap().0[5];
        assert_eq!((five.rounds, five.failed, five.average()), (32, 2, Some(20.0)));
        let mut seen = Vec::new();
        s.hours("2026-12-01", "2026-12-02", |day, hour, data| seen.push((day, hour, data.rounds))).unwrap();
        assert_eq!(seen, [("2026-12-01".into(), 5, 11), ("2026-12-02".into(), 5, 21)]);

        let outage = Outage { start: "2026-12-02 23:59:58".into(), end: "2026-12-03 00:00:10".into(), seconds: 12.0, home: true };
        s.add_outage(&outage).unwrap();
        assert_eq!(s.outages("2026-12-02", "2026-12-02").unwrap(), [outage]);
        assert!(s.outages("2026-12-03", "2026-12-03").unwrap().is_empty());
        for i in 0..SESSIONS + 5 {
            s.add_session(&Session { spikes: i, ..Session::default() }).unwrap();
        }
        let sessions = s.sessions().unwrap();
        assert_eq!((sessions.len(), sessions[0].spikes), (SESSIONS as usize, SESSIONS + 4));
        s.forget_before("2026-12-02").unwrap();
        assert_eq!((s.hour("2026-12-01", 5).unwrap().rounds, s.hour("2026-12-02", 5).unwrap().rounds), (0, 21));
    }

    #[test]
    fn events_and_settings_come_back() {
        let s = Store::memory();
        let list = [Event::InternetLost, Event::Warning { rule: Rule::Loss, value: 7 }];
        for event in list.clone() {
            s.add_event(&Entry { at: "2026-12-17 14:00:00".into(), event }).unwrap();
        }
        s.0.execute("INSERT INTO events (at, event) VALUES ('x', '{\"type\":\"from_the_future\"}')", []).unwrap();
        let back: Vec<Event> = s.events(10).unwrap().into_iter().map(|e| e.event).collect();
        assert_eq!(back, [list[1].clone(), list[0].clone()]);
        s.set("language", "de").unwrap();
        s.set("language", "en").unwrap();
        assert_eq!(s.setting("language").unwrap().as_deref(), Some("en"));
        assert_eq!(s.setting("missing").unwrap(), None);
    }
}
