//! Opening animation, drawn from the shapes of the logo: the tile appears, the bars grow, the synapse
//! connects and fires, then the logo moves to its place in the rail. A click or key skips it.

use crate::gfx::*;
use crate::state::report;
use crate::waves::{Waves, cross_fade};

const FIRE: f32 = 1.15;
const LEAVE: f32 = 2.45;
const DONE: f32 = 3.2;

#[derive(Default)]
pub struct Splash {
    time: f32,
    /// The finished window without its logo.
    window: Vec<u32>,
}

fn between(e: f32, a: f32, b: f32) -> f32 {
    ((e - a) / (b - a)).clamp(0.0, 1.0)
}

fn ease(e: f32, a: f32, b: f32) -> f32 {
    1.0 - (1.0 - between(e, a, b)).powi(3)
}

fn glide(e: f32, a: f32, b: f32) -> f32 {
    let n = between(e, a, b);
    n * n * n * (n * (6.0 * n - 15.0) + 10.0)
}

fn mix(a: f32, b: f32, n: f32) -> f32 {
    a + (b - a) * n
}

impl Splash {
    /// Jumps to the last part instead of cutting the picture off.
    pub fn skip(&mut self) {
        self.time = self.time.max(LEAVE);
    }

    /// The finished window has to be drawn before the next picture.
    pub fn needs_window(&self) -> bool {
        self.time >= LEAVE && self.window.is_empty()
    }

    #[cfg(test)]
    pub fn flies(&self) -> bool {
        self.time > LEAVE
    }

    /// Draws the next picture. Returns false when the animation is over. `logo` is its final place.
    pub fn frame(&mut self, g: &mut Gfx, seconds: f32, logo: (f32, f32, f32)) -> bool {
        if self.needs_window() {
            self.window = g.pixels().0.to_vec();
        } else {
            // Loading the fonts and the first picture must not eat up the beginning.
            self.time += seconds.min(0.04);
            // The flight starts with the next picture, when the finished window is there.
            if self.window.is_empty() {
                self.time = self.time.min(LEAVE);
            }
        }
        let e = self.time;
        if e >= DONE {
            return false;
        }
        let (w, h) = g.size();
        let (cx, cy, size) = (w / 2.0, h / 2.0 - 44.0, (h * 0.24).min(148.0));
        let px = g.scale;
        let bounds = g.whole();
        let seen = ease(e, FIRE, FIRE + 0.7);
        let (pixels, stride) = g.pixels();
        pixels.fill(0xFF00_0000 | BG);
        if seen > 0.0 {
            let waves = Waves {
                lines: 14,
                opacity: (0.05 * seen, 0.17 * seen),
                width: 1.1 * px,
                left: -10.0 * px,
                span: (w + 20.0) * px,
                middle: cy * px,
                grow: (1.0 + h / 1600.0) * px,
                fade: (-2.0, -1.0),
                corner: 0.0,
                bounds,
            };
            waves.draw(pixels, stride, bounds, e);
        }
        if self.window.len() == pixels.len() {
            cross_fade(pixels, &self.window, ease(e, LEAVE, DONE));
        } else if !self.window.is_empty() {
            // The size of the window changed meanwhile.
            return false;
        }

        let drawn = g.paint(|g| {
            g.origin = (0.0, 0.0);
            for delay in [0.0, 0.2] {
                let n = ease(e, FIRE + delay, FIRE + delay + 0.85);
                if n > 0.0 && n < 1.0 {
                    let d = size * (1.0 + 0.75 * n);
                    g.outline(cx - d / 2.0, cy - d / 2.0, d, d, MINT, 0.6 * (1.0 - n), d * 0.23 + size * 0.2 * n, 2.4 - 1.6 * n);
                }
            }
            let go = glide(e, LEAVE, DONE);
            let grow = ease(e, 0.0, 0.6);
            let kick = (std::f32::consts::PI * between(e, FIRE, FIRE + 0.34)).sin() * 0.045;
            let (x, y, small) = logo;
            g.emblem(
                mix(cx, x + small / 2.0, go),
                mix(cy, y + small / 2.0, go),
                mix(size, small, go) * (0.72 + 0.28 * grow + kick),
                grow,
                (ease(e, 0.28, 0.85), ease(e, 0.4, 0.97)),
                ease(e, 0.5, 0.8),
                ease(e, 0.72, FIRE + 0.05),
            );
            let gone = 1.0 - ease(e, LEAVE - 0.16, LEAVE);
            let rise = ease(e, FIRE + 0.05, FIRE + 0.5);
            g.text_faded(0.0, cy + size / 2.0 + 18.0 + 12.0 * (1.0 - rise), w, "Nervus", 40.0, Font::Bold, WHITE, Align::Center, rise * gone);
            g.text_faded(0.0, cy + size / 2.0 + 78.0, w, "MADE BY SYNAPSE LABS", 13.0, Font::Bold, DIM, Align::Center, ease(e, FIRE + 0.28, FIRE + 0.75) * gone);
        });
        if let Err(error) = drawn {
            report("opening animation", error);
            return false;
        }
        true
    }
}
