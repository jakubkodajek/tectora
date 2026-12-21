//! The window cut: the face of the joined roof a roof window lies in.

use crate::geom::poly::{Plane, Poly, Tag, Where, area, common, locate};
use crate::predicates::V2;

use super::{Joined, Piece, WindowCut};

impl Joined {
    /// A roof window `width` along the eave and `height` up the slope,
    /// both in the roof plane, from its lower corner `(x, y)` at the start
    /// of the eave: the face it lies on and how much of it lies on that
    /// face. Where the corner lies on a line of the roof, the face is the
    /// one that holds most of the window. `None` where the window has no
    /// size or nothing of it lies on a sloped face.
    pub fn window(&self, x: f64, y: f64, width: f64, height: f64) -> Option<WindowCut> {
        let sized = |v: f64| v.is_finite() && v > 0.0;
        if !(x.is_finite() && y.is_finite() && sized(width) && sized(height)) {
            return None;
        }
        let corner = V2::new(x, y);
        let frame = |p: &Piece| {
            let plane = Plane::of(&p.polygon)?;
            let up = plane.g.unit()?;
            Some((plane, up, V2::new(up.y, -up.x)))
        };
        let plan =
            |p: &Piece| -> Vec<V2> { p.polygon.iter().map(|q| V2::new(q[0], q[1])).collect() };
        // What of the window lies on the face of `host`.
        let on = |host: &Piece| -> Option<WindowCut> {
            let (plane, up, along) = frame(host)?;
            let rise = (1.0 + plane.g.dot(plane.g)).sqrt();
            let rect: Poly = [
                corner,
                corner + along * width,
                corner + along * width + up * (height / rise),
                corner + up * (height / rise),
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
        };
        // Every face the corner lies in or on, once; the one that holds
        // most of the window.
        let mut best: Option<WindowCut> = None;
        let mut tried: Vec<(usize, usize)> = Vec::new();
        for p in &self.pieces {
            if tried.contains(&(p.part, p.face)) || locate(&plan(p), corner) == Where::Outside {
                continue;
            }
            tried.push((p.part, p.face));
            let Some(cut) = on(p) else { continue };
            if cut.area > best.as_ref().map_or(0.0, |b| b.area) {
                best = Some(cut);
            }
        }
        best
    }
}
