//! Recesses that the overhangs of their sides close beside a lower roof
//! (`MODEL-002`, `MODEL-017`): the overhang of a higher side over the lower
//! roof on the other side, and a recess between level eaves filled whatever
//! eave stands at its back. Figures by hand, 45 degrees everywhere.
mod common;

use common::*;
use std::collections::BTreeMap;
use tectora_roof::testing::{Path, roof_with};
use tectora_roof::{Knot, Profile, Roof, RoofError, V2, Wall};

const R2: f64 = std::f64::consts::SQRT_2;

/// A house `[0, 5] x [0, 8.2]` with a lower arm `[0, 12] x [0, 4]` and an
/// upper arm `[0, 9] x [4.6, 8.2]`, both to the east: a recess 0.6 m wide,
/// 4 m deep to the end of the upper arm, open to the east. Every overhang
/// 1 m, so every plane is a metre above its eave on its wall line. `eaves`
/// are those of the south wall, the lower arm's end and north side, the
/// recess's back, the upper arm's south side, end and north side, and the
/// west wall.
fn two_arms(eaves: [f64; 8]) -> Vec<Wall> {
    let pts = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 4.0),
        (5.0, 4.0),
        (5.0, 4.6),
        (9.0, 4.6),
        (9.0, 8.2),
        (0.0, 8.2),
    ];
    walls(&pts, &eaves.map(|e| (eave(45.0, e), 1.0)))
}

/// The walls as drawn, from every start, turned and mirrored.
fn poses(walls: &[Wall]) -> Vec<(String, Vec<Wall>, bool)> {
    let mut out = Vec::new();
    for k in 0..walls.len() {
        let mut w = walls.to_vec();
        w.rotate_left(k);
        out.push((format!("start {k}"), w, false));
    }
    for deg in [37.0f64, 90.0, 200.0] {
        let (s, c) = deg.to_radians().sin_cos();
        let at = |p: V2| V2::new(c * p.x - s * p.y + 3.7, s * p.x + c * p.y - 2.1);
        let turned = walls.iter().map(|w| {
            let mut x = w.clone();
            (x.a, x.b) = (at(w.a), at(w.b));
            x
        });
        out.push((format!("turned {deg}"), turned.collect(), false));
    }
    let mirrored = walls.iter().rev().map(|w| {
        let mut x = w.clone();
        (x.a, x.b) = (V2::new(-w.b.x, w.b.y), V2::new(-w.a.x, w.a.y));
        x
    });
    out.push(("mirrored".to_string(), mirrored.collect(), true));
    out
}

/// The roof's line lengths by kind, mirrored back where it is.
fn lengths(r: &Roof, mirrored: bool) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for l in &r.lines {
        let kind = match (format!("{:?}", l.kind).as_str(), mirrored) {
            ("VergeLeft", true) => "VergeRight".to_string(),
            ("VergeRight", true) => "VergeLeft".to_string(),
            (k, _) => k.to_string(),
        };
        *out.entry(kind).or_default() += l.length();
    }
    out
}

/// Asserts that `roof` has the plan `once` covered once, `twice` a second
/// time and the lines `want`, no others, in every pose.
fn gives(name: &str, walls: &[Wall], once: f64, twice: f64, want: &[(&str, f64)]) {
    for (pose, w, mirrored) in poses(walls) {
        let r = tectora_roof::roof(&w).unwrap_or_else(|e| panic!("{name}, {pose}: {e:?}"));
        let area = (once + twice) * R2;
        assert!(
            (r.area() - area).abs() <= 1e-6,
            "{name}, {pose}: area {:.6}, by hand {area:.6}",
            r.area()
        );
        assert!(
            (r.under_overhangs - twice).abs() <= 1e-6,
            "{name}, {pose}: twice {:.6}, by hand {twice}",
            r.under_overhangs
        );
        let got = lengths(&r, mirrored);
        let kinds: Vec<&str> = got.keys().map(String::as_str).collect();
        let mut names: Vec<&str> = want.iter().map(|x| x.0).collect();
        names.sort_unstable();
        assert_eq!(kinds, names, "{name}, {pose}");
        for (k, v) in want {
            assert!(
                (got[*k] - v).abs() <= 1e-6,
                "{name}, {pose}: {k} {:.6}, by hand {v:.6}",
                got[*k]
            );
        }
    }
}

/// Asserts the area of the roof and its plan roofed twice in every pose.
fn covers(name: &str, walls: &[Wall], area: f64, twice: f64) {
    for (pose, w, _) in poses(walls) {
        let r = tectora_roof::roof(&w).unwrap_or_else(|e| panic!("{name}, {pose}: {e:?}"));
        for (what, got, want) in [
            ("area", r.area(), area),
            ("twice", r.under_overhangs, twice),
        ] {
            assert!(
                (got - want).abs() <= 1e-6,
                "{name}, {pose}: {what} {got:.6}, by hand {want:.6}"
            );
        }
    }
}

/// The upper arm's south side and end have their eaves at 4, all others at
/// 3 (`MODEL-017`, a recess closed over a lower roof). Planes: south
/// `4 + y`, the lower arm's north side `8 - y` and end `16 - x`, the back
/// `9 - x`, the upper arm's south side `y + 0.4`, end `14 - x` and north
/// side `12.2 - y`, west `4 + x`.
///
/// The upper arm's south overhang is wider than the recess: from its wall
/// line `y = 4.6` it comes down over the recess and over the lower arm to
/// `y = 3.8`, where it meets that arm's plane at 4.2 (its eave line would be
/// `y = 3.6`). The lower arm's plane runs in under it to the wall `y = 4.6`
/// at 3.4, the back's beside it from the corner `x = 5.6` on, rising to 5 at
/// `x = 4`, where the higher plane starts.
///
/// Plan of the eave outline: `14 x 6 + 11 x 4.2 = 130.2`. Twice: the higher
/// arm over the lower roof between the valley with the back `x = 8.6 - y`
/// and that with the lower arm round the corner, `x = min(10, 6 + y)`, for
/// `y` from 3.8 to 4 (1.04) and to 4.6 (3.42), and its end's strip `[9, 10] x
/// [4.6, 5]` over the lower arm's overhang (0.4): 4.86.
///
/// Eave: south 14, the lower arm's end 6 and north side `x` 9 to 13, the
/// upper arm's end `y` 4 to 8.2 and north side 11, west 10.2: 49.4. The
/// north plane runs round the higher end's corner to its eave line: verge
/// `(10, 8.2, 4) (10, 9.2, 3)`. Wall valley: on `y = 4.6` the lower arm's
/// plane 3.4 and the back's `1.6·√2`, on `x = 9` its overhang's `0.4·√2`.
/// Valley: the lower arm and the back `(5.6, 4.6, 3.4) (3, 2, 6)`, the
/// higher side over the lower arm 5 level, over the back `(4.8, 3.8, 4.2)
/// (2.7, 5.9, 6.3)`, the higher end over the lower arm `(9.8, 3.8, 4.2)
/// (10, 4, 4)`: `5 + (2.6 + 2.1 + 0.2)·√3`. Ridge: `y = 2` from 3 to 10,
/// `x = 2.5` from 2.5 to 5.7, `y = 5.9` from 2.7 to 7.7: 15.2. Hip, in plan
/// along x: 3.5 and 3 (south), 0.5 (south and back), 3 (the lower arm's
/// end), 2.1 and 2.3 (the upper arm's end), 3.5 and 0.2 (north): 18.1·√3.
#[test]
fn a_higher_overhang_wider_than_the_recess_ends_on_the_lower_roof_beyond_it() {
    let walls = two_arms([3.0, 3.0, 3.0, 3.0, 4.0, 4.0, 3.0, 3.0]);
    let r3 = 3f64.sqrt();
    gives(
        "arms",
        &walls,
        130.2,
        4.86,
        &[
            ("Eave", 49.4),
            ("VergeLeft", R2),
            ("WallValley", 3.4 + 2.0 * R2),
            ("Valley", 5.0 + 4.9 * r3),
            ("Ridge", 15.2),
            ("Hip", 18.1 * r3),
        ],
    );
}

