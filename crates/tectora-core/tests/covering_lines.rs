//! `PROD-007`: the line rows by covering, checked against figures derived
//! another way on every kind of roof and every way to cover it (review of
//! the bug report of 2026-12-29).
//!
//! The split cuts a line where it meets the faces' sides (`linecover`).
//! Here every line is walked in steps with a test of its own at each point,
//! and where the coverings change is found by halving; a line that lies on
//! no face fails. Where the buildings stand apart the tiles' rows must be the totals of the roof
//! without the other covering's buildings, and the text list's LÍNIE are
//! the tiles' rows.

use std::collections::{BTreeMap, BTreeSet};

use tectora_core::calc::generate_project;
use tectora_core::edit::dormers::{DORMER_KINDS, build_dormer, default_params};
use tectora_core::examples::{EXAMPLES, StandardRoof, standard_roof};
use tectora_core::export::{CoveringLines, ListOptions, covering_lines_of, list_summary};
use tectora_core::geom::Point2;
use tectora_core::model::{ManualFace, ManualLine};
use tectora_core::quantities::dacad_line_totals_of;
use tectora_core::roof::{RoofFace, RoofGeometry, RoofLine};
use tectora_core::tower::Tower;
use tectora_core::{Chimney, PitchBreak, Project, RoofWindow};

mod support;

type Codes = BTreeMap<String, f64>;

fn moved(mut part: tectora_core::RoofPart, dx: f64, dy: f64) -> tectora_core::RoofPart {
    for e in part.edges.iter_mut() {
        e.start.x += dx;
        e.start.y += dy;
    }
    part
}

