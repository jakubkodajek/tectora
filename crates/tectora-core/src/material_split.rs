//! One roof plane over walls in line with different roof materials, split
//! per wall.
//!
//! The core roofs neighbouring walls in line with the same eave height,
//! overhang and cladding as one plane: it does not
//! compare the material, so the plane's faces all name one of the walls and
//! carry its material, and the other wall's sheet metal (or tiles) is lost
//! from the area per material. Tectora departs from DACAD here (Jakub,
//! 2026-11-21): each such face is cut, in plan, by lines square to the wall
//! line at the corners where the material changes. The strip above each
//! wall is that wall's, with its material: the roof falls square to its
//! eave, so the strip is the part of the plane that drains onto the wall.
//!
//! Only the material changes. The roof, its faces' outlines taken together,
//! its area, its line lengths and every deduction stay exactly what the
//! core gave; a face is split only when each of its deductions can be
//! placed on one side or the other:
//!
//! * what a roof window takes off the face (`MODEL-019`) by the share of its
//!   plan outline over each piece, no piece giving more than it has
//!   (`GEO-005`); the window itself is booked on the piece its corner lies on;
//! * chimneys, holes and dormers by the share of their plan outline over
//!   each piece, scaled to the deduction the face carries. Where that
//!   share does not account for the deduction (a cut by another building
//!   of a joined roof), the face stays whole and
//!   [`crate::check::merged_materials`] warns instead.
//!
//! Lines on the plane that cross a cut (the eave, a ridge or valley running
//! along it) are split at the cut, so lines per material follow the faces.
//! No new line is drawn: the cut is no line of the roof. The pieces stand
//! among the building's faces where their walls do (`GEO-011`).

use geo::{Area, BooleanOps, MultiPolygon};

use crate::geom::{Point2, signed_area};
use crate::model::{Project, RoofPart, RoofWindow};
use crate::planar::{Plane, from_geo, on_or_inside, plan, to_geo, window_laid_on};
use crate::result::{RoofFace, RoofGeometry, RoofLine, counted_material};

/// Smallest piece of a face kept, m² in plan.
const MIN_PIECE: f64 = 1e-6;
/// How far a line's end may lie from a cut and still not be split, m.
const ON_CUT: f64 = 1e-6;
/// How far a window's corner may lie from a piece and still be on it, m (as
/// [`crate::planar::window_face`] takes it).
const ON_CORNER: f64 = 1e-4;

/// Splits the faces of every plane over walls in line with different
/// materials (see the module docs). `geos[i]` is the roof of
/// `project.parts[i]`, as `calc::generate_valid` gives them.
pub(crate) fn split(project: &Project, geos: &mut [RoofGeometry]) {
    for (pi, part) in project.parts.iter().enumerate() {
        let Some(geo) = geos.get(pi) else { break };
        if geo.error.is_some() || geo.faces.is_empty() {
            continue;
        }
        for run in runs(part) {
            let mut all = geos.to_vec();
            if split_run(project, part, &run, pi, &mut all) {
                geos.clone_from_slice(&all);
            }
        }
    }
}