/// The same with the lower arm as long as the upper, `[0, 9] x [0, 4]`, the
/// upper arm's south side at 4 and its end at 3.1 with an overhang of 0.9:
/// the arms' ends stand in one line with one plane `13 - x`, whose overhangs
/// meet across the recess in one surface, over the lower arm's plane `8 - y`
/// beyond their level line `x = 5 + y`. No line runs within the surface.
/// Outside the walls that line is the lower arm's hip, seen or not, up to
/// `(10, 5, 3)`, whichever of the two ends the surface across it belongs to
/// and in every pose; inside, from `(8.8, 3.8)` to `(9, 4)`, the surface goes
/// on over it as a carried band does, and it is none (`MODEL-010`).
///
/// Plan of the eave outline `11 x 10.2` less `0.1 x 4.2` beside the upper
/// arm's end: 111.78. Twice: from the valley `x = 8.6 - y` to `x = 5 + y`,
/// `y` from 3.8 to 4.6 (3.84), and right of the wall `x = 9` to that line
/// and to `x = 9.9`, `y` to 5 (`0.32 - 0.005`): 4.155.
///
/// Eave: south 11, the lower arm's end 6 and north side `x` 9 to 10, the
/// upper arm's end `y` 4.9 to 9.1 and north side 10.9, west 10.2: 43.3; the
/// north plane's verge `(9.9, 9.1, 3.1) (9.9, 9.2, 3)`. Wall valley as above.
/// Valley: 2.6 and 2.1 in plan as above, the higher side over the lower arm
/// level from 4.8 to 8.8. Ridge: `y = 2` from 3 to 7, `x = 2.5` from 2.5 to
/// 5.7, `y = 5.9` from 2.7 to 6.7: 11.2. Hip along x: 3.5 and 3 (south), 0.5
/// (south and back), 1.8 and 1 (the lower arm's end and north side), 2.1 and
/// 3.2 (the upper arm's end), 3.5 and 0.2 (north): 18.8·√3.
#[test]
fn ends_in_one_line_across_a_recess_are_one_surface_over_the_lower_arm() {
    let pts = [
        (0.0, 0.0),
        (9.0, 0.0),
        (9.0, 4.0),
        (5.0, 4.0),
        (5.0, 4.6),
        (9.0, 4.6),
        (9.0, 8.2),
        (0.0, 8.2),
    ];
    let mut defs = vec![(eave(45.0, 3.0), 1.0); 8];
    defs[4].0 = eave(45.0, 4.0);
    defs[5] = (eave(45.0, 3.1), 0.9);
    let r3 = 3f64.sqrt();
    gives(
        "ends in line",
        &walls(&pts, &defs),
        111.78,
        4.155,
        &[
            ("Eave", 43.3),
            ("VergeLeft", 0.1 * R2),
            ("WallValley", 3.4 + 2.0 * R2),
            ("Valley", 4.0 + 4.7 * r3),
            ("Ridge", 11.2),
            ("Hip", 18.8 * r3),
        ],
    );
}

/// Both sides of the recess have their eaves at 3 like every other wall but
/// its back, at 2 (`MODEL-002`): the overhangs close it, its walls have no
/// eave and no plane, so nothing lower runs in at the back. The roof is that
/// of the outline filled to the end of the upper arm, an L of eave lines `14
/// x 6` and `11 x 4.2`: plan 130.2, nothing twice. Planes as above, the
/// upper arm's end now `13 - x`.
///
/// Eave `14 + 6 + 3 + 4.2 + 11 + 10.2 = 48.4`. Valley `(10, 5, 3) (7, 2,
/// 6)`. Ridge `y = 2` from 7 to 10 and `y = 4.1` from 4.1 to 4.9 at 8.1:
/// 3.8. Hip along x: west 5.1 twice, the upper arm's end 5.1 and, beyond
/// the ridge of the lower arm, 2.1, the lower arm's end 3 twice: 23.4·√3.
#[test]
fn a_recess_closed_between_level_eaves_is_filled_whatever_the_eave_at_its_back() {
    let r3 = 3f64.sqrt();
    let want = [
        ("Eave", 48.4),
        ("Valley", 3.0 * r3),
        ("Ridge", 3.8),
        ("Hip", 23.4 * r3),
    ];
    for back in [2.0, 2.9, 3.0] {
        let walls = two_arms([3.0, 3.0, 3.0, back, 3.0, 3.0, 3.0, 3.0]);
        gives(&format!("back at {back}"), &walls, 130.2, 0.0, &want);
    }
}

/// A notch 0.6 m wide and 1.5 m deep in the south wall of a rectangle `10 x
/// 6`, its sides' eaves at 3 like the house's and its back's at 2 (`MODEL-002`):
/// the hip roof of the plain rectangle, eave lines `12 x 8`. Its wall is one
/// again, so its plane is one face.
#[test]
fn a_closed_notch_with_a_low_back_leaves_the_plain_hip_roof() {
    let pts = [
        (0.0, 0.0),
        (4.0, 0.0),
        (4.0, 1.5),
        (4.6, 1.5),
        (4.6, 0.0),
        (10.0, 0.0),
        (10.0, 6.0),
        (0.0, 6.0),
    ];
    let mut defs = vec![(eave(45.0, 3.0), 1.0); 8];
    defs[2].0 = eave(45.0, 2.0);
    let walls = walls(&pts, &defs);
    let want = [("Eave", 40.0), ("Ridge", 4.0), ("Hip", 16.0 * 3f64.sqrt())];
    gives("notch", &walls, 96.0, 0.0, &want);
    assert_eq!(tectora_roof::roof(&walls).unwrap().faces.len(), 4);
}

/// Plate 4/3/1625 (every plane at 6 on its wall line, so every eave its
/// overhang lower): a house `[0, 6] x [0, 8]` with bays `[6, 6.5] x [2, 4]`
/// and `[3, 4] x [8, 8.75]` and a notch `[0, 1.5] x [5, 7]` in the west. The
/// notch's north side has its eave line at `y = 4.75`, 3.75 high, beyond the
/// south side's wall line; the south side's at `y = 6`, 5 high, and the
/// back's at `x = 0.5`, 5 high, end on the north side's plane `y - 1` along
/// `y = 5.5 + x` (`MODEL-017`, a recess closed over a lower roof).
///
/// Plan of the eave outline, in strips along x: `y` -0.4 to 1: 9.4 x 1.4; to
/// 4: 7.9 x 3; to 5: 6.4; to 6: 7.4; to 11: 35 without `[4, 5] x [10.25,
/// 11]` and `[3, 4] x [9.5, 11]`: 83.41. Twice: in the notch the south side
/// over `[0, 0.5] x [5, 6]` (0.5) and it and the back over `x` 0.5 to 1.5 up
/// to `y = 5.5 + x` (1.5); at the north bay the west side over the house's
/// north overhang, `x` 2.75 to 3, `y` from `11 - x` to 9.5 (0.34375), and
/// the east side over it, `x` 4 to 5.5, `y` from `4 + x` to 9.5 (1.125):
/// 3.46875.
#[test]
fn the_sides_of_a_notch_end_on_the_plane_of_its_lower_side() {
    let pts = [
        (0.0, 0.0),
        (3.0, 0.0),
        (6.0, 0.0),
        (6.0, 1.0),
        (6.0, 2.0),
        (6.5, 2.0),
        (6.5, 4.0),
        (6.0, 4.0),
        (6.0, 5.0),
        (6.0, 8.0),
        (5.0, 8.0),
        (4.0, 8.0),
        (4.0, 8.75),
        (3.0, 8.75),
        (3.0, 8.0),
        (0.0, 8.0),
        (0.0, 7.0),
        (1.5, 7.0),
        (1.5, 5.0),
        (0.0, 5.0),
    ];
    let over = [
        0.4, 0.4, 3.0, 1.5, 0.0, 1.0, 0.0, 0.0, 1.0, 3.0, 2.25, 1.5, 0.75, 0.25, 3.0, 0.0, 2.25,
        1.0, 1.0, 0.4,
    ];
    let walls = walls(&pts, &over.map(|o| (eave(45.0, 6.0 - o), o)));
    for (pose, w, _) in poses(&walls) {
        let r = tectora_roof::roof(&w).unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        assert!(
            (r.area() - (83.41 + 3.46875) * R2).abs() <= 1e-6,
            "{pose}: {}",
            r.area()
        );
        assert!((r.under_overhangs - 3.46875).abs() <= 1e-6, "{pose}");
    }
}

