//! A bay with a hipped front before a gabled house, against the roof by
//! hand (`MODEL-017`): over pitch, eave, depth and overhang of the bay.

mod common;
use common::*;
use std::collections::BTreeMap;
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

/// What a bay's roof does at the house, told from the bay's numbers alone.
/// Heights are compared at two lines: the house's eave line, where its plane
/// is `EAVE` high, and its wall line, where it is `h = EAVE + v T` high.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Kind {
    /// The bay stays under the house's overhang from its eave line on and
    /// ends on the wall.
    Under,
    /// Its front is over the house's eave line and under `h` at the wall: it
    /// takes a piece out of the overhang and ends on the wall.
    Cuts,
    /// It is over the house's plane all the way to the wall line and goes on
    /// in the house's roof until its two sides close.
    ComesIn,
    /// As `ComesIn`, but its front is flatter than the house and still has a
    /// side where the house's plane has caught up with it: from there the
    /// front goes on over the whole house (`MODEL-008`).
    GoesOn,
    /// Eaves at one height, the bay's sides close in the house's roof.
    Level,
    /// Eaves at one height, the front goes on over the whole house.
    LevelGoesOn,
    /// Steeper than the house, its front is under the house's plane at the
    /// eave line and over `h` at the wall: the house's overhang ends beside
    /// it and lies over its front only on both sides of the bay.
    Dives,
}

/// The lengths the closed forms are made of. `u` runs from the house's eave
/// line into the house, so its plane is `EAVE + T u` high, its wall line is
/// at `u = v` and its ridge at `u = v + 4`.
struct Sizes {
    /// The bay between its eave lines.
    wide: f64,
    /// Between the bay's two side planes at the house's height, at `u = 0`
    /// and at the wall line: a side at `e + t s` is `EAVE + T u` high at
    /// `s = (EAVE + T u - e) / t`.
    at_eave: f64,
    at_wall: f64,
    /// Where those two sides close: `at_eave` narrows by `2 T / t` a metre.
    closes: f64,
    /// Where the bay's front is level with the house's plane:
    /// `e + t (d + u) = EAVE + T u`.
    level: f64,
}

fn sizes(b: Bay) -> Sizes {
    let (t, tt) = (tan(b.pitch), tan(HOUSE));
    let wide = 3.0 + 2.0 * b.overhang;
    let at_eave = wide - 2.0 * (EAVE - b.eave) / t;
    Sizes {
        wide,
        at_eave,
        at_wall: at_eave - 2.0 * tt / t * b.overhang,
        closes: at_eave * t / (2.0 * tt),
        level: (b.eave + t * b.depth - EAVE) / (tt - t),
    }
}

fn kind(b: Bay) -> Kind {
    let (t, tt) = (tan(b.pitch), tan(HOUSE));
    let s = sizes(b);
    let flatter = b.pitch < HOUSE;
    let runs_out = flatter && s.level < s.closes - 1e-6 && s.level < b.overhang + 4.0;
    if b.eave == EAVE {
        return if runs_out {
            Kind::LevelGoesOn
        } else {
            Kind::Level
        };
    }
    let front = |from_eave: f64| b.eave + t * from_eave;
    let over_eave = front(b.depth) > EAVE + 1e-9;
    let over_wall = front(b.depth + b.overhang) > EAVE + b.overhang * tt && s.at_wall > 0.0;
    match (over_eave, over_wall) {
        (false, true) => Kind::Dives,
        (false, false) => Kind::Under,
        (true, false) if s.at_eave > 0.0 => Kind::Cuts,
        (true, false) => Kind::Under,
        (true, true) if runs_out => Kind::GoesOn,
        (true, true) => Kind::ComesIn,
    }
}

