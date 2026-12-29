//! Country and state outlines (Natural Earth, public domain) and the map projection.

use serde::Deserialize;

type Ring = Vec<[f64; 2]>;

#[derive(Deserialize)]
struct Raw {
    countries: Vec<RawShape>,
    states: Vec<RawShape>,
}

#[derive(Deserialize)]
struct RawShape {
    p: Vec<Vec<Ring>>,
}

pub struct Shape {
    pub rings: Vec<Vec<[f32; 2]>>,
    /// Left, top, right, bottom.
    pub bounds: [f32; 4],
}

pub struct World {
    pub countries: Vec<Shape>,
    pub states: Vec<Shape>,
}

/// Web Mercator, in degrees, with y pointing down.
pub fn project(lat: f64, lon: f64) -> [f32; 2] {
    let lat = lat.clamp(-84.0, 84.0).to_radians();
    let y = (std::f64::consts::FRAC_PI_4 + lat / 2.0)
        .tan()
        .ln()
        .to_degrees();
    [lon as f32, -y as f32]
}

fn shape(raw: RawShape) -> Shape {
    let rings: Vec<Vec<[f32; 2]>> = raw
        .p
        .iter()
        .flatten()
        .map(|ring| ring.iter().map(|p| project(p[1], p[0])).collect())
        .collect();
    let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for [x, y] in rings.iter().flatten() {
        let [l, t, r, b] = bounds;
        bounds = [l.min(*x), t.min(*y), r.max(*x), b.max(*y)];
    }
    Shape { rings, bounds }
}

impl World {
    pub fn load() -> Self {
        let raw: Raw = serde_json::from_str(include_str!("../assets/map.json")).expect("map data");
        World {
            countries: raw.countries.into_iter().map(shape).collect(),
            states: raw.states.into_iter().map(shape).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn north_is_up() {
        assert!(project(40.0, 0.0)[1] < project(6.0, 0.0)[1]);
        assert!(project(0.0, 0.0)[1].abs() < 1e-4);
    }

    #[test]
    fn every_country_has_an_outline() {
        let world = World::load();
        assert!(
            world
                .countries
                .iter()
                .all(|c| c.rings.iter().any(|r| r.len() > 3))
        );
    }
}