/// An L with its wing to the north, all at 45 degrees with overhangs of 1:
/// the house `[0, 10] x [0, 6]`, eaves 3, and the wing `[2, 5] x [6, 12]`,
/// eaves 4. In the house's north wall a notch `[7, 8.5] x [4.5, 6]`, which
/// the overhangs of its sides close at one height: the roof is that of the
/// house without it (`MODEL-002`), also under the wing's overhangs.
///
/// Plan of the eave outline: `12 x 8` and `5 x 6` north of `y = 7`: 126.
/// Twice (`MODEL-017`): the wing's side overhangs over the house's north
/// one, `[1, 2]` and `[5, 6] x [6, 7]`, 2; and carried on over the house's
/// north plane `10 - y` as far as they are above it, the east one `10 - x`
/// where `y > x`, the west one `3 + x` where `y > 7 - x`, half a square
/// each. `(126 + 3)·√2`. The sweeps left the lower roof out under the
/// carried bands.
#[test]
fn a_notch_closed_between_level_eaves_does_not_change_the_roof_beside_it() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 6.0),
        (8.5, 6.0),
        (8.5, 4.5),
        (7.0, 4.5),
        (7.0, 6.0),
        (5.0, 6.0),
        (5.0, 12.0),
        (2.0, 12.0),
        (2.0, 6.0),
        (0.0, 6.0),
    ];
    let mut defs = vec![(eave(45.0, 3.0), 1.0); 12];
    for d in &mut defs[7..10] {
        d.0 = eave(45.0, 4.0);
    }
    covers("with the notch", &walls(&pts, &defs), 129.0 * R2, 3.0);
    let (mut pts, mut defs) = (pts.to_vec(), defs);
    pts.drain(3..7);
    defs.drain(3..7);
    covers("without", &walls(&pts, &defs), 129.0 * R2, 3.0);
}

/// A recess `[4, 5.5] x [0, 2]` in the south of `[0, 10] x [0, 6]`, its sides'
/// overhangs of 1 closing it at one height, whose east side goes on only to
/// `y = -0.3`, where a south wall with an overhang `o` begins; all others 1.
/// The south eave west of the recess is on `y = -1`. With `o = 0.7` the
/// east side hides the corner at the mouth, the recess is filled and the roof
/// is that of the eave outline `12 x 8`, whatever eave is at the back. With
/// `o = 0` the eave comes round the corner to `x = 5` in front of the east
/// side's end: it ends there (`MODEL-002`, the eave outline), `[-1, 5] x
/// [-1, 7]` and `[5, 11] x [-0.3, 7]`, and the recess is not filled, which
/// would take the eave on to `x = 5.5`. With another eave at the back that
/// roof is refused. All at 45 degrees from eaves at 3.
#[test]
fn a_recess_is_filled_only_where_that_keeps_the_eave_outline() {
    let pts = [
        (0.0, 0.0),
        (4.0, 0.0),
        (4.0, 2.0),
        (5.5, 2.0),
        (5.5, -0.3),
        (10.0, -0.3),
        (10.0, 6.0),
        (0.0, 6.0),
    ];
    let house = |o: f64, back: f64| {
        let mut defs = vec![(eave(45.0, 3.0), 1.0); 8];
        defs[4].1 = o;
        defs[2].0 = eave(45.0, back);
        walls(&pts, &defs)
    };
    for back in [3.0, 2.9, 2.0] {
        covers(
            &format!("hidden, {back}"),
            &house(0.7, back),
            96.0 * R2,
            0.0,
        );
    }
    covers("in front", &house(0.0, 3.0), (48.0 + 43.8) * R2, 0.0);
    for (pose, w, _) in poses(&house(0.0, 2.0)) {
        match tectora_roof::roof(&w) {
            Err(tectora_roof::RoofError::NotCovered(_)) => {}
            other => panic!("{pose}: {:?}", other.map(|r| r.area())),
        }
    }
}

/// `two_arms` with the upper arm's eaves `d` higher (`MODEL-002`,
/// `MODEL-017`): up to 5 mm they are level and the recess is closed, the plan
/// 130.2; from there on the upper arm lies over the lower roof as far as the
/// two meet: in the recess from `y = 4.3 - d/2` to the wall `y = 4.6`, for `x`
/// from `9.6 - d - y` to `5 + d + y`, `1.29 + 2.6·d + 3·d²/4`, and before its
/// end `[9, 10] x [4.6, 5]` for `x` up to `5 + d + y`, `0.32 + 0.4·d -
/// d²/2`: twice `1.61 + 3·d + d²/4`. The roof jumps by 2.3 m² at 5 mm.
#[test]
fn the_roof_beside_a_closed_recess_jumps_where_its_eaves_stop_being_level() {
    for d in [0.0, 0.004, 0.005, 0.0051, 0.01, 0.1, 0.3] {
        let up = 3.0 + d;
        let walls = two_arms([3.0, 3.0, 3.0, 3.0, up, up, 3.0, 3.0]);
        let twice = if d <= 5e-3 {
            0.0
        } else {
            1.61 + 3.0 * d + d * d / 4.0
        };
        covers(&format!("{d}"), &walls, (130.2 + twice) * R2, twice);
    }
}

/// Plate 1/9/4055 (45 degrees, every plane at 6 on its wall line, so every
/// eave its overhang lower): `[0, 10] x [0, 8]` with a recess `[9, 10] x [1,
/// 2]` and a notch `[2, 3] x [0, 0.5]`. The recess is closed between level
/// eaves, so the east wall goes on across it. In the notch the west side's
/// plane `8 - x`, eave 3.5, overhang 2.5, comes to the east side's wall `x =
/// 3`, whose eave is at 6: the notch is open below that and roofed by the
/// west side's plane alone, 0.5 of plan.
///
/// Plan: the eave outline is `[-0.5, 10.5] x [-0.5, 8.5]`, 99, with the west
/// wall's corner `[-0.5, 1] x [-1.5, -0.5]`, 1.5, and the
/// east wall's strip 0.3 further out, `[10.5, 10.8] x [3, 8.5]`, 1.65: 102.15.
/// Twice (`MODEL-017`): the west side's Corner zone `[3, 4.5] x [-0.5, 0]`
/// under the south overhang, 0.75. `(102.15 + 0.75)·√2 = 145.522576`. The
/// sweeps left the west side's plane out, `102.15·√2`.
#[test]
fn a_low_overhang_runs_under_the_eave_beyond_a_notch_it_closes() {
    let pts = [
        (0.0, 0.0),
        (1.0, 0.0),
        (2.0, 0.0),
        (2.0, 0.5),
        (3.0, 0.5),
        (3.0, 0.0),
        (10.0, 0.0),
        (10.0, 1.0),
        (9.0, 1.0),
        (9.0, 2.0),
        (10.0, 2.0),
        (10.0, 3.0),
        (10.0, 8.0),
        (0.0, 8.0),
    ];
    let over = [
        1.5, 0.5, 2.5, 0.0, 0.0, 0.5, 0.5, 0.8, 1.5, 0.8, 0.5, 0.8, 0.5, 0.5,
    ];
    let walls = walls(&pts, &over.map(|o| (eave(45.0, 6.0 - o), o)));
    covers("plate 1/9/4055", &walls, 102.9 * R2, 0.75);
}

/// Walls of a pitch `low` up to `rise` above the eave and `high` above that.
fn broken(low: f64, high: f64, rise: f64, e: f64) -> Profile {
    let knot = |z: f64, pitch: f64| Knot {
        z,
        slope: 1.0 / tan(pitch),
    };
    Profile::new(vec![knot(e, low), knot(e + rise, high)]).unwrap()
}

