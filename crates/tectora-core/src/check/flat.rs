//! What is odd about a flat roof (`INP-007`): the checks of a pitched one
//! that fit it, and those of its own. The figures stay as they are.

use super::*;

/// Eaves closer in height than this lie level, m.
const LEVEL: f64 = 0.01;

/// The warnings of the flat roofs `geos` (in the order of `project.parts`),
/// as `(building, warning)`: buildings on each other, walls of different
/// materials, what a face loses beyond its area, and the objects, towers and
/// hand-drawn items as on a pitched roof. The dormers have no roof there and
/// are not looked at.
pub(crate) fn flat_roof(
    project: &crate::Project,
    geos: &[RoofGeometry],
) -> Vec<(usize, RoofWarning)> {
    let without = crate::Project {
        dormers: Vec::new(),
        ..project.clone()
    };
    let mut out = on_each_other(&project.parts, geos);
    for (i, (part, geo)) in project.parts.iter().zip(geos).enumerate() {
        if geo.faces.is_empty() {
            continue;
        }
        out.extend(materials(part).into_iter().map(|w| (i, w)));
        out.extend(over_cut(geo).map(|w| (i, w)));
    }
    // The warning that names the window takes the place of the one that does
    // not.
    for (i, w) in windows_over_faces(&without, geos) {
        out.retain(|(k, g)| *k != i || g.kind != w.kind);
        out.push((i, w));
    }
    out.extend(off_roof(&without, geos));
    out.extend(overlapping_objects(&without, geos));
    out.extend(towers_below_roof(&without, geos));
    out.extend(tower_roofs_blocked(&without, geos));
    out
}

/// Two flat roofs that both count one place: level ones lie on each other
/// ([`WarningKind::OverlappingFaces`] on the later building), and a lower
/// one that runs on within the walls of a higher building is hidden there
/// ([`WarningKind::HiddenUnderNeighbour`]). A roof that ends over another
/// one's overhang is real.
fn on_each_other(parts: &[RoofPart], geos: &[RoofGeometry]) -> Vec<(usize, RoofWarning)> {
    struct Flat {
        part: usize,
        z: f64,
        roof: MultiPolygon<f64>,
        walls: MultiPolygon<f64>,
        at: [f64; 4],
    }
    let flats: Vec<Flat> = (parts.iter().zip(geos).enumerate())
        .filter_map(|(part, (p, g))| {
            let f = g.faces.first().filter(|f| f.polygon.len() >= 3)?;
            let (roof, walls) = (plan(f), p.outline());
            Some(Flat {
                part,
                z: f.polygon[0][2],
                at: plan_box(roof.iter().map(|p| (p.x, p.y))),
                roof: clip::one(to_geo(&roof)),
                walls: clip::one(to_geo(&walls)),
            })
        })
        .collect();
    let (mut twice, mut hidden) = (vec![0.0; parts.len()], vec![0.0; parts.len()]);
    for (i, a) in flats.iter().enumerate() {
        crate::work::tick(flats.len() - i);
        for b in flats[i + 1..].iter().filter(|b| !boxes_apart(&a.at, &b.at)) {
            if (a.z - b.z).abs() < LEVEL {
                twice[b.part] += clip::intersection(&a.roof, &b.roof).unsigned_area();
            } else {
                let (low, high) = if a.z < b.z { (a, b) } else { (b, a) };
                hidden[low.part] += clip::intersection(&low.roof, &high.walls).unsigned_area();
            }
        }
    }
    let told = |kind, least: f64, areas: Vec<f64>| {
        (areas.into_iter().enumerate())
            .filter(move |(_, a)| *a > least)
            .map(move |(i, a)| (i, RoofWarning::new(kind, a)))
    };
    told(WarningKind::OverlappingFaces, OVERLAP_TOL, twice)
        .chain(told(WarningKind::HiddenUnderNeighbour, HIDDEN_TOL, hidden))
        .collect()
}

/// `code` of a [`WarningKind::MergedMaterials`] about a flat roof, which has
/// one covering for all its walls.
pub const FLAT_ROOF: &str = "flat_roof";

/// The walls of a flat roof whose material is not its first wall's: the roof
/// takes that one's alone. The first wall of each other material is named.
fn materials(part: &RoofPart) -> Vec<RoofWarning> {
    let Some(first) = part.edges.first().map(|e| e.material) else {
        return Vec::new();
    };
    let mut seen = vec![first];
    let mut out = Vec::new();
    for (i, e) in part.edges.iter().enumerate() {
        if seen.contains(&e.material) {
            continue;
        }
        seen.push(e.material);
        out.push(RoofWarning {
            edges: vec![0, i],
            code: Some(FLAT_ROOF.into()),
            ..RoofWarning::new(WarningKind::MergedMaterials, 0.0)
        });
    }
    out
}
