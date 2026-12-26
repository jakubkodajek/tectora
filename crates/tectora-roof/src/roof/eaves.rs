//! The eave outline of the groups and the sweep over it (MODEL-002,
//! MODEL-003).

use super::*;

/// The eave outline: the walls moved out by their overhangs, all at one
/// rate, so that a recess narrower than the overhangs closes and walls in
/// line with different overhangs are joined by a step (MODEL-002).
/// The walls of `stands` stay on their wall lines (MODEL-017). Returns the
/// outline counter-clockwise; `Some(g)` names the group a side belongs to.
pub(super) fn eave_outline(
    groups: &[Group],
    stands: &[bool],
) -> Result<Vec<(V2, Option<usize>)>, RoofError> {
    let mut loops = eave_loops(groups, stands)?;
    if loops.len() != 1 {
        return Err(RoofError::Courtyard);
    }
    Ok(loops.swap_remove(0))
}

/// The eave outline with the courtyards the overhangs close (MODEL-002):
/// the outline first, counter-clockwise, then the eaves round each
/// courtyard, clockwise.
pub(super) fn eave_loops(groups: &[Group], stands: &[bool]) -> Result<Vec<Outline>, RoofError> {
    let m = groups.len();
    let edges: Vec<EdgeIn> = groups
        .iter()
        .zip(stands)
        .map(|(g, back)| EdgeIn {
            u: -g.u,
            c: -g.u.left().dot(g.a),
            profile: Profile::new(vec![Knot {
                z: 0.0,
                slope: if *back { 0.0 } else { g.overhang },
            }])
            .unwrap_or_default(),
            yields: false,
            ends: false,
            point: g.point,
            stands: false,
            over: 0.0,
            came: 0.0,
            holds: false,
        })
        .collect();
    let start: Vec<Node> = (0..m)
        .rev()
        .map(|g| Node {
            p: groups[g].b,
            e: g,
        })
        .collect();
    let out = sweep(edges, vec![start], 0.0, Some(1.0), InLine::Step)?;
    // A side that has come down to a point between the walls beside its
    // own wall is a point (MODEL-021). One left without a length between
    // other walls is what remains of a recess the overhangs just close:
    // its wall has no eave and no plane (MODEL-002).
    let beside = |g: usize, o: Option<usize>, next: bool| {
        o.is_none_or(|o| o == if next { (g + 1) % m } else { (g + m - 1) % m })
    };
    // The back and the sides of a recess the overhangs close are none of these:
    // where they just close it, all three come down to one point together.
    let mut shut = vec![false; m];
    for g in (0..m).filter(|&g| closed_without_an_eave(groups, g)) {
        let of = [(g + m - 1) % m, g, (g + 1) % m];
        if of.iter().all(|&k| !stands[k]) {
            of.iter().for_each(|&k| shut[k] = true);
        }
    }
    let mut outer: Option<Outline> = None;
    let mut yards: Vec<Outline> = Vec::new();
    for l in &out.front {
        let pts: Vec<V2> = l.iter().map(|n| n.p).collect();
        let area = signed_area(&pts);
        // A loop with no width is where the overhangs closed a recess
        // exactly: a line, not an outline or a courtyard (MODEL-002).
        let around: f64 = (0..pts.len())
            .map(|k| (pts[(k + 1) % pts.len()] - pts[k]).len())
            .sum();
        if area.abs() <= POINT_EPS * around {
            continue;
        }
        let n = l.len();
        let sides: Outline = (0..n)
            .rev()
            .map(|k| {
                let e = l[k].e;
                (l[(k + 1) % n].p, (e < m).then_some(e))
            })
            .collect();
        let sides: Outline = (0..n)
            .filter(|&i| {
                let (before, after) = (sides[(i + n - 1) % n], sides[(i + 1) % n]);
                let remains = same_point(sides[i].0, after.0)
                    && sides[i].1.is_some_and(|g| {
                        !groups[g].point
                            && (shut[g]
                                || !(beside(g, before.1, false) && beside(g, after.1, true)))
                    });
                !remains
            })
            .map(|i| sides[i])
            .collect();
        let sides = steps_on_passed_walls(groups, stands, sides);
        if area > 0.0 {
            yards.push(sides);
        } else if outer.is_some() {
            return Err(RoofError::Internal("the eave outline is two outlines"));
        } else {
            outer = Some(sides);
        }
    }
    let outer = outer.ok_or(RoofError::Internal("the eave outline is empty"))?;
    let mut loops = vec![outer];
    loops.extend(yards);
    Ok(loops)
}

/// Whether the overhang of the lower eave `o` passes the end of the wall
/// `w`, which stands back: `w` is shorter than that overhang (MODEL-017).
pub(super) fn passes(o: &Group, stands: bool, w: &Group) -> bool {
    !w.point
        && w.back
        && !stands
        && o.level < w.level - LEVEL_EPS
        && o.overhang > (w.b - w.a).len() + POINT_EPS
}