/// Generated house 1575: `[0, 13.15] x [0, 9]` between a gable in the west
/// and a lower arm `[3.25, 21.05] x [3.4, 11.1]` with a gable in the east,
/// and a bay `[13.15, 15.45] x [0.55, 2.6]`. Every wall 61 degrees for 2.15 m
/// of rise, `r = 2.15 / tan 61` of plan, then 38; overhangs 0.95, gables 0.5;
/// eaves at 3.3, the lower arm's at 2.2. The bay's north side and the lower
/// arm's south wall, 0.8 m apart, face each other across a recess.
///
/// A plane `x` in from its eave line at 3.3 is level with one `f(x)` in from
/// its eave line at 2.2: `x + g`, `g = 1.1 / tan 61`, up to `a = 1.05 / tan
/// 61`, then `r + (x tan 61 - 1.05) / tan 38`. In the recess the bay's side
/// and the lower plane are level `m = (1.1 - g) / 2` in from the bay's eave.
///
/// Twice (`MODEL-017`, a recess closed over a lower roof), with `F(p, q)` the
/// integral of `f` from `p` to `q`:
/// - the bay's side from its wall to `m`, 2.3 wide (between valley and hip);
/// - the bay's end over the lower eave, `0.95 x 0.15`, and round the corner;
/// - the recess's back, carried on over the lower roof north of the recess,
///   from `3.55 - x` to `2.45 + f(x)`;
/// - the house's north eave over the lower arm's west one, `0.95²` less the
///   corner where the lower plane is the higher, and carried on over it.
///
/// Plan of the eave outline in strips from the south: `14.6 x 0.55 + 16.9 x
/// 2.85 + 22.05 x 7.5 + 19.25 x 2.1 = 261.995`. Of the whole plan the part
/// `steep` is below the break, face by face in the order of the walls.
#[test]
fn a_bay_beside_a_lower_arm_has_its_overhang_over_that_arms_roof() {
    let pts = [
        (0.0, 0.0),
        (13.15, 0.0),
        (13.15, 0.55),
        (15.45, 0.55),
        (15.45, 2.6),
        (13.15, 2.6),
        (13.15, 3.4),
        (21.05, 3.4),
        (21.05, 11.1),
        (3.25, 11.1),
        (3.25, 9.0),
        (0.0, 9.0),
    ];
    let (up, low) = (broken(61.0, 38.0, 2.15, 3.3), broken(61.0, 38.0, 2.15, 2.2));
    let mut defs = vec![(up, 0.95); 12];
    for w in [6, 8, 9] {
        defs[w].0 = low.clone();
    }
    defs[7] = (gable(), 0.5);
    defs[11] = (gable(), 0.5);

    let (t, u) = (tan(61.0), tan(38.0));
    let (r, a, g) = (2.15 / t, 1.05 / t, 1.1 / t);
    let m = (1.1 - g) / 2.0;
    // F(0, x), for x up to a and beyond it.
    let below = |x: f64| x * x / 2.0 + g * x;
    let from_0 = |x: f64| match x <= a {
        true => below(x),
        false => below(a) + (x - a) * (r + (x - a) * t / u / 2.0),
    };
    let f = |p: f64, q: f64| from_0(q) - from_0(p);
    // From p to q in from the back's eave line, its plane north of the bay's.
    let back = |p: f64, q: f64| f(p, q) + (q * q - p * p) / 2.0 - 1.1 * (q - p);
    let s = 1.1 - g;
    let twice = 2.3 * (0.95 - m)
        + 0.95 * 0.15
        + (0.95 * 0.95 - s * s) / 2.0
        + s * m / 2.0
        + back(m, 0.95)
        + (0.95 * 0.95 - (0.95 - g) * (0.95 - g) / 2.0)
        + (f(0.95 - g, 0.95) - 0.95 * g);
    let steep = r * (14.6 - r / 2.0) + 0.55 * r + 2.3 * r + (2.85 + g) * m + 3.95 * (r - m)
        - (r * r - m * m)
        + 2.3 * (r - m)
        + back(m, r)
        + 8.4 * (r - 0.15)
        + 6.1 * 0.15
        + r * (19.25 - r / 2.0)
        + r * (3.05 - r / 2.0)
        + 2.8 * r
        + f(0.0, r);
    let area = steep / cos(61.0) + (261.995 + twice - steep) / cos(38.0);
    covers("house 1575", &walls(&pts, &defs), area, twice);
}

/// Generated house 854: `[0, 10.3] x [0, 9.5]`, eaves at 3.85, with a wing
/// `[0, 6.35] x [9.5, 16.15]` to the north, eaves at 5.35 and a half-hip of
/// 54 degrees from 6.95; walls 67 degrees for 1.85 m of rise, `r = 1.85 / tan
/// 67` of plan, then 38; overhangs 1, gable and half-hip 0.15. In the north
/// wall beside the wing a notch `[7.75, 9.75] x [7.7, 9.5]`, just closed by
/// its sides' overhangs at one height: the roof is that of the house without
/// it, whatever the eave at its back (`MODEL-002`).
///
/// The wing's east overhang lies over the house's north plane, before the
/// wall `y = 9.5` and carried on past the wing's end (`MODEL-017`), as far as
/// it is above it: `x` in from its eave line down to `f(x)` in from that
/// plane's, `x + g`, `g = 1.5 / tan 67`, up to `a = 0.35 / tan 67`, `r + (x
/// tan 67 - 0.35) / tan 38` up to `r` and `x + 1.5 / tan 38` beyond. Twice is
/// the integral of `f` over its overhang, 0 to 1. The sweeps with the notch
/// had 0.774.
///
/// Plan of the eave outline: `11.45 x 11.5 + 8.35 x 5.8 = 180.105`. `steep`
/// is the plan below the break: south, west, the wing's west side and east
/// side (both less the corner `cut` that the half-hip takes off) and north.
/// `half` is the half-hip: a trapezoid up to the break, a triangle above.
#[test]
fn a_notch_beside_a_higher_wing_does_not_cut_the_roof_under_its_overhang() {
    let pts = [
        (0.0, 0.0),
        (10.3, 0.0),
        (10.3, 9.5),
        (9.75, 9.5),
        (9.75, 7.7),
        (7.75, 7.7),
        (7.75, 9.5),
        (6.35, 9.5),
        (6.35, 16.15),
        (0.0, 16.15),
        (0.0, 9.5),
    ];
    let house = |back: f64| {
        let (low, up) = (
            broken(67.0, 38.0, 1.85, 3.85),
            broken(67.0, 38.0, 1.85, 5.35),
        );
        let mut defs = vec![(low, 1.0); 11];
        defs[1] = (gable(), 0.15);
        defs[4].0 = broken(67.0, 38.0, 1.85, back);
        defs[7].0 = up.clone();
        defs[8] = (eave(54.0, 6.95), 0.15);
        defs[9].0 = up;
        let mut w = walls(&pts, &defs);
        w[8].eave_wall = false;
        w
    };
    let (t, u) = (tan(67.0), tan(38.0));
    let (r, a, g) = (1.85 / t, 0.35 / t, 1.5 / t);
    // The integral of f up to r, and on to 1.
    let to_r = a * a / 2.0 + g * a + (r - a) * (r + 0.75 / u);
    let twice = to_r + (1.0 - r) * ((1.0 + r) / 2.0 + 1.5 / u);
    // The half-hip: at 6.95 on its eave line, at the break `h` further in.
    let (from, h) = (1.6 / t, 0.25 / tan(54.0));
    let cut = (r - from) * h / 2.0;
    let top = 8.35 - 2.0 * r;
    let half = h * (8.35 - from - r) + top * top * u / tan(54.0) / 4.0;
    let steep = r * (11.45 - r / 2.0)
        + r * (10.5 - r / 2.0)
        + (6.8 * r - cut)
        + (5.8 * r + to_r - cut)
        + 4.1 * r;
    let flat = 180.105 + twice - steep - half;
    let area = steep / cos(67.0) + half / cos(54.0) + flat / cos(38.0);
    for back in [3.85, 3.84, 2.0] {
        covers(&format!("back at {back}"), &house(back), area, twice);
    }
}

/// Walls round the corners `(x, y, overhang of the wall from there)` of a
/// plate: 45 degrees, every plane at 6 on its wall line.
fn plate(corners: &[(f64, f64, f64)]) -> Vec<Wall> {
    let pts: Vec<_> = corners.iter().map(|c| (c.0, c.1)).collect();
    let defs: Vec<_> = corners
        .iter()
        .map(|c| (eave(45.0, 6.0 - c.2), c.2))
        .collect();
    walls(&pts, &defs)
}

