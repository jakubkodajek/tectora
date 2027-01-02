//! The window cut: the face of the joined roof a roof window lies in, and
//! what of the roof is seen in it from above.

use crate::geom::boxes::{apart, span};
use crate::geom::poly::{Plane, Poly, Tag, all_without, area, clip, common, distance_within};
use crate::predicates::{MM_ALIGNED, POINT_EPS, SURFACE_EPS, V2};

use super::{Joined, Piece, WindowCut};

/// A roof window: `width` along the eave and `height` up the slope, both in
/// the roof plane, from its lower corner `(x, y)` at the start of the eave.
struct Window {
    corner: V2,
    width: f64,
    height: f64,
}

impl Window {
    /// `None` without a place or a size.
    fn new(x: f64, y: f64, width: f64, height: f64) -> Option<Window> {
        let sized = |v: f64| v.is_finite() && v > 0.0;
        (x.is_finite() && y.is_finite() && sized(width) && sized(height)).then(|| Window {
            corner: V2::new(x, y),
            width,
            height,
        })
    }
}

/// A roof window's place in plan, laid on a face of a roof.
pub struct WindowPlan {
    corner: V2,
    rect: Poly,
    /// Square metres of the window to one of its plan.
    rise: f64,
}

impl WindowPlan {
    /// A window whose corner lies on no face stands on the one it lies this
    /// near to (`MODEL-019`), metres: past the edge by no more it is on the
    /// roof (`INP-006`).
    pub const REACH: f64 = 0.02;
    /// Its corner lies on the line between two faces where it is no more than
    /// this farther from the one than from the other (`MODEL-019`), metres.
    pub const ON_LINE: f64 = MM_ALIGNED;

    /// `w` laid along the eave of the face of `host`; `None` on a level face.
    fn on(host: &Piece, w: &Window) -> Option<WindowPlan> {
        let plane = Plane::of(&host.polygon)?;
        let up = plane.g.unit()?;
        let along = V2::new(up.y, -up.x);
        let rise = (1.0 + plane.g.dot(plane.g)).sqrt();
        let corner = w.corner;
        let rect = [
            corner,
            corner + along * w.width,
            corner + along * w.width + up * (w.height / rise),
            corner + up * (w.height / rise),
        ]
        .into_iter()
        .map(|q| (q, Tag::Inner))
        .collect();
        Some(WindowPlan { corner, rect, rise })
    }

    /// How much of the window lies on each of `pieces` that it lies on.
    fn shares<'a>(&self, pieces: impl Iterator<Item = (usize, &'a Piece)>) -> Vec<(usize, f64)> {
        pieces
            .map(|(i, p)| {
                let share = area(&common(&untagged(p), &self.rect));
                (i, share * self.rise)
            })
            .filter(|(_, a)| *a > 0.0)
            .collect()
    }

    /// Its four corners, from its lower corner at the start of the eave.
    pub fn corners(&self) -> Vec<V2> {
        self.rect.iter().map(|(q, _)| *q).collect()
    }

    /// The plan area of `share` square metres of the window.
    pub fn in_plan(&self, share: f64) -> f64 {
        share / self.rise
    }
}

/// [`WindowPlan::REACH`] with its end, wherever the roof stands.
const REACHED: f64 = WindowPlan::REACH + POINT_EPS;

fn plan(p: &Piece) -> Vec<V2> {
    p.polygon.iter().map(|q| V2::new(q[0], q[1])).collect()
}

/// Of faces with their distances from a corner those it lies as near to as to
/// the nearest: on a line of the roof rounding to millimetres puts it to
/// either side (`MODEL-012`).
fn as_near_as_the_nearest<K>(faces: &mut Vec<(K, f64)>) {
    let least = faces.iter().map(|(_, d)| *d).fold(f64::INFINITY, f64::min);
    faces.retain(|(_, d)| *d <= least + WindowPlan::ON_LINE);
}

/// The plan of `p` as an outline of cuts that are no line.
fn untagged(p: &Piece) -> Poly {
    plan(p).into_iter().map(|q| (q, Tag::Inner)).collect()
}

impl Joined {
    /// A roof window `width` along the eave and `height` up the slope,
    /// both in the roof plane, from its lower corner `(x, y)` at the start
    /// of the eave: the face it lies on and how much of it lies on that
    /// face. Where the corner lies on a line of the roof, the face is the
    /// one that holds most of the window; where it lies on no face, the
    /// nearest within [`WindowPlan::REACH`]. `None` where the window has no
    /// size or nothing of it lies on a sloped face.
    pub fn window(&self, x: f64, y: f64, width: f64, height: f64) -> Option<WindowCut> {
        Some(self.window_plan(x, y, width, height)?.1)
    }

    /// The place of a roof window in plan, laid on the face that
    /// [`Joined::window`] finds for it, with what of it lies on that face.
    pub fn window_plan(
        &self,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) -> Option<(WindowPlan, WindowCut)> {
        let w = Window::new(x, y, width, height)?;
        // Every face the corner lies in or on, or as near to as any, once; the
        // one that holds most of the window.
        let mut near: Vec<(&Piece, f64)> = (self.pieces.iter())
            .filter_map(|p| Some((p, distance_within(&plan(p), w.corner, REACHED)?)))
            .collect();
        as_near_as_the_nearest(&mut near);
        let mut best: Option<(WindowPlan, WindowCut)> = None;
        let mut tried: Vec<(usize, usize)> = Vec::new();
        for (p, _) in near {
            if tried.contains(&(p.part, p.face)) {
                continue;
            }
            tried.push((p.part, p.face));
            let Some((plan, cut)) = self.window_on(p, &w) else {
                continue;
            };
            if cut.area > best.as_ref().map_or(0.0, |(_, b)| b.area) {
                best = Some((plan, cut));
            }
        }
        best
    }

