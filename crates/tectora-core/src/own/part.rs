//! The clad gables of one building (MODEL-022).

use tectora_roof::{V2, Wall};

use crate::model::RoofPart;
use crate::result::RoofGeometry;

use super::{GABLE_EPS, MARKER_EPS};

/// How far a roof edge may lie off a gable's eave line and still be over
/// it, m.
const CLAD_EPS: f64 = 1e-6;

/// Books the clad gables of one building (MODEL-022): what of each stands
/// over its stretch of the eave line, from its own eave height up to the
/// edge of the building's roof `faces` over that line.
pub(super) fn clad_gables(
    part: &RoofPart,
    walls: &[Wall],
    reversed: bool,
    faces: &[Vec<[f64; 3]>],
    geo: &mut RoofGeometry,
) {
    let n = part.edges.len();
    let edge_of = |k: usize| if reversed { n - 1 - k } else { k };
    // Every wall with a length: the way it runs, into the building, where
    // its eave line lies and where it starts and ends along it.
    let frame = |w: &Wall| {
        let d = w.b - w.a;
        let len = d.len();
        (len > MARKER_EPS).then(|| {
            let u = d * (1.0 / len);
            let into = u.left();
            (u, into, into.dot(w.a) - w.overhang, u.dot(w.a), u.dot(w.b))
        })
    };
    for (k, w) in walls.iter().enumerate() {
        let Some(def) = part.edges.get(edge_of(k)) else {
            continue;
        };
        if !(def.clad && (def.pitch_deg - 90.0).abs() <= GABLE_EPS) {
            continue;
        }
        let Some((u, into, line, from, to)) = frame(w) else {
            continue;
        };
        // The edges of the roof over the eave line, as `(s, z)` pairs
        // along the wall.
        let mut edges: Vec<[(f64, f64); 2]> = Vec::new();
        for f in faces {
            for i in 0..f.len() {
                let (p, q) = (f[i], f[(i + 1) % f.len()]);
                let on = |c: [f64; 3]| (into.dot(V2::new(c[0], c[1])) - line).abs() <= CLAD_EPS;
                let (sp, sq) = (u.dot(V2::new(p[0], p[1])), u.dot(V2::new(q[0], q[1])));
                if on(p) && on(q) && (sp - sq).abs() > CLAD_EPS {
                    edges.push(if sp < sq {
                        [(sp, p[2]), (sq, q[2])]
                    } else {
                        [(sq, q[2]), (sp, p[2])]
                    });
                }
            }
        }
        // As far beyond the wall's ends as the roof goes on over the line
        // without a gap (under the overhangs of the walls round the
        // corners), but not over another wall of this line.
        let (mut lo, mut hi) = (from, to);
        loop {
            let (l, h) = edges.iter().fold((lo, hi), |(l, h), e| {
                if e[0].0 <= h + CLAD_EPS && e[1].0 >= l - CLAD_EPS {
                    (l.min(e[0].0), h.max(e[1].0))
                } else {
                    (l, h)
                }
            });
            if l >= lo && h <= hi {
                break;
            }
            (lo, hi) = (l, h);
        }
        for (j, other) in walls.iter().enumerate() {
            let Some((ou, _, oline, ofrom, oto)) = frame(other) else {
                continue;
            };
            if j == k
                || ou.dot(u) < 1.0 - tectora_roof::predicates::PARALLEL_EPS
                || (oline - line).abs() > CLAD_EPS
            {
                continue;
            }
            if oto <= from + CLAD_EPS {
                lo = lo.max(from);
            }
            if ofrom >= to - CLAD_EPS {
                hi = hi.min(to);
            }
        }
        // Stretch by stretch between the ends of the edges: the highest
        // edge over it, from the gable's eave height up.
        let mut cuts: Vec<f64> = edges
            .iter()
            .flat_map(|e| [e[0].0, e[1].0])
            .chain([lo, hi])
            .filter(|s| *s >= lo && *s <= hi)
            .collect();
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|a, b| (*a - *b).abs() <= CLAD_EPS);
        let z0 = def.eave_height;
        let at = |s: f64, z: f64| {
            let p = u * s + into * line;
            [p.x, p.y, z]
        };
        let (mut area, mut pieces) = (0.0, Vec::new());
        for pair in cuts.windows(2) {
            let (s, t) = (pair[0], pair[1]);
            let mid = (s + t) / 2.0;
            let height = |e: &[(f64, f64); 2], x: f64| {
                e[0].1 + (e[1].1 - e[0].1) * (x - e[0].0) / (e[1].0 - e[0].0)
            };
            let mut over: Vec<&[(f64, f64); 2]> = edges
                .iter()
                .filter(|e| e[0].0 <= mid && e[1].0 >= mid)
                .collect();
            over.sort_by(|a, b| height(b, mid).total_cmp(&height(a, mid)));
            let Some(top) = over.first() else { continue };
            // Where a lower plane ends on the wall too, the wall shows
            // from that plane up.
            let under = over
                .iter()
                .find(|e| height(e, mid) < height(top, mid) - CLAD_EPS);
            let foot = |x: f64| under.map_or(z0, |e| height(e, x).max(z0));
            // That plane may rise above the gable's own eave height on the
            // way: the foot bends there.
            let bend = under.and_then(|e| {
                let (a, b) = (height(e, s) - z0, height(e, t) - z0);
                (a * b < 0.0).then(|| (s + (t - s) * a / (a - b), z0))
            });
            // The stretch in the wall's own plane, `(along, up)`, cut off
            // at the eave height.
            let whole: Vec<(f64, f64)> = std::iter::once((s, foot(s)))
                .chain(bend)
                .chain([(t, foot(t)), (t, height(top, t)), (s, height(top, s))])
                .collect();
            let mut shown: Vec<(f64, f64)> = Vec::with_capacity(whole.len() + 2);
            for i in 0..whole.len() {
                let (a, b) = (whole[i], whole[(i + 1) % whole.len()]);
                if a.1 >= z0 {
                    shown.push(a);
                }
                if (a.1 > z0 && b.1 < z0) || (a.1 < z0 && b.1 > z0) {
                    shown.push((a.0 + (b.0 - a.0) * (z0 - a.1) / (b.1 - a.1), z0));
                }
            }
            // Where the roof starts below the eave height the cut runs out along
            // it and back: no face stands there.
            while let Some(i) = (0..shown.len()).find(|&i| {
                let n = shown.len();
                let (a, b, c) = (shown[(i + n - 1) % n], shown[i], shown[(i + 1) % n]);
                let level = a.1 == b.1 && b.1 == c.1;
                n > 2 && level && (b.0 - a.0) * (c.0 - b.0) <= 0.0
            }) {
                shown.remove(i);
            }
            let twice: f64 = (0..shown.len())
                .map(|i| {
                    let (a, b) = (shown[i], shown[(i + 1) % shown.len()]);
                    a.0 * b.1 - b.0 * a.1
                })
                .sum();
            let piece = twice / 2.0;
            if !(piece.is_finite() && piece > CLAD_EPS * CLAD_EPS) {
                continue;
            }
            area += piece;
            pieces.push(shown.iter().map(|&(x, z)| at(x, z)).collect());
        }
        if pieces.is_empty() {
            continue;
        }
        let edge = edge_of(k);
        geo.clad_area += area;
        crate::result::add_material_area(&mut geo.clad_materials, def.material, area);
        geo.clad_faces.push(crate::result::CladFace {
            edge,
            material: def.material,
            pieces,
            area,
        });
    }
    geo.clad_faces.sort_by_key(|c| c.edge);
}
