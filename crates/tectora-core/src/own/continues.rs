//! A gable past which the roof goes on (`PROD-013`): the building is a part
//! cut out of a bigger roof, and the verge along that wall is the edge of the
//! drawing, not of the roof. The roof stays as it is calculated; the stretches
//! of its verges along such a wall go from the counted lines to the uncounted.

use tectora_roof::predicates::{DRAWN_EPS, POINT_EPS, SURFACE_EPS};
use tectora_roof::{PIECE_EPS, V2};

use crate::geom::signed_area;
use crate::model::{Project, RoofPart, taken_outline as outline};
use crate::planar::lerp3;
use crate::result::{LineKind, RoofGeometry, RoofLine};

use super::MARKER_EPS;
use super::rooms::parted;

/// Takes the verges along the walls of `job` past which the roof goes on out
/// of the counted lines of `geos`. `job` is the job the core was given: its
/// walls lie where the lines were made.
pub(super) fn uncount(job: &Project, geos: &mut [RoofGeometry]) {
    let continues = |p: &RoofPart| p.edges.iter().any(|e| e.continues_roof());
    if !job.parts.iter().any(continues) {
        return;
    }
    // A building of two rooms got its roof room by room, each with corners of
    // its own where they meet.
    let rooms = parted(job);
    let walls_of: Vec<(usize, &RoofPart)> = match &rooms {
        Some(r) => r.with_their_building().collect(),
        None => job.parts.iter().enumerate().collect(),
    };
    for (k, geo) in geos.iter_mut().enumerate() {
        if geo.error.is_some() {
            continue;
        }
        let edges: Vec<RoofEdge> = (walls_of.iter())
            .filter(|(of, part)| *of == k && continues(part))
            .flat_map(|(_, part)| roof_edges(part))
            .collect();
        if edges.is_empty() {
            continue;
        }
        let mut counted = Vec::with_capacity(geo.lines.len());
        for line in std::mem::take(&mut geo.lines) {
            if line.kind != LineKind::Verge {
                counted.push(line);
                continue;
            }
            crate::work::tick(edges.len());
            for (from, to, left_out) in stretches(&line, &edges) {
                // An end of the line stays the very point it was.
                let at = |t: f64| match t {
                    0.0 => line.a,
                    1.0 => line.b,
                    t => lerp3(line.a, line.b, t),
                };
                let mut piece = line.clone();
                (piece.a, piece.b) = (at(from), at(to));
                if left_out {
                    geo.uncounted_lines.push(piece);
                } else {
                    counted.push(piece);
                }
            }
        }
        geo.lines = counted;
    }
}

/// The edge a roof has along a gable, in plan.
struct RoofEdge {
    from: V2,
    /// The way it runs, a unit.
    along: V2,
    length: f64,
}

impl RoofEdge {
    /// Where `p` lies along the edge, if it lies on its line.
    fn at(&self, p: V2) -> Option<f64> {
        let d = p - self.from;
        (self.along.cross(d).abs() <= PIECE_EPS).then(|| self.along.dot(d))
    }

    /// The stretch of the line `a`-`b` on this edge, as parts of the line.
    fn covers(&self, line: &RoofLine) -> Option<(f64, f64)> {
        let end = |p: [f64; 3]| self.at(V2::new(p[0], p[1]));
        let (a, b) = (end(line.a)?, end(line.b)?);
        // One that stands upright lies along no wall.
        if (b - a).abs() <= POINT_EPS {
            return None;
        }
        let of = |s: f64| ((s - a) / (b - a)).clamp(0.0, 1.0);
        let (s, t) = (of(0.0), of(self.length));
        let (s, t) = (s.min(t), s.max(t));
        (t > s).then_some((s, t))
    }
}

/// The edges the roof can have along the walls of `part` past which it goes on:
/// moved out by the wall's overhang and, where the core may have left that out
/// (`MODEL-024`), over the wall itself.
fn roof_edges(part: &RoofPart) -> Vec<RoofEdge> {
    let ring: Vec<V2> = outline(part).iter().map(|c| V2::new(c.x, c.y)).collect();
    // The building lies to the left of its walls, or to the right of them in one
    // drawn clockwise.
    let turn = if signed_area(&outline(part)) < 0.0 {
        -1.0
    } else {
        1.0
    };
    let n = ring.len();
    let side = |i: usize| (ring[i], ring[(i + 1) % n]);
    let long = |i: usize| {
        let (a, b) = side(i);
        (b - a).len() > MARKER_EPS
    };
    let mut out = Vec::new();
    for (i, e) in part.edges.iter().enumerate() {
        if !e.continues_roof() || !long(i) {
            continue;
        }
        let (a, b) = side(i);
        let Some(along) = (b - a).unit() else {
            continue;
        };
        crate::work::tick(n);
        // A direction change is no wall (`INP-007`): the wall beside it counts.
        let before = (1..n).map(|k| (i + n - k) % n).find(|&k| long(k));
        let after = (1..n).map(|k| (i + k) % n).find(|&k| long(k));
        let (Some(before), Some(after)) = (before, after) else {
            continue;
        };
        let mut offsets = vec![e.overhang];
        if e.overhang > 0.0 {
            offsets.push(0.0);
        }
        for overhang in offsets {
            let edge = Beside {
                along,
                outward: along.left() * -turn,
                overhang,
                length: (b - a).len(),
            };
            let (p, q) = side(before);
            let start = edge.past(-1.0, (q, p), part.edges[before].overhang, turn);
            let end = edge.past(1.0, side(after), part.edges[after].overhang, turn);
            let length = edge.length + start + end;
            if length.is_finite() && length > 0.0 {
                out.push(RoofEdge {
                    from: a + edge.outward * overhang - along * start,
                    along,
                    length,
                });
            }
        }
    }
    out
}

