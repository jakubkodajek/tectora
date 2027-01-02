//! Which covering each stretch of a roof line belongs to (`PROD-007`), the
//! one rule behind the price list, the line rows by covering, the lines per
//! material and the shares the Calculation tab gives.
//!
//! A line of the core is one straight line even where the faces beside it
//! change (`MODEL-018`): a house's eave with a lean-to against its middle,
//! or the common eave of two sheds in one plane. It is cut here where it
//! enters or leaves a face, and every stretch counts for the faces it runs
//! along. A line that only crosses a face touches it at a point, which is
//! no stretch.
//!
//! - An edge of a roof (eave, verge, shed top) is the edge of its own
//!   building's faces: a lean-to of the same height against a metal eave
//!   does not make that eave the tiles'. Where the roofs of two buildings
//!   share an edge (two sheds back to back, or side by side in one plane)
//!   the core gives it once, to one of them; it counts for the other too,
//!   when no other line runs there. An eave is shared by faces that
//!   rise from it and a top by faces that fall from it: the eave above a
//!   lean-to is not the lean-to's.
//! - Any other line (ridge, hip, valley, pitch break, abutment) is where
//!   faces meet and counts for every one of them.

use crate::check::plane_of;
use crate::geom::{Point2, signed_area};
use crate::quantities::{bounds, on_outline, on_segment};
use crate::result::{LineKind, RoofFace, RoofGeometry, RoofLine, counted_material};

/// Stretches shorter than this belong to the one beside them: the reach
/// within which [`bounds`] takes a point for one on a face.
const MIN_STRETCH: f64 = 0.02;
/// A face that rises less than this per metre is level: far above what the
/// digits of its corners leave of a slope, far below any pitch typed (0.01°
/// is 1.7e-4).
const LEVEL_GRADE: f64 = 1e-6;
/// A side of a face runs in a line's direction when the sine of the angle
/// between them is no more than this; its corner's other side does not.
const ALONG: f64 = 0.1;

/// One stretch of a line.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stretch {
    /// Where it starts and ends, as shares of the line from `a`.
    pub from: f64,
    pub to: f64,
    /// The materials (0 counted as the tiles) of the faces it runs along,
    /// sorted, each once.
    pub materials: Vec<u8>,
    /// Its length, and the length it counts with, m.
    pub length: f64,
    pub counted: f64,
}

fn at(l: &RoofLine, t: f64) -> [f64; 3] {
    std::array::from_fn(|k| l.a[k] + t * (l.b[k] - l.a[k]))
}

/// Shares of the line where it meets a side of `face` in plan or passes
/// one of its corners, or goes through the height of its plane.
fn cuts(l: &RoofLine, face: &RoofFace, out: &mut Vec<f64>) {
    let d = [l.b[0] - l.a[0], l.b[1] - l.a[1], l.b[2] - l.a[2]];
    let l2 = d[0] * d[0] + d[1] * d[1];
    let n = face.polygon.len();
    if l2 < 1e-18 {
        // An upright line: where the corners' heights are.
        if d[2].abs() > 1e-9 {
            out.extend(face.polygon.iter().map(|p| (p[2] - l.a[2]) / d[2]));
        }
        return;
    }
    for i in 0..n {
        let (p, q) = (face.polygon[i], face.polygon[(i + 1) % n]);
        let w = [p[0] - l.a[0], p[1] - l.a[1]];
        // A corner beside the line: a side along it starts or ends there.
        if (w[0] * d[1] - w[1] * d[0]).abs() <= MIN_STRETCH * l2.sqrt() {
            out.push((w[0] * d[0] + w[1] * d[1]) / l2);
        }
        let e = [q[0] - p[0], q[1] - p[1]];
        let den = d[0] * e[1] - d[1] * e[0];
        if den.abs() > 1e-12 {
            let u = (w[0] * d[1] - w[1] * d[0]) / den;
            if (0.0..=1.0).contains(&u) {
                out.push((w[0] * e[1] - w[1] * e[0]) / den);
            }
        }
    }
}