/// The roofs: the examples as they are and with each kind of object and
/// wall option, buildings apart, joined, over each other, with towers and
/// hand-drawn lines and faces.
fn roofs() -> Vec<(String, Project)> {
    let mut out = Vec::new();
    for (k, ex) in EXAMPLES.iter().enumerate() {
        let base = ex.project();
        out.push((ex.id.to_string(), base.clone()));
        let pts: Vec<Point2> = base.parts[0].outline();
        let x0 = pts.iter().fold(f64::MAX, |a, p| a.min(p.x));
        let x1 = pts.iter().fold(f64::MIN, |a, p| a.max(p.x));
        let y0 = pts.iter().fold(f64::MAX, |a, p| a.min(p.y));
        let mid = x0 + (x1 - x0) * 0.4;
        let e0 = &base.parts[0].edges[0];

        let mut p = base.clone();
        let host = e0.eave_height + 1.2 * e0.pitch_deg.to_radians().tan();
        p.dormers.push(build_dormer(&default_params(
            DORMER_KINDS[k % DORMER_KINDS.len()],
            Point2::new(mid, y0 + 1.2),
            0.0,
            (host * 100.0).round() / 100.0 + 1.0,
        )));
        out.push((format!("{} + dormer", ex.id), p));

        let mut p = base.clone();
        let (cx, cy) = (mid, y0 + 2.0);
        p.chimneys.push(Chimney {
            corners: vec![
                Point2::new(cx, cy),
                Point2::new(cx + 0.6, cy),
                Point2::new(cx + 0.6, cy + 0.6),
                Point2::new(cx, cy + 0.6),
            ],
            height: e0.eave_height + 5.0,
        });
        p.windows.push(RoofWindow {
            x: mid + 1.5,
            y: y0 + 1.5,
            width: 0.78,
            height: 1.18,
        });
        out.push((format!("{} + chimney + window", ex.id), p));

        let mut p = base.clone();
        for e in p.parts[0].edges.iter_mut() {
            if e.is_gable() {
                e.clad = true;
            } else if e.pitch_deg > 20.0 {
                e.breaks = vec![PitchBreak {
                    height: e.eave_height + 1.0,
                    pitch_deg: e.pitch_deg - 15.0,
                }];
            }
        }
        out.push((format!("{} + clad gables + breaks", ex.id), p));

        // A tower beside the building (sheet metal by default).
        let mut p = base.clone();
        p.towers
            .push(Tower::pyramid(Point2::new(x1 + 10.0, y0), 2.0, 5.0, 2.0));
        out.push((format!("{} + tower apart", ex.id), p));

        // Hand-drawn lines and a face beside the building.
        let mut p = base.clone();
        for (code, y) in [("T", 0.0), ("OL", 1.0), ("F", 2.0), ("M", 3.0)] {
            p.manual_lines.push(ManualLine {
                a: [x1 + 30.0, y, 0.0],
                b: [x1 + 33.0, y, 0.0],
                code: code.into(),
                length: None,
                label: String::new(),
                material: 1,
            });
        }
        p.manual_faces.push(ManualFace {
            points: vec![
                Point2::new(x1 + 30.0, 10.0),
                Point2::new(x1 + 34.0, 10.0),
                Point2::new(x1 + 34.0, 13.0),
                Point2::new(x1 + 30.0, 13.0),
            ],
            pitch_deg: 30.0,
            label: String::new(),
            material: 1,
        });
        out.push((format!("{} + hand-drawn", ex.id), p));
    }

    let mut two = Project::new("two");
    two.parts
        .push(standard_roof(StandardRoof::Hip, 12.0, 8.0, 35.0, 3.0, 0.5));
    two.parts.push(moved(
        standard_roof(StandardRoof::Gable, 10.0, 8.0, 38.0, 3.0, 0.3),
        20.0,
        0.0,
    ));
    out.push(("two buildings".into(), two));

    // A low lean-to under the eave of a house: over each other in plan,
    // at different heights.
    let mut under = Project::new("under");
    under.parts.push(standard_roof(
        StandardRoof::Gable,
        12.0,
        8.0,
        38.0,
        6.0,
        0.8,
    ));
    under.parts.push(moved(
        standard_roof(StandardRoof::Shed, 6.0, 3.0, 10.0, 2.2, 0.0),
        3.0,
        -3.0,
    ));
    out.push(("lean-to under the eave".into(), under));

    // Two buildings wall to wall at the same eave height (touching, not
    // overlapping).
    let mut touch = Project::new("touch");
    touch.parts.push(standard_roof(
        StandardRoof::Gable,
        10.0,
        8.0,
        35.0,
        3.0,
        0.0,
    ));
    touch.parts.push(moved(
        standard_roof(StandardRoof::Gable, 10.0, 8.0, 35.0, 3.0, 0.0),
        10.0,
        0.0,
    ));
    out.push(("two buildings wall to wall".into(), touch));

    // Edges two buildings share in part: a lean-to against the middle of an
    // eave at its height, sheds back to back and side by side in one plane,
    // and a shed lying across an eave (bug hunt 2026-12-29).
    for (name, p) in shared_edges() {
        out.push((name.into(), p));
    }

    let mut joined = Project::new("joined");
    joined.parts.push(standard_roof(
        StandardRoof::Gable,
        12.0,
        8.0,
        40.0,
        3.0,
        0.5,
    ));
    let mut w = standard_roof(StandardRoof::Gable, 6.0, 5.0, 40.0, 3.0, 0.5);
    for e in w.edges.iter_mut() {
        let (x, y) = (e.start.x, e.start.y);
        e.start = Point2::new(3.0 + y, -4.0 + x);
    }
    w.normalize_ccw();
    joined.parts.push(w);
    out.push(("joined wing".into(), joined.clone()));

    // The joined wing with a chimney on the house and a tower on its ridge.
    let mut p = joined;
    p.towers
        .push(Tower::pyramid(Point2::new(9.0, 4.0), 1.5, 8.0, 2.0));
    out.push(("joined wing + tower on the ridge".into(), p));

    // Walls in line: an eave of two walls (`material_split`).
    let mut line = support::project(vec![
        support::edge(0.0, 0.0, 35.0, 3.0, 0.5),
        support::edge(6.0, 0.0, 35.0, 3.0, 0.5),
        support::edge(12.0, 0.0, 90.0, 3.0, 0.3),
        support::edge(12.0, 8.0, 35.0, 3.0, 0.5),
        support::edge(0.0, 8.0, 90.0, 3.0, 0.3),
    ]);
    line.name = "in line".into();
    out.push(("walls in line".into(), line.clone()));
    // … with a chimney and a window on the boundary of the two walls.
    line.chimneys.push(Chimney {
        corners: vec![
            Point2::new(5.7, 1.5),
            Point2::new(6.3, 1.5),
            Point2::new(6.3, 2.1),
            Point2::new(5.7, 2.1),
        ],
        height: 9.0,
    });
    out.push(("walls in line + chimney on the boundary".into(), line));

    // A chimney through the ridge between two coverings, chimneys through
    // a hip and the ridge of a hip roof, and a roof opening with a window
    // beside it across the ridge.
    let square = |x: f64, y: f64, s: f64| {
        vec![
            Point2::new(x, y),
            Point2::new(x + s, y),
            Point2::new(x + s, y + s),
            Point2::new(x, y + s),
        ]
    };
    let mut p = Project::new("ridge");
    p.parts.push(standard_roof(
        StandardRoof::Gable,
        12.0,
        8.0,
        38.0,
        3.0,
        0.5,
    ));
    p.chimneys.push(Chimney {
        corners: square(5.0, 3.6, 0.8),
        height: 9.0,
    });
    out.push(("gable + chimney through the ridge".into(), p));
    let mut p = Project::new("hip");
    p.parts
        .push(standard_roof(StandardRoof::Hip, 12.0, 8.0, 35.0, 3.0, 0.5));
    p.chimneys.push(Chimney {
        corners: square(1.6, 1.6, 0.8),
        height: 9.0,
    });
    p.chimneys.push(Chimney {
        corners: square(5.0, 3.6, 0.8),
        height: 9.0,
    });
    out.push(("hip + chimneys through a hip and the ridge".into(), p));
    let mut p = Project::new("opening");
    p.parts.push(standard_roof(
        StandardRoof::Gable,
        12.0,
        8.0,
        38.0,
        3.0,
        0.5,
    ));
    p.roof_openings.push(Chimney {
        corners: square(7.0, 3.5, 1.0),
        height: 0.0,
    });
    p.windows.push(RoofWindow {
        x: 2.0,
        y: 2.5,
        width: 0.78,
        height: 1.18,
    });
    out.push(("gable + opening across the ridge".into(), p));
    out
}

/// A gable house of 12 × 8 m (35°, eaves at 3 m).
fn house() -> tectora_core::RoofPart {
    standard_roof(StandardRoof::Gable, 12.0, 8.0, 35.0, 3.0, 0.0)
}

/// A shed roof over the rectangle from `x`, `y`, rising away from its eave
/// (wall 0), turned by `turns` quarter turns.
fn shed(
    x: f64,
    y: f64,
    w: f64,
    d: f64,
    pitch: f64,
    eave: f64,
    turns: u8,
) -> tectora_core::RoofPart {
    let mut s = standard_roof(StandardRoof::Shed, w, d, pitch, eave, 0.0);
    for _ in 0..turns {
        for e in s.edges.iter_mut() {
            e.start = Point2::new(-e.start.y, e.start.x);
        }
    }
    let x0 = s.edges.iter().fold(f64::MAX, |a, e| a.min(e.start.x));
    let y0 = s.edges.iter().fold(f64::MAX, |a, e| a.min(e.start.y));
    moved(s, x - x0, y - y0)
}

