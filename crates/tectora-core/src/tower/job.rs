//! The towers of a job: results, quantities, line totals and the drawing
//! detail.

use super::*;

/// The most points all towers of a job are given to draw with, about 25
/// bytes each in a calculation's answer (audit r2 ARCH-003: a job at the
/// tower limits answered 12 MB and froze the editor for seconds).
pub const MAX_JOB_DRAW_POINTS: usize = 20_000;

/// The points tower `t` is drawn with at `d` (rings, ring lines, hips).
pub(super) fn draw_points(t: &Tower, d: Detail) -> usize {
    let outline = match t.shape {
        TowerShape::Circle => 32,
        _ if t.corner_radius > 0.0 => 64,
        _ => t.sides.min(MAX_SIDES) as usize,
    }
    .min(d.ring_points);
    let sharp = if t.corner_radius > 0.0 || t.shape == TowerShape::Circle {
        0
    } else if t.shape == TowerShape::Rectangle {
        4
    } else {
        t.sides.min(MAX_SIDES) as usize
    };
    let per_tier = |x: &TowerTier| if x.curved() { d.substeps + 1 } else { 2 };
    let rings: usize = t.tiers.iter().map(per_tier).sum::<usize>() + t.tiers.len() + 2;
    outline * rings + sharp * t.tiers.iter().map(per_tier).sum::<usize>()
}

/// The finest [`Detail`] at which all towers of `project` stay within
/// [`MAX_JOB_DRAW_POINTS`] (the coarsest when none does).
pub fn job_detail(project: &crate::Project) -> Detail {
    Detail::STEPS
        .iter()
        .copied()
        .find(|&d| {
            project
                .towers
                .iter()
                .map(|t| draw_points(t, d))
                .sum::<usize>()
                <= MAX_JOB_DRAW_POINTS
        })
        .unwrap_or(Detail::STEPS[Detail::STEPS.len() - 1])
}

/// Every tower's roof, in project order (`None` for a tower with
/// problems), drawn at the job's [`job_detail`].
pub fn results(project: &crate::Project) -> Vec<Option<TowerResult>> {
    let d = job_detail(project);
    project
        .towers
        .iter()
        .map(|t| t.calculate_drawn(d))
        .collect()
}

/// The towers' roof quantities, to add to the roofs': area per material,
/// eaves, pitch breaks, Pult lines and hips. Vertical tiers (a lantern's
/// walls) and the shafts are no roof area.
pub fn quantities(project: &crate::Project) -> crate::result::RoofQuantities {
    quantities_of(&results(project))
}

/// [`quantities`] of towers already calculated.
pub fn quantities_of(results: &[Option<TowerResult>]) -> crate::result::RoofQuantities {
    let mut q = crate::result::RoofQuantities::default();
    for r in results.iter().flatten() {
        for t in r.tiers.iter().filter(|t| t.kind == TierKind::Roof) {
            q.roof_area += t.area;
            crate::result::add_material_area(&mut q.area_by_material, t.material, t.area);
        }
        if let Some(c) = &r.cap {
            q.roof_area += c.area;
            crate::result::add_material_area(&mut q.area_by_material, c.material, c.area);
        }
        for l in &r.lines {
            match l.code {
                "T" => q.eave_length += l.length,
                "c" => q.knick_length += l.length,
                "P" => q.pult_length += l.length,
                "G" => {
                    q.hip_length += l.length;
                    q.hip_count += 1;
                }
                _ => {}
            }
        }
    }
    q
}

/// The towers' roof area per pitch (chord pitch of each tier, 0° for a
/// flat top), unrounded. A tier without area has no row (`GEO-009`).
pub fn area_by_pitch(project: &crate::Project) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for r in results(project).iter().flatten() {
        let roof = |t: &&TierResult| t.kind == TierKind::Roof && t.area > 0.0;
        for t in r.tiers.iter().filter(roof) {
            match t.depth_sides {
                Some(d) => {
                    out.push((t.pitch_deg, t.area - d.area));
                    out.push((d.pitch_deg, d.area));
                }
                None => out.push((t.pitch_deg, t.area)),
            }
        }
        if let Some(c) = &r.cap {
            out.push((0.0, c.area));
        }
    }
    out
}

/// The towers' line lengths by DACAD code.
pub fn line_totals(project: &crate::Project) -> Vec<(&'static str, f64)> {
    results(project)
        .iter()
        .flatten()
        .flat_map(|r| r.lines.iter().map(|l| (l.code, l.length)))
        .collect()
}

/// The towers' line lengths per material: a line counts for each of its
/// coverings ([`line_coverings`]).
pub fn lines_by_material(project: &crate::Project) -> Vec<(u8, &'static str, f64)> {
    let mut out = Vec::new();
    for (t, r) in project.towers.iter().zip(results(project)) {
        for l in r.iter().flat_map(|r| &r.lines) {
            out.extend(
                (line_coverings(t, l).into_iter()).map(|material| (material, l.code, l.length)),
            );
        }
    }
    out
}

/// The coverings (material 0 counted as the tiles) the line `l` of the tower
/// `t` counts for, each once (`GEO-014`): that of the tier it belongs to; for
/// a pitch break at the bottom of a tier also that of the tier below
/// ([`tier_below`]); for the edge of the flat top over a roof tier also the
/// top's; over a vertical tier or the shaft the edge is the top's eave alone.
pub fn line_coverings(t: &Tower, l: &TowerLine) -> Vec<u8> {
    let material = |tier: Option<&TowerTier>| {
        crate::result::counted_material(tier.map_or(DEFAULT_TOWER_MATERIAL, |x| x.material))
    };
    // The top has the covering of the last tier.
    let top = material(t.tiers.last());
    if l.at_top && l.code == "T" {
        return vec![top];
    }
    let mut out = vec![material(t.tiers.get(l.tier))];
    if l.at_top {
        out.push(top);
    } else if l.code == "c" && l.at_bottom {
        out.extend(tier_below(t, l.tier).map(|i| material(t.tiers.get(i))));
    }
    out.dedup();
    out
}

/// The tier a line at the bottom of tier `tier` of `t` also bounds: the
/// nearest one below it that has a size (`GEO-014`). A tier that neither
/// rises nor changes the width is no neighbour, whatever its material.
/// `None` when only the shaft is below.
pub fn tier_below(t: &Tower, tier: usize) -> Option<usize> {
    (0..tier.min(t.tiers.len()))
        .rev()
        .find(|&i| t.tier_has_size(i))
}