/// Two plates the sweeps built in one hand (117.512 and 94.692) and refused
/// in the other (`MODEL-012`, `MODEL-017`).
///
/// 4/9/3995, eave outline `40 - 0.3 + 1 + 36.8 + 4.275 + 1 = 82.775`. Twice:
/// the south bay's west side `4 + x` over the south overhang `6 + y` where it
/// is above it, `0.25·0.4 - 0.25²/2`, and round the corner `0.25 x 1`; its
/// east side and front over it for `x < 2.5 - y`, `0.4²/2` beside the bay and
/// `(1.4² - 0.4²)/2` before it; in the west notch the north side's 0.4 over
/// the south side's plane, `0.5 x 0.4`: 1.49875.
///
/// 4/9/4236, eave outline `2.1 + 19.5 + 10.5 + 28.5 + 6.4875 = 67.0875`.
/// Twice: in the south notch the east side `x + 3.5` over the west side's
/// plane `8 - x`, `x` 2.25 to 2.5, 0.25; north of the west bay the house's
/// west plane `6 + x` over the bay's north one `11 - y`, `0.4 - 0.4²/2`;
/// south of it the house's plane with the eave at 4.5 over the bay's south
/// side `3 + y`, `y` 0.75 to 2, `0.25 x 1.25` and, round the corner, `1 x
/// 1.25 - 0.25²/2`; and the bay's west plane over the house's lower strip, `y`
/// from `3.25 + x` to 3, 0.5: 2.60125.
#[test]
fn two_plates_built_in_one_hand_only_are_one_roof_in_both() {
    let first = plate(&[
        (0.0, 0.0, 2.0),
        (2.0, 0.0, 0.25),
        (2.0, -0.4, 1.0),
        (2.5, -0.4, 1.5),
        (2.5, 0.0, 3.0),
        (3.5, 0.0, 2.0),
        (6.0, 0.0, 2.0),
        (6.0, 3.0, 0.4),
        (6.0, 8.0, 0.75),
        (4.0, 8.0, 1.0),
        (0.0, 8.0, 2.25),
        (0.0, 7.5, 0.4),
        (0.5, 7.5, 0.0),
        (0.5, 5.5, 2.0),
        (0.0, 5.5, 0.0),
    ]);
    covers("4/9/3995", &first, 84.27375 * R2, 1.49875);
    let second = plate(&[
        (0.0, 0.0, 0.0),
        (2.0, 0.0, 1.0),
        (2.0, 1.0, 0.0),
        (2.5, 1.0, 0.4),
        (2.5, 0.0, 1.5),
        (3.5, 0.0, 0.0),
        (8.0, 0.0, 0.25),
        (8.0, 6.0, 0.75),
        (0.0, 6.0, 0.4),
        (0.0, 5.0, 1.0),
        (-0.25, 5.0, 1.0),
        (-0.25, 3.0, 2.25),
        (0.0, 3.0, 2.25),
        (0.0, 2.0, 1.5),
    ]);
    covers("4/9/4236", &second, 69.68875 * R2, 2.60125);
}

/// Plate 4/9/2118: `[0, 6] x [0, 8]` with a wing `[1, 4] x [8, 8.5]` and a
/// notch `[0.5, 1.5] x [0, 1.5]`.
fn open_notch() -> Vec<(f64, f64, f64)> {
    vec![
        (0.0, 0.0, 3.0),
        (0.5, 0.0, 0.0),
        (0.5, 1.5, 0.0),
        (1.5, 1.5, 2.0),
        (1.5, 0.0, 0.5),
        (6.0, 0.0, 0.25),
        (6.0, 8.0, 0.5),
        (4.0, 8.0, 0.75),
        (4.0, 8.5, 2.0),
        (1.0, 8.5, 0.25),
        (1.0, 8.0, 0.0),
        (0.0, 8.0, 0.0),
        (0.0, 6.0, 0.75),
    ]
}

/// The eaves of the notch's sides are at 6 and 4: it is open, its west side
/// and back have eaves at 6 and the east side's plane `4.5 + x` roofs it, up
/// to a wall valley at 5 on the west one. By the definition (`MODEL-017`)
/// that plane's Corner zone west of the notch, `[-0.5, 0.5] x [-0.5, 0]`, is
/// cut off from it, so the plate is refused. The sweeps roof the notch over
/// with the house's planes: the plan and what is roofed twice are the same,
/// so at one pitch the area is, `102.000153`, and only the lines tell.
///
/// The definition's lines, by the planes `6 + x`, `6 + y`, `6.5 - x`, `4.5 +
/// y`, `4.5 + x`, `12 - x`, `14 - y` and the wing's `10 - x`, `14.5 - y`, `5 +
/// x`, in plan along `x`: hips 1, 0.25, 2.75, 2.75 and 0.75 round the notch,
/// 2.5, 3.25, 2, 0.5, 0.5 on the house and 2.25, 1.75 on the wing, 20.25; valleys
/// 0.25 and 2.25 from the notch, 2 and 1.5 from the wing, 6; ridges `1.5 + 1.5 +
/// 0.5 + 0.5`. The wall valleys are the plane at the notch's west side, 1.5
/// level, and at its back, 1 of plan, and the wing's overhangs beside it, 0.75
/// and 0.25. Eaves, piece by piece: 3 over the notch, its west side's 1.5 and
/// its back's 1 at 6 and 0.5 on `x = 0.5` where the plane `4.5 + x` ends at 5
/// above the cut-off piece; 26.5 round the house, 1.25 on `y = -3`, 5.25 on `y
/// = -0.5` from `x = 1`, 8.5 on `x = 6.25`, 1.75 on `y = 8.5`, 1 on `y = 8`, 2
/// on `x = 0` and 6.75 on `x = -0.75`; 6 round the wing, 1.25 on `x = 4.75`, 4
/// on `y = 10.5` and 0.75 on `x = 0.75`: 35.5.
#[test]
fn a_notch_roofed_over_is_not_the_definitions_roof_though_its_area_is() {
    let drawn = plate(&open_notch());
    let s3 = 3f64.sqrt();
    let sum = |r: &Roof| lengths(r, false);
    let swept = roof_with(&drawn, Path::Sweep).unwrap();
    let defined = roof_with(&drawn, Path::Undecided).unwrap();
    assert!((swept.area() - defined.area()).abs() <= 1e-6);
    assert!((swept.under_overhangs - defined.under_overhangs).abs() <= 1e-6);
    for (kind, want) in [
        ("Eave", 35.5),
        ("Hip", 20.25 * s3),
        ("Valley", 6.0 * s3),
        ("Ridge", 4.0),
        ("WallValley", 1.5 + 2.0 * R2),
    ] {
        let got = sum(&defined)[kind];
        assert!(
            (got - want).abs() <= 1e-6,
            "{kind} {got:.6}, by hand {want:.6}"
        );
        assert!((sum(&swept)[kind] - want).abs() > 1.0, "{kind}");
    }
    refused("4/9/2118", &drawn);
}

/// Asserts that the walls are refused in every pose because the definition
/// leaves a piece of an overhang without roof.
fn refused(name: &str, walls: &[Wall]) {
    let why = "the roof outside the walls leaves a piece of an overhang without roof";
    for (pose, w, _) in poses(walls) {
        match tectora_roof::roof(&w) {
            Err(RoofError::NotCovered(x)) if x.text() == why => {}
            other => panic!("{name}, {pose}: {:?}", other.map(|r| r.area())),
        }
    }
}

/// The plate above with a second notch `[5, 6] x [5, 6]` in its east wall,
/// closed between level eaves. The walls with that one filled are the plate
/// above, so the roof is refused as it is; the sweeps' roof of the walls as
/// drawn, which has the first notch roofed over, does not stand in for it.
#[test]
fn a_filled_recess_beside_an_open_one_is_refused_with_it() {
    let mut corners = open_notch();
    corners.splice(
        6..6,
        [
            (6.0, 5.0, 0.5),
            (5.0, 5.0, 0.0),
            (5.0, 6.0, 0.5),
            (6.0, 6.0, 0.25),
        ],
    );
    let drawn = plate(&corners);
    let swept = roof_with(&drawn, Path::Sweep).unwrap();
    assert!((swept.area() - 102.000153).abs() <= 1e-6);
    refused("4/9/2118 with a level notch", &drawn);
}

/// Walls round `corners` with one overhang: the eave and pitch of the wall
/// from each corner, `true` for a gable, whose half-hip these then are.
fn with_half_hips(over: f64, corners: &[(f64, f64, f64, f64, bool)]) -> Vec<Wall> {
    let pts: Vec<_> = corners.iter().map(|c| (c.0, c.1)).collect();
    let defs: Vec<_> = corners
        .iter()
        .map(|c| match c.3 {
            90.0 => (gable(), over),
            pitch => (eave(pitch, c.2), over),
        })
        .collect();
    let mut out = walls(&pts, &defs);
    for (w, c) in out.iter_mut().zip(corners) {
        w.eave_wall = !c.4;
    }
    out
}

/// The area of a strip from width `a` to width `b`, `along` long.
fn strip(a: f64, b: f64, along: f64) -> f64 {
    (a + b) / 2.0 * along
}

