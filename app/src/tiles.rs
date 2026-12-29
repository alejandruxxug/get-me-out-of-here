//! Turns the country outlines into tiles, like the world map of a 16-bit game.

use crate::theme;
use eframe::egui::{Color32, ColorImage, Pos2, pos2};
use shot_map::world::{Shape, World};

/// Which part of the world to draw: tile (0, 0) sits at longitude 0 on the equator.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub width: usize,
    pub height: usize,
    /// Degrees per tile.
    pub step: f32,
    /// 0 to 1: how clearly the states show.
    pub states: f32,
}

pub struct Tiles {
    pub image: ColorImage,
    /// Sea tiles that twinkle now and then.
    pub stars: Vec<(i32, i32)>,
}

fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^ (h >> 13)
}

/// Soft patches about nine tiles wide, 0 to 1.
fn patch(x: i32, y: i32) -> f32 {
    const SIZE: i32 = 9;
    let corner = |cx: i32, cy: i32| (hash(cx, cy) % 1000) as f32 / 1000.0;
    let (cx, cy) = (x.div_euclid(SIZE), y.div_euclid(SIZE));
    let (fx, fy) = (
        x.rem_euclid(SIZE) as f32 / 9.0,
        y.rem_euclid(SIZE) as f32 / 9.0,
    );
    let top = corner(cx, cy) * (1.0 - fx) + corner(cx + 1, cy) * fx;
    let bottom = corner(cx, cy + 1) * (1.0 - fx) + corner(cx + 1, cy + 1) * fx;
    top * (1.0 - fy) + bottom * fy
}

/// The classic ordered dither, 0 to 1.
fn dither(x: i32, y: i32) -> f32 {
    const GRID: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    (f32::from(GRID[y.rem_euclid(4) as usize][x.rem_euclid(4) as usize]) + 0.5) / 16.0
}

const NEXT: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

impl Area {
    fn center(&self, x: usize, y: usize) -> Pos2 {
        let at = |n: i32, i: usize| (n as f32 + i as f32 + 0.5) * self.step;
        pos2(at(self.left, x), at(self.top, y))
    }

