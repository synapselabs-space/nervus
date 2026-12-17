//! Counted key presses, clicks and app times of one day. Only sums: no order, no text, no positions.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Left, right, middle and the two side buttons.
pub const BUTTONS: usize = 5;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Activity {
    /// Presses per key, by scan code. Keys of the extended block have 128 on top.
    pub keys: BTreeMap<u16, u64>,
    /// Seconds in the foreground per program.
    pub apps: BTreeMap<String, f64>,
    pub clicks: [u64; BUTTONS],
    /// Distance in steps of the mouse sensor.
    pub travel: f64,
    /// Clicks and distance per hour of the day.
    pub hours: [(u64, f64); 24],
}

impl Activity {
    pub fn add(&mut self, other: &Activity) {
        for (key, n) in &other.keys {
            *self.keys.entry(*key).or_default() += n;
        }
        for (app, seconds) in &other.apps {
            // The name is only copied if it is new.
            match self.apps.get_mut(app) {
                Some(sum) => *sum += seconds,
                None => drop(self.apps.insert(app.clone(), *seconds)),
            }
        }
        for (sum, n) in self.clicks.iter_mut().zip(other.clicks) {
            *sum += n;
        }
        self.travel += other.travel;
        for (sum, hour) in self.hours.iter_mut().zip(other.hours) {
            sum.0 += hour.0;
            sum.1 += hour.1;
        }
    }

    pub fn presses(&self) -> u64 {
        self.keys.values().sum()
    }

    pub fn all_clicks(&self) -> u64 {
        self.clicks.iter().sum()
    }

    pub fn app_seconds(&self) -> f64 {
        self.apps.values().sum()
    }

    /// Most used first. Equal counts keep the order of the keys, so the list does not jump.
    pub fn top_keys(&self) -> Vec<(u16, u64)> {
        let mut list: Vec<_> = self.keys.iter().map(|(k, n)| (*k, *n)).collect();
        list.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        list
    }

    pub fn top_apps(&self) -> Vec<(&str, f64)> {
        let mut list: Vec<_> = self.apps.iter().map(|(app, s)| (app.as_str(), *s)).collect();
        list.sort_by(|a, b| b.1.total_cmp(&a.1));
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_add_up_and_the_most_used_comes_first() {
        let mut a = Activity { keys: [(30, 2), (31, 5)].into(), apps: [("a".into(), 10.0)].into(), clicks: [1, 0, 0, 0, 0], ..Activity::default() };
        let mut b = Activity { keys: [(30, 4)].into(), apps: [("a".into(), 5.0), ("b".into(), 60.0)].into(), clicks: [2, 3, 0, 0, 0], travel: 7.0, ..Activity::default() };
        b.hours[13] = (5, 7.0);
        a.add(&b);
        assert_eq!(a.top_keys(), [(30, 6), (31, 5)]);
        assert_eq!(a.top_apps(), [("b", 60.0), ("a", 15.0)]);
        assert_eq!((a.presses(), a.all_clicks(), a.travel, a.hours[13]), (11, 6, 7.0, (5, 7.0)));
        let text = serde_json::to_string(&a).unwrap();
        assert_eq!(serde_json::from_str::<Activity>(&text).unwrap(), a);
    }
}
