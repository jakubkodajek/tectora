//! The pieces outside the walls built from the fixpoint: what is undecided
//! where, the cells carried round gables and the roof they make.

use super::*;

/// The walls' roof: every wall upright on its wall line until its plane
/// is over it.
pub(super) fn walls_roof(groups: &[Group], lead: &[usize]) -> Result<Roof, RoofError> {
    swept(groups, lead, &vec![true; groups.len()])
}

/// Plan below which a piece left without roof is not looked at: a sliver
/// thinner than `BESIDE_EPS` along a side of one metre.
pub(super) const BARE_EPS: f64 = BESIDE_EPS_SQ;

/// Whether the fixpoint `e` is one the definition leaves undecided and the
/// direct construction refuses (`MODEL-017`, undecided: refused): (a) rule
/// 2 drops a piece of a wall's declared overhang (its Front or Corner zone)
/// that rule 1 keeps; (b) a plane is roofed outside the walls whose run
/// carries it on no wall line, or a Wrap ends square on the end of the
/// run it lies in front of with another surface beyond that is not level
/// with it.
pub(super) fn undecided_here(
    groups: &[Group],
    cs: &[Cell],
    frames: &[Frame],
    carries: &[Vec<(f64, f64)>],
    runs: &[usize],
    by_faces: &[bool],
    e: &[Vec<Poly>],
) -> Result<Option<Refusal>, RoofError> {
    let free = rule_1(cs, e)?;
    for ((c, f), k) in cs.iter().zip(&free).zip(e) {
        if !matches!(c.kind, Kind::Front | Kind::Corner | Kind::Gable) {
            continue;
        }
        let dropped = f.iter().map(area).sum::<f64>() - k.iter().map(area).sum::<f64>();
        if dropped > BARE_EPS {
            return Ok(Some(Refusal::LeftBare));
        }
    }
    let m = groups.len();
    let run_carries = |r: usize| {
        (0..m).any(|g| runs[g] == r && carries[g].iter().any(|&(a, b)| b - a > DRAWN_EPS))
    };
    for (c, k) in cs.iter().zip(e) {
        // A half-hip in front of its own wall is joined to the faces there.
        let tip = c.kind == Kind::Front && by_faces[c.g];
        if !tip
            && c.kind != Kind::Carry
            && k.iter().any(|x| area(x) > BARE_EPS)
            && !run_carries(c.run)
        {
            return Ok(Some(Refusal::NotCarried));
        }
    }
    for (c, k) in cs.iter().zip(e) {
        let (Kind::Wrap(_), Some(t)) = (c.kind, c.into) else {
            continue;
        };
        let ft = &frames[t];
        for (end, beyond) in [(0.0, (t + m - 1) % m), (ft.len, (t + 1) % m)] {
            // Not the end towards the wall whose plane it is, nor a joint
            // within the run.
            if beyond == c.g
                || (runs[beyond] == runs[t] && same_direction(groups[beyond].u, groups[t].u))
            {
                continue;
            }
            let out_dir = if end == 0.0 { -1.0 } else { 1.0 };
            for x in k {
                let n = x.len();
                crate::work::tick(n * cs.len());
                for j in 0..n {
                    let (p, q) = (x[j].0, x[(j + 1) % n].0);
                    if (ft.s(p) - end).abs() > POINT_EPS_X16
                        || (ft.s(q) - end).abs() > POINT_EPS_X16
                        || (q - p).len() <= BESIDE_EPS
                    {
                        continue;
                    }
                    let mid = (p + q) * 0.5;
                    let past = mid + ft.u * (out_dir * 4.0 * BESIDE_EPS);
                    let z = c.plane.at(mid);
                    let mut level = false;
                    let mut other = false;
                    for (o, ko) in cs.iter().zip(e) {
                        if !ko
                            .iter()
                            .any(|y| matches!(locate_poly(y, past), Where::Inside))
                        {
                            continue;
                        }
                        if (o.plane.at(mid) - z).abs() <= SURFACE_EPS {
                            level = true;
                        } else {
                            other = true;
                        }
                    }
                    if other && !level {
                        return Ok(Some(Refusal::NotCarried));
                    }
                }
            }
        }
    }
    Ok(None)
}

pub(super) fn locate_poly(x: &Poly, p: V2) -> Where {
    locate(&x.iter().map(|(q, _)| *q).collect::<Vec<_>>(), p)
}

/// The pieces outside the walls of an in-scope roof: (group lead wall,
/// segment, plan) for each convex piece.
pub(in crate::roof) fn pieces_of(
    groups: &[Group],
    lead: &[usize],
) -> Result<(Roof, Vec<Piece>), RoofError> {
    let (w, pieces, _) = built(groups, lead, Strips::GoneOn, Doubt::Build)?;
    Ok((w, pieces))
}