fn shared_edges() -> Vec<(&'static str, Project)> {
    let rise = |d: f64, pitch: f64| d * pitch.to_radians().tan();
    let of = |name: &str, parts: Vec<tectora_core::RoofPart>| {
        let mut p = Project::new(name);
        p.parts = parts;
        p
    };
    vec![
        (
            "lean-to against the middle of an eave",
            of(
                "m1",
                vec![
                    house(),
                    shed(4.0, -3.0, 4.0, 3.0, 10.0, 3.0 - rise(3.0, 10.0), 0),
                ],
            ),
        ),
        (
            "lean-to a millimetre off the eave's height",
            of(
                "m1-off",
                vec![house(), shed(4.0, -3.0, 4.0, 3.0, 10.0, 2.47, 0)],
            ),
        ),
        (
            // It drops 3.5 cm in all (issue #127).
            "shallow lean-to against an eave",
            of(
                "m127",
                vec![
                    house(),
                    shed(0.0, -1.0, 12.0, 1.0, 2.0, 3.0 - rise(1.0, 2.0), 0),
                ],
            ),
        ),
        (
            "sheds back to back",
            of(
                "m6",
                vec![
                    shed(0.0, 0.0, 8.0, 4.0, 25.0, 3.0, 0),
                    shed(0.0, 4.0, 8.0, 4.0, 25.0, 3.0, 2),
                ],
            ),
        ),
        (
            "sheds side by side in one plane",
            of(
                "m4",
                vec![
                    shed(0.0, 0.0, 10.0, 6.0, 25.0, 3.0, 0),
                    shed(0.0, 0.0, 6.0, 6.0, 25.0, 3.0, 0),
                ],
            ),
        ),
        (
            "shed crossing the plane of a house",
            of(
                "x1",
                vec![
                    standard_roof(StandardRoof::Gable, 12.0, 8.0, 45.0, 3.0, 0.0),
                    shed(3.0, -3.0, 6.0, 3.0, 10.0, 3.0 - rise(3.0, 10.0), 1),
                ],
            ),
        ),
    ]
}

fn dist_to_segment(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let l2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let t = if l2 < 1e-12 {
        0.0
    } else {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1] + (p[2] - a[2]) * d[2]) / l2).clamp(0.0, 1.0)
    };
    let q = [a[0] + t * d[0], a[1] + t * d[1], a[2] + t * d[2]];
    ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt()
}

/// Whether `p` lies within two millimetres of the outline of `face` in space.
fn on_edge(face: &RoofFace, p: [f64; 3]) -> bool {
    let poly = &face.polygon;
    let n = poly.len();
    (0..n).any(|i| dist_to_segment(p, poly[i], poly[(i + 1) % n]) < 0.002)
}

/// Whether `p` lies on `face`: within a centimetre of its outline in
/// space, or on its plane inside it (winding number in plan).
fn on_face(face: &RoofFace, p: [f64; 3]) -> bool {
    let poly = &face.polygon;
    let n = poly.len();
    if n < 3 {
        return false;
    }
    if on_edge(face, p) {
        return true;
    }
    // The plane through the face (least squares would be overkill: the
    // faces are planar): normal by Newell, through the centroid.
    let mut nrm = [0.0f64; 3];
    let mut c = [0.0f64; 3];
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        nrm[0] += (a[1] - b[1]) * (a[2] + b[2]);
        nrm[1] += (a[2] - b[2]) * (a[0] + b[0]);
        nrm[2] += (a[0] - b[0]) * (a[1] + b[1]);
        for k in 0..3 {
            c[k] += a[k] / n as f64;
        }
    }
    let len = (nrm[0] * nrm[0] + nrm[1] * nrm[1] + nrm[2] * nrm[2]).sqrt();
    if len < 1e-9 || (nrm[2] / len).abs() < 1e-3 {
        return false;
    }
    let off = (nrm[0] * (p[0] - c[0]) + nrm[1] * (p[1] - c[1]) + nrm[2] * (p[2] - c[2])) / len;
    if off.abs() > 0.002 {
        return false;
    }
    let mut wn = 0i32;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let cross = (b[0] - a[0]) * (p[1] - a[1]) - (p[0] - a[0]) * (b[1] - a[1]);
        if a[1] <= p[1] {
            if b[1] > p[1] && cross > 0.0 {
                wn += 1;
            }
        } else if b[1] <= p[1] && cross < 0.0 {
            wn -= 1;
        }
    }
    wn != 0
}

/// The materials (0 counted as 1) line `l` of roof `own` counts for at its
/// point `p`: an eave, verge or shed top for the faces whose edge it is
/// (another building's only where that has no line of its own), any other
/// line for every face it lies on.
fn materials_at(geos: &[RoofGeometry], own: usize, l: &RoofLine, p: [f64; 3]) -> BTreeSet<u8> {
    let of = |keep: &dyn Fn(usize, &RoofFace) -> bool| -> BTreeSet<u8> {
        geos.iter()
            .enumerate()
            .flat_map(|(gi, g)| g.faces.iter().map(move |f| (gi, f)))
            .filter(|(gi, f)| keep(*gi, f))
            .map(|(_, f)| f.material.max(1))
            .collect()
    };
    if matches!(l.dacad_code(), "T" | "P" | "OL" | "OR" | "OS") {
        // Another line runs there, in either building's list: it is the
        // other building's edge.
        let lined = geos
            .iter()
            .flat_map(|g| &g.lines)
            .any(|x| !std::ptr::eq(x, l) && dist_to_segment(p, x.a, x.b) < 0.04);
        // The same edge: an eave the other face rises from, a top it
        // falls from, by more than `on_edge` lets the two be apart. Told
        // here by the corners' heights against the point, a derivation of
        // its own: `linecover` goes by the slope of the face's plane.
        let same = |f: &RoofFace| {
            let high = f.polygon.iter().any(|q| q[2] > p[2] + 0.003);
            let low = f.polygon.iter().any(|q| q[2] < p[2] - 0.003);
            match l.dacad_code() {
                "T" => high || !low,
                "P" => low || !high,
                _ => true,
            }
        };
        let m = of(&|gi, f| on_edge(f, p) && (gi == own || (same(f) && !lined)));
        if !m.is_empty() {
            return m;
        }
        let m = of(&|gi, f| gi == own && on_face(f, p));
        if !m.is_empty() {
            return m;
        }
    }
    of(&|_, f| on_face(f, p))
}