    /// Writes `mark` into every tile whose middle is inside the shape.
    fn fill(&self, shape: &Shape, shift: f32, mark: u8, out: &mut [u8]) {
        let column = |x: f32| (x + shift) / self.step - self.left as f32 - 0.5;
        let row = |y: f32| y / self.step - self.top as f32 - 0.5;
        let [l, t, r, b] = shape.bounds;
        let (w, h) = (self.width as f32, self.height as f32);
        if column(r) < 0.0 || column(l) > w || row(b) < 0.0 || row(t) > h {
            return;
        }
        let first = row(t).ceil().max(0.0) as usize;
        let last = (row(b).floor().min(h - 1.0) + 1.0).max(0.0) as usize;
        let mut crossings = vec![vec![]; last.saturating_sub(first)];
        for ring in &shape.rings {
            for pair in ring.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let (ya, yb) = (row(a[1]), row(b[1]));
                let from = ya.min(yb).ceil().max(first as f32) as usize;
                let to = (ya.max(yb).ceil().max(0.0) as usize).min(last);
                for y in from..to {
                    let part = (y as f32 - ya) / (yb - ya);
                    crossings[y - first].push(column(a[0] + (b[0] - a[0]) * part));
                }
            }
            // An island smaller than a tile still gets one.
            let small = |axis: usize| {
                let ends = ring.iter().fold((f32::MAX, f32::MIN), |(low, high), p| {
                    (low.min(p[axis]), high.max(p[axis]))
                });
                (ends.1 - ends.0 < self.step).then_some((ends.0 + ends.1) / 2.0)
            };
            if let (Some(x), Some(y)) = (small(0), small(1)) {
                let (x, y) = (column(x).round(), row(y).round());
                if x >= 0.0 && x < w && y >= 0.0 && y < h {
                    out[y as usize * self.width + x as usize] = mark;
                }
            }
        }
        for (n, xs) in crossings.iter_mut().enumerate() {
            xs.sort_by(f32::total_cmp);
            let start = (first + n) * self.width;
            for pair in xs.as_chunks::<2>().0 {
                let from = pair[0].ceil().clamp(0.0, w) as usize;
                let to = pair[1].ceil().clamp(0.0, w) as usize;
                out[start + from..start + to.max(from)].fill(mark);
            }
        }
    }

    pub fn draw(&self, world: &World) -> Tiles {
        let (w, h) = (self.width, self.height);
        let mut lands = vec![0u8; w * h];
        let mut states = vec![0u8; w * h];
        let first = ((self.center(0, 0).x + 180.0) / 360.0).floor() as i32;
        let last = ((self.center(w, 0).x + 180.0) / 360.0).floor() as i32;
        for copy in first..=last {
            let shift = copy as f32 * 360.0;
            for (n, land) in world.countries.iter().enumerate() {
                self.fill(land, shift, (n % 255) as u8 + 1, &mut lands);
            }
            if self.states > 0.0 {
                for (n, state) in world.states.iter().enumerate() {
                    self.fill(state, shift, (n % 255) as u8 + 1, &mut states);
                }
            }
        }

        let mut pixels = Vec::with_capacity(w * h);
        let mut stars = vec![];
        for y in 0..h {
            let latitude = self
                .center(0, y)
                .y
                .to_radians()
                .sinh()
                .atan()
                .to_degrees()
                .abs();
            for x in 0..w {
                let at = |dx: i32, dy: i32| {
                    let x = (x as i32 + dx).clamp(0, w as i32 - 1) as usize;
                    let y = (y as i32 + dy).clamp(0, h as i32 - 1) as usize;
                    y * w + x
                };
                let (gx, gy) = (self.left + x as i32, self.top + y as i32);
                let near = |far: i32| NEXT.iter().any(|(a, b)| lands[at(a * far, b * far)] != 0);
                pixels.push(if lands[at(0, 0)] != 0 {
                    self.land(gx, gy, latitude, |dx, dy| {
                        let i = at(dx, dy);
                        (lands[i], states[i])
                    })
                } else if near(1) || (near(2) && (gx + gy) % 2 == 0) {
                    theme::SHALLOW
                } else {
                    if hash(gx, gy).is_multiple_of(140) {
                        stars.push((gx, gy));
                    }
                    let deep = patch(gx / 2, gy) * 0.5 > dither(gx, gy);
                    if deep { theme::SEA_DEEP } else { theme::SEA }
                });
            }
        }
        Tiles {
            image: ColorImage::new([w, h], pixels),
            stars,
        }
    }

    fn land(&self, x: i32, y: i32, latitude: f32, at: impl Fn(i32, i32) -> (u8, u8)) -> Color32 {
        let (land, state) = at(0, 0);
        let icy = (latitude - 66.0) / 6.0 > dither(x, y);
        if NEXT.iter().any(|(a, b)| at(*a, *b).0 == 0) {
            return if icy {
                theme::ICE.lerp_to_gamma(theme::TEXT, 0.35)
            } else {
                theme::SHORE
            };
        }
        let base = if icy {
            theme::ICE
        } else if patch(x, y) > 0.25 + dither(x, y) * 0.5 {
            theme::LAND_WARM
        } else if hash(x, y).is_multiple_of(23) {
            theme::TREE
        } else {
            theme::LAND
        };
        let (right, below) = (at(1, 0), at(0, 1));
        if right.0 != land || below.0 != land {
            return base.lerp_to_gamma(theme::BORDER, 0.9);
        }
        let state_line = |other: (u8, u8)| state != 0 && other.1 != 0 && other.1 != state;
        if state_line(right) || state_line(below) {
            return base.lerp_to_gamma(theme::BORDER, 0.75 * self.states);
        }
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shot_map::world::project;

    #[test]
    fn land_and_sea_are_where_they_should_be() {
        let area = Area {
            left: -180,
            top: -140,
            width: 360,
            height: 280,
            step: 1.0,
            states: 0.0,
        };
        let mut lands = vec![0; area.width * area.height];
        for land in &World::load().countries {
            area.fill(land, 0.0, 1, &mut lands);
        }
        let at = |lat: f64, lon: f64| {
            let [x, y] = project(lat, lon);
            let (x, y) = (x.floor() as i32 - area.left, y.floor() as i32 - area.top);
            lands[y as usize * area.width + x as usize]
        };
        for (lat, lon) in [(6.0, -73.0), (40.0, -100.0), (25.0, 10.0), (-25.0, 135.0)] {
            assert_eq!(at(lat, lon), 1, "{lat} {lon} is land");
        }
        for (lat, lon) in [(30.0, -45.0), (0.0, -140.0), (-30.0, 80.0), (25.0, -90.0)] {
            assert_eq!(at(lat, lon), 0, "{lat} {lon} is sea");
        }
    }
}
