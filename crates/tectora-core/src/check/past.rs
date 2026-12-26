//! What lies past the roof or the face it was put on (`INP-007`): objects
//! partly off the roof and windows that run past their face.

use super::*;
use crate::edit::transform::{ItemKind, ItemRef};

/// Window area past its face that is still rounding, m².
const PAST_TOL: f64 = 0.01;

/// The windows, chimneys and openings of `project` that lie partly off the
/// roofs `geos` ([`WarningKind::ObjectPartlyOffRoof`]), as an edit is judged
/// that would put them there (`edit::onroof`): stored before that rule, or
/// left so by an edit of the walls. Those wholly off the roof are in `off`.
pub(super) fn objects_partly_off(
    project: &crate::Project,
    geos: &[RoofGeometry],
    off: &[(usize, RoofWarning)],
) -> Vec<(usize, RoofWarning)> {
    use crate::edit::onroof::{MIN_WIDTH, SLACK};
    let mut objects: Vec<(ItemKind, usize, Vec<Point2>)> = Vec::new();
    for (i, w) in project.windows.iter().enumerate() {
        objects.push((ItemKind::Window, i, crate::planar::window_outline(geos, w)));
    }
    for (kind, list) in [
        (ItemKind::Chimney, &project.chimneys),
        (ItemKind::RoofOpening, &project.roof_openings),
    ] {
        for (i, c) in list.iter().enumerate() {
            if c.has_area() && !c.crosses() {
                objects.push((kind, i, c.corners.clone()));
            }
        }
    }
    let wholly = |kind: ItemKind, i: usize| {
        let its = match kind {
            ItemKind::Window => WarningKind::WindowOffRoof,
            ItemKind::Chimney => WarningKind::ChimneyOffRoof,
            _ => WarningKind::OpeningOffRoof,
        };
        off.iter().any(|(_, w)| w.kind == its && w.item == Some(i))
    };
    objects.retain(|(kind, i, _)| !wholly(*kind, *i));
    // A roof that failed is not there to judge an object by.
    if objects.is_empty() || geos.iter().any(|g| g.error.is_some()) {
        return Vec::new();
    }
    let faces: Vec<(MultiPolygon<f64>, [f64; 4])> = (geos.iter().flat_map(|g| &g.faces))
        .filter(|f| f.polygon.len() >= 3 && f.pitch_deg < 89.9)
        .map(|f| (clip::one(to_geo(&plan(f))), bbox(&plan(f))))
        .collect();
    if faces.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (kind, index, pts) in objects {
        let at = plan_box(pts.iter().map(|p| (p.x, p.y)));
        let mut rest = clip::one(to_geo(&pts));
        crate::work::tick(faces.len());
        for (face, _) in faces.iter().filter(|(_, b)| !boxes_apart(&at, b)) {
            if rest.0.is_empty() {
                break;
            }
            rest = clip::difference(&rest, face);
        }
        let area = wider_than(&rest, MIN_WIDTH);
        if area <= SLACK {
            continue;
        }
        if let Some(part) = nearest_part(project, geos, pts[0]) {
            let w = RoofWarning {
                objects: vec![ItemRef { kind, index }],
                ..RoofWarning::new(WarningKind::ObjectPartlyOffRoof, area)
            };
            out.push((part, w));
        }
    }
    out
}

/// The area of the pieces of `m` whose mean width is `width` or more: a
/// narrower one is a gap between the faces of a curved roof.
fn wider_than(m: &MultiPolygon<f64>, width: f64) -> f64 {
    let ring = |r: &LineString<f64>| -> f64 {
        (r.lines())
            .map(|l| (l.end.x - l.start.x).hypot(l.end.y - l.start.y))
            .sum()
    };
    let round = |p: &Polygon<f64>| ring(p.exterior()) + p.interiors().iter().map(ring).sum::<f64>();
    (m.0.iter())
        .filter(|p| 2.0 * p.unsigned_area() >= width * round(p))
        .map(|p| p.unsigned_area())
        .sum()
}

/// The windows that run past the face they are deducted from
/// ([`WarningKind::WindowPastFace`]): over a ridge, a hip or a valley, by an
/// edit of the walls or as placed. The face loses what lies on it
/// (`MODEL-019`), the price-sheet list books the whole window (`GEO-005`).
/// Not those `told` has already: a window larger than its face, or partly off
/// the roof.
pub(crate) fn windows_past_faces(
    project: &crate::Project,
    geos: &[RoofGeometry],
    told: &[(usize, RoofWarning)],
) -> Vec<(usize, RoofWarning)> {
    let known = |part: usize, i: usize| {
        let window = ItemRef {
            kind: ItemKind::Window,
            index: i,
        };
        told.iter().any(|(p, w)| match w.kind {
            WarningKind::CutExceedsFace => *p == part && w.item == Some(i),
            WarningKind::ObjectPartlyOffRoof => w.objects.contains(&window),
            _ => false,
        })
    };
    let mut out = Vec::new();
    let mut used = vec![false; project.windows.len()];
    for (part, geo) in geos.iter().enumerate() {
        // What of each window the roof lost in all its faces, in the order of
        // the cuts.
        let lost = (geo.openings.iter())
            .filter(|o| o.kind == crate::result::OpeningKind::Window)
            .map(|o| o.area);
        for (cut, lost) in geo.window_cuts.iter().zip(lost) {
            // A cut does not say which window it is: the first one of its
            // size on its face that no other cut is, as both keep the order
            // of the job.
            let same = |i: usize| {
                let w = &project.windows[i];
                !used[i] && w.width == cut.width && w.height == cut.height
            };
            crate::work::tick(project.windows.len());
            let on_face = |i: &usize| {
                let w = &project.windows[*i];
                crate::planar::window_face(geos, w) == Some((part, cut.face))
            };
            let all = 0..project.windows.len();
            let Some(i) = (all.clone().filter(|i| same(*i)).find(on_face))
                .or_else(|| all.clone().find(|i| same(*i)))
            else {
                continue;
            };
            used[i] = true;
            let short: f64 = cut.short.iter().map(|(_, a)| a).sum();
            let past = cut.width * cut.height - lost - short;
            if past > PAST_TOL && !known(part, i) {
                let w = RoofWarning {
                    item: Some(i),
                    ..RoofWarning::new(WarningKind::WindowPastFace, past)
                };
                out.push((part, w));
            }
        }
    }
    out
}