pub(super) type Built = (Roof, Vec<Piece>, Vec<(Piece, f64)>);

/// The pieces outside the walls and the carried bands ([`Built`]).
pub(super) type Round = (Vec<Piece>, Vec<(Piece, f64)>);

/// The walls' roof, the pieces outside the walls and the bands carried
/// over the walls' roof and its continuation in front of a gable, with the
/// eave of the wall whose band each is; `strips` says what becomes of the
/// overhangs of walls whose own plane is no roof.
pub(super) fn built(
    groups: &[Group],
    lead: &[usize],
    strips: Strips,
    doubt: Doubt,
) -> Result<Built, RoofError> {
    let w = walls_roof(groups, lead).map_err(|e| match e {
        RoofError::Unsound { cover, outline } => RoofError::WallsUnsound { cover, outline },
        e => e,
    })?;
    let (pieces, carried) = built_round(groups, &w, strips, doubt)?;
    Ok((w, pieces, carried))
}

/// The pieces and the carried bands of [`built`] round the walls' roof `w`.
pub(super) fn built_round(
    groups: &[Group],
    w: &Roof,
    strips: Strips,
    doubt: Doubt,
) -> Result<Round, RoofError> {
    let runs = runs_of(groups);
    let carries = carried(groups, w);
    let (gables, mut by_faces, at_an_end) = gable_cells(groups, w, &runs, doubt)?;
    let passed = passed_walls(groups, w, &runs, &carries, strips, doubt)?;
    for (b, p) in by_faces.iter_mut().zip(&passed.walls) {
        *b |= p;
    }
    let mut cs = cells(groups, &runs, &by_faces, &passed, &|_, _| None);
    let rounds = caught_up(groups, w, &cs)?;
    if !rounds.is_empty() {
        let ends = |i, t| ends_at(&rounds, i, t);
        cs = cells(groups, &runs, &by_faces, &passed, &ends);
    }
    let caught = go_on_round(groups, &runs, &rounds, &mut cs);
    cs.extend(gables);
    cs.extend(passed.cells);
    within_outline(groups, &mut cs);
    let over = match closes_or_touches(groups) {
        true => over_walls_roof(groups, w, &mut cs)?,
        false => Vec::new(),
    };
    let of = (&passed.walls[..], &caught[..], &at_an_end[..]);
    let bands = carry_cells(groups, w, &runs, of, &mut cs, doubt)?;
    cs.extend(bands);
    cs.extend(over);
    let frames: Vec<Frame> = groups.iter().map(Frame::of).collect();
    let mut e = fixpoint(&cs, &frames, &carries)?;
    if doubt == Doubt::Refuse {
        doubt.known(undecided_here(
            groups, &cs, &frames, &carries, &runs, &by_faces, &e,
        )?)?;
    }
    // The carried bands, each part once where bands of one plane as drawn
    // are carried over it from both sides.
    let mut carried_out: Vec<(usize, (Piece, f64))> = Vec::new();
    let order = lower_first(groups, &cs);
    for &i in order.iter().filter(|&&i| cs[i].kind == Kind::Carry) {
        let c = &cs[i];
        for p in std::mem::take(&mut e[i]) {
            let mut rest = vec![p];
            for (_, ((_, _, _, plane, q), _)) in &carried_out {
                if one_as_drawn(plane, &c.plane) {
                    crate::work::tick(rest.len());
                    rest = rest.iter().flat_map(|r| cut_out(r, q)).collect();
                }
            }
            for r in rest {
                if area(&r) > POINT_EPS_SQ {
                    carried_out.push((i, ((c.g, c.seg, c.slope, c.plane, r), c.over_e)));
                }
            }
        }
    }
    // In the order of the walls again.
    carried_out.sort_by_key(|x| x.0);
    let carried_out = carried_out.into_iter().map(|x| x.1).collect();
    Ok((once_per_plane(&cs, &order, e), carried_out))
}