/// Generated house 18685: `[0, 8.7] x [0, 9.6]` with gables in the west, a
/// bay `[8.7, 11.25] x [0.85, 5.5]` and a wing `[4, 12.45] x [6.1, 15.1]` in
/// the east, the recess of 0.6 between bay and wing closed by level eaves. 55
/// degrees, eaves 4.2, overhangs 0.85; the bay's end is a gable with a half-hip
/// of 66 degrees at 6.75. With the recess filled that gable meets the wing's
/// south wall at the inside corner `(11.25, 6.1)`.
///
/// Outside the walls the half-hip is an eave wall with its eave at 6.75
/// (`MODEL-017`, H2). So the wing's south plane, `4.2 + (y - 5.25) tan 55`,
/// runs under its overhang to the wall `x = 11.25`, and the half-hip's plane
/// `6.75 + (12.1 - x) tan 66` goes on over it, from the eave line `y = 5.25` to
/// where they are level: `(2.55 + (12.1 - x) tan 66) / tan 55` of plan, 1.7855
/// at `x = 12.1` and 3.1223 at 11.25, 2.085835 in all, roofed twice. Once is
/// the eave outline, `10.4 x 0.85 + 12.95 x 5.25 + 14.15 x 5.2 + 10.15 x 5.5 =
/// 206.2325`. The half-hip's plane lies between the bay's south plane and the
/// wing's south plane, 5.25 apart, up to the wing's ridge `y = 10.6`, from
/// there the wing's north plane, to the ridge with the wing's west plane.
#[test]
fn a_half_hip_at_an_inside_corner_has_its_overhang_over_the_wings_roof() {
    let (e, p, h) = (4.2, 55.0, 6.75);
    let corners = [
        (0.0, 0.0, e, p, false),
        (8.7, 0.0, e, p, false),
        (8.7, 0.85, e, p, false),
        (11.25, 0.85, h, 66.0, true),
        (11.25, 5.5, e, p, false),
        (8.7, 5.5, e, p, false),
        (8.7, 6.1, e, p, false),
        (12.45, 6.1, 0.0, 90.0, true),
        (12.45, 15.1, e, p, false),
        (4.0, 15.1, e, p, false),
        (4.0, 9.6, e, p, false),
        (0.0, 9.6, 0.0, 90.0, true),
    ];
    let (t, s) = (tan(p), tan(66.0));
    let level = |x: f64| (h - e + (12.1 - x) * s) / t;
    let twice = strip(level(12.1), level(11.25), 0.85);
    let once = 10.4 * 0.85 + 12.95 * 5.25 + 14.15 * 5.2 + 10.15 * 5.5;
    // Where the half-hip's plane is as high as the wing's ridge, and where it
    // meets the wing's west plane, `4.2 + (x - 3.15) tan 55`.
    let at_ridge = 12.1 - (e + 5.35 * t - h) / s;
    let top = (h - e + 12.1 * s + 3.15 * t) / (s + t);
    let steep = 5.25 * (12.1 - at_ridge) + strip(5.25, 15.95 - 2.0 * level(top), at_ridge - top);
    let area = (once + twice - steep) / cos(p) + steep / cos(66.0);
    assert!((area - 373.345396).abs() < 1e-6, "{area}");
    let drawn = with_half_hips(0.85, &corners);
    covers("house 18685", &drawn, area, twice);
}

/// Generated house 14435: `[0, 16.25] x [0, 6.55]` with a half-hip of 34
/// degrees at 3.9 in the east and a wing `[0, 9.75] x [6.55, 13.2]` in the
/// north, a corner `[8.7, 9.75] x [12.5, 13.2]` left out of it. 22 degrees,
/// overhangs 0.55, eaves 2.9 and in the wing's west and at that corner 1.75;
/// the wing's east wall is a gable with a half-hip of 34 degrees at 3.55, its
/// north one with one of 41 at 3.05. The recess `[8.7, 9.75] x [6.55, 7.15]`
/// between the house's north wall and that gable is closed by level eaves, so
/// filled the gable meets the north wall at the inside corner `(9.75, 6.55)`.
///
/// The outline is `17.35 x 7.65 + 10.85 x 5.95 + 9.8 x 0.7 = 204.145`. Twice:
/// - the half-hip's overhang over the house's north plane `2.9 + (7.1 - y) tan
///   22`, from `y = 7.1` to where they are level, `(0.65 + (10.3 - x) tan 34) /
///   tan 22` further south, 1.609 at `x = 10.3` and 2.527 at 9.75: 1.137351;
/// - the overhang of the wall `y = 12.5` over the plane of the corner's west
///   side, 1.15 lower, to where that is level: `1.15 / tan 22` in from its eave
///   line at `y = 13.05` and 0.55 more at 12.5: 1.716742.
///
/// The half-hip's plane, `u` in from its eave line, lies between the planes of
/// the wall `y = 12.5` and the house's north wall, 5.95 apart, until it is as
/// high as the house's ridge `y = 3.275`; then the house's south plane bounds
/// it, up to the line `y = 6.55`, and that line, up to the wing's west plane.
#[test]
fn a_half_hip_over_a_lower_eave_runs_to_the_valley_with_its_roof() {
    let (e, l, p) = (2.9, 1.75, 22.0);
    let corners = [
        (0.0, 0.0, e, p, false),
        (16.25, 0.0, 3.9, 34.0, true),
        (16.25, 6.55, e, p, false),
        (8.7, 6.55, l, p, false),
        (8.7, 7.15, e, p, false),
        (9.75, 7.15, 3.55, 34.0, true),
        (9.75, 12.5, e, p, false),
        (8.7, 12.5, l, p, false),
        (8.7, 13.2, 3.05, 41.0, true),
        (0.0, 13.2, l, p, false),
        (0.0, 6.55, e, p, false),
    ];
    let (t, s, n) = (tan(p), tan(34.0), tan(41.0));
    let level = |u: f64| (0.65 + u * s) / t;
    let low = 1.15 / t;
    let twice = strip(level(0.0), level(0.55), 0.55) + strip(low, low + 0.55, 0.55);
    let once = 17.35 * 7.65 + 10.85 * 5.95 + 9.8 * 0.7;
    // As high as the house's ridge, its south plane at `y = 6.55`, and the
    // wing's west plane `1.75 + (x + 0.55) tan 22`.
    let ridge = (3.825 * t - 0.65) / s;
    let line = (7.1 * t - 0.65) / s;
    let west = (l - 3.55 + 10.85 * t) / (s + t);
    let north = |u: f64| 13.05 - level(u);
    let south = |u: f64| level(u) - 0.55;
    let half_hip = 5.95 * ridge
        + strip(5.95, north(line) - south(line), line - ridge)
        + strip(north(line) - 6.55, north(west) - 6.55, west - line);
    // The two other half-hips are triangles: half their eaves, `1 / tan 22` from
    // the corners in the east and `1.3 / tan 22` in the north, and their height
    // to the ridge between their neighbours.
    let east = (7.65 / 2.0 - 1.0 / t) * (3.825 * t - 1.0) / s;
    let gabled = (4.9 - 1.3 / t) * (4.9 * t - 1.3) / n;
    let area = (once + twice - half_hip - east - gabled) / cos(p)
        + (half_hip + east) / cos(34.0)
        + gabled / cos(41.0);
    assert!((area - 225.381213).abs() < 1e-6, "{area}");
    let drawn = with_half_hips(0.55, &corners);
    covers("house 14435", &drawn, area, twice);
}

/// Asserts the lengths of the kinds of line in `want` in every pose.
fn lines_are(name: &str, walls: &[Wall], want: &[(&str, f64)]) {
    for (pose, w, mirrored) in poses(walls) {
        let r = tectora_roof::roof(&w).unwrap_or_else(|e| panic!("{name}, {pose}: {e:?}"));
        let got = lengths(&r, mirrored);
        for (kind, v) in want {
            let l = got.get(*kind).copied().unwrap_or(0.0);
            assert!(
                (l - v).abs() <= 1e-6,
                "{name}, {pose}: {kind} {l:.6}, by hand {v:.6}"
            );
        }
    }
}

/// The plan area inside the corners `p`.
fn plan(p: &[(f64, f64)]) -> f64 {
    let n = p.len();
    let twice: f64 = (0..n)
        .map(|i| p[i].0 * p[(i + 1) % n].1 - p[(i + 1) % n].0 * p[i].1)
        .sum();
    twice.abs() / 2.0
}