/// The lengths of line `l` per material, walked in steps of 10 cm; a point
/// a line only crosses (under 5 cm) is no length along it.
fn walked(geos: &[RoofGeometry], own: usize, l: &RoofLine) -> BTreeMap<u8, f64> {
    let len = l.length();
    let at = |t: f64| std::array::from_fn(|k| l.a[k] + t * (l.b[k] - l.a[k]));
    let m = |t: f64| materials_at(geos, own, l, at(t));
    let n = ((len / 0.1).ceil() as usize).max(2);
    // Not at the very ends, where the neighbouring faces' outlines start.
    let t = |i: usize| (i as f64 + 0.5) / n as f64;
    let mut runs: Vec<(f64, BTreeSet<u8>)> = vec![(0.0, m(t(0)))];
    for i in 1..n {
        let (mut lo, mut hi) = (t(i - 1), t(i));
        let (before, after) = (m(lo), m(hi));
        if before == after {
            continue;
        }
        for _ in 0..24 {
            let c = 0.5 * (lo + hi);
            if m(c) == before {
                lo = c;
            } else {
                hi = c;
            }
        }
        runs.push((hi, after));
    }
    let mut out: BTreeMap<u8, f64> = BTreeMap::new();
    let mut last: BTreeSet<u8> = BTreeSet::new();
    for i in 0..runs.len() {
        let to = runs.get(i + 1).map_or(1.0, |r| r.0);
        let run = (to - runs[i].0) * len;
        if (run >= 0.05 || runs.len() == 1) && !runs[i].1.is_empty() {
            last = runs[i].1.clone();
        }
        for x in &last {
            *out.entry(*x).or_default() += run;
        }
    }
    out
}

struct Split {
    tiles: Codes,
    other: BTreeMap<u8, Codes>,
}

/// The split derived here: every calculated line walked along its length.
/// `Err` names a line that lies on no face.
fn derived(project: &Project, geos: &[RoofGeometry]) -> Result<Split, String> {
    let mut s = Split {
        tiles: Codes::new(),
        other: BTreeMap::new(),
    };
    for (gi, g) in geos.iter().enumerate() {
        for (li, l) in g.lines.iter().enumerate() {
            let by = walked(geos, gi, l);
            if by.is_empty() {
                return Err(format!(
                    "line {li} of roof {gi} ({} {:.2} m, {:?} to {:?}) lies on no face",
                    l.dacad_code(),
                    l.length(),
                    l.a,
                    l.b
                ));
            }
            for (m, len) in by {
                let to = if m == 1 {
                    &mut s.tiles
                } else {
                    s.other.entry(m).or_default()
                };
                *to.entry(l.dacad_code().to_string()).or_default() += len;
            }
        }
    }
    for l in project.manual_lines.iter().filter(|l| l.counted()) {
        let to = match l.material.max(1) {
            1 => &mut s.tiles,
            m => s.other.entry(m).or_default(),
        };
        *to.entry(l.code.clone()).or_default() += l.length();
    }
    Ok(s)
}

fn differs(a: &Codes, b: &Codes, tol: f64) -> Option<String> {
    let keys: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    for k in keys {
        let (x, y) = (
            a.get(k).copied().unwrap_or(0.0),
            b.get(k).copied().unwrap_or(0.0),
        );
        if (x - y).abs() > tol {
            return Some(format!("{k}: {x:.3} vs {y:.3}"));
        }
    }
    None
}

/// The ways to cover a roof: each wall alone in another covering, each
/// building, each dormer, and mixes of three coverings, material 0 and an
/// own material past the default five.
fn coverings(base: &Project) -> Vec<(String, Project)> {
    let mut out = Vec::new();
    for pi in 0..base.parts.len() {
        for wi in 0..base.parts[pi].edges.len() {
            for m in [2u8, 4] {
                let mut p = base.clone();
                p.parts[pi].edges[wi].material = m;
                out.push((format!("building {pi} wall {wi} in {m}"), p));
            }
        }
        for m in [2u8, 3, 5, 6, 0] {
            let mut p = base.clone();
            for e in &mut p.parts[pi].edges {
                e.material = m;
            }
            out.push((format!("building {pi} in {m}"), p));
        }
        // Tiles on one wall of a building otherwise of metal.
        for wi in 0..base.parts[pi].edges.len() {
            let mut p = base.clone();
            for (i, e) in p.parts[pi].edges.iter_mut().enumerate() {
                e.material = if i == wi { 1 } else { 2 };
            }
            out.push((format!("building {pi} in 2 but wall {wi}"), p));
        }
    }
    for di in 0..base.dormers.len() {
        let mut p = base.clone();
        for e in &mut p.dormers[di].edges {
            e.material = 2;
        }
        out.push((format!("dormer {di} in 2"), p));
    }
    if !base.manual_lines.is_empty() {
        let mut p = base.clone();
        for l in &mut p.manual_lines {
            l.material = 2;
        }
        out.push(("hand-drawn lines in 2".into(), p.clone()));
        for f in &mut p.manual_faces {
            f.material = 6;
        }
        out.push(("hand-drawn lines in 2, faces in 6".into(), p));
    }
    // Every wall another covering in turn: 1, 2, 4, 0, 6, 1, …
    let mut p = base.clone();
    let mut k = 0usize;
    for part in &mut p.parts {
        for e in &mut part.edges {
            e.material = [1u8, 2, 4, 0, 6][k % 5];
            k += 1;
        }
    }
    out.push(("every wall another covering".into(), p));
    // Everything in one covering other than tiles.
    let mut p = base.clone();
    for part in &mut p.parts {
        for e in &mut part.edges {
            e.material = 2;
        }
    }
    for d in &mut p.dormers {
        for e in &mut d.edges {
            e.material = 2;
        }
    }
    for t in &mut p.towers {
        for tier in &mut t.tiers {
            tier.material = 2;
        }
    }
    out.push(("all in 2".into(), p));
    out
}

