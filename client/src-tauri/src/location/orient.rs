//! EXPERIMENT: which way the player faces, from `CamDir` (r_DisplayInfo 2).
//!
//! The three numbers are CryEngine's XYZ angles of the camera in the solar
//! system's frame: the camera's matrix is Rz(z)·Ry(y)·Rx(x) and it looks along
//! its +y. Checked on 2026-11-29 against the HUD compass in a hangar at
//! Area18 (six looks, about 1° apart) and against looking at the ceiling and
//! the floor. On foot that is where the player looks, in a seat where the
//! cockpit camera looks.
//!
//! A planet's or moon's frame turns with it, about the system's z with no
//! tilt (the frames' z values agree to the metre). Planets do not move, so
//! `system = centre + Rz(−θ)·planet`, and only the angle θ is missing. Every
//! read that gives both positions puts the centre on a circle around the
//! system position, with the planet position's distance from the axis as the
//! radius; the planet's turning moves the circles, and after a minute they
//! meet in one point. A learned centre is kept (planets.json), since a planet
//! stands in the same place on every shard and every day.

use super::parse::Zone;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub type V = [f64; 3];
const D: f64 = std::f64::consts::PI / 180.0;

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Forward, right and up of the camera, in the solar system's frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Facing {
    pub forward: V,
    pub right: V,
    pub up: V,
}

impl Facing {
    /// From `CamDir`'s three angles, in degrees.
    pub fn from_camdir(a: [f64; 3]) -> Facing {
        let (sx, cx) = (a[0] * D).sin_cos();
        let (sy, cy) = (a[1] * D).sin_cos();
        let (sz, cz) = (a[2] * D).sin_cos();
        // Columns of Rz·Ry·Rx.
        let right = [cz * cy, sz * cy, -sy];
        let forward = [cz * sy * sx - sz * cx, sz * sy * sx + cz * cx, cy * sx];
        let up = [cz * sy * cx + sz * sx, sz * sy * cx - cz * sx, cy * cx];
        Facing { forward, right, up }
    }

    /// The same directions in a frame turned by `theta` about z from the
    /// system's: a planet's, θ radians on.
    pub fn turned(self, theta: f64) -> Facing {
        let (s, c) = theta.sin_cos();
        let t = |v: V| [c * v[0] - s * v[1], s * v[0] + c * v[1], v[2]];
        Facing { forward: t(self.forward), right: t(self.right), up: t(self.up) }
    }

    /// A vector in this frame, in the camera's own axes: (right, forward, up).
    pub fn local(&self, v: V) -> V {
        [dot(v, self.right), dot(v, self.forward), dot(v, self.up)]
    }
}

/// One read with the player's position in a planet's frame and the system's.
#[derive(Clone, Copy, Debug)]
struct Sample {
    sys: V,
    planet: V,
}

/// What is known about one planet's or moon's frame.
#[derive(Default, Serialize, Deserialize, Clone, Debug)]
pub struct Planet {
    /// Its centre in the system's frame, once learned.
    pub centre: Option<V>,
    #[serde(skip)]
    samples: Vec<Sample>,
}

/// Samples closer together than this add little and are skipped.
const SPACING: f64 = 500.0;
const KEEP: usize = 120;
/// A centre is trusted when every sample's circle passes this close to it.
const FIT: f64 = 50.0;
/// How far apart the first and last reads must be: about 25 s at a planet's
/// equator, longer near a pole.
const SPREAD: f64 = 10_000.0;

impl Planet {
    fn add(&mut self, s: Sample) {
        if self.samples.last().is_some_and(|l| {
            let d = [s.sys[0] - l.sys[0], s.sys[1] - l.sys[1]];
            (d[0] * d[0] + d[1] * d[1]).sqrt() < SPACING
        }) {
            return;
        }
        self.samples.push(s);
        if self.samples.len() > KEEP {
            self.samples.remove(0);
        }
        if let Some(c) = solve(&self.samples) {
            self.centre = Some(c);
        }
    }

