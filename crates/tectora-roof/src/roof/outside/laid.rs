//! The definition's roof outside the walls laid round the walls' roof of
//! another one (`MODEL-017`, `MODEL-024`): what a finished roof should have in
//! its overhangs by the planes it has itself just inside its wall lines.

use super::*;

/// The faces the definition gives round `roof`, whose own faces inside the
/// walls stand for the walls' roof: lead wall, plane and plan of each convex
/// piece. No check of the whole is made: the inside is taken as it is given.
/// What the definition leaves undecided there is built all the same. Of a plane
/// that `roof` has on no wall line of its run nothing hangs there: it counts
/// only where `there`, the pieces of `roof`, has it too.
pub(super) fn laid_round(
    groups: &[Group],
    roof: &Roof,
    there: &[Faced],
) -> Result<Vec<Faced>, RoofError> {
    let w = inside_walls(groups, roof)?;
    let (pieces, carried) = built_round(groups, &w, Strips::GoneOn, Doubt::Build)?;
    let runs = runs_of(groups);
    let on_line: Vec<usize> = (self::carried(groups, &w).iter().zip(&runs))
        .filter(|(stretches, _)| stretches.iter().any(|&(a, b)| b - a > DRAWN_EPS))
        .map(|(_, &run)| run)
        .collect();
    let yields = yielding(groups, &w, &carried)?;
    let mut out = Vec::new();
    for p in under_bands(&w, &yields)? {
        out.extend(p.convex()?.into_iter().map(|x| (p.wall, p.plane, x)));
    }
    let label = |g: usize| (w.lead.get(groups[g].lead).copied()).unwrap_or(groups[g].lead);
    for (g, _, _, plane, x) in pieces {
        if on_line.contains(&runs[g]) {
            out.push((label(g), plane, x));
            continue;
        }
        crate::work::tick(there.len());
        out.extend(
            there
                .iter()
                .filter(|(_, p, _)| one_as_drawn(p, &plane))
                .map(|(_, _, y)| (label(g), plane, common(&x, y)))
                .filter(|(_, _, y)| area(y) > POINT_EPS_SQ),
        );
    }
    let bands = carried
        .into_iter()
        .map(|((g, _, _, plane, x), _)| (label(g), plane, x));
    out.extend(bands);
    Ok(out)
}

/// The plan inside the walls, as convex pieces.
pub(super) fn within_walls(groups: &[Group]) -> Result<Vec<Poly>, RoofError> {
    let pts: Vec<V2> = groups.iter().map(|g| g.a).collect();
    triangles(&super::super::clean(&pts), |_| Tag::Inner)
}

/// The faces of `roof` inside the walls, the lowest where some lie over each
/// other: an overhang carried in over a lower roof is not the walls' roof.
fn inside_walls(groups: &[Group], roof: &Roof) -> Result<Roof, RoofError> {
    let walls = within_walls(groups)?;
    // Per face its pieces inside the walls.
    let mut faces: Vec<(Part, Vec<Poly>)> = Vec::new();
    for f in &roof.faces {
        let Some(p) = Part::of(f, 0)? else { continue };
        let convex = p.convex()?;
        crate::work::tick(convex.len() * walls.len());
        let mut within: Vec<Poly> = (convex.iter())
            .flat_map(|x| walls.iter().map(|t| common(x, t)))
            .collect();
        within.retain(|x| area(x) > POINT_EPS_SQ);
        faces.push((p, within));
    }
    let mut out = Vec::new();
    for (i, (p, own)) in faces.iter().enumerate() {
        let mut own = own.clone();
        for (j, (q, over)) in faces.iter().enumerate() {
            if i == j || one_as_drawn(&p.plane, &q.plane) {
                continue;
            }
            for x in over {
                own = less_where_above(own, x, &p.plane, &q.plane);
            }
        }
        let parts: Vec<Part> = own.iter().map(|x| p.cut(x)).collect();
        let mut joined = Vec::new();
        faces_of_plane(&parts, &(0..parts.len()).collect::<Vec<_>>(), &mut joined);
        // Slivers may join to an outline that does not come apart again, and
        // one that does not come apart by itself is no face.
        match joined.iter().all(comes_apart) {
            true => out.append(&mut joined),
            false => out.extend(parts.iter().map(Part::face).filter(comes_apart)),
        }
    }
    Ok(Roof {
        faces: out,
        lead: roof.lead.clone(),
        ..Roof::default()
    })
}

/// Whether the face can be cut into convex pieces.
fn comes_apart(f: &Face) -> bool {
    matches!(Part::of(f, 0), Ok(Some(p)) if p.convex().is_ok())
}
