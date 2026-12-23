//! Recesses that the overhangs of their sides close beside a lower roof
//! (`MODEL-002`, `MODEL-017`): the overhang of a higher side over the lower
//! roof on the other side, and a recess between level eaves filled whatever
//! eave stands at its back. Figures by hand, 45 degrees everywhere.
mod common;

use common::*;
use std::collections::BTreeMap;
use tectora_roof::{Roof, V2, Wall};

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