/// Generated house 8574 (`MODEL-017`, a half-hip at an inside corner; the
/// gable stands on its wall line inside the walls, `MODEL-008`). 41 degrees
/// from 3.75, overhangs 1; the wall `x = 0` a gable, the wall `y = 2.05` a
/// gable with a half-hip of 49 degrees at 5.3. The recess `[9.95, 10.9] x
/// [2.05, 2.8]` is closed by level eaves, so filled the walls are `(0,0)
/// (9.95,0) (9.95,2.05) (15.35,2.05) (15.35,2.8) (17.55,2.8) (17.55,9.7)
/// (6.9,9.7) (6.9,6.3) (0,6.3)`.
///
/// Once is the eave outline, `11.95 x 8.3` in the west, `5.4 x 9.65` and `2.2 x
/// 8.9` in the east and `5.05 x 3.4` in the north, 188.045.
///
/// Planes, `t = tan 41`, `s = tan 49`: south `P0 = 3.75 + (y + 1) t`, the
/// wall `x = 9.95` `P1 = 3.75 + (10.95 - x) t`, the half-hip `Ph = 5.3 + (y -
/// 1.05) s`, the wall `x = 15.35` `P5 = 3.75 + (16.35 - x) t`, the two north
/// planes `P10 = 3.75 + (7.3 - y) t` and `P8 = 3.75 + (10.7 - y) t` with the
/// west plane between them, `P9 = 3.75 + (x - 5.9) t`.
///
/// The hip of `P0` and `P1`, `x + y = 9.95`, gets to the gable's wall line `y =
/// 2.05` at `x = 7.9` at 6.4013. `Ph` is over that line only from `5.3 + s =
/// 6.4504`, so `P0` arrives while the gable is still upright and becomes a
/// plane higher up: an upright step square to both on `x = 7.9` (`MODEL-008`,
/// first case). So the half-hip's plane has the corners
/// - `(xw, 1.05)` and `(xe, 1.05)`, where `P1` and `P5` are at 5.3, `1.55 / t`
///   in from 10.95 and 16.35;
/// - `(11.125, yt)`, where `P5` and `P9` are level and `Ph` meets them;
/// - `(xv, yr)`, `Ph = P10` on `y = yr`, to their valley `P9 = P10`;
/// - `(7.9, yr)` and `(7.9, y0)` on the step, `y0` where `Ph = P0`;
/// - `(x0, y0)`, where `P0`, `P1` and `Ph` meet, `x0 = 9.95 - y0`.
///
/// Twice: `Ph` over `P1` and `P0` south of the gable's wall line, `[7.9,
/// 10.95] x [1.05, 2.05]` less what is west of `Ph`'s lower end.
///
/// The hips at one pitch run `4.45` and `4.45` (east), `5.225` and `0.775`
/// (north body and to its ridge `x = 11.125`) and `3.05` (`P0` and `P1`) along
/// `x`, the valleys `4.45` at `(16.35, 1.8)` and `xv - 5.9`.
#[test]
fn a_plane_gets_to_a_half_hips_wall_before_the_half_hip_starts() {
    let (e, h, p) = (3.75, 5.3, 41.0);
    let corners = [
        (0.0, 0.0, e, p, false),
        (9.95, 0.0, e, p, false),
        (9.95, 2.8, e, p, false),
        (10.9, 2.8, e, p, false),
        (10.9, 2.05, h, 49.0, true),
        (15.35, 2.05, e, p, false),
        (15.35, 2.8, e, p, false),
        (17.55, 2.8, e, p, false),
        (17.55, 9.7, e, p, false),
        (6.9, 9.7, e, p, false),
        (6.9, 6.3, e, p, false),
        (0.0, 6.3, 0.0, 90.0, true),
    ];
    let (t, s) = (tan(p), tan(49.0));
    let half_hip = |y: f64| h + (y - 1.05) * s;
    let step = 9.95 - 2.05;
    assert!(e + 3.05 * t < half_hip(2.05));
    let (xw, xe) = (10.95 - (h - e) / t, 16.35 - (h - e) / t);
    let yt = 1.05 + (e + 5.225 * t - h) / s;
    let yr = (e + 7.3 * t - h + 1.05 * s) / (s + t);
    let xv = 13.2 - yr;
    let y0 = (h - 1.05 * s - e - t) / (t - s);
    let x0 = 9.95 - y0;
    let steep = plan(&[
        (xw, 1.05),
        (xe, 1.05),
        (11.125, yt),
        (xv, yr),
        (step, yr),
        (step, y0),
        (x0, y0),
    ]);
    let once = 11.95 * 8.3 + 5.4 * 9.65 + 2.2 * 8.9 + 5.05 * 3.4;
    let twice = 3.05 - strip(xw - step, x0 - step, y0 - 1.05);
    let area = (once + twice - steep) / cos(p) + steep / cos(49.0);
    assert!((once - 188.045).abs() < 1e-9 && (area - 254.484351).abs() < 1e-6);
    let drawn = with_half_hips(1.0, &corners);
    covers("house 8574", &drawn, area, twice);
    // A line at one pitch, by its plan along `x`, and one on the half-hip.
    let level = |along: f64| along * (2.0 + t * t).sqrt();
    let on = |a: (f64, f64), b: (f64, f64)| {
        ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2) + (half_hip(a.1) - half_hip(b.1)).powi(2)).sqrt()
    };
    let hips = level(4.45 + 4.45 + 5.225 + 0.775 + 3.05)
        + on((xe, 1.05), (11.125, yt))
        + on((xv, yr), (11.125, yt));
    let valleys = level(4.45 + xv - 5.9) + (x0 - step) + on((x0, y0), (xw, 1.05));
    let ridges = (step + 1.0) + (xv - step) + 2.2 + (5.475 - yt);
    let eaves = 11.95 + 3.05 + (xe - xw) + 0.75 + 2.2 + 8.9 + 12.65 + 3.4 + 6.9;
    let want = [
        ("Hip", hips),
        ("Valley", valleys),
        ("Ridge", ridges),
        ("Eave", eaves),
    ];
    lines_are("house 8574", &drawn, &want);
}

/// Generated house 12572 (`MODEL-017`, `MODEL-008`, as house 8574). 36 degrees
/// from 4.6, overhangs 0.55; the wall `y = 0.3` is a gable with a half-hip of
/// 53 degrees at 5.45 and an overhang of 0.35. The recess `[11.45, 12.15] x
/// [0.3, 1.8]` is closed by level eaves, so filled the walls are `(0,0)
/// (11.45,0) (11.45,0.3) (15.4,0.3) (15.4,1.8) (16.2,1.8) (16.2,8.9)
/// (4.35,8.9) (4.35,6.1) (0,6.1)`.
///
/// Once is the eave outline, `12.55 x 7.2` in the west, `3.95 x 9.5` and `0.8 x
/// 8.2` in the east and `8.2 x 2.8` in the north, 157.405.
///
/// The hip of the south plane `4.6 + (y + 0.55) t` and that of the wall `x =
/// 11.45`, `t = tan 36`, gets to the gable's wall line at `x = 11.15`, at
/// `4.6 + 0.85 t = 5.2176`; the half-hip's plane `5.45 + (y + 0.05) s`, `s = tan 53`,
/// is over that line only from 5.9145. So a step stands on `x = 11.15`, and
/// the half-hip's plane is the triangle between it, its eave `y = -0.05` to
/// `xe`, where the plane of the wall `x = 15.4`, `4.6 + (15.95 - x) t`, is at
/// 5.45, and the hip with that plane, which ends on the step at `yt`. Above
/// `yt` that plane ends on the step in a shed top, to its ridge height at `y =
/// 4.25`, where the south plane is as high. Twice: `[11.15, 12] x [-0.05,
/// 0.3]`, the overhang over the two lower planes.
///
/// The hips at one pitch run 3.6 and 3.6 (west), 0.85, 1.4, 0.2 and 0.9
/// (along the middle), 5 (north-west), 4.1 and 4.1 (east) along `x`; the
/// valleys 3.6 and 4.1; the ridges are 4.35 on `y = 3.05`, 2.15 on `y = 4.45`
/// and 0.8 on `y = 5.35`.
#[test]
fn a_half_hips_plane_ends_on_the_step_where_the_plane_beside_it_arrived() {
    let (e, h, p) = (4.6, 5.45, 36.0);
    let corners = [
        (0.0, 0.0, e, p, false),
        (11.45, 0.0, e, p, false),
        (11.45, 1.8, e, p, false),
        (12.15, 1.8, e, p, false),
        (12.15, 0.3, h, 53.0, true),
        (15.4, 0.3, e, p, false),
        (15.4, 1.8, e, p, false),
        (16.2, 1.8, e, p, false),
        (16.2, 8.9, e, p, false),
        (4.35, 8.9, e, p, false),
        (4.35, 6.1, e, p, false),
        (0.0, 6.1, e, p, false),
    ];
    let (t, s) = (tan(p), tan(53.0));
    let step = 11.45 - 0.3;
    assert!(e + 0.85 * t < h + 0.35 * s);
    let xe = 15.95 - (h - e) / t;
    let up = (e + (15.95 - step) * t - h) / s;
    let yt = up - 0.05;
    let steep = (xe - step) * up / 2.0;
    let once = 12.55 * 7.2 + 3.95 * 9.5 + 0.8 * 8.2 + 8.2 * 2.8;
    let twice = 0.85 * 0.35;
    let area = (once + twice - steep) / cos(p) + steep / cos(53.0);
    assert!((once - 157.405).abs() < 1e-9 && (area - 196.466157).abs() < 1e-6);
    let mut drawn = with_half_hips(0.55, &corners);
    drawn[4].overhang = 0.35;
    covers("house 12572", &drawn, area, twice);
    let level = |along: f64| along * (2.0 + t * t).sqrt();
    let hip = ((xe - step).powi(2) + up * up * (1.0 + s * s)).sqrt();
    let round = 1.3 + 0.8 + 8.2 + 12.95 + 2.8 + 4.35 + 7.2 + 12.55 + 0.85;
    let want = [
        (
            "Hip",
            level(3.6 + 3.6 + 0.85 + 1.4 + 0.2 + 0.9 + 5.0 + 4.1 + 4.1) + hip,
        ),
        ("Valley", level(3.6 + 4.1)),
        ("Ridge", 4.35 + 2.15 + 0.8),
        ("ShedTop", 4.25 - yt),
        ("Eave", round + (xe - step)),
    ];
    lines_are("house 12572", &drawn, &want);
}