/// Cuts the candidates straight in front of a wall off where the eave outline
/// ends ([`in_outline`]).
fn within_outline(groups: &[Group], cs: &mut Vec<Cell>) {
    // The gable in front of which a face goes on across its side on that
    // gable's wall line.
    let gable = |c: &Cell| {
        let side = mean(c.joined_to.first()?);
        crate::work::tick(groups.len());
        groups.iter().position(|g| {
            let f = Frame::of(g);
            let (s, d) = (f.s(side), f.d(side));
            !g.eave_wall && d.abs() <= POINT_EPS_X16 && s >= 0.0 && s <= f.len
        })
    };
    for c in cs.iter_mut() {
        let of = match c.kind {
            Kind::Front => Some(c.g),
            Kind::Wrap(_) | Kind::Pass => c.into,
            Kind::Gable => gable(c),
            Kind::Corner | Kind::Carry => None,
        };
        let Some(of) = of else { continue };
        crate::work::tick(c.pieces.len());
        c.pieces = (std::mem::take(&mut c.pieces).into_iter())
            .map(|x| in_outline(groups, of, x))
            .filter(|x| area(x) > POINT_EPS_SQ)
            .collect();
        if !c.pieces.is_empty() {
            c.bbox = poly_bounds(&c.pieces);
        }
    }
    cs.retain(|c| !c.pieces.is_empty());
}

/// The cells of `cs`, those of the lower planes first by their heights over the
/// middle of the walls' corners: which of two planes a few millimetres apart
/// comes first is then the same on the mirrored plan. Of one plane, the heights
/// compared to `POINT_EPS`, first those in the overhang of the lower eave: where two
/// bands of it lie over a roof, that yields to it if it yields to either (rule 1);
/// others keep their place.
fn lower_first(groups: &[Group], cs: &[Cell]) -> Vec<usize> {
    crate::work::tick(groups.len() + cs.len());
    let sum = (groups.iter()).fold(V2::new(0.0, 0.0), |m, g| m + g.a);
    let middle = sum * (1.0 / groups.len().max(1) as f64);
    let height: Vec<f64> = (cs.iter())
        .map(|c| (c.plane.at(middle) / POINT_EPS).round())
        .collect();
    let mut order: Vec<usize> = (0..cs.len()).collect();
    order.sort_by(|&a, &b| {
        (height[a].total_cmp(&height[b])).then(cs[a].over_e.total_cmp(&cs[b].over_e))
    });
    order
}

/// The kept pieces, where pieces of planes that are one as drawn lie over
/// each other, as one surface (`MODEL-017` rule 1, `MODEL-013`): a piece
/// keeps only what no piece before it of that plane has, Fronts before
/// Corner zones before Wraps, and of two of a kind the one that comes first in
/// `order`. In the order of their walls.
fn once_per_plane(cs: &[Cell], order: &[usize], e: Vec<Vec<Poly>>) -> Vec<Piece> {
    let rank = |k: Kind| match k {
        Kind::Front => 0,
        Kind::Corner => 1,
        Kind::Gable => 2,
        Kind::Wrap(_) | Kind::Pass => 3,
        Kind::Carry => 4,
    };
    let mut order = order.to_vec();
    order.sort_by_key(|&i| rank(cs[i].kind));
    let mut e: Vec<Option<Vec<Poly>>> = e.into_iter().map(Some).collect();
    let mut out: Vec<(usize, Piece)> = Vec::new();
    for i in order {
        let c = &cs[i];
        for p in e[i].take().unwrap_or_default() {
            let mut rest = vec![p];
            for (_, (g, _, _, plane, q)) in &out {
                if *g == c.g || !one_as_drawn(plane, &c.plane) {
                    continue;
                }
                crate::work::tick(rest.len());
                rest = rest.iter().flat_map(|r| cut_out(r, q)).collect();
                if rest.is_empty() {
                    break;
                }
            }
            for r in rest {
                if area(&r) > POINT_EPS_SQ {
                    out.push((i, (c.g, c.seg, c.slope, c.plane, r)));
                }
            }
        }
    }
    out.sort_by_key(|&(i, _)| (rank(cs[i].kind), cs[i].g, i));
    out.into_iter().map(|x| x.1).collect()
}

/// The faces of the walls' roof as convex pieces: plane, plan and the eave
/// of their wall.
pub(super) fn below_faces(
    groups: &[Group],
    w: &Roof,
) -> Result<Vec<(Plane, Poly, f64, usize)>, RoofError> {
    let eave_of = |label: usize| {
        groups
            .iter()
            .find(|g| w.lead.get(g.lead).copied().unwrap_or(g.lead) == label)
            .and_then(|g| g.profile.first_knot())
            .unwrap_or(f64::NAN)
    };
    let mut below: Vec<(Plane, Poly, f64, usize)> = Vec::new();
    for f in &w.faces {
        let Some(pl) = Plane::of(&f.polygon) else {
            continue;
        };
        let e = eave_of(f.wall);
        let plan: Vec<V2> = f.polygon.iter().map(|p| V2::new(p[0], p[1])).collect();
        crate::work::tick(plan.len());
        for t in triangles(&plan, |_| Tag::Inner)? {
            below.push((pl, t, e, f.wall));
        }
    }
    Ok(below)
}