    /// The frame's turn now, from one read with both positions.
    pub fn theta(&self, sys: V, planet: V) -> Option<f64> {
        let c = self.centre?;
        let a = planet[1].atan2(planet[0]);
        let b = (sys[1] - c[1]).atan2(sys[0] - c[0]);
        Some(a - b)
    }
}

/// The centre where the samples' circles meet, by least squares on their
/// differences (which are linear in it), checked against every circle.
fn solve(samples: &[Sample]) -> Option<V> {
    if samples.len() < 6 {
        return None;
    }
    let o = samples[0].sys;
    // Circles from reads close together cross at a shallow angle: wait until
    // the planet has carried the player SPREAD along.
    let last = samples[samples.len() - 1].sys;
    if ((last[0] - o[0]).powi(2) + (last[1] - o[1]).powi(2)).sqrt() < SPREAD {
        return None;
    }
    let r2 = |s: &Sample| s.planet[0] * s.planet[0] + s.planet[1] * s.planet[1];
    let r0 = r2(&samples[0]);
    // 2·dᵢ·c = |dᵢ|² + r₀² − rᵢ², with dᵢ and c measured from the first sample.
    let (mut a11, mut a12, mut a22, mut b1, mut b2) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for s in &samples[1..] {
        let d = [s.sys[0] - o[0], s.sys[1] - o[1]];
        let rhs = d[0] * d[0] + d[1] * d[1] + r0 - r2(s);
        let (x, y) = (2.0 * d[0], 2.0 * d[1]);
        a11 += x * x;
        a12 += x * y;
        a22 += y * y;
        b1 += x * rhs;
        b2 += y * rhs;
    }
    let det = a11 * a22 - a12 * a12;
    if det.abs() < 1e-6 * (a11 * a22).max(1.0) {
        return None;
    }
    let cx = (a22 * b1 - a12 * b2) / det;
    let cy = (a11 * b2 - a12 * b1) / det;
    let centre = [o[0] + cx, o[1] + cy, samples[0].sys[2] - samples[0].planet[2]];
    let fits = samples.iter().all(|s| {
        let d = ((s.sys[0] - centre[0]).powi(2) + (s.sys[1] - centre[1]).powi(2)).sqrt();
        (d - r2(s).sqrt()).abs() < FIT
    });
    fits.then_some(centre)
}

/// A planet's or moon's turning frame, by its zone name: `OOC_` and not a
/// Lagrange point's.
pub fn turns(name: &str) -> bool {
    name.starts_with("OOC_") && !super::places::is_lagrange(&name.replace('_', " "))
}

/// A planet's turn found in one read stands this long for reads that miss the
/// system's line (a digit misread on a bright wall): ArcCorp turns about a
/// third of a degree in it.
const HOLD: std::time::Duration = std::time::Duration::from_secs(10);

/// Every planet's centre as learned so far, and each one's last known turn.
#[derive(Default)]
pub struct Planets(pub HashMap<String, Planet>, std::cell::RefCell<HashMap<String, (f64, std::time::Instant)>>);

impl Planets {
    /// Learn from one read: its planet frame and the system's.
    pub fn learn(&mut self, zones: &[Zone]) -> bool {
        let sys = zones.iter().find(|z| z.name.starts_with("SolarSystem"));
        let planet = zones.iter().find(|z| turns(&z.name));
        let (Some(sys), Some(planet)) = (sys, planet) else { return false };
        let p = self.0.entry(planet.name.clone()).or_default();
        let had = p.centre;
        p.add(Sample { sys: sys.pos, planet: planet.pos });
        had.is_none() && p.centre.is_some()
    }

    /// The facing in `frame`'s axes, when the frame's turn is known: the
    /// system's and a Lagrange point's frames share the system's axes.
    pub fn facing_in(&self, frame: &str, facing: Facing, zones: &[Zone]) -> Option<Facing> {
        if !turns(frame) {
            return Some(facing);
        }
        let planet = zones.iter().find(|z| z.name == frame)?;
        let known = self.0.get(frame)?;
        let now = zones.iter().find(|z| z.name.starts_with("SolarSystem")).and_then(|sys| known.theta(sys.pos, planet.pos));
        let theta = match now {
            Some(t) => {
                self.1.borrow_mut().insert(frame.to_string(), (t, std::time::Instant::now()));
                t
            }
            None => {
                let (t, at) = *self.1.borrow().get(frame)?;
                if at.elapsed() > HOLD {
                    return None;
                }
                t
            }
        };
        Some(facing.turned(theta))
    }