/// Generated house 257: a body `[0, 12.75] x [0, 9.25]` with gables in the
/// west, a wing `[4.9, 12.75] x [9.25, 13.55]` in the north with a gable in the
/// west and a body `[6.5, 19.05] x [5.55, 15.05]` in the east. 19 degrees,
/// overhangs 0.8, eaves 5.95 and on the east body 5.55. The recess `[4.9, 6.5]
/// x [9.25, 9.9]` is closed between level eaves, so filled the wing's gable
/// meets the wall `y = 9.25` at the inside corner `(4.9, 9.25)`.
///
/// Planes, `t = tan 19`: the body's south `S = 5.95 + (y + 0.8) t`, north `N =
/// 5.95 + (10.05 - y) t` and east `E = 5.95 + (13.55 - x) t`; the wing's north
/// `W = 5.95 + (14.35 - y) t`; the east body's south `5.55 + (y - 4.75) t` and
/// west `5.55 + (x - 5.7) t`, both 0.4 lower, `d = 0.4 / t` of plan.
///
/// `W` ends in its verge over the gable's eave line `x = 4.1`, from its eave
/// at `y = 14.35` to its ridge with `S` at `y = 6.775`, and `S` from there to
/// the ridge with `N` at `y = 4.625`. `N` has the eave of `W`, so it does not
/// run in under it (`MODEL-017`, rule 1): it ends on `x = 4.1` too, `4.3 t`
/// lower, all along from its eave `y = 10.05` to 4.625. That side is the foot of
/// the step, a wall valley of 5.425 of plan, also behind `y = 9.25`, inside the
/// walls.
///
/// Once is the eave outline, `14.35 x 10.85` and `6.3 x 11.1`, `1.6 x 4.3` and
/// `7.85 x 5.8` north of it. Twice: `E` and `W` over the lower planes of the east
/// body, 0.8 wide from its eave line to where they are level, `d` in at the
/// eave and `d + 0.8` at the wall, each with a wall valley as long under it.
///
/// Lines: the wing's ridge with the east body's south plane is on `y = r`, `r =
/// (19.1 + d) / 2`; the valleys of the lower planes run to it from `(13.55,
/// 4.75 + d)` and `(5.7 + d, 14.35)`. Hips: three of 5.55 along `x` on the east
/// body and `10.3 - r` between the ridges, `S` and `E` 7.575 to the wing's
/// ridge, `E` and `W` from there to `y = r`. The ridges run on `y = 4.625`, 6.775,
/// `r` (from `x = 18.3 + d - r` to `20.05 + d - r`) and 10.3.
#[test]
fn a_wall_that_ends_under_a_gables_verge_has_its_foot_named_inside_the_walls() {
    let (h, l, p) = (5.95, 5.55, 19.0);
    let corners = [
        (0.0, 0.0, h, p, false),
        (12.75, 0.0, h, p, false),
        (12.75, 5.55, l, p, false),
        (19.05, 5.55, l, p, false),
        (19.05, 15.05, l, p, false),
        (6.5, 15.05, l, p, false),
        (6.5, 13.55, h, p, false),
        (4.9, 13.55, 0.0, 90.0, true),
        (4.9, 9.9, h, p, false),
        (6.5, 9.9, l, p, false),
        (6.5, 9.25, h, p, false),
        (0.0, 9.25, 0.0, 90.0, true),
    ];
    let drawn = with_half_hips(0.8, &corners);
    let t = tan(p);
    let d = 0.4 / t;
    let once = 14.35 * 10.85 + 6.3 * 11.1 + 1.6 * 4.3 + 7.85 * 5.8;
    let twice = 2.0 * strip(d, d + 0.8, 0.8);
    let area = (once + twice) / cos(p);
    assert!((area - 296.700882).abs() < 1e-6, "{area}");
    covers("house 257", &drawn, area, twice);
    let r = (19.1 + d) / 2.0;
    let level = |along: f64| along * (2.0 + t * t).sqrt();
    let up = |along: f64| along / cos(p);
    let want = [
        ("WallValley", up(5.425 + 2.0 * (d + 0.8))),
        ("VergeRight", up(7.575 + 5.425)),
        ("VergeLeft", up(2.15 + 5.425)),
        ("Hip", level(3.0 * 5.55 + (10.3 - r) + 7.575 + (r - 6.775))),
        ("Valley", level(2.0 * (14.35 - r))),
        ("Ridge", 4.9 + 1.875 + 1.75 + 3.05),
        (
            "Eave",
            2.3 + 1.6 + 4.9 + 14.35 + 5.55 + 7.1 + 11.1 + 14.15 + 2.0 * d,
        ),
        ("Break", 0.0),
        ("ShedTop", 0.0),
        ("VergeOblique", 0.0),
    ];
    lines_are("house 257", &drawn, &want);
}

/// House 257 with its recess drawn filled, and the eave of the body's north
/// wall `y = 9.25` at `low`. The gable stands on its wall line `x = 4.9`
/// (`MODEL-017`), its verge is on `x = 4.1`. At 5.95 the wall's plane has the
/// eave of the planes over the gable and ends under the verge, as above. At
/// 5.55 their eave is higher (rule 1), and it runs on to the gable's wall: 0.8
/// wide from its eave `y = 10.05` to its ridge with the body's south plane,
/// where `5.55 + (10.05 - y) t = 5.95 + (y + 0.8) t`, `y = (9.25 - d) / 2`, all
/// roofed twice, and as long a wall valley.
#[test]
fn a_lower_wall_runs_under_a_gables_verge_and_a_level_one_ends_there() {
    let (h, l, p) = (5.95, 5.55, 19.0);
    let t = tan(p);
    let d = 0.4 / t;
    let once = 14.35 * 10.85 + 6.3 * 11.1 + 1.6 * 4.3 + 7.85 * 5.8;
    let beside = 2.0 * strip(d, d + 0.8, 0.8);
    let ridge = (9.25 - d) / 2.0;
    for (low, under, foot) in [
        (h, 0.0, 10.05 - 4.625),
        (l, 0.8 * (10.05 - ridge), 10.05 - ridge),
    ] {
        let corners = [
            (0.0, 0.0, h, p, false),
            (12.75, 0.0, h, p, false),
            (12.75, 5.55, l, p, false),
            (19.05, 5.55, l, p, false),
            (19.05, 15.05, l, p, false),
            (6.5, 15.05, l, p, false),
            (6.5, 13.55, h, p, false),
            (4.9, 13.55, 0.0, 90.0, true),
            (4.9, 9.25, low, p, false),
            (0.0, 9.25, 0.0, 90.0, true),
        ];
        let name = format!("house 257 with the wall at {low}");
        let drawn = with_half_hips(0.8, &corners);
        let twice = beside + under;
        covers(&name, &drawn, (once + twice) / cos(p), twice);
        let foot = ("WallValley", (foot + 2.0 * (d + 0.8)) / cos(p));
        lines_are(&name, &drawn, &[foot]);
    }
}
