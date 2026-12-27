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
/// edit of the walls or as placed; also one nothing is deducted for, its foot
/// on the ridge itself. The face loses what lies on it (`MODEL-019`), the
/// price-sheet list books the whole window (`GEO-005`). Not those `told` has
/// already: a window larger than its face, off the roof or partly so.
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
            WarningKind::WindowOffRoof => w.item == Some(i),
            WarningKind::ObjectPartlyOffRoof => w.objects.contains(&window),
            _ => false,
        })
    };
    // The face each window sits on, and how much of it lies there, m².
    let held: Vec<Option<((usize, usize), f64)>> = (project.windows.iter())
        .map(|w| {
            let (g, k) = crate::planar::window_face(geos, w)?;
            let face = &geos[g].faces[k];
            let own = clip::one(to_geo(&crate::planar::window_outline(geos, w)));
            let on = clip::intersection(&own, &clip::one(to_geo(&plan(face)))).unsigned_area();
            let cos = face.pitch_deg.to_radians().cos();
            Some(((g, k), if cos > 1e-6 { on / cos } else { 0.0 }))
        })
        .collect();
    let mut out = Vec::new();
    let mut say = |part: usize, i: usize, past: f64| {
        if past > PAST_TOL && !known(part, i) {
            let w = RoofWarning {
                item: Some(i),
                ..RoofWarning::new(WarningKind::WindowPastFace, past)
            };
            out.push((part, w));
        }
    };
    let mut used = vec![false; project.windows.len()];
    for (part, geo) in geos.iter().enumerate() {
        // What of each window the roof lost in all its faces, in the order of
        // the cuts.
        let lost = (geo.openings.iter())
            .filter(|o| o.kind == crate::result::OpeningKind::Window)
            .map(|o| o.area);
        for (cut, lost) in geo.window_cuts.iter().zip(lost) {
            let short: f64 = cut.short.iter().map(|(_, a)| a).sum();
            // A cut does not say which window it is: of those of its size on
            // its face that no other cut is, the one that lies there by as
            // much, the first of equal ones, as both keep the order of the
            // job.
            crate::work::tick(project.windows.len());
            let fits = |i: usize| {
                let w = &project.windows[i];
                let of_size = !used[i] && w.width == cut.width && w.height == cut.height;
                of_size.then(|| match held[i] {
                    Some((at, on)) => (at != (part, cut.face), (on - lost - short).abs()),
                    None => (true, f64::INFINITY),
                })
            };
            let best = (0..project.windows.len())
                .filter_map(|i| Some((i, fits(i)?)))
                .min_by(|(_, a), (_, b)| {
                    // Closer by less than a rounding is no closer.
                    let near = |v: f64| (v / PAST_TOL).round();
                    a.0.cmp(&b.0).then(near(a.1).total_cmp(&near(b.1)))
                });
            let Some((i, _)) = best else {
                continue;
            };
            used[i] = true;
            say(part, i, cut.width * cut.height - lost - short);
        }
    }
    for (i, w) in project.windows.iter().enumerate() {
        // One on a building without a roof is not judged: that has its error.
        if let (false, Some(((part, _), _))) = (used[i], held[i])
            && geos[part].error.is_none()
        {
            say(part, i, w.width * w.height);
        }
    }
    out
}
