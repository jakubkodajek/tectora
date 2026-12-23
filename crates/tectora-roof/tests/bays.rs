//! A bay with a hipped front before a gabled house, against the roof by
//! hand (`MODEL-017`): over pitch, eave, depth and overhang of the bay.

mod common;
use common::*;
use tectora_roof::{LineKind, Roof, RoofError, V2, Wall, roof};

/// The house's pitch and eave; the bay's walls along `x`.
const HOUSE: f64 = 40.0;
const EAVE: f64 = 3.0;
const BAY: (f64, f64) = (4.5, 7.5);

/// A bay before the 12 x 8 m house: its pitch, its eave, how far it comes
/// out, and the overhang of every wall.
#[derive(Clone, Copy, Debug)]
struct Bay {
    pitch: f64,
    eave: f64,
    depth: f64,
    overhang: f64,
}

/// The bay's front runs along `y = 0`, the house's front along `y = depth`.
fn bay_walls(b: Bay) -> Vec<Wall> {
    let d = b.depth;
    let pts = [
        (BAY.0, 0.0),
        (BAY.1, 0.0),
        (BAY.1, d),
        (12.0, d),
        (12.0, d + 8.0),
        (0.0, d + 8.0),
        (0.0, d),
        (BAY.0, d),
    ];
    let bay = (eave(b.pitch, b.eave), b.overhang);
    let house = (eave(HOUSE, EAVE), b.overhang);
    let end = (gable(), b.overhang);
    walls(
        &pts,
        &[
            bay.clone(),
            bay.clone(),
            house.clone(),
            end.clone(),
            house.clone(),
            end,
            house,
            bay,
        ],
    )
}

/// The part of a convex polygon where `a·x + b·y + c >= 0`.
fn half(poly: &[(f64, f64)], (a, b, c): (f64, f64, f64)) -> Vec<(f64, f64)> {
    let at = |p: (f64, f64)| a * p.0 + b * p.1 + c;
    let mut out = Vec::new();
    for i in 0..poly.len() {
        let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
        let (u, v) = (at(p), at(q));
        if u >= 0.0 {
            out.push(p);
        }
        if (u > 0.0 && v < 0.0) || (u < 0.0 && v > 0.0) {
            let s = u / (u - v);
            out.push((p.0 + (q.0 - p.0) * s, p.1 + (q.1 - p.1) * s));
        }
    }
    out
}

fn plan(poly: &[(f64, f64)]) -> f64 {
    (0..poly.len())
        .map(|i| {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            p.0 * q.1 - q.0 * p.1
        })
        .sum::<f64>()
        / 2.0
}

/// The roof's area and the plan roofed twice, by hand.
///
/// `H = EAVE + T (y - depth + v)` is the house's front plane, `h = EAVE + v T`
/// its height over its wall line. The bay's roof is the lowest of its three
/// planes, front `e + t (y + v)` and sides `e + t (x - 4.5 + v)` and
/// `e + t (7.5 + v - x)`.
///
/// - The bay's roof lies over its walls and overhangs up to the house's wall
///   line: `(3 + 2 v) (depth + v)`. It goes on into the house only where it
///   is over `h` on that line, as far as it is above `H`; where it is lower
///   it ends on the house's wall (`WF`, `WS`).
/// - The house's roof is the rectangle of its eave lines, less where the
///   bay's roof is above it: inside, and under its front overhang. That
///   overhang lies past the wall's ends only in front of the stretches where
///   the house's plane stands behind the wall line.
/// - With eaves at one height the two roofs meet from their eave lines, in
///   the valleys, and no plan is roofed twice.
/// - Where the bay's front comes in and is flatter than the house, the
///   house's plane catches up with it along a level line. If the front still
///   has a side there, it goes on over the whole house from that line up to
///   the ridge (`MODEL-008`: the steeper plane ends).
fn by_hand(b: Bay) -> (f64, f64) {
    let (t, tt) = (tan(b.pitch), tan(HOUSE));
    let (v, d) = (b.overhang, b.depth);
    let (left, right) = (BAY.0 - v, BAY.1 + v);
    let c = EAVE - tt * (d - v);
    // Where each of the bay's planes is above the house's.
    let above = [
        (0.0, t - tt, b.eave + t * v - c),
        (t, -tt, b.eave - t * left - c),
        (-t, -tt, b.eave + t * right - c),
    ];
    let over = |y0: f64, y1: f64, x0: f64, x1: f64| {
        let mut p = vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
        for a in above {
            p = half(&p, a);
        }
        if p.is_empty() { 0.0 } else { plan(&p) }
    };
    // Where the house's plane is level with the bay's front, and the front's
    // width there.
    let level = (b.eave + t * v - c) / (tt - t);
    let goes_on = |comes_in: bool| {
        comes_in && t < tt && right - left - 2.0 * (level + v) > 1e-6 && level < d + 4.0
    };
    // The house's own front plane ends on that line, or at the ridge.
    let ends = |comes_in: bool| if goes_on(comes_in) { level } else { d + 4.0 };
    let h = EAVE + v * tt;
    let (bay, off, twice, front_in);
    if b.eave == EAVE {
        let inside = over(d - v, ends(true), left, right);
        bay = (right - left) * d + inside;
        (off, twice, front_in) = (inside, 0.0, true);
    } else {
        // The stretch of the wall line over which the bay comes in.
        let run = (h - b.eave) / t;
        let comes_in = run < d + v && run < (right - left) / 2.0;
        let inside = if comes_in {
            over(d, ends(true), left, right)
        } else {
            0.0
        };
        let mut lost = over(d - v, d, left, right);
        if comes_in {
            let (x0, x1) = (left + run, right - run);
            lost += (x1 - x0) * v - over(d - v, d, x0, x1);
        }
        bay = (right - left) * (d + v) + inside;
        off = inside + lost;
        twice = (right - left) * v - lost;
        front_in = comes_in;
    }
    let (long, back) = (12.0 + 2.0 * v, d + 8.0 + v);
    // The front plane beyond the level line, up to its ridge with the back.
    let on = if goes_on(front_in) {
        let ridge = (EAVE + tt * back - b.eave - t * v) / (t + tt);
        long * (ridge - level)
    } else {
        0.0
    };
    let house = long * (8.0 + 2.0 * v) - off - on;
    (house / cos(HOUSE) + (bay + on) / cos(b.pitch), twice)
}

