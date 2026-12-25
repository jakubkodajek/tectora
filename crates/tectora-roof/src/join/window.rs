//! The window cut: the face of the joined roof a roof window lies in.

use crate::geom::poly::{Plane, Poly, Tag, Where, area, common, locate};
use crate::predicates::V2;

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

    /// The plan area of `share` square metres of the window.
    pub fn in_plan(&self, share: f64) -> f64 {
        share / self.rise
    }
}

fn plan(p: &Piece) -> Vec<V2> {
    p.polygon.iter().map(|q| V2::new(q[0], q[1])).collect()
}

/// The plan of `p` as an outline of cuts that are no line.
fn untagged(p: &Piece) -> Poly {
    plan(p).into_iter().map(|q| (q, Tag::Inner)).collect()
}

/// What of a window is no more than this, m², is the rounding of a
/// difference and lies on no face.
const WINDOW_EPS: f64 = 1e-9;

impl Joined {
    /// A roof window `width` along the eave and `height` up the slope,
    /// both in the roof plane, from its lower corner `(x, y)` at the start
    /// of the eave: the face it lies on and how much of it lies on that
    /// face. Where the corner lies on a line of the roof, the face is the
    /// one that holds most of the window. `None` where the window has no
    /// size or nothing of it lies on a sloped face.
    pub fn window(&self, x: f64, y: f64, width: f64, height: f64) -> Option<WindowCut> {
        let w = Window::new(x, y, width, height)?;
        // Every face the corner lies in or on, once; the one that holds
        // most of the window.
        let mut best: Option<WindowCut> = None;
        let mut tried: Vec<(usize, usize)> = Vec::new();
        for p in &self.pieces {
            if tried.contains(&(p.part, p.face)) || locate(&plan(p), w.corner) == Where::Outside {
                continue;
            }
            tried.push((p.part, p.face));
            let Some(cut) = self.window_on(p, &w) else {
                continue;
            };
            if cut.area > best.as_ref().map_or(0.0, |b| b.area) {
                best = Some(cut);
            }
        }
        best
    }

    /// The place of a roof window ([`Joined::window`]) in plan: laid on the
    /// face [`Joined::window`] finds for it.
    pub fn window_plan(&self, x: f64, y: f64, width: f64, height: f64) -> Option<WindowPlan> {
        let cut = self.window(x, y, width, height)?;
        let host = (self.pieces.iter()).find(|p| (p.part, p.face) == (cut.part, cut.face))?;
        WindowPlan::on(host, &Window::new(x, y, width, height)?)
    }

    /// The pieces of the roof that lie in the window `w`, whatever their
    /// face, each with its share of the window's `width` x `height`. Those of
    /// the face the window's corner lies in or on come first, of more such
    /// faces the one that holds most of the window. `None` where the corner
    /// lies on no face that holds anything of it. What lies under the roof of
    /// that first face's part, as a building's under a dormer's overhang, is
    /// held by that part alone.
    pub fn under_window(&self, w: &WindowPlan) -> Option<Vec<(usize, f64)>> {
        let face = |i: usize| (self.pieces[i].part, self.pieces[i].face);
        let mut under = w.shares(self.pieces.iter().enumerate());
        let mut best: Option<((usize, usize), f64)> = None;
        for &(i, _) in &under {
            if locate(&plan(&self.pieces[i]), w.corner) == Where::Outside {
                continue;
            }
            let held: f64 = (under.iter().filter(|(k, _)| face(*k) == face(i)))
                .map(|(_, a)| a)
                .sum();
            if held > best.map_or(0.0, |(_, a)| a) {
                best = Some((face(i), held));
            }
        }
        let (first, _) = best?;
        let over: Vec<Poly> = (under.iter())
            .filter(|(i, _)| self.pieces[*i].part == first.0)
            .map(|(i, _)| untagged(&self.pieces[*i]))
            .collect();
        for (i, held) in &mut under {
            if self.pieces[*i].part == first.0 {
                continue;
            }
            let seen = common(&untagged(&self.pieces[*i]), &w.rect);
            let hidden: f64 = over.iter().map(|o| area(&common(&seen, o))).sum();
            *held -= hidden * w.rise;
        }
        under.retain(|(_, a)| *a > WINDOW_EPS);
        under.sort_by_key(|(i, _)| face(*i) != first);
        Some(under)
    }

    /// What of `w` lies on the face of `host`.
    fn window_on(&self, host: &Piece, w: &Window) -> Option<WindowCut> {
        let of_face = (self.pieces.iter().enumerate())
            .filter(|(_, p)| p.part == host.part && p.face == host.face);
        let pieces = WindowPlan::on(host, w)?.shares(of_face);
        Some(WindowCut {
            part: host.part,
            face: host.face,
            area: pieces.iter().map(|(_, a)| a).sum(),
            pieces,
        })
    }
}
