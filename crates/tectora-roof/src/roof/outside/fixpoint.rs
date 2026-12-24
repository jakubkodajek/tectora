//! Rule 1 (eave order) and rule 2 (joined to its wall) and their fixpoint
//! (MODEL-017).

use super::*;

/// The pieces of each cell that rules 1 and 2 keep when the surfaces are
/// those of `e` (one round, `T(E)`).
pub(super) fn round(
    cells: &[Cell],
    frames: &[Frame],
    carries: &[Vec<(f64, f64)>],
    e: &[Vec<Poly>],
) -> Result<Vec<Vec<Poly>>, RoofError> {
    let free = rule_1(cells, e)?;
    rule_2(cells, frames, carries, free)
}

/// The pieces of each cell that rule 1 keeps when the surfaces are those
/// of `e`: free where no surface of an eave not higher lies above.
pub(super) fn rule_1(cells: &[Cell], e: &[Vec<Poly>]) -> Result<Vec<Vec<Poly>>, RoofError> {
    let mut free: Vec<Vec<Poly>> = Vec::with_capacity(cells.len());
    for c in cells {
        let mut pieces = c.pieces.clone();
        for (m, o) in cells.iter().enumerate() {
            if o.g == c.g
                || o.over_e > c.e + DRAWN_EPS
                || e[m].is_empty()
                || apart(&o.bbox, &c.bbox, POINT_EPS)
                || one_as_drawn(&o.plane, &c.plane)
            {
                continue;
            }
            for b in &e[m] {
                crate::work::tick(pieces.len());
                pieces = less_where_above(pieces, b, &o.plane, &c.plane);
            }
            if pieces.len() > MAX_PIECES {
                return Err(RoofError::NotCovered(Refusal::TooMany));
            }
        }
        free.push(pieces);
    }
    Ok(free)
}

/// The pieces of `free` (what rule 1 keeps) that rule 2 joins to their
/// wall.
pub(super) fn rule_2(
    cells: &[Cell],
    frames: &[Frame],
    carries: &[Vec<(f64, f64)>],
    free: Vec<Vec<Poly>>,
) -> Result<Vec<Vec<Poly>>, RoofError> {
    // Rule 2: what a chain of pieces of one run sharing sides joins to a
    // wall line that carries the plane; and a wall's own plane that is the
    // lower beside a joined Wrap in front of it, across their level line
    // (the hip continued, `MODEL-002`).
    let mut out: Vec<Vec<Poly>> = vec![Vec::new(); cells.len()];
    let list: Vec<(usize, usize)> = (0..cells.len())
        .flat_map(|ci| (0..free[ci].len()).map(move |k| (ci, k)))
        .collect();
    let boxes: Vec<[f64; 4]> = list
        .iter()
        .map(|&(ci, k)| boxed(&free[ci][k].iter().map(|(q, _)| *q).collect::<Vec<_>>()))
        .collect();
    let mut reached: Vec<bool> = list
        .iter()
        .map(|&(ci, k)| {
            let c = &cells[ci];
            seeds(c, &frames[c.g], &carries[c.g], &free[ci][k])
        })
        .collect();
    let mut stack: Vec<usize> = (0..list.len()).filter(|&k| reached[k]).collect();
    while let Some(a) = stack.pop() {
        crate::work::tick(list.len());
        let ca = &cells[list[a].0];
        let pa = &free[list[a].0][list[a].1];
        for b in 0..list.len() {
            if reached[b] || apart(&boxes[a], &boxes[b], POINT_EPS) {
                continue;
            }
            let cb = &cells[list[b].0];
            let hip = cb.kind == Kind::Front && ca.into == Some(cb.g);
            if !(ca.run == cb.run || hip) {
                continue;
            }
            // Where a cell is cut in two is not the roof's: a sliver between two
            // cuts is joined to its cell by whatever side it has.
            let least = match list[a].0 == list[b].0 {
                true => POINT_EPS_X16,
                false => BESIDE_EPS,
            };
            if share_more(pa, &free[list[b].0][list[b].1], least) {
                reached[b] = true;
                stack.push(b);
            }
        }
    }
    for (k, &(ci, pk)) in list.iter().enumerate() {
        if reached[k] {
            out[ci].push(free[ci][pk].clone());
        }
    }
    Ok(out)
}

/// Whether two rounds keep the same regions: per cell the same area, and
/// as much in common as each has (a cell's pieces do not overlap), so two
/// regions of equal area in different places are not taken for one.
pub(super) fn same(a: &[Vec<Poly>], b: &[Vec<Poly>]) -> bool {
    a.iter().zip(b).all(|(x, y)| {
        let (p, q): (f64, f64) = (x.iter().map(area).sum(), y.iter().map(area).sum());
        let tol = AREA_EPS * p.abs().max(1.0);
        if (p - q).abs() > tol {
            return false;
        }
        crate::work::tick(x.len() * y.len());
        let both: f64 = x
            .iter()
            .flat_map(|u| y.iter().map(move |v| (u, v)))
            .filter(|(u, v)| {
                !apart(
                    &poly_bounds(std::slice::from_ref(*u)),
                    &poly_bounds(std::slice::from_ref(*v)),
                    POINT_EPS,
                )
            })
            .map(|(u, v)| area(&common(u, v)))
            .sum();
        (p - both).abs() <= tol
    })
}

/// The fixpoint of rules 1 and 2: from no surfaces, round after round,
/// until a round gives what the one before gave (the roof) or what the
/// one before that gave (two fixpoints: refused).
pub(super) fn fixpoint(
    cells: &[Cell],
    frames: &[Frame],
    carries: &[Vec<(f64, f64)>],
) -> Result<Vec<Vec<Poly>>, RoofError> {
    let mut seq: Vec<Vec<Vec<Poly>>> = vec![vec![Vec::new(); cells.len()]];
    for _ in 0..2 * cells.len() + 4 {
        let next = round(cells, frames, carries, seq.last().unwrap_or(&Vec::new()))?;
        seq.push(next);
        let k = seq.len() - 1;
        if same(&seq[k], &seq[k - 1]) {
            return Ok(seq.swap_remove(k));
        }
        if k >= 2 && same(&seq[k], &seq[k - 2]) {
            return Err(RoofError::NotCovered(Refusal::Undecided));
        }
    }
    Err(RoofError::NotCovered(Refusal::TooMany))
}