/// The roof's area and the plan roofed twice, by hand, a closed form for each
/// [`Kind`]. `House = (12 + 2 v)(8 + 2 v)` is the plan of the house's roof,
/// `W` the bay's width, and `S(u)` the plan of the piece the bay takes out of
/// the house's front plane up to `u`, a trapezoid `u` deep that narrows from
/// `at_eave` by `2 T / t` a metre (a triangle where it closes):
///
/// - `Under`: `House / cos T + W (d + v) / cos t`, twice `W v`.
/// - `Cuts`: `House - S` and the same bay, twice `W v - S`, `S` up to the
///   line where the two are level, or closed before it.
/// - `ComesIn`: `House - S` and `W d + S` with the bay's `W v - S(v)` beside
///   that under the overhang, which is the twice.
/// - `GoesOn`: as `ComesIn` up to the level line, and from there up to the
///   ridge with the plane behind the whole length is the bay's.
/// - `Level`, `LevelGoesOn`: the same with nothing roofed twice.
/// - `Dives`: the bay's front is level with the house's plane at `u0`, between
///   the house's eave line and its wall line, and over it from there on:
///   `all - S(u0)` of the house is the bay's. In front of that line the
///   house's plane is the higher and its eave too, so its overhang lies over
///   the bay, but not all along: "sideways it lies only in front of the
///   stretches of its wall line past the wall's end just inside which the
///   walls' roof has a plane of the band" (`MODEL-017`). At the wall line the
///   bay's front stands between the two stretches, `at_wall` wide, so in front
///   of it `at_wall u0` of overhang is not there. `House - (all - S(u0)) -
///   at_wall u0` and `W d + all` with the bay's `W v - S(v)` beside that under
///   the overhang; twice `W v - (S(v) - S(u0)) - at_wall u0`.
fn by_hand(b: Bay) -> (f64, f64) {
    let (t, tt) = (tan(b.pitch), tan(HOUSE));
    let (v, d) = (b.overhang, b.depth);
    let s = sizes(b);
    let (long, deep) = (12.0 + 2.0 * v, 8.0 + 2.0 * v);
    let cut = |u: f64| u * (s.at_eave - tt / t * u);
    let roof = |house: f64, bay: f64| house / cos(HOUSE) + bay / cos(b.pitch);
    // The front from the level line to the ridge: `e + t (d + u)` meets
    // `EAVE + T (8 + 2 v - u)`.
    let ridge = (EAVE + tt * deep - b.eave - t * d) / (t + tt);
    let front = long * (ridge - s.level);
    let bay = s.wide * (d + v);
    match kind(b) {
        Kind::Under => (roof(long * deep, bay), s.wide * v),
        Kind::Cuts => {
            // A steeper front is never level with the house again.
            let to = if b.pitch < HOUSE {
                s.level.min(s.closes)
            } else {
                s.closes
            };
            (roof(long * deep - cut(to), bay), s.wide * v - cut(to))
        }
        Kind::ComesIn => {
            let (all, band) = (cut(s.closes), cut(v));
            let twice = s.wide * v - band;
            (roof(long * deep - all, s.wide * d + all + twice), twice)
        }
        Kind::GoesOn => {
            let (all, band) = (cut(s.level), cut(v));
            let twice = s.wide * v - band;
            let house = long * deep - all - front;
            (roof(house, s.wide * d + all + twice + front), twice)
        }
        Kind::Level => {
            let all = cut(s.closes);
            (roof(long * deep - all, s.wide * d + all), 0.0)
        }
        Kind::LevelGoesOn => {
            let all = cut(s.level);
            let house = long * deep - all - front;
            (roof(house, s.wide * d + all + front), 0.0)
        }
        Kind::Dives => {
            let (all, front, band) = (cut(s.closes), cut(s.level), cut(v));
            let bare = s.at_wall * s.level;
            let twice = s.wide * v - (band - front) - bare;
            let house = long * deep - (all - front) - bare;
            (roof(house, s.wide * d + all + s.wide * v - band), twice)
        }
    }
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

/// The closed forms against figures that share nothing with them: one bay of
/// each kind, its layers told point by point from `MODEL-017` and added up on
/// a grid of 2.5 mm, whose error along the edges stays under 0.015 m².
#[test]
fn the_closed_forms_are_the_roof_told_point_by_point() {
    for (kind_of, (pitch, eave, depth, overhang), area, twice) in [
        (Kind::Under, (25.0, 2.2, 1.0, 0.5), 159.3529, 2.0),
        (Kind::Cuts, (30.0, 2.5, 1.0, 0.5), 158.9526, 1.4574),
        (Kind::ComesIn, (35.0, 2.8, 1.5, 0.4), 154.3284, 0.4202),
        (Kind::GoesOn, (20.0, 2.9, 1.0, 0.5), 140.3487, 0.8511),
        (Kind::Level, (35.0, 3.0, 1.0, 0.3), 145.6199, 0.0),
        (Kind::LevelGoesOn, (20.0, 3.0, 0.5, 0.5), 136.5649, 0.0),
        (Kind::Dives, (42.0, 2.3, 0.75, 0.5), 158.4853, 1.2338),
    ] {
        let b = Bay {
            pitch,
            eave,
            depth,
            overhang,
        };
        assert_eq!(kind(b), kind_of, "{b:?}");
        let got = by_hand(b);
        assert!((got.0 - area).abs() < 0.015, "{b:?}: {got:?} for {area}");
        assert!((got.1 - twice).abs() < 0.01, "{b:?}: {got:?} for {twice}");
    }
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

/// A bay steeper than the house, 42 degrees from 2.3, 0.75 m deep, with 0.5 m
/// of overhang, in eight poses (refused by name until 2026-12-24, when the
/// definition took in inside corners between two pitches, `MODEL-017`).
///
/// With `t = tan 42 = 0.900404` and `T = tan 40 = 0.839100` the bay's front
/// is at `2.3 + 0.75 t = 2.975303` on the house's eave line, 2.47 cm under
/// it, and gains `t - T = 0.061304` a metre: level at `u0 = 0.402858`,
/// before the wall line at 0.5. The bay is 4 m wide. At the house's height
/// its sides are `4 - 1.4 / t = 2.445142` apart on the eave line and `2 T / t
/// = 1.863829` a metre less further in: 1.513228 on the wall line, none at
/// 1.311892. `S(u) = u (2.445142 - 0.931915 u)` is 0.833800 at `u0`, 0.989593
/// at the wall line and 1.603881 where they close. Before the front `1.513228
/// u0 = 0.609616` of overhang is not there.
///
/// - Twice `2 - (0.989593 - 0.833800) - 0.609616 = 1.234592`.
/// - The house `13 * 9 - (1.603881 - 0.833800) - 0.609616 = 115.620303`.
/// - The bay `3 + 1.603881 + 2 - 0.989593 = 5.614289`, all in plan.
///
/// Roof: `115.620303 / cos 40 + 5.614289 / cos 42 = 158.486357`.
#[test]
fn a_steep_bays_front_between_two_ends_of_the_overhang_is_the_roof_by_hand() {
    let b = Bay {
        pitch: 42.0,
        eave: 2.3,
        depth: 0.75,
        overhang: 0.5,
    };
    assert_eq!(kind(b), Kind::Dives);
    let (area, twice) = by_hand(b);
    assert!((area - 158.486357).abs() < 1e-6, "{area}");
    assert!((twice - 1.234592).abs() < 1e-6, "{twice}");
    let mut rep = Report::default();
    for pose in 0..8 {
        let r = posed(b, pose % 4, pose > 3).unwrap();
        let mut c = Case::new(format!("pose {pose}"));
        c.eq("area", r.area(), area);
        c.eq("twice", r.under_overhangs, twice);
        rep.add(c);
    }
    rep.finish("a steep bay");
}

/// The same over the bay's pitch, eave, depth and overhang. How many bays
/// there are of each kind follows from their numbers alone and was counted
/// apart from this test.
#[test]
fn a_hipped_bay_before_a_house_is_the_roof_by_hand() {
    let mut rep = Report::default();
    let mut kinds: BTreeMap<Kind, usize> = BTreeMap::new();
    let mut bays = 0;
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
                    let kind = kind(b);
                    *kinds.entry(kind).or_default() += 1;
                    match posed(b, pose % 4, pose > 3) {
                        Ok(r) => {
                            let (area, twice) = by_hand(b);
                            c.eq("area", r.area(), area);
                            c.eq("twice", r.under_overhangs, twice);
                        }
                        Err(x) => c.errors.push(format!("{x:?}")),
                    }
                    rep.add(c);
                }
            }
        }
    }
    let counted = [
        (Kind::Under, 5296),
        (Kind::Cuts, 1591),
        (Kind::ComesIn, 8716),
        (Kind::GoesOn, 720),
        (Kind::Level, 1444),
        (Kind::LevelGoesOn, 194),
        (Kind::Dives, 57),
    ];
    assert_eq!(kinds, BTreeMap::from(counted), "of {bays} bays");
    rep.finish("bays");
}