fn tower_codes(project: &Project) -> Vec<(u8, &'static str, f64)> {
    tectora_core::tower::lines_by_material(project)
}

fn check(name: &str, p: &Project, problems: &mut Vec<String>) -> bool {
    let geos = generate_project(p);
    if geos.iter().any(|g| g.error.is_some()) {
        return false;
    }
    let totals = dacad_line_totals_of(&geos, p);
    let got: Option<CoveringLines> = covering_lines_of(p, &geos);
    let mut want = match derived(p, &geos) {
        Ok(s) => s,
        Err(e) => {
            problems.push(format!("{name}: {e}"));
            return true;
        }
    };
    for (m, code, len) in tower_codes(p) {
        let to = if m.max(1) == 1 {
            &mut want.tiles
        } else {
            want.other.entry(m).or_default()
        };
        *to.entry(code.to_string()).or_default() += len;
    }
    let hand = |tiles: bool| {
        p.manual_faces
            .iter()
            .any(|f| f.pitch_counts() && (f.material.max(1) == 1) == tiles)
    };
    let hand_tiles = hand(true);
    // A line of another covering splits a roof of tiles by itself.
    let hand_other =
        hand(false) || (p.manual_lines.iter()).any(|l| l.counted() && l.material.max(1) != 1);
    let clad_tiles = geos
        .iter()
        .flat_map(|g| &g.clad_faces)
        .any(|c| c.material.max(1) == 1);
    let clad_other = geos
        .iter()
        .flat_map(|g| &g.clad_faces)
        .any(|c| c.material.max(1) != 1);
    let face_mats: BTreeSet<u8> = geos
        .iter()
        .flat_map(|g| &g.faces)
        .map(|f| f.material.max(1))
        .chain(tower_codes(p).iter().map(|x| x.0.max(1)))
        .collect();
    let has_tiles = face_mats.contains(&1) || hand_tiles || clad_tiles;
    let has_other = face_mats.iter().any(|m| *m != 1) || clad_other || hand_other;
    let mixed = has_tiles && has_other;
    let Some(got) = got else {
        if mixed {
            problems.push(format!(
                "{name}: tiles and another covering, but no split ({face_mats:?})"
            ));
        }
        return true;
    };
    if !mixed {
        problems.push(format!(
            "{name}: one covering ({face_mats:?}), but a split: {:?}",
            got.other.iter().map(|o| o.material).collect::<Vec<_>>()
        ));
        return true;
    }
    // Each code is rounded to the centimetre.
    let tol = 0.011;
    if let Some(d) = differs(&got.tiles.codes, &want.tiles, tol) {
        problems.push(format!("{name}: tiles {d}"));
    }
    let got_other: BTreeMap<u8, Codes> = got
        .other
        .iter()
        .map(|o| (o.material, o.lines.codes.clone()))
        .collect();
    let mats: BTreeSet<u8> = got_other.keys().chain(want.other.keys()).copied().collect();
    for m in mats {
        let empty = Codes::new();
        if let Some(d) = differs(
            got_other.get(&m).unwrap_or(&empty),
            want.other.get(&m).unwrap_or(&empty),
            tol,
        ) {
            problems.push(format!("{name}: covering {m} {d}"));
        }
    }
    // No covering has more of a code than the roof, and every line is
    // some covering's.
    for (code, total) in &totals {
        let t = got.tiles.codes.get(code).copied().unwrap_or(0.0);
        let o: f64 = got
            .other
            .iter()
            .map(|o| o.lines.codes.get(code).copied().unwrap_or(0.0))
            .sum();
        if t > total + 0.011 || t + o < total - 0.011 * (1.0 + got.other.len() as f64) {
            problems.push(format!(
                "{name}: {code} total {total:.2}, tiles {t:.2}, others {o:.2}"
            ));
        }
    }
    // The text list's LÍNIE are the tiles' rows.
    let s = list_summary(p, &ListOptions::new("", "29.12.2026 10:00"));
    let listed: Codes = s.lines.iter().map(|l| (l.code.clone(), l.length)).collect();
    let shown: Codes = got
        .tiles
        .codes
        .iter()
        .filter(|(_, v)| v.abs() > 0.004)
        .map(|(k, v)| (k.clone(), *v))
        .collect();
    let listed: Codes = listed
        .into_iter()
        .filter(|(_, v)| v.abs() > 0.004)
        .collect();
    if let Some(d) = differs(&shown, &listed, 0.0051) {
        problems.push(format!("{name}: tiles' rows and the list's LÍNIE {d}"));
    }
    true
}

