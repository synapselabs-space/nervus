//! Smooth movement. Every moving value is a critically damped spring: it starts and stops softly, never
//! overshoots, and can change its target at any moment without a jump.

use std::collections::HashMap;

struct Spring {
    value: f32,
    speed: f32,
    target: f32,
    /// Stiffness. The movement takes about 5 / `pull` seconds.
    pull: f32,
}

/// Values are found by a number that belongs to one element of the window.
#[derive(Default)]
pub struct Motion {
    springs: HashMap<u32, Spring>,
    /// Animations are switched off in Windows.
    pub calm: bool,
}

impl Motion {
    pub fn new(calm: bool) -> Self {
        Self { calm, ..Self::default() }
    }

    /// Sets where the value should go and returns where it is. A new value starts at its target.
    pub fn to(&mut self, id: u32, target: f32, pull: f32) -> f32 {
        let spring = self.springs.entry(id).or_insert(Spring { value: target, speed: 0.0, target, pull });
        spring.target = target;
        spring.pull = pull;
        if self.calm {
            spring.value = target;
        }
        spring.value
    }

    /// Puts the value somewhere else at once, from where it moves back to its target.
    pub fn jump(&mut self, id: u32, value: f32) {
        if let Some(spring) = self.springs.get_mut(&id)
            && !self.calm
        {
            spring.value = value;
            spring.speed = 0.0;
        }
    }

    pub fn forget(&mut self, id: u32) {
        self.springs.remove(&id);
    }

    pub fn step(&mut self, seconds: f32) {
        for s in self.springs.values_mut().filter(|s| s.moves()) {
            // Exact solution of the spring, so the movement is the same at every frame rate.
            let away = s.value - s.target;
            let push = (s.speed + s.pull * away) * seconds;
            let fade = (-s.pull * seconds).exp();
            s.value = s.target + (away + push) * fade;
            s.speed = (s.speed - s.pull * push) * fade;
            if (s.value - s.target).abs() < 0.002 && s.speed.abs() < 0.05 {
                s.value = s.target;
                s.speed = 0.0;
            }
        }
    }

    pub fn moving(&self) -> bool {
        self.moving_besides(&[])
    }

    /// Whether anything moves that is not in the list.
    pub fn moving_besides(&self, ids: &[u32]) -> bool {
        self.springs.iter().any(|(id, s)| s.moves() && !ids.contains(id))
    }

    pub fn moves(&self, id: u32) -> bool {
        self.springs.get(&id).is_some_and(Spring::moves)
    }
}

impl Spring {
    fn moves(&self) -> bool {
        self.value != self.target || self.speed != 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrives_without_overshoot_at_any_frame_rate() {
        for rate in [30.0, 60.0, 144.0] {
            let mut m = Motion::default();
            assert_eq!(m.to(1, 0.0, 25.0), 0.0, "a new value does not move");
            let mut last = 0.0;
            for _ in 0..rate as usize {
                let value = m.to(1, 1.0, 25.0);
                assert!(value >= last && value <= 1.0);
                last = value;
                m.step(1.0 / rate);
            }
            assert!(!m.moving());
            assert_eq!(m.to(1, 1.0, 25.0), 1.0);
        }
    }

    #[test]
    fn half_way_is_the_same_at_any_frame_rate() {
        let half = |rate: usize| {
            let mut m = Motion::default();
            m.to(1, 0.0, 25.0);
            m.to(1, 1.0, 25.0);
            (0..rate / 10).for_each(|_| m.step(1.0 / rate as f32));
            m.to(1, 1.0, 25.0)
        };
        assert!((half(30) - half(240)).abs() < 1e-3);
    }

    #[test]
    fn calm_means_no_movement() {
        let mut m = Motion::new(true);
        m.to(1, 0.0, 25.0);
        assert_eq!(m.to(1, 1.0, 25.0), 1.0);
        assert!(!m.moving());
    }
}