    /// The roof as it is seen from above. Where the roofs of two parts lie
    /// over each other, as a dormer's overhang over the building's roof, every
    /// point is the higher one's, of two at one height the later part's.
    pub fn from_above(&self) -> FromAbove<'_> {
        let planes: Vec<Option<Plane>> = (self.pieces.iter())
            .map(|p| Plane::of(&p.polygon))
            .collect();
        let plans: Vec<Poly> = self.pieces.iter().map(untagged).collect();
        let boxes: Vec<[f64; 4]> = plans.iter().map(span).collect();
        let mut by_x: Vec<usize> = (0..plans.len()).collect();
        by_x.sort_by(|&a, &b| boxes[a][0].total_cmp(&boxes[b][0]));
        let mut seen: Vec<Vec<Poly>> = plans.iter().map(|p| vec![p.clone()]).collect();
        for (n, &i) in by_x.iter().enumerate() {
            for &k in &by_x[n + 1..] {
                crate::work::tick(1);
                if boxes[k][0] > boxes[i][2] {
                    break;
                }
                let (Some(a), Some(b)) = (planes[i], planes[k]) else {
                    continue;
                };
                if self.pieces[i].part == self.pieces[k].part || apart(&boxes[i], &boxes[k], 0.0) {
                    continue;
                }
                let both = common(&plans[i], &plans[k]);
                if both.is_empty() {
                    continue;
                }
                // The later part is above where it is at least as high.
                let ((low, below), (high, above)) = if self.pieces[i].part < self.pieces[k].part {
                    ((i, a), (k, b))
                } else {
                    ((k, b), (i, a))
                };
                let (n, c) = (below.g - above.g, above.c - below.c + SURFACE_EPS);
                all_without(&mut seen[low], &clip(&both, n, c, Tag::Inner));
                all_without(&mut seen[high], &clip(&both, -n, -c, Tag::Inner));
            }
        }
        FromAbove { roof: self, seen }
    }

    /// What of `w` lies on the face of `host`.
    fn window_on(&self, host: &Piece, w: &Window) -> Option<(WindowPlan, WindowCut)> {
        let of_face = (self.pieces.iter().enumerate())
            .filter(|(_, p)| p.part == host.part && p.face == host.face);
        // Laid by the first piece of the face, whichever holds the corner: the
        // planes of two pieces differ in their last digits.
        let place = WindowPlan::on(of_face.clone().next()?.1, w)?;
        let pieces = place.shares(of_face);
        let cut = WindowCut {
            part: host.part,
            face: host.face,
            area: pieces.iter().map(|(_, a)| a).sum(),
            pieces,
        };
        Some((place, cut))
    }
}

/// A roof as it is seen from above ([`Joined::from_above`]).
pub struct FromAbove<'a> {
    roof: &'a Joined,
    /// Of every piece of the roof what is seen of it, as convex outlines.
    seen: Vec<Vec<Poly>>,
}

impl FromAbove<'_> {
    /// The pieces of the roof seen in the window `w`, each with its share of
    /// the window's `width` x `height`: never more than that in all.
    pub fn under_window(&self, w: &WindowPlan) -> Vec<(usize, f64)> {
        let reach = span(&w.rect);
        (self.seen.iter().enumerate())
            .map(|(i, seen)| {
                crate::work::tick(1);
                let near = |p: &&Poly| !apart(&span(p), &reach, 0.0);
                let held: f64 = (seen.iter().filter(near))
                    .map(|p| area(&common(p, &w.rect)))
                    .sum();
                (i, held * w.rise)
            })
            .filter(|(_, a)| *a > 0.0)
            .collect()
    }

    /// The part and face seen at the lower corner of the window `w`, `under`
    /// which lie these pieces, by the rule of [`Joined::window_plan`]: on a line
    /// of the roof the one that holds most of the window.
    pub fn at_corner(&self, w: &WindowPlan, under: &[(usize, f64)]) -> Option<(usize, usize)> {
        let face = |i: usize| (self.roof.pieces[i].part, self.roof.pieces[i].face);
        let mut near: Vec<(usize, f64)> = (under.iter())
            .filter_map(|&(i, _)| {
                let away = |p: &Poly| {
                    let corners: Vec<V2> = p.iter().map(|(q, _)| *q).collect();
                    distance_within(&corners, w.corner, REACHED)
                };
                let least = self.seen[i].iter().filter_map(away).reduce(f64::min)?;
                Some((i, least))
            })
            .collect();
        as_near_as_the_nearest(&mut near);
        let mut best: Option<((usize, usize), f64)> = None;
        for (i, _) in near {
            let held: f64 = (under.iter().filter(|(k, _)| face(*k) == face(i)))
                .map(|(_, a)| a)
                .sum();
            if held > best.map_or(0.0, |(_, a)| a) {
                best = Some((face(i), held));
            }
        }
        best.map(|(f, _)| f)
    }
}
