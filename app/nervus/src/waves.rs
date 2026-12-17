//! The contour waves, drawn straight into the pixels of the window. Decoration only, they do not show
//! measurements. Every line is a function of x, so a column needs no general shape drawing: that keeps
//! 60 pictures per second cheap without loading a graphics driver.

/// Part of a picture in pixels, right and bottom excluded.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Area {
    pub fn cut(self, other: Area) -> Area {
        let left = self.left.max(other.left);
        let top = self.top.max(other.top);
        Area { left, top, right: self.right.min(other.right).max(left), bottom: self.bottom.min(other.bottom).max(top) }
    }

    pub fn width(self) -> usize {
        (self.right - self.left) as usize
    }

    pub fn height(self) -> usize {
        (self.bottom - self.top) as usize
    }
}

/// Positions and sizes in pixels.
pub struct Waves {
    pub lines: usize,
    /// Opacity of the last line and what the first one has on top.
    pub opacity: (f32, f32),
    pub width: f32,
    pub left: f32,
    pub span: f32,
    pub middle: f32,
    /// Height of the swing.
    pub grow: f32,
    /// The waves appear between these two points.
    pub fade: (f32, f32),
    /// Corner radius of `bounds`, the waves stay inside of it.
    pub corner: f32,
    pub bounds: Area,
}

const INK: [f32; 3] = [119.0, 241.0, 199.0];

impl Waves {
    /// `pixels` is a picture with `stride` pixels per row, only `clip` is touched.
    pub fn draw(&self, pixels: &mut [u32], stride: usize, clip: Area, time: f32) {
        let rows = (pixels.len() / stride.max(1)) as i32;
        let clip = clip.cut(self.bounds).cut(Area { left: 0, top: 0, right: stride as i32, bottom: rows });
        let swell = 1.0 + 0.1 * (time * 0.43).sin();
        // sin(a + b) falls apart into parts per line and parts per column, the inner loop only multiplies.
        let lines: Vec<_> = (0..self.lines)
            .map(|i| {
                let t = i as f32 / (self.lines - 1) as f32;
                let (sa, ca) = (t * 3.1 - 1.6 - time * 0.62).sin_cos();
                let (sb, cb) = (time * 0.37 - 2.1 * t).sin_cos();
                let alpha = self.opacity.0 + self.opacity.1 * (1.0 - t) * (1.0 - t);
                (self.middle + ((t - 0.5) * 60.0 + 4.0) * self.grow, sa, ca, sb, cb, alpha)
            })
            .collect();
        for x in clip.left.max(self.left as i32)..clip.right {
            let at = x as f32 + 0.5;
            let fade = ((at - self.fade.0) / (self.fade.1 - self.fade.0)).clamp(0.0, 1.0);
            let fade = fade * fade * (3.0 - 2.0 * fade);
            if fade <= 0.004 {
                continue;
            }
            // Near the rounded corners the column is shorter.
            let side = (self.corner - (at - self.bounds.left as f32).min(self.bounds.right as f32 - at)).max(0.0);
            let inset = (self.corner - (self.corner * self.corner - side * side).max(0.0).sqrt()).ceil() as i32;
            let (top, bottom) = (clip.top.max(self.bounds.top + inset), clip.bottom.min(self.bounds.bottom - inset));
            let f = (at - self.left) / self.span;
            let (sp, cp) = (f * 8.6).sin_cos();
            let (sq, cq) = (f * 13.4).sin_cos();
            let reach = 12.0 + f * 35.0;
            for &(low, sa, ca, sb, cb, alpha) in &lines {
                let (sin_p, cos_p) = ((sp * ca + cp * sa) * swell, (cp * ca - sp * sa) * swell);
                let (sin_q, cos_q) = (sq * cb + cq * sb, cq * cb - sq * sb);
                let y = low + (sin_p * reach + cos_q * 13.0) * self.grow;
                let slope = (cos_p * 8.6 * reach + 35.0 * sin_p - 174.2 * sin_q) * self.grow / self.span;
                // Distance to the line, not to the point above it: steep parts stay as thin as flat ones.
                let lean = 1.0 / (1.0 + slope * slope).sqrt();
                let half = self.width * 0.5 + 0.5;
                let tall = half / lean;
                let first = ((y - tall - 0.5).ceil() as i32).max(top);
                let last = ((y + tall - 0.5).floor() as i32).min(bottom - 1);
                for row in first..=last {
                    let cover = (half - (row as f32 + 0.5 - y).abs() * lean).clamp(0.0, 1.0);
                    let pixel = &mut pixels[row as usize * stride + x as usize];
                    *pixel = mix(*pixel, INK, cover * alpha * fade);
                }
            }
        }
    }
}

