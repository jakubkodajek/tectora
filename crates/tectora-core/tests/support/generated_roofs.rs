//! The generated roofs of `calc_consistency.rs` (`GEO-009`) and
//! `norm_totals.rs` (`GEO-013`).

use super::*;
use tectora_core::model::{Chimney, HalfHip, PitchBreak, RoofWindow};

pub fn square(x: f64, y: f64, x2: f64, y2: f64) -> Chimney {
    Chimney {
        corners: vec![
            Point2::new(x, y),
            Point2::new(x2, y),
            Point2::new(x2, y2),
            Point2::new(x, y2),
        ],
        height: 10.2,
    }
}

pub fn one_building(edges: Vec<tectora_core::EdgeDef>) -> Project {
    let mut p = Project::new("consistency");
    p.parts.push(RoofPart {
        height: None,
        drawn_to: 0.0,
        name: "A".into(),
        edges,
    });
    p
}

/// xorshift64, fixed seeds: the same roofs on every run.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        r.next();
        r
    }
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        ((a + (b - a) * self.next()) * 100.0).round() / 100.0
    }
    fn pick(&mut self, v: &[f64]) -> f64 {
        v[((self.next() * v.len() as f64) as usize).min(v.len() - 1)]
    }
    fn chance(&mut self, p: f64) -> bool {
        self.next() < p
    }
}

/// A rectangle or an L with mixed walls (pitches, gables, half-hips,
/// pitch breaks, lowered eaves, a second material), chimneys and a window.
pub fn generated(seed: u64) -> Project {
    let mut r = Rng::new(seed);
    let (w, d) = (r.range(5.0, 16.0), r.range(4.0, 11.0));
    let pts: Vec<(f64, f64)> = if r.chance(0.5) {
        vec![(0.0, 0.0), (w, 0.0), (w, d), (0.0, d)]
    } else {
        let (a, b) = (r.range(w * 0.35, w * 0.65), r.range(d * 1.4, d * 2.0));
        vec![(0.0, 0.0), (w, 0.0), (w, d), (a, d), (a, b), (0.0, b)]
    };
    let pitch = r.pick(&[15.0, 22.0, 30.0, 40.0, 45.0, 50.0]);
    let eave = r.pick(&[2.8, 3.5, 4.2, 6.0]);
    let ov = r.pick(&[0.0, 0.3, 0.5, 0.8]);
    let mut edges = Vec::new();
    for (i, &(x, y)) in pts.iter().enumerate() {
        let mut e = edge(x, y, pitch, eave, ov);
        if r.chance(0.15) {
            e.pitch_deg = r.pick(&[25.0, 35.0, 55.0]);
        }
        if pts.len() == 4 && i % 2 == 1 && r.chance(0.5) {
            e.pitch_deg = 90.0;
            if r.chance(0.3) {
                e.half_hip = Some(HalfHip {
                    height: eave + r.range(1.0, 2.0),
                    pitch_deg: r.pick(&[45.0, 60.0]),
                });
            }
        }
        if r.chance(0.1) {
            e.eave_height = eave + r.pick(&[-0.8, 0.5]);
        }
        if e.pitch_deg < 89.0 && r.chance(0.12) {
            e.breaks.push(PitchBreak {
                height: e.eave_height + r.range(0.6, 1.4),
                pitch_deg: r.pick(&[15.0, 25.0, 60.0]),
            });
        }
        if r.chance(0.1) {
            e.material = 2;
        }
        edges.push(e);
    }
    let mut p = one_building(edges);
    p.parts[0].normalize_ccw();
    let inside = |x: f64, y: f64| {
        let n = pts.len();
        let mut c = false;
        for i in 0..n {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            if (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0) {
                c = !c;
            }
        }
        c
    };
    for _ in 0..2 {
        let (x, y, s) = (r.range(0.0, w), r.range(0.0, d), r.range(0.4, 1.0));
        if r.chance(0.4)
            && [(x, y), (x + s, y), (x, y + s), (x + s, y + s)]
                .iter()
                .all(|&(a, b)| inside(a, b))
        {
            p.chimneys.push(square(x, y, x + s, y + s));
        }
    }
    let (x, y) = (r.range(0.5, w - 1.5), r.range(0.3, 1.5));
    if r.chance(0.3) && inside(x, y) {
        p.windows.push(RoofWindow {
            x,
            y,
            width: 0.78,
            height: 1.18,
        });
    }
    p
}