/// Whether the plan box of `face` reaches the line.
fn near(l: &RoofLine, face: &RoofFace) -> bool {
    (0..2).all(|k| {
        let (lo, hi) = (l.a[k].min(l.b[k]), l.a[k].max(l.b[k]));
        face.polygon.iter().any(|p| p[k] <= hi + MIN_STRETCH)
            && face.polygon.iter().any(|p| p[k] >= lo - MIN_STRETCH)
    })
}

/// Whether the edge `l` through the plan points `pts` is the same edge of
/// `face`: an eave its foot, a shed top its top. The top of a lean-to
/// against an eave is no eave of the lean-to.
///
/// Told by the way the face's plane falls beside its own side there, never
/// by heights against the line: a lean-to of 2° over 1 m drops 3.5 cm, less
/// than what [`on_outline`] takes for one height. A level face has its foot
/// and its top all round, and a side the face neither rises nor falls from
/// (a verge) is neither.
fn same_edge(l: &RoofLine, face: &RoofFace, pts: &[[f64; 3]; 2]) -> bool {
    let rises = match l.kind {
        LineKind::Eave => 1.0,
        LineKind::Pult => -1.0,
        _ => return true,
    };
    let Some([gx, gy, _]) = plane_of(&face.polygon) else {
        return false;
    };
    if gx.hypot(gy) <= LEVEL_GRADE {
        return true;
    }
    let outline: Vec<Point2> = (face.polygon.iter())
        .map(|q| Point2::new(q[0], q[1]))
        .collect();
    let turn = signed_area(&outline).signum();
    let d = [l.b[0] - l.a[0], l.b[1] - l.a[1]];
    let n = face.polygon.len();
    // The side the line runs along: the nearest of those in its direction.
    (0..n)
        .map(|i| (face.polygon[i], face.polygon[(i + 1) % n]))
        .filter(|(a, b)| pts.iter().any(|p| on_segment(*a, *b, *p)))
        .filter_map(|(a, b)| {
            let e = [b[0] - a[0], b[1] - a[1]];
            let len = e[0].hypot(e[1]);
            let along = (d[0] * e[1] - d[1] * e[0]).abs() <= ALONG * len * d[0].hypot(d[1]);
            if len <= 0.0 || !along {
                return None;
            }
            let off = |p: &[f64; 3]| ((p[0] - a[0]) * e[1] - (p[1] - a[1]) * e[0]).abs() / len;
            // How the face rises from that side inwards.
            let grade = turn * (gy * e[0] - gx * e[1]) / len;
            Some((off(&pts[0]).max(off(&pts[1])), grade))
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .is_some_and(|(_, grade)| rises * grade > LEVEL_GRADE)
}

/// Whether a line other than `l` runs along the stretch through `pts`: then
/// the core gives the other building's edge there too, in either
/// building's lines (an abutment is often the higher one's). An edge past
/// which the roof goes on is given too, though it is not counted (`PROD-013`).
fn has_line(geos: &[RoofGeometry], l: &RoofLine, pts: &[[f64; 3]]) -> bool {
    geos.iter()
        .flat_map(|g| g.all_lines())
        .any(|x| !std::ptr::eq(x, l) && pts.iter().all(|p| on_segment(x.a, x.b, *p)))
}

/// The stretches of line `l` of roof `own`, end to end, neighbours of the
/// same materials joined. `materials` is empty only for a line along which
/// there is no face at all.
pub(crate) fn stretches(geos: &[RoofGeometry], own: usize, l: &RoofLine) -> Vec<Stretch> {
    let len = l.length();
    let whole = |materials| {
        vec![Stretch {
            from: 0.0,
            to: 1.0,
            materials,
            length: len,
            counted: len,
        }]
    };
    let faces: Vec<(usize, &RoofFace)> = geos
        .iter()
        .enumerate()
        .flat_map(|(gi, g)| g.faces.iter().map(move |f| (gi, f)))
        .filter(|(_, f)| f.polygon.len() >= 3 && near(l, f))
        .collect();
    let mut all: Vec<u8> = faces
        .iter()
        .map(|(_, f)| counted_material(f.material))
        .collect();
    all.sort_unstable();
    all.dedup();
    if all.len() < 2 || !len.is_finite() {
        return whole(all);
    }
    let mut ts = Vec::new();
    for (_, f) in &faces {
        cuts(l, f, &mut ts);
    }
    ts.retain(|t| t.is_finite() && *t > 0.0 && *t < 1.0);
    ts.sort_by(f64::total_cmp);
    let min = MIN_STRETCH / len.max(1e-9);
    let mut ends = vec![0.0];
    for t in ts {
        if t - ends[ends.len() - 1] >= min && 1.0 - t >= min {
            ends.push(t);
        }
    }
    ends.push(1.0);

    let edge = matches!(l.kind, LineKind::Eave | LineKind::Verge | LineKind::Pult);
    let mut out: Vec<Stretch> = Vec::new();
    for w in ends.windows(2) {
        // Two points of it: along the stretch, not across it.
        let pts = [0.25, 0.75].map(|s| at(l, w[0] + s * (w[1] - w[0])));
        let on = |f: &RoofFace| pts.iter().all(|p| bounds(f, *p));
        let of = |keep: &dyn Fn(usize, &RoofFace) -> bool| -> Vec<u8> {
            let mut m: Vec<u8> = faces
                .iter()
                .filter(|(gi, f)| keep(*gi, f))
                .map(|(_, f)| counted_material(f.material))
                .collect();
            m.sort_unstable();
            m.dedup();
            m
        };
        let mut materials = Vec::new();
        if edge {
            materials = of(&|gi, f| {
                pts.iter().all(|p| on_outline(f, *p))
                    && (gi == own || same_edge(l, f, &pts) && !has_line(geos, l, &pts))
            });
            if materials.is_empty() {
                materials = of(&|gi, f| gi == own && on(f));
            }
        }
        if materials.is_empty() {
            materials = of(&|_, f| on(f));
        }
        match out.last_mut() {
            // Beside no face (a gap no wider than the corners' rounding):
            // with the stretch before it, so no length is lost.
            Some(s) if materials.is_empty() || s.materials == materials => s.to = w[1],
            Some(s) if s.materials.is_empty() => {
                s.materials = materials;
                s.to = w[1];
            }
            _ => out.push(Stretch {
                from: w[0],
                to: w[1],
                materials,
                length: 0.0,
                counted: 0.0,
            }),
        }
    }
    for s in &mut out {
        s.length = (s.to - s.from) * len;
        s.counted = s.length;
    }
    out
}

/// [`stretches`] of line `l`, which counts with `counted` m: what the
/// objects `objects` take off it comes off the stretches that lie on or
/// under them, and the rest off all by their length.
pub(crate) fn counted_stretches(
    geos: &[RoofGeometry],
    own: usize,
    l: &RoofLine,
    counted: f64,
    objects: &[Vec<Point2>],
) -> Vec<Stretch> {
    let mut out = stretches(geos, own, l);
    if let [one] = out.as_mut_slice() {
        one.counted = counted;
        return out;
    }
    let mut off = (l.length() - counted).max(0.0);
    if off <= 1e-12 {
        return out;
    }
    let under: Vec<f64> = out
        .iter()
        .map(|s| crate::lineinfo::covered(objects, at(l, s.from), at(l, s.to)) * s.length)
        .collect();
    let total: f64 = under.iter().sum();
    if total > 1e-12 {
        let share = (off / total).min(1.0);
        for (s, u) in out.iter_mut().zip(&under) {
            s.counted -= u * share;
        }
        off -= total * share;
    }
    let left: f64 = out.iter().map(|s| s.counted).sum();
    if off > 1e-12 && left > 1e-12 {
        let keep = (1.0 - off / left).max(0.0);
        for s in &mut out {
            s.counted *= keep;
        }
    }
    out
}

/// The stretches of every line of every roof with the lengths they count
/// with: per roof, per line.
pub(crate) fn of_project(
    project: &crate::model::Project,
    geos: &[RoofGeometry],
) -> Vec<Vec<Vec<Stretch>>> {
    let cut = crate::lineinfo::cut_outlines(project);
    geos.iter()
        .enumerate()
        .map(|(gi, g)| {
            let counted = crate::lineinfo::counted_lengths(project, &cut, g);
            let objects = crate::lineinfo::objects_of(project, &cut, g);
            g.lines
                .iter()
                .zip(counted)
                .map(|(l, c)| counted_stretches(geos, gi, l, c, &objects))
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The plan turned by `deg` round the origin.
    fn turned(p: [f64; 3], deg: f64) -> [f64; 3] {
        let (s, c) = deg.to_radians().sin_cos();
        [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]]
    }

    /// A roof over `x` 0 to 10 and `y` 0 to `depth`, rising from `y` = 0,
    /// its corners in either order, turned by `deg` in plan.
    fn face(pitch: f64, depth: f64, backwards: bool, deg: f64) -> RoofFace {
        let top = depth * pitch.to_radians().tan();
        let mut polygon = [
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, depth, top],
            [0.0, depth, top],
        ]
        .map(|p| turned(p, deg))
        .to_vec();
        if backwards {
            polygon.reverse();
        }
        RoofFace {
            edge: 0,
            pitch_deg: pitch,
            polygon,
            area: 1.0,
            deducted: 0.0,
            material: 1,
        }
    }

    /// Whether a line of `kind` between `a` and `b`, drawn either way, is
    /// the face's edge too.
    fn same(kind: LineKind, f: &RoofFace, a: [f64; 3], b: [f64; 3]) -> bool {
        let one = |a, b| {
            let l = RoofLine {
                kind,
                side: None,
                a,
                b,
            };
            same_edge(&l, f, &[at(&l, 0.25), at(&l, 0.75)])
        };
        let there = one(a, b);
        assert_eq!(there, one(b, a), "{kind:?} {a:?} {b:?}");
        there
    }

    /// The faces as drawn and turned by 30°, their corners in either order.
    const POSES: [(bool, f64); 4] = [(false, 0.0), (true, 0.0), (false, 30.0), (true, 30.0)];

    /// The foot is an eave and no top, the top a shed top and no eave, and
    /// a verge neither, at every pitch and depth, 1 cm beside the line in
    /// height as on it, whichever way the face is turned.
    #[test]
    fn a_faces_foot_and_top_are_told_at_any_pitch_and_depth() {
        use LineKind::{Eave, Pult};
        for pitch in [0.01, 1.0, 2.0, 20.0, 89.9] {
            for depth in [0.05, 0.3, 1.0, 4.0] {
                for (backwards, deg) in POSES {
                    let f = face(pitch, depth, backwards, deg);
                    let top = depth * f64::to_radians(pitch).tan();
                    let line = |a, b| (turned(a, deg), turned(b, deg));
                    let what = format!("{pitch}° over {depth} m, {backwards}, turned {deg}°");
                    for off in [-0.01, 0.0, 0.01] {
                        let (a, b) = line([0.0, 0.0, off], [10.0, 0.0, off]);
                        assert!(same(Eave, &f, a, b), "{what}, {off} m");
                        assert!(!same(Pult, &f, a, b), "{what}, {off} m");
                        let (a, b) = line([0.0, depth, top + off], [10.0, depth, top + off]);
                        assert!(same(Pult, &f, a, b), "{what}, {off} m");
                        assert!(!same(Eave, &f, a, b), "{what}, {off} m");
                    }
                    let (a, b) = line([0.0, 0.0, 0.0], [0.0, depth, top]);
                    assert!(!same(Eave, &f, a, b) && !same(Pult, &f, a, b), "{what}");
                }
            }
        }
    }

    /// A level face has its foot and its top on every side.
    #[test]
    fn a_level_faces_sides_are_eaves_and_tops() {
        for (backwards, deg) in POSES {
            let f = face(0.0, 1.0, backwards, deg);
            for off in [-0.01, 0.0, 0.01] {
                for y in [0.0, 1.0] {
                    let (a, b) = (turned([0.0, y, off], deg), turned([10.0, y, off], deg));
                    for kind in [LineKind::Eave, LineKind::Pult] {
                        assert!(same(kind, &f, a, b), "{kind:?} {y} {off} {deg}");
                    }
                }
            }
        }
    }
}