fn mix(back: u32, ink: [f32; 3], alpha: f32) -> u32 {
    let a = (alpha * 256.0) as u32;
    let channel = |shift: u32, ink: f32| ((((back >> shift) & 255) * (256 - a) + ink as u32 * a) >> 8) << shift;
    0xFF00_0000 | channel(16, ink[0]) | channel(8, ink[1]) | channel(0, ink[2])
}

/// Moves `pixels` towards `other`, `amount` from 0 to 1.
pub fn cross_fade(pixels: &mut [u32], other: &[u32], amount: f32) {
    let b = (amount.clamp(0.0, 1.0) * 256.0) as u32;
    let a = 256 - b;
    for (p, o) in pixels.iter_mut().zip(other) {
        // Two channels at once, each has 8 bits of room.
        let rb = (((*p & 0xFF00FF) * a + (o & 0xFF00FF) * b) >> 8) & 0xFF00FF;
        let g = (((*p & 0x00FF00) * a + (o & 0x00FF00) * b) >> 8) & 0x00FF00;
        *p = 0xFF00_0000 | rb | g;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waves(bounds: Area) -> Waves {
        let (w, h) = (bounds.width() as f32, bounds.height() as f32);
        Waves { lines: 40, opacity: (0.09, 0.7), width: 0.9, left: bounds.left as f32, span: w, middle: bounds.top as f32 + h / 2.0, grow: h / 178.0, fade: (-2.0, -1.0), corner: 20.0, bounds }
    }

    #[test]
    fn stays_inside_clip_and_bounds() {
        let bounds = Area { left: 10, top: 10, right: 290, bottom: 110 };
        for clip in [bounds, Area { left: -50, top: -50, right: 999, bottom: 999 }, Area { left: 40, top: 60, right: 80, bottom: 70 }] {
            let mut pixels = vec![0xFF00_0000; 300 * 120];
            (0..200).for_each(|i| waves(bounds).draw(&mut pixels, 300, clip, i as f32 * 0.37));
            let inside = bounds.cut(clip);
            let touched: Vec<_> = (0..pixels.len()).filter(|&i| pixels[i] != 0xFF00_0000).map(|i| ((i % 300) as i32, (i / 300) as i32)).collect();
            assert!(!touched.is_empty());
            assert!(touched.iter().all(|&(x, y)| x >= inside.left && x < inside.right && y >= inside.top && y < inside.bottom));
            assert!(!touched.contains(&(10, 10)), "the corner stays free");
        }
    }

    /// Milliseconds per picture: `cargo test --release -p nervus -- --ignored --nocapture cost`
    #[test]
    #[ignore]
    fn cost_of_a_picture() {
        let bounds = Area { left: 568, top: 96, right: 1147, bottom: 273 };
        let mut pixels = vec![0xFF17_1C1E; 1172 * 708];
        let start = std::time::Instant::now();
        (0..1000).for_each(|i| waves(bounds).draw(&mut pixels, 1172, bounds, i as f32 * 0.016));
        println!("{:.3} ms", start.elapsed().as_secs_f64());
    }

    #[test]
    fn fading_reaches_both_ends() {
        let (from, to) = (vec![0xFF10_2030; 4], vec![0xFFF0_E0D0; 4]);
        for (amount, wanted) in [(0.0, &from), (1.0, &to)] {
            let mut pixels = from.clone();
            cross_fade(&mut pixels, &to, amount);
            assert_eq!(&pixels, wanted);
        }
    }
}