/// The outline with the step beside a wall that a lower overhang has
/// passed put on that wall's wall line (MODEL-017): the overhang ends
/// square on the line of the higher wall. The sweep that makes the
/// outline leaves the step where the wall had come to when it was
/// passed.
pub(super) fn steps_on_passed_walls(
    groups: &[Group],
    stands: &[bool],
    mut sides: Outline,
) -> Outline {
    let (m, n) = (groups.len(), sides.len());
    if m < 3 || n < 3 {
        return sides;
    }
    let at = |g: usize, passed: bool| {
        let w = &groups[g];
        let out = if passed || stands[g] { 0.0 } else { w.overhang };
        (w.u.left(), w.u.left().dot(w.a) - out)
    };
    for i in 0..n {
        let (j, h) = ((i + 1) % n, (i + n - 1) % n);
        let (None, Some(before), Some(after)) = (sides[i].1, sides[h].1, sides[j].1) else {
            continue;
        };
        let g = (before + 1) % m;
        if (g + 1) % m != after
            || !(passes(&groups[before], stands[before], &groups[g])
                || passes(&groups[after], stands[after], &groups[g]))
        {
            continue;
        }
        let Some(u) = (sides[j].0 - sides[i].0).unit() else {
            continue;
        };
        // Along the wall as it was drawn: its end no more than
        // `DRAWN_EPS` off the step's direction.
        let w = &groups[g];
        if u.cross(w.u).abs() * (w.b - w.a).len() > DRAWN_EPS {
            continue;
        }
        let ((nb, cb), (ng, cg), (na, ca)) = (at(before, false), at(g, true), at(after, false));
        let (Some(p), Some(q)) = (
            crate::predicates::meet(nb, cb, ng, cg),
            crate::predicates::meet(ng, cg, na, ca),
        ) else {
            continue;
        };
        sides[i].0 = p;
        sides[j].0 = q;
    }
    sides
}

/// One sweep of the building: the walls of `stands` on their wall lines
/// until their planes are over them, every other wall on its eave line.
/// Checked whole (MODEL-014).
pub(super) fn swept(groups: &[Group], lead: &[usize], stands: &[bool]) -> Result<Roof, RoofError> {
    swept_without(groups, lead, stands, &[])
}

/// [`swept`] with the walls of `sideless` kept to the sides they have in
/// the eave outline itself: where a wall beside one of them stands back,
/// their eave line goes on to its wall line as a step, not as their side
/// (MODEL-017).
pub(super) fn swept_without(
    groups: &[Group],
    lead: &[usize],
    stands: &[bool],
    sideless: &[usize],
) -> Result<Roof, RoofError> {
    // A courtyard the overhangs close is roofed round only where no wall
    // stands back (MODEL-015).
    let mut loops = if stands.iter().any(|s| *s) || groups.iter().any(|g| g.back) {
        vec![eave_outline(groups, stands)?]
    } else {
        eave_loops(groups, stands)?
    };
    if !sideless.is_empty() {
        let plain = eave_outline(groups, &vec![false; groups.len()])?;
        for &g in sideless {
            let n = plain.len();
            let Some(k) = plain.iter().position(|s| s.1 == Some(g)) else {
                continue;
            };
            let (a, b) = (plain[k].0, plain[(k + 1) % n].0);
            let sides = &mut loops[0];
            let n = sides.len();
            let Some(i) = sides.iter().position(|s| s.1 == Some(g)) else {
                continue;
            };
            let (p, q) = (sides[i].0, sides[(i + 1) % n].0);
            let Some(u) = (q - p).unit() else { continue };
            let len = (q - p).dot(u);
            let (ta, tb) = (
                (a - p).dot(u).clamp(0.0, len),
                (b - p).dot(u).clamp(0.0, len),
            );
            if tb - ta <= POINT_EPS {
                continue;
            }
            let mut put: Vec<(V2, Option<usize>)> = Vec::new();
            if ta > POINT_EPS {
                put.push((p, None));
            }
            put.push((p + u * ta, Some(g)));
            if tb < len - POINT_EPS {
                put.push((p + u * tb, None));
            }
            sides.splice(i..=i, put);
        }
    }
    let outline = &loops[0];
    // Groups whose eave lines are one line and whose profiles are one
    // profile are one plane: one edge of the sweep, so that their surfaces
    // join into one face wherever they come to lie side by side.
    let plane: Vec<usize> = (0..groups.len())
        .map(|g| {
            (0..g)
                .find(|&h| {
                    !groups[h].point
                        && !groups[g].point
                        && same_direction(groups[h].u, groups[g].u)
                        && (line(&groups[h]) - line(&groups[g])).abs() <= POINT_EPS
                        && groups[h].profile == groups[g].profile
                        && groups[h].yields == groups[g].yields
                        && stands[h] == stands[g]
                        // Walls that stand on their wall lines are one
                        // edge only where those lines are one line too:
                        // one eave line with two overhangs is two wall
                        // lines (MODEL-017).
                        && (!stands[g]
                            || (groups[h].overhang - groups[g].overhang).abs() <= POINT_EPS)
                        // One edge is one wall to the sweep: it stands
                        // back as a whole or not at all (MODEL-017).
                        && groups[h].back == groups[g].back
                })
                .unwrap_or(g)
        })
        .collect();
    let mut lead = lead.to_vec();
    for l in lead.iter_mut() {
        if let Some(g) = groups.iter().position(|g| g.lead == *l) {
            *l = groups[plane[g]].lead;
        }
    }
    // A roof round a courtyard that does not come out is refused as the
    // courtyard it is (MODEL-014).
    let named = |e: RoofError| {
        if matches!(e, RoofError::NotCovered(_)) {
            return e;
        }
        if loops.len() > 1 {
            RoofError::Courtyard
        } else {
            e
        }
    };
    let layer = layer(groups, &plane, &loops, stands).map_err(named)?;
    let mut roof = Roof {
        outline: outline.iter().map(|(p, _)| *p).collect(),
        courtyards: loops[1..]
            .iter()
            .map(|l| l.iter().map(|(p, _)| *p).collect())
            .collect(),
        lead,
        events: layer.out.events,
        ..Roof::default()
    };
    assemble(&mut roof, &layer);
    roof.lines = join_lines(std::mem::take(&mut roof.lines));
    check(roof, layer.area).map_err(named)
}
