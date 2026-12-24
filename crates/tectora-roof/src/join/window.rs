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

fn plan(p: &Piece) -> Vec<V2> {
    p.polygon.iter().map(|q| V2::new(q[0], q[1])).collect()
}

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

    /// What of a roof window ([`Joined::window`]) laid on the face `on` (part
    /// and face) lies on it, wherever its corner is: also in a chimney or an
    /// opening that is cut out of the face there. `None` where the roof has
    /// nothing of that face or it is level.
    pub fn window_on_face(
        &self,
        on: (usize, usize),
        (x, y): (f64, f64),
        width: f64,
        height: f64,
    ) -> Option<WindowCut> {
        let w = Window::new(x, y, width, height)?;
        let host = self.pieces.iter().find(|p| (p.part, p.face) == on)?;
        self.window_on(host, &w)
    }

    /// What of `w` lies on the face of `host`.
    fn window_on(&self, host: &Piece, w: &Window) -> Option<WindowCut> {
        let plane = Plane::of(&host.polygon)?;
        let up = plane.g.unit()?;
        let along = V2::new(up.y, -up.x);
        let rise = (1.0 + plane.g.dot(plane.g)).sqrt();
        let corner = w.corner;
        let rect: Poly = [
            corner,
            corner + along * w.width,
            corner + along * w.width + up * (w.height / rise),
            corner + up * (w.height / rise),
        ]
        .into_iter()
        .map(|q| (q, Tag::Inner))
        .collect();
        let pieces: Vec<(usize, f64)> = self
            .pieces
            .iter()
            .enumerate()
            .filter(|(_, p)| p.part == host.part && p.face == host.face)
            .map(|(i, p)| {
                let piece: Poly = plan(p).into_iter().map(|q| (q, Tag::Inner)).collect();
                (i, area(&common(&piece, &rect)) * rise)
            })
            .filter(|(_, a)| *a > 0.0)
            .collect();
        Some(WindowCut {
            part: host.part,
            face: host.face,
            area: pieces.iter().map(|(_, a)| a).sum(),
            pieces,
        })
    }
}