    pub fn centres(&self) -> HashMap<String, V> {
        self.0.iter().filter_map(|(k, p)| p.centre.map(|c| (k.clone(), c))).collect()
    }

    pub fn load(centres: HashMap<String, V>) -> Planets {
        Planets(centres.into_iter().map(|(k, c)| (k, Planet { centre: Some(c), samples: Vec::new() })).collect(), Default::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heading(f: Facing, planet_pos: V) -> f64 {
        // Compass on a planet: north +z, east = z × up.
        let l = (planet_pos.iter().map(|x| x * x).sum::<f64>()).sqrt();
        let up = [planet_pos[0] / l, planet_pos[1] / l, planet_pos[2] / l];
        let e = [-up[1], up[0], 0.0];
        let el = (e[0] * e[0] + e[1] * e[1]).sqrt();
        let east = [e[0] / el, e[1] / el, 0.0];
        let north = [up[1] * east[2] - up[2] * east[1], up[2] * east[0] - up[0] * east[2], up[0] * east[1] - up[1] * east[0]];
        (dot(f.forward, east).atan2(dot(f.forward, north)) / D).rem_euclid(360.0)
    }

    #[test]
    fn camdir_in_the_area18_hangar_matches_the_hud_compass() {
        // Shots of 2026-11-29: CamDir, and the compass read off the HUD.
        let p = [-748_152.2, -102_694.8, -264_083.3];
        let shots = [([-150.0, -68.0, 87.0], 258.8), ([105.0, 0.0, -153.0], 359.3), ([-113.0, 7.0, 23.0], 171.1), ([151.0, 68.0, -90.0], 79.5)];
        for (cam, want) in shots {
            let f = Facing::from_camdir(cam).turned(70.0 * D);
            let got = heading(f, p);
            let off = (got - want + 540.0).rem_euclid(360.0) - 180.0;
            assert!(off.abs() < 3.0, "{cam:?}: {got} vs {want}");
        }
        // Looking up at the ceiling: forward has a big part along up.
        let f = Facing::from_camdir([-61.0, -65.0, 75.0]).turned(70.0 * D);
        let l = 790_000.0f64;
        assert!(dot(f.forward, [p[0] / l, p[1] / l, p[2] / l]) > 0.9);
    }

    #[test]
    fn a_turning_planets_centre_is_learned_from_the_reads() {
        let centre = [18_587_686_000.0, -22_151_906_000.0, 0.0];
        let at = [-748_152.0, -102_694.0, -264_083.0];
        let mut p = Planet::default();
        // A player standing still while the planet turns 0.033°/s (a 3 h day), read every 2 s.
        for i in 0..40 {
            let th = 70.0 * D + i as f64 * 2.0 * 0.0333 * D;
            let (s, c) = (-th).sin_cos();
            let sys = [centre[0] + c * at[0] - s * at[1], centre[1] + s * at[0] + c * at[1], centre[2] + at[2]];
            let r = |x: f64| (x * 10.0).round() / 10.0;
            p.add(Sample { sys: sys.map(r), planet: at });
        }
        let got = p.centre.expect("learned");
        assert!((got[0] - centre[0]).abs() < 2000.0 && (got[1] - centre[1]).abs() < 2000.0, "{got:?}");
        let (s, c) = (-70.0 * D).sin_cos();
        let sys = [centre[0] + c * at[0] - s * at[1], centre[1] + s * at[0] + c * at[1], at[2]];
        let th = p.theta(sys, at).unwrap();
        assert!(((th - 70.0 * D + 9.0 * std::f64::consts::PI).rem_euclid(2.0 * std::f64::consts::PI) - std::f64::consts::PI).abs() < 0.3 * D, "{} {got:?}", th / D);
    }
}