/// Every roof, every covering: the split is the one derived here.
#[test]
fn the_split_is_the_one_derived_line_by_line() {
    let mut problems = Vec::new();
    let mut checked = 0;
    for (name, base) in roofs() {
        for (how, p) in coverings(&base) {
            if check(&format!("{name}, {how}"), &p, &mut problems) {
                checked += 1;
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    assert!(checked >= 1381, "{checked}");
}

/// Buildings that stand apart: the tiles' rows are the totals of the roof
/// without the other covering's buildings, and the other covering's rows
/// the totals of its buildings alone.
#[test]
fn apart_the_tiles_rows_are_the_roof_without_the_other_buildings() {
    let mut problems = Vec::new();
    let mut checked = 0;
    for (name, base) in roofs() {
        // Wall to wall at one height the roofs share their verges.
        if base.parts.len() < 2
            || !base.towers.is_empty()
            || name.contains("wall to wall")
            || shared_edges().iter().any(|x| x.0 == name)
        {
            continue;
        }
        let geos = generate_project(&base);
        if geos
            .iter()
            .any(|g| g.error.is_some() || !g.joined_with.is_empty())
        {
            continue;
        }
        for pi in 0..base.parts.len() {
            let mut p = base.clone();
            for e in &mut p.parts[pi].edges {
                e.material = 2;
            }
            let Some(got) = covering_lines_of(&p, &generate_project(&p)) else {
                problems.push(format!("{name}, building {pi}: no split"));
                continue;
            };
            let mut tiles = base.clone();
            tiles.parts.remove(pi);
            let mut metal = base.clone();
            metal.parts = vec![base.parts[pi].clone()];
            let of = |q: &Project| -> Codes {
                dacad_line_totals_of(&generate_project(q), q)
                    .into_iter()
                    .filter(|(_, v)| v.abs() > 0.004)
                    .collect()
            };
            let nz = |c: &Codes| -> Codes {
                c.iter()
                    .filter(|(_, v)| v.abs() > 0.004)
                    .map(|(k, v)| (k.clone(), *v))
                    .collect()
            };
            if let Some(d) = differs(&nz(&got.tiles.codes), &of(&tiles), 0.011) {
                problems.push(format!("{name}, building {pi} in metal: tiles {d}"));
            }
            match got.other.as_slice() {
                [o] if o.material == 2 => {
                    if let Some(d) = differs(&nz(&o.lines.codes), &of(&metal), 0.011) {
                        problems.push(format!("{name}, building {pi} in metal: metal {d}"));
                    }
                }
                x => problems.push(format!(
                    "{name}, building {pi}: coverings {:?}",
                    x.iter().map(|o| o.material).collect::<Vec<_>>()
                )),
            }
            checked += 1;
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    assert!(checked >= 4, "{checked}");
}

/// Figures by hand: a covering has the lengths along its own faces, not
/// the whole of a line another covering shares (bug hunt 2026-12-29).
#[test]
fn a_line_counts_for_each_covering_by_the_length_along_its_faces() {
    let in_metal = |name: &str, pi: usize| -> CoveringLines {
        let (_, mut p) = shared_edges().into_iter().find(|x| x.0 == name).unwrap();
        for e in &mut p.parts[pi].edges {
            e.material = 2;
        }
        covering_lines_of(&p, &generate_project(&p)).expect(name)
    };
    let is = |c: &Codes, want: &[(&str, f64)], what: &str| {
        let want: Codes = want.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        assert_eq!(differs(c, &want, 0.011), None, "{what}: {c:?}");
    };
    let slope = |d: f64, pitch: f64| d / pitch.to_radians().cos();
    let (v, w) = (2.0 * slope(4.0, 35.0), slope(3.0, 10.0));
    let house = [("T", 24.0), ("F", 12.0), ("OL", v), ("OR", v)];
    // At exactly one height the core gives the common edge as the house's
    // eave alone, which is no eave of the lean-to.
    let lean = [("T", 4.0), ("OL", w), ("OR", w)];
    let topped = [("T", 4.0), ("P", 4.0), ("OL", w), ("OR", w)];
    for (name, lean) in [
        ("lean-to against the middle of an eave", &lean[..]),
        ("lean-to a millimetre off the eave's height", &topped[..]),
    ] {
        let c = in_metal(name, 0);
        is(&c.tiles.codes, lean, "tile lean-to");
        is(&c.other[0].lines.codes, &house, "metal house");
        let c = in_metal(name, 1);
        is(&c.tiles.codes, &house, "tile house");
        is(&c.other[0].lines.codes, lean, "metal lean-to");
    }

    // The core gives the shared top once; it is the top of both sheds,
    // whichever of them is the metal one.
    let s = slope(4.0, 25.0);
    let one = [("T", 8.0), ("P", 8.0), ("OL", s), ("OR", s)];
    for pi in 0..2 {
        let c = in_metal("sheds back to back", pi);
        is(&c.tiles.codes, &one, "tile shed");
        is(&c.other[0].lines.codes, &one, "metal shed");
    }
}

/// Two roofs a centimetre apart in height: the higher one's verge or eave
/// is not the lower one's, whichever was drawn first (code review
/// 2026-12-29).
#[test]
fn an_edge_a_centimetre_above_another_roof_is_not_its_edge() {
    let building = |walls: &[(f64, f64, f64)], eave: f64, material: u8| {
        let mut p = support::project(
            walls
                .iter()
                .map(|(x, y, pitch)| support::edge(*x, *y, *pitch, eave, 0.0))
                .collect(),
        );
        for e in &mut p.parts[0].edges {
            e.material = material;
        }
        p.parts.remove(0)
    };
    let tiles = |parts: [&tectora_core::RoofPart; 2]| -> Codes {
        let mut p = Project::new("step");
        p.parts = parts.into_iter().cloned().collect();
        covering_lines_of(&p, &generate_project(&p))
            .unwrap()
            .tiles
            .codes
    };
    let of = |c: &Codes, k: &str| c.get(k).copied().unwrap_or(0.0);

    // A hipped roof has no verge.
    let gable = building(
        &[
            (8.0, 7.0, 45.0),
            (18.0, 7.0, 90.0),
            (18.0, 15.0, 45.0),
            (8.0, 15.0, 90.0),
        ],
        3.01,
        2,
    );
    let hip = building(
        &[
            (4.0, 7.0, 45.0),
            (12.0, 7.0, 45.0),
            (12.0, 15.0, 45.0),
            (4.0, 15.0, 45.0),
        ],
        3.0,
        1,
    );
    for parts in [[&gable, &hip], [&hip, &gable]] {
        let c = tiles(parts);
        assert_eq!((of(&c, "OL"), of(&c, "OR")), (0.0, 0.0), "{c:?}");
    }

    // A shed of 7 m passes under 4.5 m of the other's eave: 2.5 m are left.
    let house = building(
        &[
            (0.0, 3.0, 35.0),
            (8.0, 3.0, 35.0),
            (8.0, 9.0, 35.0),
            (0.0, 9.0, 35.0),
        ],
        4.0,
        2,
    );
    let eave = 4.0 - 0.01 - 1.5 * 20f64.to_radians().tan();
    let shed = building(
        &[
            (3.5, 0.5, 90.0),
            (10.5, 0.5, 90.0),
            (10.5, 4.5, 20.0),
            (3.5, 4.5, 90.0),
        ],
        eave,
        1,
    );
    for parts in [[&house, &shed], [&shed, &house]] {
        let c = tiles(parts);
        assert!((of(&c, "T") - 2.5).abs() < 0.011, "{c:?}");
    }
}

/// A tile gable house of 10 × 8 m (35°, eaves at 5 m, the one at y = 4 its
/// wall 0) and a metal lean-to over `depth` m of the 10 m before that wall.
/// `at_wall` says where the lean-to's eave is: at the wall or away from it;
/// `z` is the lean-to's height at the wall.
fn tile_house_and_metal_lean_to(pitch: f64, depth: f64, at_wall: bool, z: f64) -> Project {
    let house = moved(
        standard_roof(StandardRoof::Gable, 10.0, 8.0, 35.0, 5.0, 0.0),
        0.0,
        4.0,
    );
    let drop = depth * pitch.to_radians().tan();
    let mut lean = if at_wall {
        shed(0.0, 4.0 - depth, 10.0, depth, pitch, z, 2)
    } else {
        shed(0.0, 4.0 - depth, 10.0, depth, pitch, z - drop, 0)
    };
    for e in &mut lean.edges {
        e.material = 2;
    }
    let mut p = Project::new("lean-to");
    p.parts = vec![house, lean];
    p
}

/// The split of `p` is `tiles` and `metal`, whichever building was drawn
/// first, and the two together with what `shared` counts twice are the
/// roof's totals.
fn assert_split(
    name: &str,
    p: &Project,
    tiles: &[(&str, f64)],
    metal: &[(&str, f64)],
    shared: &[(&str, f64)],
) {
    let codes =
        |v: &[(&str, f64)]| -> Codes { v.iter().map(|(k, l)| (k.to_string(), *l)).collect() };
    for turned in [false, true] {
        let mut p = p.clone();
        if turned {
            p.parts.reverse();
        }
        let geos = generate_project(&p);
        assert!(geos.iter().all(|g| g.error.is_none()), "{name}");
        let got = covering_lines_of(&p, &geos).expect(name);
        let [other] = got.other.as_slice() else {
            panic!("{name}: {:?}", got.other);
        };
        assert_eq!(other.material, 2, "{name}");
        let what = format!("{name}, turned {turned}");
        assert_eq!(
            differs(&got.tiles.codes, &codes(tiles), 0.011),
            None,
            "{what}: tiles"
        );
        assert_eq!(
            differs(&other.lines.codes, &codes(metal), 0.011),
            None,
            "{what}: metal"
        );
        let mut sum = dacad_line_totals_of(&geos, &p);
        for (k, l) in shared {
            *sum.entry(k.to_string()).or_default() += l;
        }
        let mut both = got.tiles.codes.clone();
        for (k, l) in &other.lines.codes {
            *both.entry(k.clone()).or_default() += l;
        }
        assert_eq!(differs(&both, &sum, 0.021), None, "{what}: the sum");
    }
}

/// From the flattest pitch the calculation takes.
const PITCHES: [f64; 3] = [2.0, 5.0, 20.0];
const DEPTHS: [f64; 3] = [0.3, 1.0, 4.0];

/// The house's rows: two eaves, the ridge and its four verges.
fn house_rows() -> [(&'static str, f64); 4] {
    let v = 8.0 / 35f64.to_radians().cos();
    [("T", 20.0), ("F", 10.0), ("OL", v), ("OR", v)]
}

/// The job of issue #127: a lean-to of 2° and 1 m whose top is the house's
/// eave.
const ISSUE_127: &str = r#"{"schema_version":6,"name":"shallow-leanto-top-at-eave","parts":[{"name":"house","edges":[{"start":{"x":0.0,"y":4.0},"pitch_deg":35.0,"eave_height":5.0,"overhang":0.0,"material":1},{"start":{"x":10.0,"y":4.0},"pitch_deg":90.0,"eave_height":5.0,"overhang":0.0,"material":1},{"start":{"x":10.0,"y":12.0},"pitch_deg":35.0,"eave_height":5.0,"overhang":0.0,"material":1},{"start":{"x":0.0,"y":12.0},"pitch_deg":90.0,"eave_height":5.0,"overhang":0.0,"material":1}]},{"name":"leanto","edges":[{"start":{"x":0.0,"y":3.0},"pitch_deg":2.0,"eave_height":4.965079230508252,"overhang":0.0,"material":2},{"start":{"x":10.0,"y":3.0},"pitch_deg":90.0,"eave_height":4.9,"overhang":0.0,"material":2},{"start":{"x":10.0,"y":4.0},"pitch_deg":90.0,"eave_height":4.9,"overhang":0.0,"material":2},{"start":{"x":0.0,"y":4.0},"pitch_deg":90.0,"eave_height":4.9,"overhang":0.0,"material":2}]}]}"#;

/// The house's eave at the lean-to's top is the house's alone, however
/// little the lean-to drops (issue #127: at 2° over 1 m the metal got 20 m
/// of eave for its 10).
#[test]
fn a_shallow_lean_to_gets_no_eave_from_the_house_above_it() {
    let issue: Project = serde_json::from_str(ISSUE_127).unwrap();
    let side = 1.0 / 2f64.to_radians().cos();
    assert_split(
        "issue 127",
        &issue,
        &house_rows(),
        &[("T", 10.0), ("OL", side), ("OR", side)],
        &[],
    );
    for pitch in PITCHES {
        for depth in DEPTHS {
            let side = depth / pitch.to_radians().cos();
            assert_split(
                &format!("{pitch}° over {depth} m"),
                &tile_house_and_metal_lean_to(pitch, depth, false, 5.0),
                &house_rows(),
                &[("T", 10.0), ("OL", side), ("OR", side)],
                &[],
            );
        }
    }
    // Under 2° a wall has no roof (`pitch_range`): the house keeps its rows
    // and there is nothing to split.
    for depth in DEPTHS {
        let p = tile_house_and_metal_lean_to(1.0, depth, false, 5.0);
        let geos = generate_project(&p);
        assert!(covering_lines_of(&p, &geos).is_none(), "{depth}");
        let rows = house_rows().map(|(k, l)| (k.to_string(), l));
        assert_eq!(
            differs(&dacad_line_totals_of(&geos, &p), &rows.into(), 0.011),
            None,
            "{depth}"
        );
    }
}

/// The reverse roof: a metal house and a shallow tile lean-to whose top meets
/// the house's eave. By hand, the lean-to is 10 m wide and 1 m deep at 2°:
/// - tiles: its own eave, `T` 10.00, and its two verges of 1 / cos 2° =
///   1.0006 m, `OL` 1.00 and `OR` 1.00; its top is the house's eave, no line
///   of its own;
/// - metal: the house's two eaves `T` 2 × 10 = 20.00, its ridge `F` 10.00 and
///   on each side two verges of 4 / cos 35° = 4.8831 m, `OL` and `OR` 9.77.
///
/// The text list's LÍNIE are the tiles' three rows; until issue #127 its `T`
/// was 20.00, with the metal house's eave in it.
#[test]
fn a_shallow_tile_lean_to_gets_no_eave_from_a_metal_house() {
    let mut p = tile_house_and_metal_lean_to(2.0, 1.0, false, 5.0);
    for (part, material) in p.parts.iter_mut().zip([2, 1]) {
        for e in &mut part.edges {
            e.material = material;
        }
    }
    assert_split(
        "metal house",
        &p,
        &[("T", 10.0), ("OL", 1.0), ("OR", 1.0)],
        &[("T", 20.0), ("F", 10.0), ("OL", 9.77), ("OR", 9.77)],
        &[],
    );
    let list = list_summary(&p, &ListOptions::new("", "29.12.2026 10:00"));
    let mut rows: Vec<(String, String)> = (list.lines.iter())
        .filter(|l| l.length > 0.004)
        .map(|l| (l.code.clone(), format!("{:.2}", l.length)))
        .collect();
    rows.sort();
    let want = [("OL", "1.00"), ("OR", "1.00"), ("T", "10.00")];
    assert_eq!(rows, want.map(|(k, l)| (k.to_string(), l.to_string())));
}

/// Two sheds back to back share the one top the core gives: it stays the
/// top of both, however shallow they are.
#[test]
fn a_shed_top_two_coverings_share_counts_for_both_at_any_pitch() {
    for pitch in PITCHES {
        for depth in DEPTHS {
            let mut p = Project::new("back to back");
            p.parts = vec![
                shed(0.0, 0.0, 10.0, depth, pitch, 3.0, 0),
                shed(0.0, depth, 10.0, depth, pitch, 3.0, 2),
            ];
            for e in &mut p.parts[1].edges {
                e.material = 2;
            }
            let side = depth / pitch.to_radians().cos();
            let one = [("T", 10.0), ("P", 10.0), ("OL", side), ("OR", side)];
            let name = format!("{pitch}° over {depth} m");
            assert_split(&name, &p, &one, &one, &[("P", 10.0)]);
        }
    }
}

/// The mirrored lean-to, which falls to the house: against the wall under
/// the eave its foot is an abutment of its own (`WH`) and the house keeps
/// its eave; at the eave's height the two make one gutter (`S`), which lies
/// between both coverings and is no eave of either.
#[test]
fn a_lean_to_falling_to_the_house_keeps_its_foot() {
    let v = 8.0 / 35f64.to_radians().cos();
    for pitch in PITCHES {
        for depth in DEPTHS {
            let side = depth / pitch.to_radians().cos();
            let metal = |foot| [(foot, 10.0), ("P", 10.0), ("OL", side), ("OR", side)];
            assert_split(
                &format!("{pitch}° over {depth} m under the eave"),
                &tile_house_and_metal_lean_to(pitch, depth, true, 4.0),
                &house_rows(),
                &metal("WH"),
                &[],
            );
            assert_split(
                &format!("{pitch}° over {depth} m at the eave"),
                &tile_house_and_metal_lean_to(pitch, depth, true, 5.0),
                &[("T", 10.0), ("S", 10.0), ("F", 10.0), ("OL", v), ("OR", v)],
                &metal("S"),
                &[("S", 10.0)],
            );
        }
    }
}