/// The runs of two or more neighbouring walls the core roofs as one plane
/// ([`crate::check::one_plane`]) with more than one material among them,
/// each in wall order.
fn runs(part: &RoofPart) -> Vec<Vec<usize>> {
    let n = part.edges.len();
    if n < 3 {
        return Vec::new();
    }
    let joined = |j: usize| crate::check::one_plane(part, j, (j + 1) % n);
    // Start after a break, so no run is cut where the loop closes.
    let Some(start) = (0..n).find(|&j| !joined((j + n - 1) % n)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut run = vec![start];
    for step in 1..=n {
        let prev = (start + step - 1) % n;
        let j = (start + step) % n;
        if step < n && joined(prev) {
            run.push(j);
            continue;
        }
        let mats = run
            .iter()
            .map(|&w| counted_material(part.edges[w].material))
            .collect::<std::collections::BTreeSet<_>>();
        if run.len() >= 2 && mats.len() >= 2 {
            out.push(std::mem::take(&mut run));
        }
        run = vec![j];
    }
    out
}

/// A strip of the plane: from `lo` to `hi` along the wall line, the wall
/// whose strip it is and its material.
struct Strip {
    lo: f64,
    hi: f64,
    wall: usize,
    material: u8,
}

/// One face cut into strips: per strip, its plan pieces.
struct Cut {
    face: usize,
    pieces: Vec<(usize, Vec<Point2>)>,
}

/// Splits the faces of `run` in `geos[pi]`; false (and `geos` as it may
/// now be, to be dropped) where the faces cannot be split exactly.
fn split_run(
    project: &Project,
    part: &RoofPart,
    run: &[usize],
    pi: usize,
    geos: &mut [RoofGeometry],
) -> bool {
    let n = part.edges.len();
    let start = |w: usize| part.edges[w].start;
    let first = run[0];
    let (o, end) = (start(first), start((first + 1) % n));
    let len = (end.x - o.x).hypot(end.y - o.y);
    if len < 1e-9 {
        return false;
    }
    let u = Point2::new((end.x - o.x) / len, (end.y - o.y) / len);
    let along = |p: Point2| (p.x - o.x) * u.x + (p.y - o.y) * u.y;

    // The faces the core gave the plane, all on one wall of the run.
    let geo = &geos[pi];
    let faces: Vec<usize> = (0..geo.faces.len())
        .filter(|&k| run.contains(&geo.faces[k].edge))
        .collect();
    let owners: std::collections::BTreeSet<usize> =
        faces.iter().map(|&k| geo.faces[k].edge).collect();
    if owners.len() != 1 {
        return false;
    }

    // Strips: neighbouring walls of one material are one strip; the first
    // and the last run on past the run's ends (an overhang at a gable).
    let mut strips: Vec<Strip> = Vec::new();
    for (i, &w) in run.iter().enumerate() {
        let m = counted_material(part.edges[w].material);
        let at = if i == 0 {
            f64::NEG_INFINITY
        } else {
            along(start(w))
        };
        match strips.last_mut() {
            Some(s) if s.material == m => {
                if owners.contains(&w) {
                    s.wall = w;
                }
            }
            _ => {
                if let Some(s) = strips.last_mut() {
                    s.hi = at;
                }
                strips.push(Strip {
                    lo: at,
                    hi: f64::INFINITY,
                    wall: w,
                    material: m,
                });
            }
        }
    }
    let cuts_at: Vec<f64> = strips.iter().skip(1).map(|s| s.lo).collect();
    if strips.windows(2).any(|s| s[1].lo <= s[0].lo + ON_CUT) {
        return false;
    }

    // Each face's plan pieces, strip by strip.
    let reach = 10.0
        * (1.0
            + geo
                .faces
                .iter()
                .flat_map(|f| &f.polygon)
                .map(|p| p[0].abs().max(p[1].abs()))
                .fold(o.x.abs().max(o.y.abs()), f64::max));
    let v = Point2::new(-u.y, u.x);
    let band = |lo: f64, hi: f64| {
        let (lo, hi) = (lo.max(-reach), hi.min(reach));
        let at = |t: f64, s: f64| Point2::new(o.x + u.x * t + v.x * s, o.y + u.y * t + v.y * s);
        vec![at(lo, -reach), at(hi, -reach), at(hi, reach), at(lo, reach)]
    };
    let clockwise = signed_area(&part.outline()) < 0.0;
    let mut cuts = Vec::new();
    for &k in &faces {
        let face = &geo.faces[k];
        let shape = MultiPolygon::new(vec![to_geo(&plan(face))]);
        let mut pieces = Vec::new();
        for (si, s) in strips.iter().enumerate() {
            let part = shape.intersection(&MultiPolygon::new(vec![to_geo(&band(s.lo, s.hi))]));
            let first = pieces.len();
            for poly in part.0.iter().filter(|p| p.unsigned_area() > MIN_PIECE) {
                if !poly.interiors().is_empty() {
                    return false;
                }
                pieces.push((si, from_geo(poly)));
            }
            // Several pieces over one wall stand along it, counter-clockwise
            // round the building (GEO-011).
            let at = |(_, poly): &(usize, Vec<Point2>)| {
                let middle = poly.iter().map(|&p| along(p)).sum::<f64>() / poly.len() as f64;
                if clockwise { -middle } else { middle }
            };
            pieces[first..].sort_by(|a, b| at(a).total_cmp(&at(b)));
        }
        if pieces.is_empty() {
            return false;
        }
        cuts.push(Cut { face: k, pieces });
    }

    // The windows booked on the plane.
    let windows = windows_on(project, &geos[pi], &faces);
    let objects: Vec<Vec<Point2>> = project
        .chimneys
        .iter()
        .chain(&project.roof_openings)
        .map(|c| c.corners.clone())
        .chain(geos[pi].footprints.iter().cloned())
        .filter(|c| c.len() >= 3)
        .collect();

    let geo = &mut geos[pi];
    // The pieces of each face, and where the windows go: the piece each is
    // booked on and those that are short of it, as (face, piece).
    let mut split_up: Vec<(usize, Vec<RoofFace>)> = Vec::new();
    let mut booked: Vec<(usize, (usize, usize))> = Vec::new();
    let mut short: Vec<(usize, (usize, usize), f64)> = Vec::new();
    for cut in &cuts {
        let face = geo.faces[cut.face].clone();
        let plane = Plane::of(&face);
        let sec = plane.sec();
        let mut built: Vec<RoofFace> = cut
            .pieces
            .iter()
            .map(|(si, poly)| RoofFace {
                edge: strips[*si].wall,
                pitch_deg: face.pitch_deg,
                polygon: poly.iter().map(|&p| [p.x, p.y, plane.z(p)]).collect(),
                area: crate::geom::signed_area(poly).abs() * sec,
                deducted: 0.0,
                material: strips[*si].material,
            })
            .collect();
        let gross: f64 = built.iter().map(|f| f.area).sum();
        if (gross - (face.area + face.deducted)).abs() > 1e-6 * (1.0 + gross) {
            return false;
        }

        // What each window takes off the face, and its outline over each
        // piece in plan.
        let mut taking: Vec<(f64, Vec<f64>)> = Vec::new();
        for on in &windows {
            let wc = &geo.window_cuts[on.cut];
            // Above or below a pitch break it takes nothing.
            if wc.face != cut.face && !one_plane(&plane, &on.plane, on.corner) {
                continue;
            }
            let over: Vec<f64> = built
                .iter()
                .map(|b| shared(&plan(b), &on.outline))
                .collect();
            if wc.face == cut.face {
                booked.push((on.cut, (cut.face, piece_at(&built, &over, on.corner))));
            }
            let lacks: f64 = (wc.short.iter())
                .filter(|(k, _)| *k == cut.face)
                .map(|(_, a)| a)
                .sum();
            let all: f64 = over.iter().sum();
            for (piece, o) in over.iter().enumerate() {
                if lacks > 0.0 && *o > 0.0 {
                    short.push((on.cut, (cut.face, piece), lacks * o / all));
                }
            }
            // `taken` is what the face it is booked on lost; another face of
            // the plane lost what lies on it.
            let taken = if wc.face == cut.face {
                wc.taken
            } else {
                (all * sec - lacks).max(0.0)
            };
            taking.push((taken, over));
        }
        let windows_d: f64 = taking.iter().map(|(a, _)| a).sum();

        // Chimneys, holes and dormers: by their plan share over each piece.
        let rest = face.deducted - windows_d;
        if rest > 1e-6 {
            let share: Vec<f64> = built
                .iter()
                .map(|b| {
                    let piece = MultiPolygon::new(vec![to_geo(&plan(b))]);
                    objects
                        .iter()
                        .map(|c| {
                            piece
                                .intersection(&MultiPolygon::new(vec![to_geo(c)]))
                                .unsigned_area()
                        })
                        .sum::<f64>()
                        * sec
                })
                .collect();
            let total: f64 = share.iter().sum();
            if total <= 0.0 || (total - rest).abs() > 1e-3 + 0.01 * rest {
                return false;
            }
            for (b, s) in built.iter_mut().zip(&share) {
                b.deducted += s / total * rest;
            }
        }
        for (taken, over) in taking {
            let room: Vec<f64> = built.iter().map(|b| b.area - b.deducted).collect();
            for (b, a) in built.iter_mut().zip(share_out(taken, over, room)) {
                b.deducted += a;
            }
        }
        for b in built.iter_mut() {
            b.area -= b.deducted;
        }
        // The last piece takes what rounding left, so the face's figures
        // add up to the core's exactly.
        let Some((last, others)) = built.split_last_mut() else {
            return false;
        };
        last.area = face.area - others.iter().map(|f| f.area).sum::<f64>();
        last.deducted = face.deducted - others.iter().map(|f| f.deducted).sum::<f64>();
        if built
            .iter()
            .any(|f| !(f.area > -1e-9 && f.area.is_finite() && f.deducted.is_finite()))
        {
            return false;
        }

        split_up.push((cut.face, built));
    }

    // The pieces stand in the place of their face, then all faces wall by
    // wall (GEO-011); what names a face by its index follows.
    let mut faces_now: Vec<RoofFace> = Vec::with_capacity(geo.faces.len() + split_up.len());
    let mut place = vec![0; geo.faces.len()];
    for (k, face) in std::mem::take(&mut geo.faces).into_iter().enumerate() {
        place[k] = faces_now.len();
        match split_up.iter_mut().find(|(of, _)| *of == k) {
            Some((_, pieces)) => faces_now.append(pieces),
            None => faces_now.push(face),
        }
    }
    geo.faces = faces_now;
    for wc in &mut geo.window_cuts {
        wc.face = place[wc.face];
        wc.short.retain(|(k, _)| !faces.contains(k));
        for (k, _) in &mut wc.short {
            *k = place[*k];
        }
    }
    for (ci, (k, piece)) in booked {
        geo.window_cuts[ci].face = place[k] + piece;
    }
    for (ci, (k, piece), a) in short {
        geo.window_cuts[ci].short.push((place[k] + piece, a));
    }
    geo.wall_by_wall(clockwise);

    // Lines on the plane crossing a cut, split there.
    let split_faces: Vec<RoofFace> = geo
        .faces
        .iter()
        .filter(|f| run.contains(&f.edge))
        .cloned()
        .collect();
    let mut lines = Vec::with_capacity(geo.lines.len());
    for line in geo.lines.drain(..) {
        lines.extend(split_line(line, &cuts_at, o, u, &split_faces));
    }
    geo.lines = lines;
    true
}

/// A window booked on a face of the plane: which of the roof's window cuts it
/// is, the plane of that face, its corner and its outline in plan.
struct OnPlane {
    cut: usize,
    plane: Plane,
    corner: Point2,
    outline: Vec<Point2>,
}

/// Whether two planes are one, at `p` and in their slopes.
fn one_plane(a: &Plane, b: &Plane, p: Point2) -> bool {
    (a.z(p) - b.z(p)).abs() < 1e-6 && (a.a - b.a).hypot(a.b - b.b) < 1e-6
}

/// The windows whose cuts are booked on one of `faces` of `geo`. A cut does
/// not say which window it is, and one nothing is deducted for has none: a
/// cut's window is the first of its size that lies on its face, with its
/// corner before any other. A cut without one (next to nothing of it lies on
/// the face) is left out.
fn windows_on(project: &Project, geo: &RoofGeometry, faces: &[usize]) -> Vec<OnPlane> {
    let mut used = vec![false; project.windows.len()];
    let mut out = Vec::new();
    for (cut, wc) in geo.window_cuts.iter().enumerate() {
        if !faces.contains(&wc.face) {
            continue;
        }
        let face = &geo.faces[wc.face];
        let on = plan(face);
        let corner = |w: &RoofWindow| Point2::new(w.x, w.y);
        let find = |by_corner: bool| {
            crate::work::tick(project.windows.len());
            project.windows.iter().enumerate().find(|(i, w)| {
                !used[*i]
                    && w.width == wc.width
                    && w.height == wc.height
                    && (!by_corner || on_or_inside(&on, corner(w), ON_CORNER))
                    && shared(&on, &window_laid_on(Some(face), w)) > 0.0
            })
        };
        let Some((i, w)) = find(true).or_else(|| find(false)) else {
            continue;
        };
        used[i] = true;
        out.push(OnPlane {
            cut,
            plane: Plane::of(face),
            corner: corner(w),
            outline: window_laid_on(Some(face), w),
        });
    }
    out
}

/// The plan area two outlines share, m²; none below [`MIN_PIECE`].
fn shared(a: &[Point2], b: &[Point2]) -> f64 {
    let one = |p: &[Point2]| MultiPolygon::new(vec![to_geo(p)]);
    let area = one(a).intersection(&one(b)).unsigned_area();
    if area > MIN_PIECE { area } else { 0.0 }
}

/// The piece a window is booked on: the one its `corner` lies on and, where
/// it lies on the edge of several or of none, the one of those that holds
/// most of the window (`MODEL-019`), `over` being what lies on each.
fn piece_at(pieces: &[RoofFace], over: &[f64], corner: Point2) -> usize {
    let holds = |i: &usize| on_or_inside(&plan(&pieces[*i]), corner, ON_CORNER);
    // The first of equal ones.
    let more = |a: &usize, b: &usize| over[*a].total_cmp(&over[*b]);
    let all = || (0..pieces.len()).rev();
    (all().filter(holds).max_by(more))
        .or_else(|| all().max_by(more))
        .unwrap_or(0)
}

/// `taken` m² shared among pieces by their `weight`, none getting more than
/// its `room`: what one cannot give the others do, those with a weight
/// first.
fn share_out(taken: f64, weight: Vec<f64>, room: Vec<f64>) -> Vec<f64> {
    let mut out = vec![0.0; room.len()];
    let mut left = taken;
    for mut weight in [weight, room.clone()] {
        // Every round but the last fills a piece.
        for _ in 0..room.len() {
            let all: f64 = weight.iter().sum();
            if left <= 0.0 || all <= 0.0 {
                break;
            }
            let now = left;
            for i in 0..room.len() {
                let (want, can) = (now * (weight[i] / all), (room[i] - out[i]).max(0.0));
                if want >= can {
                    weight[i] = 0.0;
                }
                let a = want.min(can);
                out[i] += a;
                left -= a;
            }
        }
    }
    out
}

/// `line` cut where it crosses one of the cut lines (square to the wall
/// line through `o` along `u`, at the distances `cuts_at`) on one of the
/// split `faces`.
fn split_line(
    line: RoofLine,
    cuts_at: &[f64],
    o: Point2,
    u: Point2,
    faces: &[RoofFace],
) -> Vec<RoofLine> {
    let along = |p: [f64; 3]| (p[0] - o.x) * u.x + (p[1] - o.y) * u.y;
    let (ta, tb) = (along(line.a), along(line.b));
    let mut at: Vec<f64> = cuts_at
        .iter()
        .filter(|&&t| t > ta.min(tb) + ON_CUT && t < ta.max(tb) - ON_CUT)
        .map(|&t| (t - ta) / (tb - ta))
        .filter(|&s| {
            let p = crate::planar::lerp3(line.a, line.b, s);
            faces.iter().any(|f| crate::quantities::bounds(f, p))
        })
        .collect();
    if at.is_empty() {
        return vec![line];
    }
    at.sort_by(f64::total_cmp);
    let mut out = Vec::with_capacity(at.len() + 1);
    let mut from = line.a;
    for s in at {
        let to = crate::planar::lerp3(line.a, line.b, s);
        out.push(RoofLine {
            a: from,
            b: to,
            ..line.clone()
        });
        from = to;
    }
    out.push(RoofLine { a: from, ..line });
    out
}