/// The bay in another pose: turned by a quarter `turn` times, or mirrored
/// first.
fn posed(b: Bay, turn: usize, mirrored: bool) -> Result<Roof, RoofError> {
    let mut w = bay_walls(b);
    let at = |p: V2| {
        let p = if mirrored { V2::new(-p.x, p.y) } else { p };
        (0..turn).fold(p, |p, _| V2::new(-p.y, p.x))
    };
    for w in &mut w {
        (w.a, w.b) = (at(w.a), at(w.b));
        if mirrored {
            std::mem::swap(&mut w.a, &mut w.b);
        }
    }
    if mirrored {
        w.reverse();
    }
    roof(&w)
}

/// The house 12 x 8 m at 40 degrees and the bay of 3 x 1 m at 30 with its
/// eave half a metre lower, all with 0.5 m of overhang, in eight poses.
///
/// The bay's front reaches the house's wall line at `2.5 + 1.5 tan 30 =
/// 3.366`, 5 cm under the house's plane (`3.420`), so it ends on the house's
/// wall, `4 - 2 * 1.5` m wide. The house's overhang, from its eave line at
/// `y = 0.5`, starts 7.7 cm under the bay's front and is level with it at
/// `y = 0.79551`: there it is off over a trapezoid of `(2.26795 + 1.40898) / 2
/// * 0.29551 = 0.54328` m² and lies over the bay from there on. Roof:
/// `(117 - 0.54328) / cos 40 + 6 / cos 30 = 158.9516`.
#[test]
fn a_bays_front_that_ends_under_the_houses_plane_stays_before_the_house() {
    let b = Bay {
        pitch: 30.0,
        eave: 2.5,
        depth: 1.0,
        overhang: 0.5,
    };
    let (area, twice) = by_hand(b);
    assert!((area - 158.9516).abs() < 1e-4, "{area}");
    let (t, tt) = (tan(30.0), tan(HOUSE));
    // Where the two planes are level, and the bay's width at the house's
    // eave line and there.
    let y = (EAVE - 0.5 * tt - 2.5 - 0.5 * t) / (t - tt);
    let (foot, level) = (4.0 - 1.0 / t, 4.0 - 2.0 * (y + 0.5));
    let side = (y - 0.5).hypot((foot - level) / 2.0).hypot((y - 0.5) * tt);
    let mut rep = Report::default();
    for pose in 0..8 {
        let r = posed(b, pose % 4, pose > 3).unwrap();
        let mut c = Case::new(format!("pose {pose}"));
        c.eq("area", r.area(), area);
        c.eq("twice", r.under_overhangs, twice);
        c.len(&r, LineKind::WallFront, 1.0);
        c.len(&r, LineKind::WallValley, 2.0 * 1.5f64.hypot(1.5 * t));
        c.len(&r, LineKind::Break, 0.0);
        c.len(&r, LineKind::Eave, 13.0 + 7.0 + 13.0 - foot);
        c.len(&r, LineKind::Ridge, 13.0);
        c.len(&r, LineKind::Valley, level + 2.0 * side);
        rep.add(c);
    }
    rep.finish("a bay");
}

/// The same over the bay's pitch, eave, depth and overhang. Refused by name
/// may be only a bay steeper than the house whose front comes into its roof:
/// the house's overhang there ends beside the bay (not built, `MODEL-017`).
#[test]
fn a_hipped_bay_before_a_house_is_the_roof_by_hand() {
    let mut rep = Report::default();
    let (mut refused, mut bays) = (0, 0);
    for pitch in (20..=45).map(f64::from) {
        for e in 0..=10 {
            for depth in [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0] {
                for o in 0..=8 {
                    let b = Bay {
                        pitch,
                        eave: f64::from(20 + e) / 10.0,
                        depth,
                        overhang: f64::from(o) / 10.0,
                    };
                    bays += 1;
                    // One pose each, all eight in turn.
                    let pose = bays % 8;
                    let mut c = Case::new(format!("{b:?} pose {pose}"));
                    let front = b.eave + (b.depth + b.overhang) * tan(b.pitch);
                    let comes_in = front > EAVE + b.overhang * tan(HOUSE);
                    match posed(b, pose % 4, pose > 3) {
                        Ok(r) => {
                            let (area, twice) = by_hand(b);
                            c.eq("area", r.area(), area);
                            c.eq("twice", r.under_overhangs, twice);
                        }
                        Err(RoofError::NotCovered(_)) if b.pitch > HOUSE && comes_in => {
                            refused += 1;
                        }
                        Err(x) => c.errors.push(format!("{x:?}")),
                    }
                    rep.add(c);
                }
            }
        }
    }
    assert!(refused <= 57, "{refused} of {bays} bays refused");
    rep.finish("bays");
}