/// A wall's roof edge, to be ended at the walls beside it.
struct Beside {
    along: V2,
    outward: V2,
    overhang: f64,
    length: f64,
}

impl Beside {
    /// How far the roof edge runs past the wall's corner `near`: to the corner of
    /// the eave outline (`MODEL-002`), where it meets the line of the next wall,
    /// from that corner to its `far` end, moved out by `overhang`. `way` is 1 at the
    /// wall's end and -1 at its start. None where the walls lie in one line as
    /// drawn: they share the corner, and their edges end square to it.
    fn past(&self, way: f64, (near, far): (V2, V2), overhang: f64, turn: f64) -> f64 {
        let on = self.along * way;
        let Some(next) = (far - near).unit() else {
            return 0.0;
        };
        // How far the end of the shorter wall lies off the longer one's line.
        let off = on.cross(next).abs() * self.length.min((far - near).len());
        if on.dot(next) > 0.0 && off <= DRAWN_EPS {
            return 0.0;
        }
        let out = next.left() * (-turn * way);
        let to = on.dot(out);
        let meets = (overhang - out.dot(self.outward * self.overhang)) / to;
        if meets.is_finite() { meets } else { 0.0 }
    }
}

/// The verge `line` in stretches from its start to its end, as parts of it, each
/// with whether it lies on one of `edges`. A stretch no longer than a line that
/// is drawn goes with the longer one beside it.
fn stretches(line: &RoofLine, edges: &[RoofEdge]) -> Vec<(f64, f64, bool)> {
    let mut on: Vec<(f64, f64)> = edges.iter().filter_map(|e| e.covers(line)).collect();
    on.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64, bool)> = Vec::new();
    let mut to = 0.0;
    for (s, t) in on {
        if s > to {
            out.push((to, s, false));
        }
        if t > to {
            out.push((s.max(to), t, true));
            to = t;
        }
    }
    if to < 1.0 {
        out.push((to, 1.0, false));
    }
    let joined = |out: &mut Vec<(f64, f64, bool)>| {
        out.dedup_by(|next, last| {
            let same = next.2 == last.2;
            if same {
                last.1 = next.1;
            }
            same
        });
    };
    joined(&mut out);
    let shortest = (DRAWN_EPS + SURFACE_EPS) / line.length();
    let size = |s: &(f64, f64, bool)| s.1 - s.0;
    while out.len() > 1 {
        let Some(k) = (0..out.len()).min_by(|&i, &j| size(&out[i]).total_cmp(&size(&out[j])))
        else {
            break;
        };
        if size(&out[k]) > shortest {
            break;
        }
        crate::work::tick(out.len());
        // The stretches beside it are of the other kind, and one with it now.
        out[k].2 = !out[k].2;
        joined(&mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verge(length: f64) -> RoofLine {
        RoofLine::new(LineKind::Verge, [0.0; 3], [length, 0.0, 0.0])
    }

    fn edge(from: f64, to: f64) -> RoofEdge {
        RoofEdge {
            from: V2::new(from, 0.0),
            along: V2::new(1.0, 0.0),
            length: to - from,
        }
    }

    /// Two continuing walls in one line leave out one stretch, also where a hair
    /// lies between them, and a sliver goes with what is beside it.
    #[test]
    fn walls_side_by_side_leave_out_one_stretch() {
        let parts = |edges: &[RoofEdge]| -> Vec<(i64, i64, bool)> {
            let mm = |t: f64| (t * 1e4).round() as i64;
            (stretches(&verge(10.0), edges).into_iter())
                .map(|(s, t, on)| (mm(s), mm(t), on))
                .collect()
        };
        let one = [(0, 6000, true), (6000, 10000, false)];
        assert_eq!(parts(&[edge(-1.0, 3.0), edge(3.0, 6.0)]), one);
        assert_eq!(parts(&[edge(3.001, 6.0), edge(-1.0, 3.0)]), one);
        assert_eq!(parts(&[edge(-1.0, 6.0), edge(2.0, 3.0)]), one);
        assert_eq!(parts(&[edge(0.004, 9.997)]), [(0, 10000, true)]);
        assert_eq!(parts(&[edge(9.996, 12.0)]), [(0, 10000, false)]);
        assert_eq!(parts(&[edge(11.0, 12.0)]), [(0, 10000, false)]);
        assert_eq!(parts(&[]), [(0, 10000, false)]);
    }

    /// The other way round a line is cut at the same places.
    #[test]
    fn a_line_that_runs_against_the_wall_is_cut_alike() {
        let mut l = verge(10.0);
        std::mem::swap(&mut l.a, &mut l.b);
        let got = stretches(&l, &[edge(-1.0, 4.0)]);
        assert_eq!(got.len(), 2, "{got:?}");
        assert!((got[0].1 - 0.6).abs() < 1e-12 && !got[0].2 && got[1].2);
    }

    fn job(walls: &[(f64, f64, f64, f64)]) -> Project {
        let mut p = Project::new("job");
        let wall = |&(x, y, pitch, overhang): &(f64, f64, f64, f64)| {
            crate::edit::plain_edge(crate::geom::Point2::new(x, y), pitch, 3.0, overhang)
        };
        p.parts
            .push(RoofPart::new("B", walls.iter().map(wall).collect()));
        p
    }

    /// The lengths of the uncounted lines of `p` with the walls `on` told to
    /// continue, after a check that no length is lost.
    fn left_out(p: &Project, on: &[usize]) -> f64 {
        let sum = |ls: &[RoofLine]| ls.iter().map(RoofLine::length).sum::<f64>();
        let plain = crate::calc::generate_project(p);
        let mut p = p.clone();
        on.iter()
            .for_each(|&i| p.parts[0].edges[i].roof_continues = true);
        let geos = crate::calc::generate_project(&p);
        assert!(geos[0].error.is_none(), "{:?}", geos[0].error);
        let (l, u) = (sum(&geos[0].lines), sum(&geos[0].uncounted_lines));
        assert!((l + u - sum(&plain[0].lines)).abs() < 1e-9);
        assert_eq!(
            geos[0].quantities().ridge_height,
            plain[0].quantities().ridge_height
        );
        u
    }

    /// Two houses of 6 x 4 m in one outline, meeting at the corner (6, 4) alone.
    /// The west gable's verges run 2.5 m in plan each. The first house's east
    /// verge starts at its south eave, y = -0.5, and past the ridge it goes down
    /// to y = 4, where the second house's south plane, which has the same height
    /// there, takes over: 4.5 m in plan. Its room ends the edge at its own north
    /// eave; the wall that follows in the outline would end it at y = 3.5.
    #[test]
    fn a_room_ends_its_roof_edge_at_its_own_corner() {
        let g = 90.0;
        let p = job(&[
            (0.0, 0.0, 40.0, 0.5),
            (6.0, 0.0, g, 0.5),
            (6.0, 4.0, 40.0, 0.5),
            (12.0, 4.0, g, 0.5),
            (12.0, 8.0, 40.0, 0.5),
            (6.0, 8.0, g, 0.5),
            (6.0, 4.0, 40.0, 0.5),
            (0.0, 4.0, g, 0.5),
        ]);
        let v = 5.0 / 40f64.to_radians().cos();
        let far = left_out(&p, &[7]);
        assert!((far - v).abs() < 1e-6, "{far} {v}");
        let near = left_out(&p, &[1]);
        assert!((near - 0.9 * v).abs() < 1e-6, "{near} {v}");
    }

    /// A lean-to is as high as before with every gable continuing, and its top
    /// edge, 4 m along the north wall, is left out with the two sides of
    /// `3 / cos 10`; walls in one line with other overhangs share the corner
    /// between them.
    #[test]
    fn a_lean_to_and_a_stepped_overhang_keep_their_roof() {
        let shed = job(&[
            (0.0, 0.0, 10.0, 0.0),
            (4.0, 0.0, 90.0, 0.0),
            (4.0, 3.0, 90.0, 0.0),
            (0.0, 3.0, 90.0, 0.0),
        ]);
        let u = left_out(&shed, &[1, 2, 3]);
        let edges = 6.0 / 10f64.to_radians().cos() + 4.0;
        assert!((u - edges).abs() < 1e-6, "{u} {edges}");
        // The south half of the gable has 0.5 m of overhang, the north half none.
        let p = job(&[
            (0.0, 0.0, 40.0, 0.5),
            (10.0, 0.0, 90.0, 0.5),
            (10.0001, 4.0, 90.0, 0.0),
            (10.0, 8.0, 40.0, 0.5),
            (0.0, 8.0, 90.0, 0.5),
        ]);
        let half = 4.5 / 40f64.to_radians().cos();
        for wall in [1, 2] {
            let u = left_out(&p, &[wall]);
            assert!((u - half).abs() < 1e-3, "wall {wall}: {u} {half}");
        }
    }
}
