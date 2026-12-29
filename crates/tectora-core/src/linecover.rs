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

use crate::geom::Point2;
use crate::quantities::{bounds, on_outline, on_segment};
use crate::result::{LineKind, RoofFace, RoofGeometry, RoofLine, counted_material};

/// Stretches shorter than this belong to the one beside them: the reach
/// within which [`bounds`] takes a point for one on a face.
const MIN_STRETCH: f64 = 0.02;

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

/// Whether an edge of the kind `kind` through `p` is the same edge of
/// `face`: an eave its foot, a shed top its top. The top of a lean-to
/// against an eave is no eave of the lean-to.
fn same_edge(kind: LineKind, face: &RoofFace, p: [f64; 3]) -> bool {
    let n = face.polygon.len() as f64;
    let mid = face.polygon.iter().map(|q| q[2] / n).sum::<f64>();
    match kind {
        LineKind::Eave => mid >= p[2] - MIN_STRETCH,
        LineKind::Pult => mid <= p[2] + MIN_STRETCH,
        _ => true,
    }
}

/// Whether a line other than `l` runs along the stretch through `pts`: then
/// the core gives the other building's edge there too, in either
/// building's lines (an abutment is often the higher one's).
fn has_line(geos: &[RoofGeometry], l: &RoofLine, pts: &[[f64; 3]]) -> bool {
    geos.iter()
        .flat_map(|g| &g.lines)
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
                    && (gi == own || same_edge(l.kind, f, pts[0]) && !has_line(geos, l, &pts))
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
