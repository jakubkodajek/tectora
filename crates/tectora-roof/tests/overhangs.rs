//! MODEL-017 on outlines that are not one of the closed forms of
//! `closed_forms.rs`: eaves at two heights with overhangs round inside
//! and outside corners. The expected values are derived by hand in the
//! comment of each test.

mod common;

use common::*;
use tectora_roof::LineKind::*;
use tectora_roof::testing::{Path, roof_with};
use tectora_roof::{Knot, Profile, Roof, V2, Wall, roof};

/// The plan area of the faces, of the eave outline, and whether every
/// corner of a face is inside the outline's bounding box.
fn plan(r: &Roof) -> (f64, f64) {
    let faces: f64 = r
        .faces
        .iter()
        .map(|f| {
            let n = f.polygon.len();
            0.5 * (0..n)
                .map(|i| {
                    let (a, b) = (f.polygon[i], f.polygon[(i + 1) % n]);
                    a[0] * b[1] - a[1] * b[0]
                })
                .sum::<f64>()
        })
        .sum();
    let n = r.outline.len();
    let outline = 0.5
        * (0..n)
            .map(|i| {
                let (a, b) = (r.outline[i], r.outline[(i + 1) % n]);
                a.x * b.y - a.y * b.x
            })
            .sum::<f64>();
    (faces, outline)
}

/// A main block `[0, 10] x [0, 8]` with 45° eaves at 3 on its long sides
/// and gables on `x = 0` and `x = 10`, the overhang 0.5 all round, and a
/// lower wing `[-6, 0] x [2, 6]` with 45° eaves at 1 (overhang 0.5) and a
/// gable without an overhang at its west end.
///
/// The main roof is two planes 11 long and 4.5 wide in plan: eaves 22,
/// ridge 11, four verges of `4.5·√2`. The wing's planes are 2.5 wide and
/// their ridge is at 3.5, below the main verge everywhere over the wing
/// (the main planes are at 5 and more there). So the wing runs on under
/// the verge's overhang to the gable wall `x = 0`, 6 long: eaves 12,
/// ridge 6, two verges of `2.5·√2` at its west end and two abutments of
/// `2.5·√2` at the wall. Roofed twice is the strip `0.5 x 5` between the
/// gable wall and the main verge. No hip and no valley anywhere.
#[test]
fn a_wing_runs_under_the_verge_of_the_gable_it_meets() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 8.0),
        (0.0, 8.0),
        (0.0, 6.0),
        (-6.0, 6.0),
        (-6.0, 2.0),
        (0.0, 2.0),
    ];
    let defs = [
        (eave(45.0, 3.0), 0.5),
        (gable(), 0.5),
        (eave(45.0, 3.0), 0.5),
        (gable(), 0.5),
        (eave(45.0, 1.0), 0.5),
        (gable(), 0.0),
        (eave(45.0, 1.0), 0.5),
        (gable(), 0.5),
    ];
    let roof = build(&pts, &defs).unwrap();
    let s = 2f64.sqrt();
    let mut k = Case::new("wing under a verge".into());
    k.len(&roof, Eave, 34.0);
    k.len(&roof, Ridge, 17.0);
    k.len(&roof, WallValley, 5.0 * s);
    k.eq(
        "verges",
        roof.length(VergeLeft) + roof.length(VergeRight),
        23.0 * s,
    );
    k.only(&roof, &[Eave, Ridge, WallValley, VergeLeft, VergeRight]);
    k.eq("area", roof.area(), 129.0 * s);
    k.eq("roofed twice", roof.under_overhangs, 2.5);
    k.eq("top z", max_z(&roof), 7.5);
    let mut r = Report::default();
    r.add(k);
    r.finish("a_wing_runs_under_the_verge_of_the_gable_it_meets");
}

/// An L `(0,0) (10,0) (10,5) (5,5) (5,10) (0,10)`, every wall a 45° eave
/// with the overhang 0.5, at 1 except wall 3 on `x = 5`, at 2. That wall
/// runs from the inside corner `(5, 5)` to the outside corner `(5, 10)`.
///
/// At the inside corner the plane of wall 2 (eave line `y = 5.5`, rising
/// south) is the lower one. It runs under wall 3's overhang to the wall
/// line `x = 5` and ends there in an abutment from its eave to where it
/// is as high as wall 3's plane over the wall line, 2.5: 1.5 in plan,
/// `1.5·√2` long. The valley of the two planes starts on wall 3's eave
/// line where plane 2 is at 2, at `(5.5, 4.5)`. Roofed twice is the strip
/// `x 5..5.5` from the valley `y = x - 1` to `y = 5.5`: `0.5·(1.5 + 1)/2`.
/// At the outside corner the plane of wall 4 (eave line `y = 10.5`) is
/// the lower one: it passes over wall 3 and ends in a verge on that
/// wall's eave line from `y = 10.5` to where it is at 2, `y = 9.5`: `√2`.
///
/// Eaves: walls 0 and 5 are 11, wall 1 is 6, wall 2 runs from 10.5 to the
/// wall line 5 (5.5), wall 3 from 4.5 to 9.5 (5), wall 4 from -0.5 to 5.5
/// (6). Every plane is at 45°, so the area is the plan of the eave
/// outline, 96, and of what is roofed twice, over `cos 45°`.
#[test]
fn a_higher_eave_between_an_inside_and_an_outside_corner() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 5.0),
        (5.0, 5.0),
        (5.0, 10.0),
        (0.0, 10.0),
    ];
    let low = (eave(45.0, 1.0), 0.5);
    let defs = [
        low.clone(),
        low.clone(),
        low.clone(),
        (eave(45.0, 2.0), 0.5),
        low.clone(),
        low,
    ];
    let roof = build(&pts, &defs).unwrap();
    let s = 2f64.sqrt();
    let mut k = Case::new("higher eave on an L".into());
    k.len(&roof, Eave, 44.5);
    k.len(&roof, WallValley, 1.5 * s);
    k.eq(
        "verges",
        roof.length(VergeLeft) + roof.length(VergeRight) + roof.length(VergeOblique),
        s,
    );
    k.only(
        &roof,
        &[Eave, Ridge, Hip, Valley, WallValley, VergeLeft, VergeRight],
    );
    k.eq("area", roof.area(), 96.625 * s);
    k.eq("roofed twice", roof.under_overhangs, 0.625);
    let mut r = Report::default();
    r.add(k);
    r.finish("a_higher_eave_between_an_inside_and_an_outside_corner");
}

/// A block `[0, 10] x [0, 8]` with a notch `[3, 6] x [0, 2]` in its south
/// side, every wall a 45° eave with the overhang 0.5, at 1 except the
/// notch's back wall 2 on `y = 2` and its side wall 3 on `x = 6`, at 2.
///
/// Walls 2 and 3 meet at an inside corner with their eaves at one height:
/// neither runs under the other, their valley starts at the corner of the
/// eave outline `(5.5, 1.5)`. At the other inside corner `(3, 2)` wall 1
/// is the lower one: its plane (eave line `x = 3.5`, rising west) runs
/// under wall 2's overhang to the wall line `y = 2` and ends there in an
/// abutment 1.5 in plan, `1.5·√2` long; roofed twice is `0.625` as on the
/// L above. At the outside corner `(6, 0)` the plane of wall 4 (eave line
/// `y = -0.5`) passes over wall 3 and ends in a verge on `x = 5.5` from
/// `y = -0.5` to `y = 0.5`: `√2`.
///
/// Eaves: wall 0 is 4, wall 1 runs from -0.5 to the wall line 2 (2.5),
/// wall 2 from where plane 1 is at 2, `x = 2.5`, to 5.5 (3), wall 3 from
/// 1.5 to 0.5 (1), wall 4 from 5.5 to 10.5 (5), walls 5 to 7 are 9, 11
/// and 9. The eave outline is `11 x 9` less the notch `2 x 2`.
#[test]
fn eaves_at_one_height_do_not_run_under_each_other() {
    let pts = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, 2.0),
        (6.0, 2.0),
        (6.0, 0.0),
        (10.0, 0.0),
        (10.0, 8.0),
        (0.0, 8.0),
    ];
    let low = (eave(45.0, 1.0), 0.5);
    let high = (eave(45.0, 2.0), 0.5);
    let defs = [
        low.clone(),
        low.clone(),
        high.clone(),
        high,
        low.clone(),
        low.clone(),
        low.clone(),
        low,
    ];
    let roof = build(&pts, &defs).unwrap();
    let s = 2f64.sqrt();
    let mut k = Case::new("level eaves in a notch".into());
    k.len(&roof, Eave, 44.5);
    k.len(&roof, WallValley, 1.5 * s);
    k.eq(
        "verges",
        roof.length(VergeLeft) + roof.length(VergeRight) + roof.length(VergeOblique),
        s,
    );
    k.only(
        &roof,
        &[Eave, Ridge, Hip, Valley, WallValley, VergeLeft, VergeRight],
    );
    k.eq("area", roof.area(), 95.625 * s);
    k.eq("roofed twice", roof.under_overhangs, 0.625);
    // The valley of the level eaves starts at the corner of the outline.
    let at_corner = roof.lines.iter().any(|l| {
        l.kind == Valley
            && [l.a, l.b]
                .iter()
                .any(|p| (p[0] - 5.5).abs() < 1e-7 && (p[1] - 1.5).abs() < 1e-7)
    });
    assert!(at_corner, "no valley from (5.5, 1.5)");
    let mut r = Report::default();
    r.add(k);
    r.finish("eaves_at_one_height_do_not_run_under_each_other");
}

/// The 15° plane of wall 7 (eave at 3 on `y = 9.8`) is over wall 5's wall
/// line `x = 6` below that wall's eave at 4. Wall 5's eave line `x = 6.8`
/// is outside wall 7's corner, so the lower plane passes over wall 5 and
/// ends on its eave line; what is roofed twice is what the lower planes
/// have under wall 5's overhang, `0.4·(2/√3 + 0.8/3)` (wall 4's 60° plane
/// from its eave line `y = 8.8` to where it is as high as wall 5's plane).
/// The roof once left the corner `x 6..6.8`, `y 8.8..9` of the eave
/// outline bare (review of 2026-12-14) and was then refused; under
/// MODEL-017 as it is now it has an answer: the eave outline is covered
/// once, and twice only under that overhang.
#[test]
fn a_plane_passes_over_a_higher_wall_beside_it() {
    let pts = [
        (0.0, 0.0),
        (11.0, 0.0),
        (11.0, 6.0),
        (9.0, 6.0),
        (9.0, 8.0),
        (6.0, 8.0),
        (6.0, 9.0),
        (4.0, 9.0),
        (4.0, 8.0),
        (0.0, 8.0),
    ];
    let defs = [
        (eave(60.0, 3.0), 0.3),
        (eave(25.0, 3.0), 0.0),
        (eave(25.0, 3.4), 0.0),
        (eave(38.0, 3.4), 0.5),
        (eave(60.0, 3.0), 0.8),
        (eave(30.0, 4.0), 0.8),
        (gable(), 0.0),
        (eave(15.0, 3.0), 0.8),
        (gable(), 0.8),
        (eave(60.0, 3.0), 0.0),
    ];
    let roof = build(&pts, &defs).unwrap();
    let twice = 0.4 * (2.0 / 3f64.sqrt() + 0.8 / 3.0);
    let (faces, outline) = plan(&roof);
    let mut k = Case::new("plane over a higher wall".into());
    k.eq("roofed twice", roof.under_overhangs, twice);
    k.eq("plan", faces, outline + twice);
    k.len(&roof, ShedTop, 0.2);
    let mut r = Report::default();
    r.add(k);
    r.finish("a_plane_passes_over_a_higher_wall_beside_it");
}

/// Wall 6's plane (60°, eave at 4, overhang 0.8) stands between an inside
/// corner and wall 5 with a lower eave. It was once carried on past its
/// wall and out beyond wall 4's eave line (review of 2026-12-14) and was
/// then refused. Under MODEL-017 as it is now the eave outline is covered
/// once, and twice only where a lower plane runs under wall 6's overhang:
/// no face leaves the outline.
#[test]
fn an_overhang_stays_inside_the_eave_outline() {
    let pts = [
        (7.93, 5.41),
        (4.34, 6.73),
        (-2.74, 5.8),
        (-4.8, 2.85),
        (-4.03, -2.68),
        (-2.02, -7.3),
        (1.95, -3.92),
        (6.78, -2.52),
    ];
    let defs = [
        (eave(60.0, 3.0), 0.5),
        (eave(45.0, 3.0), 0.0),
        (eave(60.0, 3.0), 0.3),
        (gable(), 0.0),
        (eave(38.0, 4.0), 0.8),
        (eave(15.0, 3.0), 0.0),
        (eave(60.0, 4.0), 0.8),
        (gable(), 0.0),
    ];
    let roof = build(&pts, &defs).unwrap();
    let (faces, outline) = plan(&roof);
    let mut k = Case::new("overhang inside the outline".into());
    k.eq("plan", faces, outline + roof.under_overhangs);
    // Every corner of a face is inside the eave outline or on it.
    let n = roof.outline.len();
    for f in &roof.faces {
        for p in &f.polygon {
            let mut winding = 0.0;
            let mut on = false;
            for i in 0..n {
                let (a, b) = (roof.outline[i], roof.outline[(i + 1) % n]);
                let (ax, ay, bx, by) = (a.x - p[0], a.y - p[1], b.x - p[0], b.y - p[1]);
                let cross = ax * by - ay * bx;
                let dot = ax * bx + ay * by;
                if cross.abs() < 1e-6 && dot <= 1e-6 {
                    on = true;
                }
                winding += cross.atan2(dot);
            }
            if !on && winding.abs() < 1.0 {
                k.errors
                    .push(format!("a face corner outside at {:.4} {:.4}", p[0], p[1]));
            }
        }
    }
    let mut r = Report::default();
    r.add(k);
    r.finish("an_overhang_stays_inside_the_eave_outline");
}

/// A house `[0, l] x [0, d]` with a gable roof whose north eave is at `eh`
/// west of `x = c` and at `el`, lower, east of it; the south eave is at
/// `eh` west of `c` when `both` is set and at `el` all along otherwise.
/// Where an eave steps, a gable without length stands that faces east and
/// has the overhang `o`: the higher roof ends in a verge `o` beyond the
/// step. Every plane is at `p`, the eaves have the overhang `v`, the end
/// gables none.
///
/// West of the step the ridge is at `yr`, where the south and the north
/// plane are level: `d/2` with `both`, else `d/2 + (eh - el) / (2·tan p)`.
/// East of it the ridge is at `d/2`. The lower north plane runs under the
/// verge to the step wall `x = c` and ends there in an abutment from its
/// eave to its ridge, `(d/2 + v) / cos p`; so does the south one with
/// `both`. Under the verge lies, on the north side, the strip `o` wide
/// from the ridge `d/2` to the eave line: under the higher north plane
/// and, between `d/2` and `yr`, under the south plane where it goes on
/// past the lower ridge. Roofed twice is `o·(d/2 + v)` a side.
///
/// Eaves: the higher ones reach to `c + o`, the lower ones start at `c`.
/// Ridges: `c + o` west, and `l - c` east, also under the verge with
/// `both`: there the two lower planes meet. Without it the south plane
/// goes on over the lower ridge as the verge strip, the lower north plane
/// ends on its underside and there is no line: `l - c - o`. Verges:
/// both ends of the house, `(d + 2v) / cos p` each, and at `x = c + o` the
/// planes of the higher roof from the ridge of the lower one up or down
/// to their own eave or ridge: `(d/2 + v) / cos p` a side.
#[test]
fn a_lower_roof_runs_under_the_verge_at_a_step_in_the_eaves() {
    let mut r = Report::default();
    for (both, p, eh, el, o, v) in [
        (true, 40.0, 4.0, 2.6, 0.4, 0.4),
        (false, 40.0, 4.0, 2.6, 0.4, 0.4),
        (false, 43.0, 4.0, 2.601, 0.4, 0.4),
        (true, 30.0, 3.5, 3.0, 0.6, 0.2),
        (false, 35.0, 3.2, 3.0, 0.3, 0.5),
    ] {
        let (l, d, c) = (12.0, 6.0, 5.0);
        let wall = |a: (f64, f64), b: (f64, f64), profile: Profile, overhang: f64| Wall {
            a: V2::new(a.0, a.1),
            b: V2::new(b.0, b.1),
            overhang,
            eave_wall: profile != Profile::vertical(),
            profile,
            yields: false,
            direction: None,
        };
        let step = |at: (f64, f64)| Wall {
            direction: Some(V2::new(0.0, 1.0)),
            ..wall(at, at, gable(), o)
        };
        let mut walls = Vec::new();
        if both {
            walls.push(wall((0.0, 0.0), (c, 0.0), eave(p, eh), v));
            walls.push(step((c, 0.0)));
            walls.push(wall((c, 0.0), (l, 0.0), eave(p, el), v));
        } else {
            walls.push(wall((0.0, 0.0), (l, 0.0), eave(p, el), v));
        }
        walls.push(wall((l, 0.0), (l, d), gable(), 0.0));
        walls.push(wall((l, d), (c, d), eave(p, el), v));
        walls.push(step((c, d)));
        walls.push(wall((c, d), (0.0, d), eave(p, eh), v));
        walls.push(wall((0.0, d), (0.0, 0.0), gable(), 0.0));
        let mut k = Case::new(format!(
            "step both={both} p={p} eh={eh} el={el} o={o} v={v}"
        ));
        match roof(&walls) {
            Ok(roof) => {
                let half = 0.5 * d + v;
                let sides = if both { 2.0 } else { 1.0 };
                k.len(
                    &roof,
                    Eave,
                    (c + o) + (l - c) + if both { (c + o) + (l - c) } else { l },
                );
                k.len(&roof, Ridge, (c + o) + (l - c) - if both { 0.0 } else { o });
                k.len(&roof, WallValley, sides * half / cos(p));
                k.eq(
                    "verges",
                    roof.length(VergeLeft) + roof.length(VergeRight),
                    (2.0 * (d + 2.0 * v) + sides * half) / cos(p),
                );
                k.only(&roof, &[Eave, Ridge, WallValley, VergeLeft, VergeRight]);
                k.eq("roofed twice", roof.under_overhangs, sides * o * half);
                k.eq(
                    "area",
                    roof.area(),
                    ((c + o) * (d + 2.0 * v) + (l - c - o) * (d + 2.0 * v) + sides * o * half)
                        / cos(p),
                );
                let yr = if both {
                    0.5 * d
                } else {
                    0.5 * d + (eh - el) / (2.0 * tan(p))
                };
                k.eq("top z", max_z(&roof), eh + (d + v - yr) * tan(p));
            }
            Err(e) => k.errors.push(format!("{e:?}")),
        }
        r.add(k);
    }
    r.finish("a_lower_roof_runs_under_the_verge_at_a_step_in_the_eaves");
}

/// An L whose inner wall 2 on `y = 4` has its eave at 6.5 and the overhang
/// 0.5, every other wall a 30° eave at 3. The roof of the others closes at
/// `3 + 5·tan 30° = 5.89`, below that eave: wall 2 never has a plane
/// (`MODEL-017`, an overhang whose own plane is no roof; Fable decision
/// 2026-12-22, OPEN-008). Behind it stand two planes. The south plane `3 + (y +
/// 0.5)·t` rises to the wall on `x` 4 to 6 and ends on it: beyond the wall
/// it would end in a free top edge. The east plane `3 + (10.5 - x)·t` passes
/// along the wall on `x` 6 to 10, from the hip `x + y = 10`, and goes on over
/// the strip there, square from `x = 6`, and round the corner: `[6, 10.5] x
/// [4, 4.5]`, 2.25 of plan. The wall is named, since the rest of its strip has
/// no roof.
///
/// Plan: `11 x 4.5` and the wing's `5 x 6.5`, 82, and the 2.25. Eaves: south
/// and west 11, the wing's 5 and 6.5, east `4.5 + 0.5`. Hips, each `√(2 + t²)`
/// per metre of a side: `4.5` twice at the south, `2.5` twice at the north.
/// Ridge `x = 2` from 4 to 8. Shed tops: the south plane's on the wall, 2, and
/// the strip's level end at `x = 6`, 0.5. Verges: the west plane's over the
/// wing's on `y = 4`, 2 of plan, and the strip's outer side, 4.5. Wall valley:
/// the wing's east plane under the west and the south plane on `y = 4`, 2.5.
///
/// The figures do not depend on the eave once the wall stands above the roof:
/// the strip was left out whole up to an eave of 6.75 and from there roofed whole
/// by the east plane, up to 1.15 m above the south plane's top.
#[test]
fn only_the_plane_that_passes_a_high_wall_roofs_its_overhang() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 4.0),
        (4.0, 4.0),
        (4.0, 10.0),
        (0.0, 10.0),
    ];
    let low = (eave(30.0, 3.0), 0.5);
    let (t, sloped) = (tan(30.0), 1.0 / cos(30.0));
    for high in [5.95, 6.5, 7.0, 7.1, 8.0, 12.0] {
        let mut defs = vec![low.clone(); 6];
        defs[2] = (eave(30.0, high), 0.5);
        let with = build(&pts, &defs).unwrap();
        assert_eq!(with.without_overhang, vec![2], "eave {high}");
        assert!((with.area() - 84.25 * sloped).abs() < 1e-9, "eave {high}");
        assert!(with.under_overhangs.abs() < 1e-9, "eave {high}");
        for (kind, length) in [
            (Eave, 38.5),
            (Hip, 14.0 * (2.0 + t * t).sqrt()),
            (Ridge, 4.0),
            (ShedTop, 2.5),
            (VergeLeft, 2.0 * sloped),
            (VergeRight, 4.5 * sloped),
            (WallValley, 2.5 * sloped),
            (Valley, 0.0),
            (VergeOblique, 0.0),
        ] {
            let got = with.length(kind);
            assert!(
                (got - length).abs() < 1e-9,
                "eave {high}: {kind:?} {got} for {length}"
            );
        }
        defs[2].1 = 0.0;
        let roof = build(&pts, &defs).unwrap();
        assert!(roof.without_overhang.is_empty());
        assert!((roof.area() - 82.0 * sloped).abs() < 1e-9);
        for r in [&with, &roof] {
            assert!(r.faces.iter().all(|f| f.wall != 2));
            assert!((max_z(r) - (3.0 + 4.5 * t)).abs() < 1e-9);
            // No roof beyond the wall line `y = 4` where the south plane
            // rises to it.
            assert!(
                r.outline
                    .iter()
                    .all(|p| p.x <= 4.5 + 1e-9 || p.y <= 4.0 + 1e-9 || p.x >= 6.0 - 1e-9)
            );
        }
    }
}

/// MODEL-017: a short wall whose eave the roof closes below carries no
/// plane and no overhang. The house `[0, 10] x [0, 8]` has a bay
/// `[3, 5] x [-1, 0]` on its south wall, no overhangs, every eave at 3 at
/// 45° but the bay's front, which rises 1 in 2. The bay's east wall
/// (wall 3, on `x = 5`) has its eave at 4.5 and an overhang of 0.5. The
/// bay's front plane is `3 + (y + 1) / 2`, the south plane east of the bay
/// `3 + y`: the front plane has run along the whole of wall 3 at
/// `3 + 1/2 = 3.5` and the two meet at `y = 1`, height 4, below the eave
/// of wall 3. So wall 3 stands on `x = 5` and nothing starts from it: the
/// front plane is over it and the south plane ends on its face from
/// `(5, 0, 3)` to `(5, 1, 4)`.
///
/// The wall's declared overhang is roofed all the same, by the front plane
/// (`MODEL-017`; Fable decision 2026-12-22, OPEN-008): round the bay's
/// outside corner only the lower of the two planes is a candidate, and in
/// front of wall 3 that is the front's, `3 + (y + 1) / 2` against `5` and
/// more, over `[5, 5.5] x [-1, 0]` (0.5 of plan). Past the wall's end the
/// band goes on over the south plane while it is above it, over `[5, 5.5] x
/// [0, 1]` (0.5, roofed twice). So the front ends in a verge from `(5.5,
/// -1, 3)` to `(5.5, 1, 4)`, and wall 3, whose overhang is roofed, is not
/// named as left without it (`MODEL-024`). Area: 82 of plan inside the
/// walls, of it the front's plane, the flatter one, 3 over the bay up to
/// `y = 1` (`[3, 5] x [-1, 1]` less the triangle west of its hip) and above
/// `y = 1`, where it is the lower of the two, the whole south slope `(1, 1)
/// (9, 1) (7, 5) (3, 5)`, 24; with the strip's 1 that is 28 of it and 55 at
/// 45°: `55·√2 + 28·√1.25`.
#[test]
fn a_short_wall_whose_eave_the_roof_closes_below_has_the_fronts_plane_over_its_overhang() {
    let pts = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, -1.0),
        (5.0, -1.0),
        (5.0, 0.0),
        (10.0, 0.0),
        (10.0, 8.0),
        (0.0, 8.0),
    ];
    let mut defs = vec![(eave(45.0, 3.0), 0.0); 8];
    defs[2] = (eave(0.5f64.atan().to_degrees(), 3.0), 0.0);
    defs[3] = (eave(45.0, 4.5), 0.5);
    let r = build(&pts, &defs).unwrap();
    assert!(r.without_overhang.is_empty(), "{:?}", r.without_overhang);
    assert!(r.faces.iter().all(|f| f.wall != 3));
    assert!(
        r.outline
            .iter()
            .all(|p| p.y >= 0.0 - 1e-9 || p.x <= 5.5 + 1e-9)
    );
    assert!((r.under_overhangs - 0.5).abs() < 1e-9);
    assert!((r.area() - (55.0 * 2f64.sqrt() + 28.0 * 1.25f64.sqrt())).abs() < 1e-9);
    let has = |kind, a: [f64; 3], b: [f64; 3]| {
        let near = |p: [f64; 3], q: [f64; 3]| (0..3).all(|i| (p[i] - q[i]).abs() < 1e-9);
        r.lines.iter().any(|l| {
            l.kind == kind && ((near(l.a, a) && near(l.b, b)) || (near(l.a, b) && near(l.b, a)))
        })
    };
    assert!(
        has(VergeRight, [5.5, -1.0, 3.0], [5.5, 1.0, 4.0]),
        "{:?}",
        r.lines
    );
    assert!(
        has(WallValley, [5.0, 0.0, 3.0], [5.0, 1.0, 4.0]),
        "{:?}",
        r.lines
    );
}

/// The faces of a wall that stands back keep the segment numbers of its
/// profile, also where the overhang ends exactly at a pitch break: here
/// the bump's planes come 0.5 forward over the metre from 3.5 to 4.5, the
/// height of their break.
#[test]
fn segments_keep_their_numbers_under_an_overhang() {
    let (m, n, w, d) = (12.0, 8.0, 4.0, 2.0);
    let x0 = 0.5 * (m - w);
    let pts = [
        (0.0, 0.0),
        (x0, 0.0),
        (x0, -d),
        (x0 + w, -d),
        (x0 + w, 0.0),
        (m, 0.0),
        (m, n),
        (0.0, n),
    ];
    let bump = Profile::new(vec![
        Knot { z: 3.5, slope: 0.5 },
        Knot { z: 4.5, slope: 1.0 },
    ])
    .unwrap();
    let defs = [
        (eave(40.0, 3.0), 0.5),
        (bump.clone(), 0.5),
        (gable(), 0.5),
        (bump, 0.5),
        (eave(40.0, 3.0), 0.5),
        (gable(), 0.5),
        (eave(40.0, 3.0), 0.5),
        (gable(), 0.5),
    ];
    let walls = walls(&pts, &defs);
    let roof = roof(&walls).unwrap();
    for wall in [1, 3] {
        let mut seen: Vec<(usize, f64)> = roof
            .faces
            .iter()
            .filter(|f| f.wall == wall)
            .map(|f| (f.segment, f.slope))
            .collect();
        seen.sort_by_key(|a| a.0);
        seen.dedup();
        assert_eq!(seen, vec![(1, 0.5), (2, 1.0)], "wall {wall}");
    }
}

/// A house `[0, 10] x [0, 6]`, everything at 45° with an overhang of 0.5,
/// gables without overhang on `x = 0` and `x = 10`. The south eave is at
/// 3. The north eave is at 3 from `x = 0` to 4 (plane B, `z = 9.5 - y`)
/// and at 5 from there on (plane A, `z = 11.5 - y`), and at the step
/// stands a wall without length whose plane rises east from 5 (plane P,
/// `z = 1.5 + x` from its eave line `x = 3.5`). The south plane is S,
/// `z = 3.5 + y`.
///
/// The wall without length is the higher eave at an inside corner
/// (MODEL-017): below 5 it stands on its wall line `x = 4`, so B runs on
/// under its overhang to that line. B's eave is 4 long, and B ends on the
/// wall from `(4, 6.5, 3)` to where it meets P, `(4, 4, 5.5)`: `2.5·√2`.
/// P's own eave is the 2 m of `x = 3.5` between B (`y = 4.5`) and A's eave
/// line. Roofed twice is the strip `x` 3.5 to 4 from the valley of B and P
/// (`x + y = 8`) to `y = 6.5`: `0.5·(2 + 2.5)/2`.
///
/// Lines: ridges B/S on `y = 3` to `x = 5` and A/S on `y = 4` from `x = 6`
/// (9); the valley B/P from `(3.5, 4.5, 5)` to `(5, 3, 6.5)`, `1.5·√3`;
/// hips A/P from `(3.5, 6.5, 5)` to `(6, 4, 7.5)` and P/S from
/// `(5, 3, 6.5)` to there, `3.5·√3`; eaves 10 + 4 + 6.5 + 2; verges on the
/// gables `(4.5 + 2.5 + 3.5 + 3.5)·√2`. The plan is the eave outline, 70.
#[test]
fn a_wall_without_length_at_a_step_in_the_eaves_stands_back() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 6.0),
        (4.0, 6.0),
        (4.0, 6.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(45.0, 3.0), 0.5),
        (gable(), 0.0),
        (eave(45.0, 5.0), 0.5),
        (eave(45.0, 5.0), 0.5),
        (eave(45.0, 3.0), 0.5),
        (gable(), 0.0),
    ];
    let mut ws = walls(&pts, &defs);
    ws[3].direction = Some(V2::new(0.0, -1.0));
    let roof = roof(&ws).unwrap();
    let (r2, r3) = (2f64.sqrt(), 3f64.sqrt());
    let mut k = Case::new("point wall at an eave step".into());
    k.len(&roof, Eave, 22.5);
    k.len(&roof, Ridge, 9.0);
    k.len(&roof, Valley, 1.5 * r3);
    k.len(&roof, Hip, 3.5 * r3);
    k.len(&roof, WallValley, 2.5 * r2);
    k.eq(
        "verges",
        roof.length(VergeLeft) + roof.length(VergeRight) + roof.length(VergeOblique),
        14.0 * r2,
    );
    k.eq("roofed twice", roof.under_overhangs, 1.125);
    k.eq("area", roof.area(), 71.125 * r2);
    let mut r = Report::default();
    r.add(k);
    r.finish("a_wall_without_length_at_a_step_in_the_eaves_stands_back");
}

/// A main block `[0, 10] x [0, 8]` with 45° eaves at 3 on `y = 0` and
/// `y = 8` (planes `z = 3 + y` and `z = 11 - y`, ridge on `y = 4` at 7),
/// widened to `x = 12` south of `y = 5`. The step `y = 5`, `x` from 10 to
/// 12, is an eave at 4 whose 45° plane `z = 9 - y` rises south, away from
/// the gable on `x = 10` north of it; that gable has an overhang of 0.5,
/// no other wall has one.
///
/// At the inside corner `(10, 5)` the north plane over the gable is at 6,
/// two metres above the step's eave. So the gable wall's face goes on
/// south along `x = 10` as the cheek between the two roofs, and the main
/// roof's verge goes on along `x = 10.5` over the lower plane. The lower
/// plane is 2 wide (`x` from 10 to 12) and ends where it meets the south
/// plane, on `y = 3` at 6: an abutment of `2·√2` on the cheek, an eave
/// of 2, and a ridge of 1.5 from `x = 12` to the verge. Under the verge
/// the south plane goes on over that line and the lower plane ends on its
/// underside: no line there.
///
/// Eaves: 12 + 2 + 10.5. Ridges: 10.5 + 1.5. Verges: `8·√2` on `x = 0`,
/// `5·√2` on `x = 12` (3 of the south plane, 2 of the lower one) and
/// `5·√2` on `x = 10.5` (4 of the north plane, 1 of the south one). In
/// plan the south plane has `12·3 + 10.5·1`, the north one `10.5·4`, the
/// lower one `2·2`: 92.5, of which the strip `0.5 x 2` under the verge is
/// roofed twice. No hip and no valley.
#[test]
fn the_cheek_beyond_a_gable_stays_on_its_wall_line() {
    let pts = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 5.0),
        (10.0, 5.0),
        (10.0, 8.0),
        (0.0, 8.0),
    ];
    let defs = [
        (eave(45.0, 3.0), 0.0),
        (gable(), 0.0),
        (eave(45.0, 4.0), 0.0),
        (gable(), 0.5),
        (eave(45.0, 3.0), 0.0),
        (gable(), 0.0),
    ];
    let roof = build(&pts, &defs).unwrap();
    let r2 = 2f64.sqrt();
    let mut k = Case::new("cheek beyond a gable".into());
    k.len(&roof, Eave, 24.5);
    k.len(&roof, Ridge, 12.0);
    k.len(&roof, Valley, 0.0);
    k.len(&roof, Hip, 0.0);
    k.len(&roof, WallValley, 2.0 * r2);
    k.eq(
        "verges",
        roof.length(VergeLeft) + roof.length(VergeRight) + roof.length(VergeOblique),
        18.0 * r2,
    );
    k.eq("roofed twice", roof.under_overhangs, 1.0);
    k.eq("area", roof.area(), 92.5 * r2);
    let mut r = Report::default();
    r.add(k);
    r.finish("the_cheek_beyond_a_gable_stays_on_its_wall_line");
}

/// A main block `[4, 10] x [0, 10]` with 45° eaves on `y = 0` at 4 and on
/// `y = 10` at 4.5 (planes `z = 4 + y` and `z = 14.5 - y`, ridge on
/// `y = 5.25`) and a lower wing `[0, 4] x [4, 10]` against its west side,
/// with 45° eaves at 3 on `y = 4` and `y = 10` and its ridge on `y = 7` at
/// 6. The main block's west side is a gable from `y = 0` to 4 with an
/// overhang of 0.2, and where the north eave steps from 4.5 down to 3, at
/// `(4, 10)`, stands a gable without length with the same overhang. No
/// other wall has an overhang.
///
/// So two walls of two eave heights have their overhang on the one strip
/// `x` from 3.8 to 4. The main roof's verge runs along `x = 3.8` from end
/// to end, on the south plane to the ridge and on the north one beyond;
/// the wing runs under it to `x = 4` and ends there, each plane in an
/// abutment of `3·√2`. Nothing of the wing lies in the strip but its two
/// planes, each on its own side of its ridge.
///
/// Eaves: 4 + 4 of the wing, 6.2 + 6.2 of the main block. Ridges: 4 and
/// 6.2. Verges: `6·√2` on `x = 0`, `10·√2` on `x = 10` and `10·√2` on
/// `x = 3.8`. In plan the main roof is `6.2 x 10`, the wing `4 x 6`, and
/// the strip `0.2 x 6` over the wing is roofed twice.
#[test]
fn two_gables_in_line_with_eaves_at_two_heights_share_one_verge() {
    let w = |a: (f64, f64), b: (f64, f64), profile: Profile, overhang: f64| Wall {
        a: V2::new(a.0, a.1),
        b: V2::new(b.0, b.1),
        overhang,
        eave_wall: profile != Profile::vertical(),
        profile,
        yields: false,
        direction: None,
    };
    let walls = [
        w((0.0, 4.0), (4.0, 4.0), eave(45.0, 3.0), 0.0),
        w((4.0, 4.0), (4.0, 0.0), gable(), 0.2),
        w((4.0, 0.0), (10.0, 0.0), eave(45.0, 4.0), 0.0),
        w((10.0, 0.0), (10.0, 10.0), gable(), 0.0),
        w((10.0, 10.0), (4.0, 10.0), eave(45.0, 4.5), 0.0),
        Wall {
            direction: Some(V2::new(0.0, -1.0)),
            ..w((4.0, 10.0), (4.0, 10.0), gable(), 0.2)
        },
        w((4.0, 10.0), (0.0, 10.0), eave(45.0, 3.0), 0.0),
        w((0.0, 10.0), (0.0, 4.0), gable(), 0.0),
    ];
    let roof = roof(&walls).unwrap();
    let r2 = 2f64.sqrt();
    let mut k = Case::new("two gables in line".into());
    k.len(&roof, Eave, 20.4);
    k.len(&roof, Ridge, 10.2);
    k.len(&roof, WallValley, 6.0 * r2);
    k.eq(
        "verges",
        roof.length(VergeLeft) + roof.length(VergeRight),
        26.0 * r2,
    );
    k.only(&roof, &[Eave, Ridge, WallValley, VergeLeft, VergeRight]);
    k.eq("roofed twice", roof.under_overhangs, 1.2);
    k.eq("area", roof.area(), 86.0 * r2);
    let mut r = Report::default();
    r.add(k);
    r.finish("two_gables_in_line_with_eaves_at_two_heights_share_one_verge");
}

/// A house `[0, 6] x [0, 8]` with 45° eaves at 3 on its east and north
/// walls, no overhang, a gable on the south. On the west the eave of the
/// southern 5 m is at 4.5 with the overhang 0.5; the northern 3 m is a
/// gable with the overhang 0.3, and at the step `(0, 5)` stands a gable
/// without length with the overhang 0.3: the verge of the higher eave's
/// plane beyond its end.
///
/// The west plane `z = 5 + x` meets the east plane `z = 9 - x` in a ridge
/// on `x = 2` from the south gable to `y = 4`, 4 m at height 7, and the
/// north plane `z = 11 - y` in a hip on `y = 6 - x` from there down to the
/// verge line of the gable, `(-0.3, 6.3, 4.7)`: `2.3 * sqrt(3)`. The east
/// and north planes meet in a hip from `(6, 8, 3)` to `(2, 4, 7)`:
/// `4 * sqrt(3)`. Nothing is roofed twice and every point of the plan is
/// under one plane of 45°: the area is the plan area times `sqrt(2)`. The
/// plan is the house, 48, the overhang of the west eave, `0.5 x 5`, the
/// verge of the gable, `0.3 x 3`, and what the verge of the west plane
/// adds beside that, `0.2 x 0.3`: 51.46.
#[test]
fn a_gable_without_length_keeps_the_verge_of_the_higher_eave_beside_it() {
    let pts = [
        (0.0, 0.0),
        (6.0, 0.0),
        (6.0, 8.0),
        (0.0, 8.0),
        (0.0, 5.0),
        (0.0, 5.0),
    ];
    let defs = [
        (gable(), 0.0),
        (eave(45.0, 3.0), 0.0),
        (eave(45.0, 3.0), 0.0),
        (gable(), 0.3),
        (gable(), 0.3),
        (eave(45.0, 4.5), 0.5),
    ];
    let mut ws = walls(&pts, &defs);
    ws[4].direction = Some(V2::new(-1.0, 0.0));
    let roof = roof(&ws).unwrap();
    let mut k = Case::new("gable without length at an eave step".into());
    k.eq("area", roof.area(), 51.46 * 2f64.sqrt());
    k.eq("roofed twice", roof.under_overhangs, 0.0);
    k.len(&roof, Ridge, 4.0);
    k.len(&roof, Hip, 6.3 * 3f64.sqrt());
    k.len(&roof, Valley, 0.0);
    let mut r = Report::default();
    r.add(k);
    r.finish("a gable without length at an eave step");
}

/// The house of `a_wing_runs_under_the_verge_of_the_gable_it_meets`,
/// mirrored: a main block `[0, 10] x [0, 8]` with 45° eaves at 3 and a
/// lower wing `[10, 14] x [2, 6]` with 45° eaves at 1 on its east gable
/// `x = 10`; overhang 0.5 everywhere but on the wing's own gable. To the
/// north stands a cross wing `[4, 10] x [8, 10]` with eaves at 3 on
/// `x = 4` and `x = 10` and a gable on `y = 10`. Its east wall goes on in
/// the line of the main gable, and between the two, at `(10, 8)`, a wall
/// without length carries the main north plane `z = 11.5 - y` on.
///
/// The gable `x = 10` stands on its wall line below the planes over it,
/// so that the wing runs under the verge; the cross wing's wall in the
/// same line stands on it too, and the three still meet in one point.
///
/// Main roof: eaves `y = -0.5` (11) and `y = 8.5` west of the cross wing
/// (4); ridge on `y = 4` at 7.5 from verge to verge (11); verges on
/// `x = -0.5` and `x = 10.5`, `4.5·√2` on each plane (`18·√2`). Cross
/// wing: eaves on `x = 3.5` and `x = 10.5` from `y = 8.5` to 10.5 (2 + 2);
/// ridge on `x = 7` at 6.5 from where the north plane is that high,
/// `y = 5`, to the verge `y = 10.5` (5.5); two verges of `3.5·√2`; a
/// valley from each of `(3.5, 8.5, 3)` and `(10.5, 8.5, 3)` to
/// `(7, 5, 6.5)`, `3.5·√3`. Wing: eaves 4 + 4, ridge 4 at 3.5, two verges
/// of `2.5·√2` on `x = 14` and two abutments of `2.5·√2` on `x = 10`.
/// In plan: `11 x 9`, `7 x 2` and the wing's `4 x 5`, of which the strip
/// `0.5 x 5` under the main verge is roofed twice.
#[test]
fn a_wall_in_line_with_a_gable_that_stands_back_stands_back_with_it() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 2.0),
        (14.0, 2.0),
        (14.0, 6.0),
        (10.0, 6.0),
        (10.0, 8.0),
        (10.0, 8.0),
        (10.0, 10.0),
        (4.0, 10.0),
        (4.0, 8.0),
        (0.0, 8.0),
    ];
    let defs = [
        (eave(45.0, 3.0), 0.5),
        (gable(), 0.5),
        (eave(45.0, 1.0), 0.5),
        (gable(), 0.0),
        (eave(45.0, 1.0), 0.5),
        (gable(), 0.5),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 3.0), 0.5),
        (gable(), 0.5),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 3.0), 0.5),
        (gable(), 0.5),
    ];
    let mut ws = walls(&pts, &defs);
    ws[6].direction = Some(V2::new(-1.0, 0.0));
    let roof = roof(&ws).unwrap();
    let (r2, r3) = (2f64.sqrt(), 3f64.sqrt());
    let mut k = Case::new("cross wing in line with a gable that stands back".into());
    k.len(&roof, Eave, 11.0 + 4.0 + 2.0 + 2.0 + 8.0);
    k.len(&roof, Ridge, 11.0 + 5.5 + 4.0);
    k.len(&roof, Valley, 7.0 * r3);
    k.len(&roof, WallValley, 5.0 * r2);
    k.eq(
        "verges",
        roof.length(VergeLeft) + roof.length(VergeRight),
        (18.0 + 7.0 + 5.0) * r2,
    );
    k.only(
        &roof,
        &[Eave, Ridge, Valley, WallValley, VergeLeft, VergeRight],
    );
    k.eq("area", roof.area(), 133.0 * r2);
    k.eq("roofed twice", roof.under_overhangs, 2.5);
    let mut r = Report::default();
    r.add(k);
    r.finish("a_wall_in_line_with_a_gable_that_stands_back_stands_back_with_it");
}

/// A wall that stands on its wall line only because it goes on in the
/// line of one that does is not refused for having no plane (MODEL-017
/// refuses that only where a lower eave runs into the wall itself). On
/// the outline `(0,0) (14,0) (14,4) (13,4) (7,4) (7,8) (0,8)` the wall
/// from `(14, 4)` to `(13, 4)` has its eave at 3 beside an east eave at
/// 1, whose 30° plane has closed the roof there below 3: it carries no
/// plane, so its pitch changes nothing. With the pitch of the wall it
/// goes on into it is one wall with that; with another pitch the roof is
/// the same roof.
#[test]
fn a_wall_that_stands_back_with_its_neighbour_is_not_refused_for_having_no_plane() {
    let pts = [
        (0.0, 0.0),
        (14.0, 0.0),
        (14.0, 4.0),
        (13.0, 4.0),
        (7.0, 4.0),
        (7.0, 8.0),
        (0.0, 8.0),
    ];
    let with = |pitch: f64| {
        [
            (eave(45.0, 3.0), 0.5),
            (eave(30.0, 1.0), 0.5),
            (eave(pitch, 3.0), 0.5),
            (eave(45.0, 3.0), 0.5),
            (gable(), 0.5),
            (eave(45.0, 3.0), 0.5),
            (gable(), 0.5),
        ]
    };
    let one = build(&pts, &with(45.0)).unwrap();
    let other = build(&pts, &with(30.0)).unwrap();
    let mut k = Case::new("a wall without a plane in line with one that stands back".into());
    k.eq("area", other.area(), one.area());
    k.eq("roofed twice", other.under_overhangs, one.under_overhangs);
    for kind in [Eave, Ridge, Hip, Valley, WallValley, VergeLeft, VergeRight] {
        k.len(&other, kind, one.length(kind));
    }
    let mut r = Report::default();
    r.add(k);
    r.finish("a_wall_that_stands_back_with_its_neighbour_is_not_refused_for_having_no_plane");
}

/// A bay with a higher eave on a wall shorter than the overhang of the
/// lower eave beside it (MODEL-017). A house `[0, 12] x [0, 10]` with 45°
/// eaves at 3 and an overhang of 0.5 has a pointed bay on its west wall
/// between `y = 4` and `y = 6`: walls from `(0, 6)` to `(-0.25, 6)`, on
/// to the nose `(-1.25, 5)`, back to `(-0.25, 4)` and to `(0, 4)`, all
/// 45° with eaves at 6 and an overhang of 0.5. The two walls of 0.25
/// lie wholly under the overhang of the house's west eave (0.5): in the
/// eave outline they have no side, and they come into the roof where
/// the west plane `M: z = 3.5 + x` has passed them.
///
/// Bay: the plane of the north wall is `N: z = 12.5 - y` from its eave
/// line `y = 6.5`, the south one its mirror in `y = 5`, the two nose
/// planes start on `y - x = 6.25 + √2/2` and `x + y = 3.75 - √2/2`. `N`
/// and its mirror meet in a ridge on `y = 5` at 7.5, from where the nose
/// planes reach it, `x = √2 - 1.25`, to where `M` is that high, `x = 4`.
/// `N` meets `M` on `x + y = 9`, a valley from `(4, 5, 7.5)` to the eave
/// at `(2.5, 6.5, 6)`, `1.5·√3`. The eave of `N` runs on `y = 6.5` from
/// the corner with the nose plane, `x = 0.25 - √2/2`, to `x = 2.5`; the
/// nose eaves run from there to the nose `(-1.25 - √2/2, 5)`, `1.5·√2`
/// each. Hips: the nose planes meet on `y = 5` from the nose at 6 to the
/// ridge at 7.5 over `1.5·√2` in plan (`1.5·√3`); each meets `N` or its
/// mirror from the eave corner to the ridge, over `(1.5·√2 - 1.5, 1.5)`
/// in plan and 1.5 up.
///
/// House: the ridge on `y = 5` from `x = 5` to 7 at 8.5, four hips of
/// `5.5·√3`, eaves all round the `13 x 11` eave outline but on `x = -0.5`
/// between the lines of the bay's short walls (`y` 4 to 6): the overhang
/// of the west wall ends square at the end of its wall, on the line of
/// the higher wall there, as it does on a higher wall that is longer
/// than the overhang. So `M` ends on `y = 6` from its eave `(-0.5, 6, 3)`
/// to where `N` is over it, `(3, 6, 6.5)` (`3.5·√2`), and the same on
/// `y = 4`.
///
/// In plan: the `13 x 11` eave outline and the nose beyond `x = -0.5`, a
/// triangle of `(0.75 + √2/2)²`. Under the bay's overhangs `M` is roofed
/// twice: under `N`'s, between `y = 6` and 6.5 from the hip to
/// `x + y = 9` (`1.375 + √2/8`), and under the nose plane's north of
/// `y = 6` and east of `x = -0.5` (`(√2 - 1)/4 - 1/32`: the part east of
/// `x = -0.5` less the triangle south of `y = 6`, where there is no
/// `M`); the same to the south.
#[test]
fn a_wall_shorter_than_the_overhang_of_a_lower_eave_beside_it_comes_into_the_roof() {
    let r2 = 2f64.sqrt();
    let r3 = 3f64.sqrt();
    let pts = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 10.0),
        (0.0, 10.0),
        (0.0, 6.0),
        (-0.25, 6.0),
        (-1.25, 5.0),
        (-0.25, 4.0),
        (0.0, 4.0),
    ];
    let low = || (eave(45.0, 3.0), 0.5);
    let high = || (eave(45.0, 6.0), 0.5);
    let defs = [
        low(),
        low(),
        low(),
        low(),
        high(),
        high(),
        high(),
        high(),
        low(),
    ];
    let roof = roof(&walls(&pts, &defs)).unwrap();
    let mut k = Case::new("bay on walls shorter than the overhang beside them".into());
    k.len(&roof, Ridge, 2.0 + 5.25 - r2);
    k.len(&roof, Valley, 3.0 * r3);
    k.len(
        &roof,
        Eave,
        48.0 - 2.0 + 2.0 * (2.25 + r2 / 2.0) + 2.0 * 1.5 * r2,
    );
    let side = ((1.5 * r2 - 1.5).powi(2) + 1.5 * 1.5 + 1.5 * 1.5).sqrt();
    k.len(&roof, Hip, 22.0 * r3 + 1.5 * r3 + 2.0 * side);
    k.len(&roof, WallValley, 2.0 * 3.5 * r2);
    k.only(&roof, &[Eave, Ridge, Valley, Hip, WallValley]);
    let twice = 2.0 * (1.375 + r2 / 8.0 + (r2 - 1.0) / 4.0 - 1.0 / 32.0);
    k.eq("roofed twice", roof.under_overhangs, twice);
    let nose = (0.75 + r2 / 2.0).powi(2);
    k.eq("area", roof.area(), (143.0 + nose + twice) * r2);
    let mut r = Report::default();
    r.add(k);
    r.finish("a_wall_shorter_than_the_overhang_of_a_lower_eave_beside_it_comes_into_the_roof");
}

/// A wall shorter than the overhang of the lower eave beside it, between
/// that wall and another higher one (MODEL-017). Until 2026-12-15 the
/// sweep never brought it in and the roof was refused; it comes in where
/// the lower plane has come back to its end, as the cheek the lower roof
/// ends on.
///
/// Walls, with `t = tan 30°`: `P0` on `y = 0` (45°, eave 6, no overhang),
/// `P1` on `x = 7.25` (30°, eave line `x = 8.05`), `P2` on `y = 8.5`
/// (45°, eave line `y = 9.3`), `P3` on `x = 1.25` (45°, eave 3 on
/// `x = 0.75`, the low plane `z = 3 + x - 0.75`), `P4` on `y = 6.25`
/// (45°, eave line `y = 6.75`), `P5` on `x = 0.25`, 0.25 long (30°, eave
/// line `x = -0.25`), `P6` on `y = 6`, 0.25 long (45°, eave 3 on
/// `y = 6.3`, the low plane `z = 3 + 6.3 - y`), `P7` on `x = 0` (45°,
/// eave line `x = -0.5`). All but `P3` and `P6` have their eaves at 6.
///
/// At 6 the low planes are on `x = 3.75` and `y = 3.3`, so the higher
/// eaves run: `P0` 8.55, `P1` 9.3, `P2` from 8.05 to 3.75, `P4` from 3.75
/// to -0.25, `P5` from 6.75 to 3.3, `P7` from 3.3 to 0. Above 6, `h` up,
/// the 45° planes have come `h` in and the 30° ones `√3·h`:
/// - `h1 = 4.3 / (1 + √3)`: `P1` and `P3` meet, a ridge 2.55 long (the
///   corners of `P3` with `P2` and `P4` both ride on its line). The hip
///   `P2/P3` and the valley `P3/P4` are `√3·h1`, the hip `P1/P2` `√5·h1`.
/// - `h = 1.65`: `P7` closes and `P0` meets `P6`, a ridge on `y = 1.65`
///   from `x = 1.15` to `-0.25 + 1.65·√3`. Two hips of `1.65·√3`, the
///   valley `P5/P6` `1.65·√5`.
/// - `h3 = 8.3 / (2·√3)`: `P0` and `P4` close and `P1` meets `P5`, a
///   ridge `6.75 - 2·h3` long. Hips: `P0/P1` and `P4/P5` `√5·h3`,
///   `P5/P0` `√5·(h3 - 1.65)`, `P1/P4` `√5·(h3 - h1)`.
///
/// Below 6: `P3` has its eave from `y = 6.25` to 9.3, ends in a verge on
/// the eave line of `P2` (round an outside corner, `3·√2`) and runs under
/// the overhang of `P4` to its wall line (`3.5·√2`). `P6` has its eave
/// from `x = -0.5` to 0.25, ends in a verge on the eave line of `P7`
/// (`3·√2`) and runs under the overhang of `P5` to the line `x = 0.25`,
/// up to where `P5` is over it at `6 + t/2`: `(3 + t/2)·√2`. Of that
/// line the 5 cm beyond the end of the wall of `P5` are still booked as
/// a verge (open in MODEL-017), so abutments and verges are summed.
///
/// In plan: the eave outline is `8.55 x 9.3` less `1.25 x 2.55` and
/// `0.25 x 0.45`. Roofed twice: `P3` under `P4`, `∫ (9.75 - y) dy` from
/// 6.25 to 6.75, and `P6` under `P5`, `3 x 0.5 + 0.125·t`. The planes at
/// 30° are `P1`, `√3·(6.75·h3 - h3² + 2.55·h1)` in plan, and `P5`.
#[test]
fn a_wall_passed_by_a_lower_overhang_comes_in_as_the_cheek_the_lower_roof_ends_on() {
    let pts = [
        (0.0, 0.0),
        (7.25, 0.0),
        (7.25, 8.5),
        (1.25, 8.5),
        (1.25, 6.25),
        (0.25, 6.25),
        (0.25, 6.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(45.0, 6.0), 0.0),
        (eave(30.0, 6.0), 0.8),
        (eave(45.0, 6.0), 0.8),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 6.0), 0.5),
        (eave(30.0, 6.0), 0.5),
        (eave(45.0, 3.0), 0.3),
        (eave(45.0, 6.0), 0.5),
    ];
    let roof = roof(&walls(&pts, &defs)).unwrap();
    let (r2, r3, r5) = (2f64.sqrt(), 3f64.sqrt(), 5f64.sqrt());
    let t = 1.0 / r3;
    let h1 = 4.3 / (1.0 + r3);
    let h3 = 8.3 / (2.0 * r3);
    let mut k = Case::new("a wall passed by a lower overhang".into());
    k.len(
        &roof,
        Eave,
        8.55 + 9.3 + 4.3 + 3.05 + 4.0 + 3.45 + 0.75 + 3.3,
    );
    k.len(&roof, Ridge, 2.55 + (1.65 * r3 - 1.4) + (6.75 - 2.0 * h3));
    k.len(&roof, Hip, 3.3 * r3 + h1 * r3 + r5 * (4.0 * h3 - 1.65));
    k.len(&roof, Valley, h1 * r3 + 1.65 * r5);
    k.eq(
        "abutments and verges",
        roof.length(WallValley) + roof.length(VergeLeft) + roof.length(VergeRight),
        (3.5 + 3.0 + 3.0 + 3.0 + 0.5 * t) * r2,
    );
    k.only(
        &roof,
        &[Eave, Ridge, Hip, Valley, WallValley, VergeLeft, VergeRight],
    );
    let twice = 1.625 + 1.5 + 0.125 * t;
    k.eq("roofed twice", roof.under_overhangs, twice);
    let outline = 8.55 * 9.3 - 1.25 * 2.55 - 0.25 * 0.45;
    let p1 = r3 * (6.75 * h3 - h3 * h3 + 2.55 * h1);
    // `P5` lies between its valley `x = -0.25 + √3·(3.3 - y)` and, from
    // the south, its hip with `P0` `x = -0.25 + √3·y`, the ridge on
    // `x = -0.25 + √3·h3` and its hip with `P4` `x = -0.25 + √3·(6.75 - y)`.
    let p5 = r3
        * ((h3 * h3 - 3.3 * h3) - (1.65 * 1.65 - 3.3 * 1.65)
            + ((h3 - 3.3) * (3.3 - h3) + (3.3 * 3.3 - h3 * h3) / 2.0)
            + h3 * (6.75 - h3 - 3.3)
            + h3 * h3 / 2.0);
    k.eq(
        "area",
        roof.area(),
        (outline + twice - p1 - p5) * r2 + (p1 + p5) / cos(30.0),
    );
    k.eq("top z", max_z(&roof), 6.0 + h3);
    let mut r = Report::default();
    r.add(k);
    r.finish("a_wall_passed_by_a_lower_overhang_comes_in_as_the_cheek_the_lower_roof_ends_on");
}

/// A house with a small bay in its west wall and eaves at 3 and 6 (found
/// by the random comparison of 2026-12-15, case 8637). Below the
/// overhangs the line of a wall that stands back cuts a wall of the bay
/// off, and the corner of the planes beside that wall never reaches its
/// line: it has no part below the overhangs and the roof is calculated
/// all the same (MODEL-017). What the roof must be is not derived here;
/// refusing every such roof is what this guards against.
#[test]
fn a_wall_cut_off_below_the_overhangs_that_never_comes_in_does_not_refuse_the_roof() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 6.0),
        (0.0, 6.0),
        (0.0, 3.0),
        (-0.75, 3.0),
        (-1.25, 2.5),
        (-0.75, 2.0),
        (0.0, 2.0),
    ];
    let defs = [
        (eave(38.0, 6.0), 0.3),
        (eave(45.0, 6.0), 0.5),
        (eave(45.0, 3.0), 0.8),
        (eave(38.0, 6.0), 0.0),
        (eave(45.0, 3.0), 0.0),
        (eave(30.0, 6.0), 0.0),
        (eave(45.0, 6.0), 0.8),
        (eave(45.0, 6.0), 0.5),
        (eave(45.0, 3.0), 0.5),
    ];
    let r = build(&pts, &defs).unwrap();
    assert!(r.area() > 0.0);
}

/// A deep overhang out of a notch, between two higher eaves (MODEL-017).
/// A house `[0, 12] x [0, 10]` with a notch `[9, 12] x [4, 6]` in its
/// east side. Every plane is at 45° and 6.5 high over its wall line:
/// the walls have eaves at 6 and an overhang of 0.5, but the back wall
/// of the notch, on `x = 9`, has an overhang of 4 and its eave at 2.5
/// on `x = 13`, a canopy that fills the notch and stands 1 m out of it.
/// Its plane is `B: z = 2.5 + (13 - x)`.
///
/// Above 6.5 the roof is that of the wall outline at 45°. The lobes
/// south and north of the notch are 4 wide: each has two hips from its
/// east corners to `(10, 2)` (`(10, 8)`), 2 up, and a ridge 3 long from
/// there to `(7, 2)`, where the valley from the notch's inside corner
/// `(9, 4)` comes up, on `x - y = 5`. From there `B` meets the south
/// plane in a hip on `x + y = 9` to `(4.5, 4.5)`, 4.5 up, where the hip
/// from `(0, 0)` ends; the top ridge runs on `x = 4.5` from `y = 4.5` to
/// 5.5 at 11. Every such line rises 1 over `√2` in plan: `√3` a metre.
/// Below 6.5 the hips go on 0.5 down to the six outside corners of the
/// eave lines, and the two valleys 0.5 down to `(9.5, 4.5, 6)` and
/// `(9.5, 5.5, 6)`, where `B` has the height of the eaves beside it.
///
/// Eaves: 13, 11 and 13 round the house, 5 and 5 on `x = 12.5`, 3 on
/// each side of the notch from `x = 12.5` to the valley, 2 on the
/// canopy. `B` runs under the overhangs of the notch's walls to their
/// wall lines `y = 4` and `y = 6` and ends there in an abutment from
/// `(9, ., 6.5)` to the end of the wall and on along its line as far as
/// a higher plane is above it, to `x = 12.5` (`3.5·√2`); from there to
/// its eave nothing is above it and it ends in a verge (`0.5·√2`).
///
/// In plan: the `13 x 11` eave outline with the notch filled, and the
/// canopy's last `0.5 x 2` beyond it: 144. Roofed twice is `B` under
/// the overhangs on each side: between the wall line and `y = 4.5`
/// from the valley to `x = 12.5`, `∫ (12.5 - (y + 5)) dy` over 0.5,
/// 1.625.
#[test]
fn a_deep_overhang_out_of_a_notch_runs_between_two_higher_eaves() {
    let r2 = 2f64.sqrt();
    let r3 = 3f64.sqrt();
    let pts = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 4.0),
        (9.0, 4.0),
        (9.0, 6.0),
        (12.0, 6.0),
        (12.0, 10.0),
        (0.0, 10.0),
    ];
    let high = || (eave(45.0, 6.0), 0.5);
    let defs = [
        high(),
        high(),
        high(),
        (eave(45.0, 2.5), 4.0),
        high(),
        high(),
        high(),
        high(),
    ];
    let roof = roof(&walls(&pts, &defs)).unwrap();
    let mut k = Case::new("canopy out of a notch".into());
    k.len(
        &roof,
        Eave,
        13.0 + 11.0 + 13.0 + 5.0 + 5.0 + 3.0 + 3.0 + 2.0,
    );
    k.len(&roof, Ridge, 3.0 + 3.0 + 1.0);
    k.len(&roof, Hip, (2.0 * 5.0 + 4.0 * 2.5 + 2.0 * 2.5) * r3);
    k.len(&roof, Valley, 2.0 * 2.5 * r3);
    k.len(&roof, WallValley, 2.0 * 3.5 * r2);
    k.eq(
        "verges",
        roof.length(VergeLeft) + roof.length(VergeRight),
        2.0 * 0.5 * r2,
    );
    k.only(
        &roof,
        &[Eave, Ridge, Hip, Valley, WallValley, VergeLeft, VergeRight],
    );
    k.eq("roofed twice", roof.under_overhangs, 2.0 * 1.625);
    k.eq("area", roof.area(), (144.0 + 2.0 * 1.625) * r2);
    let mut r = Report::default();
    r.add(k);
    r.finish("a_deep_overhang_out_of_a_notch_runs_between_two_higher_eaves");
}

/// The same roof with one side wall of the notch drawn 3 mm off its line
/// (MODEL-017: within `DRAWN_EPS` a wall is along the step the overhang
/// leaves beside it). Every figure is the one derived above to the 2 cm
/// that 3 mm over 3 m can move a line of this roof; the verge on that
/// side is not square to its eave as drawn (`OS`). Before, the canopy
/// came out narrower than its wall and the roof was refused.
#[test]
fn a_notch_drawn_millimetres_askew_keeps_its_deep_overhang() {
    let r2 = 2f64.sqrt();
    let r3 = 3f64.sqrt();
    let pts = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 4.0),
        (9.0, 4.0),
        (9.0, 6.0),
        (12.0, 5.997),
        (12.0, 10.0),
        (0.0, 10.0),
    ];
    let high = || (eave(45.0, 6.0), 0.5);
    let defs = [
        high(),
        high(),
        high(),
        (eave(45.0, 2.5), 4.0),
        high(),
        high(),
        high(),
        high(),
    ];
    let roof = roof(&walls(&pts, &defs)).unwrap();
    let near = |what: &str, got: f64, want: f64| {
        assert!((got - want).abs() <= 0.02, "{what}: {got} for {want}");
    };
    near("eaves", roof.length(Eave), 55.0);
    near("ridges", roof.length(Ridge), 7.0);
    near("hips", roof.length(Hip), 25.0 * r3);
    near("valleys", roof.length(Valley), 5.0 * r3);
    near("abutments", roof.length(WallValley), 7.0 * r2);
    near(
        "verges",
        roof.length(VergeLeft) + roof.length(VergeRight) + roof.length(VergeOblique),
        r2,
    );
    near("roofed twice", roof.under_overhangs, 3.25);
    near("area", roof.area(), 147.25 * r2);
}

/// A wing with a hip end under the eave of a higher block, whose end
/// plane reaches the block's wall before its sides have met (MODEL-017;
/// found by the review of 2026-12-15, where the end plane went on
/// through the wall into the block). The block `[0, 6] x [0, 10]` has
/// eaves at 4 at 45° with an overhang of 0.5; the wing
/// `[6, 6 + l] x [3.5, 7.5]` has eaves at 0 without overhang, its sides
/// at `q` and its end at `r`.
///
/// The end plane `z = (6 + l - x)·tan r` is `H = l·tan r` high at the
/// wall, below 4. Each hip from an end corner reaches the wall
/// `w = H / tan q` from the side wall, less than half the width, so at
/// the wall the side planes are `w` wide and the end plane `4 - 2·w`.
/// All three end on the wall of the block, whose face goes on across
/// the mouth of the wing: the side planes in abutments `w / cos q` long,
/// the end plane level against it, `4 - 2·w` long. The hips are
/// `√(l² + w² + H²)`. A side plane is a triangle `l·w/2` in plan, the end
/// plane the rest of `4·l`. The block's roof is whole, the hip roof of
/// `7 x 11`, and its overhang lies over the wing's `0.5 x 4`. Where the
/// hips meet before the wall (`w >= 2`) the wing has a ridge to the
/// wall and only its sides end on it.
#[test]
fn a_hipped_wing_that_reaches_the_higher_wall_before_it_closes_ends_on_it() {
    let mut rep = Report::default();
    for (l, q, r) in [
        (3.0, 60.0, 20.0),
        (1.5, 45.0, 45.0),
        (4.0, 50.0, 15.0),
        (2.2, 45.0, 45.0),
        (3.0, 30.0, 50.0),
    ] {
        let (m, n, c, b, e, o, p) = (6.0, 10.0, 5.5, 2.0, 4.0, 0.5, 45.0);
        let pts = [
            (0.0, 0.0),
            (m, 0.0),
            (m, c - b),
            (m + l, c - b),
            (m + l, c + b),
            (m, c + b),
            (m, n),
            (0.0, n),
        ];
        let defs = [
            (eave(p, e), o),
            (eave(p, e), o),
            (eave(q, 0.0), 0.0),
            (eave(r, 0.0), 0.0),
            (eave(q, 0.0), 0.0),
            (eave(p, e), o),
            (eave(p, e), o),
            (eave(p, e), o),
        ];
        let roof = roof(&walls(&pts, &defs)).unwrap();
        let mut k = Case::new(format!("hipped wing l={l} {q}/{r}"));
        let (ww, dd) = (m + 2.0 * o, n + 2.0 * o);
        let half = 0.5 * ww;
        let main_hips = 4.0 * (2.0 * half * half + (half * tan(p)).powi(2)).sqrt();
        let main = ww * dd / cos(p);
        k.len(&roof, Eave, 2.0 * (ww + dd) + 2.0 * l + 2.0 * b);
        let h = l * tan(r);
        let w = h / tan(q);
        if w < b {
            assert!(h < e);
            k.len(&roof, Ridge, dd - ww);
            k.len(&roof, Hip, main_hips + 2.0 * (l * l + w * w + h * h).sqrt());
            k.len(&roof, WallValley, 2.0 * w / cos(q));
            k.len(&roof, WallFront, 2.0 * b - 2.0 * w);
            k.only(&roof, &[Eave, Ridge, Hip, WallValley, WallFront]);
            k.eq(
                "area",
                roof.area(),
                main + l * w / cos(q) + l * (2.0 * b - w) / cos(r),
            );
        } else {
            // The hips meet `d` from the end, `b·tan q` up, and a ridge
            // runs from there to the wall; the sides end on the wall
            // over their whole rise.
            let top = b * tan(q);
            let d = top / tan(r);
            assert!(d < l && top < e);
            k.len(&roof, Ridge, dd - ww + l - d);
            k.len(
                &roof,
                Hip,
                main_hips + 2.0 * (d * d + b * b + top * top).sqrt(),
            );
            k.len(&roof, WallValley, 2.0 * b / cos(q));
            k.only(&roof, &[Eave, Ridge, Hip, WallValley]);
            k.eq(
                "area",
                roof.area(),
                main + (2.0 * l * b - b * d) / cos(q) + b * d / cos(r),
            );
        }
        k.eq("roofed twice", roof.under_overhangs, o * 2.0 * b);
        k.eq("top z", max_z(&roof), e + half * tan(p));
        rep.add(k);
    }
    rep.finish("a_hipped_wing_that_reaches_the_higher_wall_before_it_closes_ends_on_it");
}

/// MODEL-017: a plane ends on the line of walls that stand back only
/// where the higher building lies behind that line. An overhang out of a
/// shallow notch hangs in the open when it comes to the line of the two
/// walls beside the notch, so its plane goes on to its own wall.
///
/// Every plane is at 45° and 6 high over its wall line (eave
/// `6 - overhang`), so above 6 the roof is that of the walls without
/// overhangs. Walls: `y = 0`; `x = 12.25`; a spur `[12, 12.25]` wide
/// beside the notch `[9, 12] x [5.75, 6]`; `y = 6` from 9 to 3; a wing
/// `[0, 3] x [6, 8]`; `x = 0`. Ridges, `h` above 6:
/// - the spur, 0.25 wide: its planes meet on `x = 12.125` at `h = 0.125`,
///   from the valley with the notch's back at `y = 5.625` to where the
///   plane of the 0.25 long wall on `y = 6` has closed, `y = 5.875`: 0.25.
/// - the wing, 3 wide: on `x = 1.5` from its hips at `y = 6.5` to the
///   valley and the hip of the house at `y = 4.5`: 2.
/// - the house, 6 deep west of the notch: on `y = 3` from `x = 3` to the
///   strip of the notch's side wall at `x = 6`: 3.
/// - the house, 5.75 deep at the notch: on `y = 2.875` from that strip at
///   `x = 6.125` to the hip of the east wall at `x = 12.25 - 2.875`: 3.25.
#[test]
fn an_overhang_out_of_a_shallow_notch_goes_on_to_its_own_wall() {
    let pts = [
        (0.0, 0.0),
        (12.25, 0.0),
        (12.25, 6.0),
        (12.0, 6.0),
        (12.0, 5.75),
        (9.0, 5.75),
        (9.0, 6.0),
        (3.0, 6.0),
        (3.0, 8.0),
        (0.0, 8.0),
    ];
    let over = [0.0, 0.5, 0.5, 0.8, 0.5, 0.3, 0.3, 0.5, 0.5, 0.5];
    let defs: Vec<_> = over.iter().map(|o| (eave(45.0, 6.0 - o), *o)).collect();
    let roof = roof(&walls(&pts, &defs)).unwrap();
    let mut k = Case::new("an overhang out of a shallow notch".into());
    k.len(&roof, Ridge, 0.25 + 2.0 + 3.0 + 3.25);
    k.eq("top z", max_z(&roof), 9.0);
    assert!(
        roof.length(WallFront) == 0.0,
        "no plane ends level on a wall: {}",
        roof.length(WallFront)
    );
    let mut r = Report::default();
    r.add(k);
    r.finish("an_overhang_out_of_a_shallow_notch_goes_on_to_its_own_wall");
}

/// MODEL-017, MODEL-012 (found by the review of 2026-12-15): two walls in
/// one line are one plane of the sweep, but only one of them may stand
/// back. A house `[0, 8] x [0, 8]` with a bay `[-1, 0] x [4, 7]` on its
/// west wall: the bay's south wall has a low eave with an overhang, so
/// the house wall south of the bay stands back; its north wall has no
/// overhang and the eave of the house, so the house wall north of it
/// does not. The roof is the same from whichever wall the outline is
/// drawn; before, the bay's end plane ended on the house wall's line
/// from four of the eight. This test holds only that the answer does
/// not depend on the first wall; that the end plane ends on the house
/// wall's line is held by
/// `a_house_wall_goes_on_above_a_bay_whatever_the_overhangs_of_its_pieces`.
#[test]
fn walls_in_line_of_which_one_stands_back_give_one_roof_from_every_wall() {
    let pts = [
        (0.0, 0.0),
        (8.0, 0.0),
        (8.0, 8.0),
        (0.0, 8.0),
        (0.0, 7.0),
        (-1.0, 7.0),
        (-1.0, 4.0),
        (0.0, 4.0),
    ];
    let house = || (eave(45.0, 5.0), 0.5);
    let defs = [
        house(),
        house(),
        house(),
        house(),
        (eave(45.0, 5.0), 0.0),
        (eave(45.0, 2.0), 0.0),
        (eave(45.0, 2.0), 0.5),
        house(),
    ];
    let figures = |first: usize| {
        let mut p = pts.to_vec();
        let mut d = defs.to_vec();
        p.rotate_left(first);
        d.rotate_left(first);
        let r = roof(&walls(&p, &d)).unwrap();
        (
            r.area(),
            r.length(Eave),
            r.length(WallFront),
            r.under_overhangs,
        )
    };
    let want = figures(0);
    for first in 1..pts.len() {
        let got = figures(first);
        for (a, b) in [
            (got.0, want.0),
            (got.1, want.1),
            (got.2, want.2),
            (got.3, want.3),
        ] {
            assert!(
                (a - b).abs() <= 1e-9,
                "from wall {first}: {got:?} for {want:?}"
            );
        }
    }
}

/// MODEL-017: a plane that reaches the line of a wall standing back on
/// one side of it only has its own ground ahead and goes on beside that
/// wall. All planes at 45°. The low part `[0, 5] x [0, 8]` has its south
/// eave `P` at 3 on `y = 0`; the high part `[5, 10] x [1, 8]` has its
/// south eave `W` at 5 with an overhang of 0.5 (eave line `y = 0.5`), on
/// its wall line at 5.5. The step between them, on `x = 5`, is a gable,
/// as are the walls on `x = 0` and `x = 10`; the north eave `N` on
/// `y = 8` is at 5.
///
/// `P` is `z = 3 + y`: it reaches the line of `W` at 4, while `W` still
/// stands, and goes on to its ridge with `N` (`z = 13 - y`) on `y = 5`.
/// `W` is `z = 4.5 + y`, 1.5 above `P`, and meets `N` on `y = 4.25`. On
/// `x = 5` the gable's face goes on as the cheek between the two: `P`
/// ends on the gable in a verge over 1 m and runs along the cheek to
/// `y = 5` (`4·√2`); above the cheek `W` ends in a verge from its eave to
/// its ridge (`3.75·√2`) and `N` from there to `y = 5` (`0.75·√2`). On
/// `x = 0` the verges are 5 and 3 long in plan, on `x = 10` twice 3.75.
/// Eaves 5, 5 and 10; ridges 5 and 5; plan 75 and the overhang
/// `5 x 0.5`, nothing roofed twice.
#[test]
fn a_plane_goes_on_beside_a_single_wall_that_stands_back() {
    let r2 = 2f64.sqrt();
    let pts = [
        (0.0, 0.0),
        (5.0, 0.0),
        (5.0, 1.0),
        (10.0, 1.0),
        (10.0, 8.0),
        (0.0, 8.0),
    ];
    let defs = [
        (eave(45.0, 3.0), 0.0),
        (gable(), 0.0),
        (eave(45.0, 5.0), 0.5),
        (gable(), 0.0),
        (eave(45.0, 5.0), 0.0),
        (gable(), 0.0),
    ];
    let roof = roof(&walls(&pts, &defs)).unwrap();
    let mut k = Case::new("a plane beside a single wall that stands back".into());
    k.len(&roof, Eave, 20.0);
    k.len(&roof, Ridge, 10.0);
    k.eq(
        "verges and the abutment on the cheek",
        roof.length(VergeLeft) + roof.length(VergeRight) + roof.length(WallValley),
        (5.0 + 3.0 + 3.75 + 3.75 + 1.0 + 4.0 + 3.75 + 0.75) * r2,
    );
    k.only(&roof, &[Eave, Ridge, VergeLeft, VergeRight, WallValley]);
    k.eq("roofed twice", roof.under_overhangs, 0.0);
    k.eq("area", roof.area(), 77.5 * r2);
    k.eq("top z", max_z(&roof), 8.75);
    let mut r = Report::default();
    r.add(k);
    r.finish("a_plane_goes_on_beside_a_single_wall_that_stands_back");
}

/// MODEL-017 (found by the review of 2026-12-15): the same wing against
/// a block without overhangs. The block's walls beside the wing then
/// stand on their wall lines as they are, upright to their eave at 4,
/// and the wing's end plane ends on their line all the same. The block
/// `[0, 6] x [0, 10]` at 45° is `60·√2`; the wing, 3 long with sides at
/// 60° and its end at 20°, is `H = 3·tan 20°` high at the wall and its
/// hips reach it `w = H / tan 60°` from the sides: two side planes of
/// `3·w/2` in plan and the end plane with the rest of `4 x 3`. Before,
/// the end plane went on into the block (93.64 for 99.39).
#[test]
fn a_hipped_wing_ends_on_a_higher_wall_without_an_overhang() {
    let (l, q, r) = (3.0, 60.0, 20.0);
    let pts = [
        (0.0, 0.0),
        (6.0, 0.0),
        (6.0, 3.5),
        (6.0 + l, 3.5),
        (6.0 + l, 7.5),
        (6.0, 7.5),
        (6.0, 10.0),
        (0.0, 10.0),
    ];
    let block = || (eave(45.0, 4.0), 0.0);
    let defs = [
        block(),
        block(),
        (eave(q, 0.0), 0.0),
        (eave(r, 0.0), 0.0),
        (eave(q, 0.0), 0.0),
        block(),
        block(),
        block(),
    ];
    let roof = build(&pts, &defs).unwrap();
    let h = l * tan(r);
    let w = h / tan(q);
    let mut k = Case::new("a wing against a block without overhangs".into());
    k.len(&roof, WallFront, 4.0 - 2.0 * w);
    k.len(&roof, WallValley, 2.0 * w / cos(q));
    k.eq(
        "area",
        roof.area(),
        60.0 * 2f64.sqrt() + l * w / cos(q) + (4.0 * l - l * w) / cos(r),
    );
    k.eq("roofed twice", roof.under_overhangs, 0.0);
    let mut rep = Report::default();
    rep.add(k);
    rep.finish("a_hipped_wing_ends_on_a_higher_wall_without_an_overhang");
}

/// MODEL-017: two walls in one line that both stand back are one plane,
/// and the one a lower overhang passes still comes into the roof. All
/// planes at 45° through one height, 6, over the wall lines, so above 6
/// the roof is that of the walls without overhangs. The house
/// `[0, 8] x [0, 6]` has its eaves at 5.5 (overhang 0.5); a bay
/// `[6.5, 7.5] x [6, 8]` on its north wall has them at 5.2 (overhang
/// 0.8). The north wall is in two pieces: 6.5 long west of the bay and
/// 0.5 long east of it, shorter than the bay's overhang, which passes it and the house's
/// east eave line `x = 8.5` too.
///
/// Without overhangs the house has its ridge on `y = 3` from `x = 3` to
/// `x = 5` (2), and the bay its ridge on `x = 7` at 6.5 from `y = 7.5`
/// to the north plane (`z = 12 - y`) at `y = 5.5` (2): 4 in all.
/// The north eave is on `y = 6.5` at 5.5: west of the bay from
/// `x = -0.5` to where the bay's west plane (`z = x - 0.5`) is at 5.5,
/// `x = 6` (6.5), and east of it from where the bay's east plane
/// (`z = 13.5 - x`) is at 5.5, `x = 8`, to the corner at `x = 8.5`
/// (0.5): 7 in all. Before, the short piece never came in, because its
/// plane was already in the front by the long piece.
#[test]
fn a_passed_wall_in_line_with_another_that_stands_back_comes_into_the_roof() {
    let pts = [
        (0.0, 0.0),
        (8.0, 0.0),
        (8.0, 6.0),
        (7.5, 6.0),
        (7.5, 8.0),
        (6.5, 8.0),
        (6.5, 6.0),
        (0.0, 6.0),
    ];
    let house = || (eave(45.0, 5.5), 0.5);
    let bay = || (eave(45.0, 4.5), 1.5);
    let defs = [
        house(),
        house(),
        house(),
        bay(),
        bay(),
        bay(),
        house(),
        house(),
    ];
    let r = roof(&walls(&pts, &defs)).unwrap();
    assert!((r.length(Ridge) - 4.0).abs() <= 1e-9, "{}", r.length(Ridge));
    let north: f64 = r
        .lines
        .iter()
        .filter(|l| l.kind == Eave && (l.a[1] - 6.5).abs() <= 1e-9 && (l.b[1] - 6.5).abs() <= 1e-9)
        .map(|l| l.length())
        .sum();
    assert!((north - 7.0).abs() <= 1e-9, "{north}");
}

/// MODEL-017: a house wall goes on above the roof of a bay in front of
/// it whatever the overhangs of its two pieces. All planes at 45°. The
/// house `[0, 8] x [0, 8]` has its eaves at 5; the bay `[-1, 0] x [4, 7]`
/// on its west wall has its west and south eaves at 2 and on its north
/// side a wall up to 5, all three without an overhang. The house walls
/// have an overhang of 0.5 but for the piece of the west wall north of
/// the bay, which has 0, 1 cm, 30 cm or 0.5.
///
/// The bay's end plane `z = 3 + x` meets its south plane `z = y - 2` in
/// a hip from `(-1, 4)` that reaches the wall line `x = 0` at `y = 5`,
/// height 3. The house wall is there to at least 5 on both sides of the
/// bay, so it goes on between them: the end plane ends on it in a wall
/// front from `y = 5` to the bay's north wall at `y = 7`, 2 long, for
/// every overhang. Nothing of the bay reaches 5, so the roof has neither
/// a ridge (the house is a square with four planes at one pitch whose
/// eaves are no more than 0.5 apart in height) nor a shed top. The bay's
/// own eaves are 3 and 1 long at 2.
/// Before, with an overhang of 1 cm or 30 cm the north piece stayed on
/// its eave line below the overhangs, the bay's planes ran on past the
/// wall line and the roof had a ridge and a shed top.
#[test]
fn a_house_wall_goes_on_above_a_bay_whatever_the_overhangs_of_its_pieces() {
    let pts = [
        (0.0, 0.0),
        (8.0, 0.0),
        (8.0, 8.0),
        (0.0, 8.0),
        (0.0, 7.0),
        (-1.0, 7.0),
        (-1.0, 4.0),
        (0.0, 4.0),
    ];
    for north in [0.0, 0.01, 0.3, 0.5] {
        let house = |o: f64| (eave(45.0, 5.0), o);
        let defs = [
            house(0.5),
            house(0.5),
            house(0.5),
            house(north),
            (eave(45.0, 5.0), 0.0),
            (eave(45.0, 2.0), 0.0),
            (eave(45.0, 2.0), 0.0),
            house(0.5),
        ];
        for first in 0..pts.len() {
            let mut p = pts.to_vec();
            let mut d = defs.to_vec();
            p.rotate_left(first);
            d.rotate_left(first);
            let r = roof(&walls(&p, &d)).unwrap();
            for (kind, want) in [(WallFront, 2.0), (Ridge, 0.0), (ShedTop, 0.0)] {
                assert!(
                    (r.length(kind) - want).abs() <= 1e-9,
                    "overhang {north} from wall {first}: {kind:?} {} for {want}",
                    r.length(kind)
                );
            }
            let low: f64 = r
                .lines
                .iter()
                .filter(|l| l.kind == Eave && (l.a[2] - 2.0).abs() <= 1e-9)
                .map(|l| l.length())
                .sum();
            assert!((low - 4.0).abs() <= 1e-9, "overhang {north}: {low}");
        }
    }
}

/// MODEL-017: a wall in the line of one that stands back does not stand
/// back with it across a wing that is as high as itself. The house
/// `[0, 16] x [0, 8]` has a porch `[2.5, 4.5] x [-2, 0]` on its south
/// wall. The porch (22°, its east wall 60°) and the south wall west of it
/// (60°) have their eaves at 3.5; the south wall east of it (20°) has its
/// eave at 4.2, the north wall (22°) at 4, the east (30°) and west (22°)
/// walls at 3.5. Every overhang is 0.8. The porch's east eave runs into
/// the higher south wall east of it, which stands back; nothing is lower
/// than the south wall west of the porch, whose plane meets the porch's
/// in a valley from the corner of their eave lines.
///
/// Every wall has an overhang, so every eave of the roof lies on an eave
/// line, at 3.5, 4 or 4.2. Before, the west piece stood back too and the
/// roof had an eave on the south wall line at `3.5 + 0.8·tan 60°`.
#[test]
fn a_wall_does_not_stand_back_across_a_wing_as_high_as_itself() {
    let pts = [
        (0.0, 0.0),
        (2.5, 0.0),
        (2.5, -2.0),
        (4.5, -2.0),
        (4.5, 0.0),
        (16.0, 0.0),
        (16.0, 8.0),
        (0.0, 8.0),
    ];
    let defs = [
        (eave(60.0, 3.5), 0.8),
        (eave(22.0, 3.5), 0.8),
        (eave(22.0, 3.5), 0.8),
        (eave(60.0, 3.5), 0.8),
        (eave(20.0, 4.2), 0.8),
        (eave(30.0, 3.5), 0.8),
        (eave(22.0, 4.0), 0.8),
        (eave(22.0, 3.5), 0.8),
    ];
    let r = roof(&walls(&pts, &defs)).unwrap();
    for l in r.lines.iter().filter(|l| l.kind == Eave) {
        for z in [l.a[2], l.b[2]] {
            assert!(
                [3.5, 4.0, 4.2].iter().any(|e| (z - e).abs() <= 1e-9),
                "an eave at {z}: {:?} - {:?}",
                l.a,
                l.b
            );
        }
    }
}

/// The ridges of a roof all of whose planes are at 6 over their wall
/// lines at 45°, with the overhangs `o` wall by wall: their length in plan
/// and their heights.
fn plate_ridges(pts: &[(f64, f64)], o: &[f64]) -> (f64, Vec<f64>) {
    let defs: Vec<_> = o.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect();
    let r = roof(&walls(pts, &defs)).unwrap();
    let ridges: Vec<_> = r.lines.iter().filter(|l| l.kind == Ridge).collect();
    (
        ridges
            .iter()
            .map(|l| (l.a[0] - l.b[0]).hypot(l.a[1] - l.b[1]))
            .sum(),
        ridges.iter().map(|l| l.a[2]).collect(),
    )
}

/// MODEL-017: a wall shorter than the overhang of the eave beside it
/// comes into the roof whether it stands back, has no overhang or has its
/// eave at that eave's height. Every plane of these roofs is at 6 over
/// its wall line at 45°, so above the walls the roof is that of the walls
/// without overhangs.
///
/// The house `[0, 6] x [0, 8]` with a bay `[6, 7] x [0.5, 2.5]` on its
/// east wall has a ridge of 2 at 9 (`x = 3`, `y` 3 to 5) and the bay's
/// ridge of 1 at 7 (`y = 1.5`, `x` 5 to 6). The bay's south wall has an
/// overhang of 0.8 past the house wall of 0.5 between the bay and the
/// south-east corner. With no other overhang that wall has its eave of
/// 0.5 at 6, the bay's south plane ends on it from `(6, 0, 5.5)` to
/// `(6, 0.5, 6)` (`0.5·√2`) and the overhang ends in a verge from
/// `(6, -0.3, 5.2)` to `(6, 0, 5.5)`. Before, that wall was no part of
/// the roof and the bay's ridge lay at 7.25.
///
/// With overhangs of 1 cm on that wall, on the bay's other walls and on
/// the east wall north of the bay, both pieces of the east wall stand
/// back and are one plane; the short one's side in the eave outline is a
/// point, the long one's is not. Before, the one edge they are was a point
/// for both.
#[test]
fn a_wall_shorter_than_the_overhang_beside_it_comes_into_the_roof() {
    let pts = [
        (0.0, 0.0),
        (2.0, 0.0),
        (6.0, 0.0),
        (6.0, 0.5),
        (7.0, 0.5),
        (7.0, 2.5),
        (6.0, 2.5),
        (6.0, 8.0),
        (0.0, 8.0),
    ];
    let o = [0.0, 0.0, 0.0, 0.8, 0.0, 0.0, 0.0, 0.0, 0.0];
    let (length, heights) = plate_ridges(&pts, &o);
    assert!((length - 3.0).abs() <= 1e-9, "ridges {length}");
    assert!(
        heights
            .iter()
            .all(|z| (z - 7.0).abs() <= 1e-9 || (z - 9.0).abs() <= 1e-9),
        "{heights:?}"
    );
    let defs: Vec<_> = o.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect();
    let r = roof(&walls(&pts, &defs)).unwrap();
    let on_the_short_wall = |kind| {
        r.lines
            .iter()
            .filter(|l| {
                l.kind == kind
                    && (l.a[0] - 6.0).abs() <= 1e-9
                    && (l.b[0] - 6.0).abs() <= 1e-9
                    && l.a[1].max(l.b[1]) <= 0.5 + 1e-9
            })
            .map(|l| ((l.a[1] - l.b[1]).powi(2) + (l.a[2] - l.b[2]).powi(2)).sqrt())
            .sum::<f64>()
    };
    assert!((on_the_short_wall(Eave) - 0.5).abs() <= 1e-9);
    assert!((on_the_short_wall(WallValley) - 0.5 * 2f64.sqrt()).abs() <= 1e-9);
    assert!((on_the_short_wall(VergeLeft) - 0.3 * 2f64.sqrt()).abs() <= 1e-9);

    let (length, heights) = plate_ridges(&pts, &[1.5, 0.3, 0.01, 0.8, 0.01, 0.01, 0.01, 0.0, 0.0]);
    assert!((length - 3.0).abs() <= 1e-9, "ridges {length}");
    assert!(
        heights
            .iter()
            .all(|z| (z - 7.0).abs() <= 1e-9 || (z - 9.0).abs() <= 1e-9),
        "{heights:?}"
    );
}

/// MODEL-017: the same for a wall whose eave is at the height of the eave
/// that passes it. The house `[0, 8]²` has a bay `[-0.4, 0] x [3, 5]` on
/// its west wall; the bay's south wall (0.4 long) and the west wall south
/// of it have overhangs of 0.8 and their eaves at 5.2. The planes are all
/// at 6 over their wall lines at 45°: the house's four planes meet in
/// `(4, 4, 10)` and the bay's ridge is `y = 4` at 7 from `x = 0.6` (the
/// hip end over its west wall) to `x = 1` (the house's west plane), 0.4
/// long. Before, the bay's south wall was no part of the roof and the
/// bay's roof ended in a shed top at 8.4.
#[test]
fn a_wall_passed_by_an_eave_at_its_own_height_comes_into_the_roof() {
    let pts = [
        (0.0, 0.0),
        (8.0, 0.0),
        (8.0, 8.0),
        (0.0, 8.0),
        (0.0, 5.0),
        (-0.4, 5.0),
        (-0.4, 3.0),
        (0.0, 3.0),
    ];
    let o = [0.0, 0.5, 1.5, 0.5, 0.0, 0.0, 0.8, 0.8];
    let (length, heights) = plate_ridges(&pts, &o);
    assert!((length - 0.4).abs() <= 1e-9, "ridges {length}");
    assert!(
        heights.iter().all(|z| (z - 7.0).abs() <= 1e-9),
        "{heights:?}"
    );
    let defs: Vec<_> = o.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect();
    let r = roof(&walls(&pts, &defs)).unwrap();
    assert!(r.lines.iter().all(|l| l.kind != ShedTop));
}

/// MODEL-017: walls side by side in one line have no wing between them,
/// and one of them does not stand back for the other across nothing. The
/// house `[0, 6]²` has a bay `[2.5, 5.5] x [6, 9]` on its north wall and a
/// bay `[-1, 0] x [4, 5]` on its west wall; the north wall west of the
/// north bay is two walls, with overhangs of 0.5 and 0.8. Every plane is
/// at 6 over its wall line at 45°: the ridges are the house's point at
/// `(3, 3)`, the north bay's from `(4, 4.5)` to `(4, 7.5)` at 7.5 (3) and
/// the west bay's from `(-0.5, 4.5)` to `(0.5, 4.5)` at 6.5 (1), 4 in all.
#[test]
fn walls_side_by_side_in_one_line_do_not_stand_back_for_each_other() {
    let pts = [
        (0.0, 0.0),
        (6.0, 0.0),
        (6.0, 6.0),
        (5.5, 6.0),
        (5.5, 9.0),
        (2.5, 9.0),
        (2.5, 6.0),
        (1.5, 6.0),
        (0.0, 6.0),
        (0.0, 5.0),
        (-1.0, 5.0),
        (-1.0, 4.0),
        (0.0, 4.0),
    ];
    let o = [
        0.0, 0.5, 0.5, 0.0, 0.0, 1.5, 0.5, 0.8, 0.0, 1.5, 1.5, 0.5, 1.5,
    ];
    let (length, heights) = plate_ridges(&pts, &o);
    assert!((length - 4.0).abs() <= 1e-9, "ridges {length}");
    assert!(
        heights
            .iter()
            .all(|z| (z - 7.5).abs() <= 1e-9 || (z - 6.5).abs() <= 1e-9),
        "{heights:?}"
    );
}

/// MODEL-017: a wall whose overhang passes the whole of the wall in its
/// line that stands back beside it stands back with it. The house
/// `[0, 8] x [0, 8]` has a bay `[8, 8.5] x [2, 3]` on its east wall; the
/// east wall south of the bay is two walls of 1 with overhangs of 1.5
/// and 0.5, and the bay's south wall has an overhang of 1.5. Every plane
/// is at 6 over its wall line at 45°, so the roof above the walls is that
/// without overhangs: the house's point at `(4, 4)` and the bay's ridge
/// of 0.5 at 6.5 (`y = 2.5`). With only the middle wall standing back
/// both overhangs of 1.5 passed it, neither it nor the bay's south wall
/// came into the roof, and a ridge lay at 7.5 over `y = 1.5`.
///
/// The second roof (review of the change that parted such walls) adds a
/// bay on the west wall and was refused.
#[test]
fn an_overhang_past_the_whole_wall_that_stands_back_beside_it_stands_back_too() {
    let pts = [
        (0.0, 0.0),
        (8.0, 0.0),
        (8.0, 1.0),
        (8.0, 2.0),
        (8.5, 2.0),
        (8.5, 3.0),
        (8.0, 3.0),
        (8.0, 8.0),
        (0.0, 8.0),
    ];
    let o = [0.0, 1.5, 0.5, 1.5, 0.5, 1.5, 0.5, 0.0, 0.0];
    let (length, heights) = plate_ridges(&pts, &o);
    assert!((length - 0.5).abs() <= 1e-9, "ridges {length}");
    assert!(
        heights.iter().all(|z| (z - 6.5).abs() <= 1e-9),
        "{heights:?}"
    );
    // The house `[0, 6] x [0, 8]` with the bays `[6, 6.5] x [2, 3]` and
    // `[-1, 0] x [5, 7]`: a ridge of 2 at 9 (`x = 3`, `y` 3 to 5), the
    // east bay's of 0.5 at 6.5 and the west bay's of 1 at 7, 3.5 in all.
    let pts = [
        (0.0, 0.0),
        (6.0, 0.0),
        (6.0, 1.0),
        (6.0, 2.0),
        (6.5, 2.0),
        (6.5, 3.0),
        (6.0, 3.0),
        (6.0, 4.0),
        (6.0, 8.0),
        (0.0, 8.0),
        (0.0, 7.0),
        (-1.0, 7.0),
        (-1.0, 5.0),
        (0.0, 5.0),
    ];
    let o = [
        1.5, 0.5, 0.8, 1.5, 0.0, 0.01, 0.01, 0.01, 0.3, 0.01, 1.5, 0.0, 0.01, 0.8,
    ];
    let (length, heights) = plate_ridges(&pts, &o);
    assert!((length - 3.5).abs() <= 1e-9, "ridges {length}");
    assert!(
        heights
            .iter()
            .all(|z| [9.0, 7.0, 6.5].iter().any(|h| (z - h).abs() <= 1e-9)),
        "{heights:?}"
    );
}

/// MODEL-017: walls in one line that the overhangs beside them pass
/// together all come into the roof. The house `[0, 10] x [0, 6]` has a
/// wing `[0.5, 1.5] x [-0.5, 0]` on its south wall; the south wall west of
/// the wing is two walls of 0.25 with overhangs of 1 cm and 0. The wing's
/// west wall has an overhang of 0.8, past both and past the house's west
/// wall, which has none. Every plane is at 6 over its wall line at 45°,
/// so the roof above the walls is that without overhangs: the house's
/// ridge on `y = 3` at 9 from `x = 3` to `x = 7` (4) and the wing's on
/// `x = 1` at 6.5 from `y = 0` to `y = 0.5`, where it meets the south
/// plane (0.5). Before, neither of the two walls came in and the short
/// ridge lay at 6.75, between the wing's east plane and the house's west
/// plane.
#[test]
fn walls_in_one_line_that_overhangs_pass_together_all_come_into_the_roof() {
    let pts = [
        (0.0, 0.0),
        (0.25, 0.0),
        (0.5, 0.0),
        (0.5, -0.5),
        (1.5, -0.5),
        (1.5, 0.0),
        (10.0, 0.0),
        (10.0, 6.0),
        (0.0, 6.0),
    ];
    let o = [0.01, 0.0, 0.8, 0.8, 0.01, 0.8, 0.5, 0.01, 0.0];
    let (length, heights) = plate_ridges(&pts, &o);
    assert!((length - 4.5).abs() <= 1e-9, "ridges {length}");
    assert!(
        heights
            .iter()
            .all(|z| (z - 9.0).abs() <= 1e-9 || (z - 6.5).abs() <= 1e-9),
        "{heights:?}"
    );
}

/// MODEL-017: a lower wall whose overhang passes the wall that stands
/// back beside it does not stand back where a higher eave meets that
/// wall, and a wall that stands back for the short wall beside it does
/// not carry that on across a wing (review of the rule above). Every
/// plane is at 6 over its wall line at 45°.
///
/// The house `[0, 10] x [0, 6]` with a wing `[6.5, 9.5] x [6, 9]` and a
/// bay `[-0.5, 0] x [4.5, 5.5]`: ridges of 4 at 9, 3 at 7.5 (the wing's,
/// `x = 8`, `y` 4.5 to 7.5) and 0.5 at 6.5 (the bay's), 7.5 in all.
///
/// The house `[0, 10] x [0, 8]` with a bay `[0.5, 2.5] x [-3, 0]` and one
/// `[-2, 0] x [4, 6]`: ridges of 2 at 10, 3 at 7 (`x = 1.5`, `y` -2 to
/// 1) and 2 at 7 (`y = 5`, `x` -1 to 1), 7 in all.
///
/// The house `[0, 8] x [0, 8]` with a bay `[8, 10] x [1, 4]`: the bay's
/// ridge of 2 at 7.5 (`y = 2.5`, `x` 6.5 to 8.5). It holds only when a
/// wall that stands back elsewhere passes as the eave it is in the sweep
/// in which it stands on its eave line.
#[test]
fn a_wall_stands_back_for_a_short_wall_beside_it_only_where_the_roof_needs_it() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 6.0),
        (9.5, 6.0),
        (9.5, 9.0),
        (6.5, 9.0),
        (6.5, 6.0),
        (5.5, 6.0),
        (0.0, 6.0),
        (0.0, 5.75),
        (0.0, 5.5),
        (-0.5, 5.5),
        (-0.5, 4.5),
        (0.0, 4.5),
    ];
    let o = [
        0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 0.01, 1.5, 0.01, 0.0, 0.8, 0.0, 0.0, 0.0,
    ];
    let (length, heights) = plate_ridges(&pts, &o);
    assert!((length - 7.5).abs() <= 1e-9, "ridges {length}");
    assert!(
        heights
            .iter()
            .all(|z| [9.0, 7.5, 6.5].iter().any(|h| (z - h).abs() <= 1e-9)),
        "{heights:?}"
    );
    let pts = [
        (0.0, 0.0),
        (0.25, 0.0),
        (0.5, 0.0),
        (0.5, -3.0),
        (2.5, -3.0),
        (2.5, 0.0),
        (10.0, 0.0),
        (10.0, 8.0),
        (0.0, 8.0),
        (0.0, 7.0),
        (0.0, 6.0),
        (-2.0, 6.0),
        (-2.0, 4.0),
        (0.0, 4.0),
        (0.0, 3.0),
    ];
    let o = [
        0.8, 0.0, 0.5, 0.0, 0.5, 0.0, 0.0, 0.0, 0.01, 0.5, 1.5, 0.3, 0.5, 0.5, 0.01,
    ];
    let (length, heights) = plate_ridges(&pts, &o);
    assert!((length - 7.0).abs() <= 1e-9, "ridges {length}");
    assert!(
        heights
            .iter()
            .all(|z| (z - 10.0).abs() <= 1e-9 || (z - 7.0).abs() <= 1e-9),
        "{heights:?}"
    );
    let pts = [
        (0.0, 0.0),
        (1.0, 0.0),
        (8.0, 0.0),
        (8.0, 0.5),
        (8.0, 1.0),
        (10.0, 1.0),
        (10.0, 4.0),
        (8.0, 4.0),
        (8.0, 8.0),
        (7.0, 8.0),
        (0.0, 8.0),
        (0.0, 7.0),
    ];
    let o = [0.5, 0.5, 1.5, 0.01, 0.5, 0.0, 0.8, 0.0, 0.3, 0.01, 0.3, 0.0];
    let (length, heights) = plate_ridges(&pts, &o);
    assert!((length - 2.0).abs() <= 1e-9, "ridges {length}");
    assert!(
        heights.iter().all(|z| (z - 7.5).abs() <= 1e-9),
        "{heights:?}"
    );
}

/// MODEL-017: a lower wall whose overhang passes the whole wall that
/// stands back beside it stands back too, whatever meets that wall at its
/// other end, and a wall that stands back as one eave with a wall that
/// does so for a short wall does not carry that on across a wing (review
/// of the narrowing). Every plane is at 6 over its wall line at 45°.
///
/// The house `[0, 10] x [0, 8]` with a bay `[6, 9] x [8, 8.75]`: the
/// house's ridge of 2 at 10 (`y = 4`, `x` 4 to 6) and the bay's at 7.5
/// (`x = 7.5`), from `y = 8.75 - 1.5 = 7.25` to where the north plane has
/// come to 7.5, `y = 6.5`: 0.75, 2.75 in all. Before, the bay's ridge lay
/// at 8.
///
/// The house `[0, 10] x [0, 6]` with a bay `[10, 10.25] x [1, 4]`: the
/// house's ridge of 4 at 9 and the bay's at 7.5 (`y = 2.5`), from
/// `x = 10.25 - 1.5 = 8.75` to where the east plane has come to 7.5,
/// `x = 8.5`: 0.25, 4.25 in all. Before, this roof was refused.
///
/// The second house of the test above, its wall from `(0, 8)` to `(0, 7)`
/// drawn as two walls with one plane, the first with a pitch break at 20
/// that changes nothing: ridges of 7 at 10 and 7 as there (a guard: the
/// roof was this before the inheritance along walls of one plane too).
#[test]
fn a_wall_stands_back_for_the_short_wall_beside_it_whatever_meets_that_wall() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 8.0),
        (9.5, 8.0),
        (9.0, 8.0),
        (9.0, 8.75),
        (6.0, 8.75),
        (6.0, 8.0),
        (0.0, 8.0),
    ];
    let o = [0.0, 0.0, 2.5, 0.5, 0.5, 1.5, 0.5, 0.3, 0.0];
    let (length, heights) = plate_ridges(&pts, &o);
    assert!((length - 2.75).abs() <= 1e-9, "ridges {length}");
    assert!(
        heights
            .iter()
            .all(|z| (z - 10.0).abs() <= 1e-9 || (z - 7.5).abs() <= 1e-9),
        "{heights:?}"
    );
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 0.5),
        (10.0, 1.0),
        (10.25, 1.0),
        (10.25, 4.0),
        (10.0, 4.0),
        (10.0, 6.0),
        (0.0, 6.0),
    ];
    let o = [0.0, 1.5, 0.5, 0.8, 0.0, 0.0, 0.0, 0.0, 0.0];
    let (length, heights) = plate_ridges(&pts, &o);
    assert!((length - 4.25).abs() <= 1e-9, "ridges {length}");
    assert!(
        heights
            .iter()
            .all(|z| (z - 9.0).abs() <= 1e-9 || (z - 7.5).abs() <= 1e-9),
        "{heights:?}"
    );
    let pts = [
        (0.0, 0.0),
        (0.25, 0.0),
        (0.5, 0.0),
        (0.5, -3.0),
        (2.5, -3.0),
        (2.5, 0.0),
        (10.0, 0.0),
        (10.0, 8.0),
        (0.0, 8.0),
        (0.0, 7.5),
        (0.0, 7.0),
        (0.0, 6.0),
        (-2.0, 6.0),
        (-2.0, 4.0),
        (0.0, 4.0),
        (0.0, 3.0),
    ];
    let o = [
        0.8, 0.0, 0.5, 0.0, 0.5, 0.0, 0.0, 0.0, 0.01, 0.01, 0.5, 1.5, 0.3, 0.5, 0.5, 0.01,
    ];
    let mut defs: Vec<_> = o.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect();
    defs[8].0 = broken(45.0, 5.99, &[(20.0, 45.0)]);
    let r = roof(&walls(&pts, &defs)).unwrap();
    let ridges: Vec<_> = r.lines.iter().filter(|l| l.kind == Ridge).collect();
    let length: f64 = ridges
        .iter()
        .map(|l| (l.a[0] - l.b[0]).hypot(l.a[1] - l.b[1]))
        .sum();
    assert!((length - 7.0).abs() <= 1e-9, "ridges {length}");
    assert!(
        ridges
            .iter()
            .all(|l| (l.a[2] - 10.0).abs() <= 1e-9 || (l.a[2] - 7.0).abs() <= 1e-9)
    );
}

/// MODEL-017: a wall that waits is passed by an eave that stands on its
/// eave line in that sweep, whether or not it stands back in another.
/// Every plane is at 6 over its wall line at 45°, so the ridges are those
/// of the walls without overhangs.
///
/// The house `[0, 10] x [0, 6]` with a recess `[6.5, 9.5] x [5.25, 6]` in
/// its north wall and one `[0, 1] x [3, 4]` in its west wall. Heights
/// over 6, by distance from the wall lines. West of the west recess: the
/// strip `y` 4 to 6 has a ridge on `y = 5` at 7 from the hips' meeting
/// `(1, 5)` to the valley from `(1, 4)`, `(2, 5)`: 1. The strip `y` 0 to 3
/// has one on `y = 1.5` at 7.5 from `(1.5, 1.5)` to the valley from
/// `(1, 3)`, `(2.5, 1.5)`: 1. East of the north recess: the planes of its
/// east side and of the east wall meet on `x = 9.75` at 6.25, from the
/// hips' meeting `(9.75, 5.75)` to the valley from `(9.5, 5.25)`,
/// `(9.75, 5)`: 0.75. The south plane and the recess's back plane meet on
/// `y = 2.625` at 8.625, from the east hips' meeting `(7.375, 2.625)` to
/// the valley from `(6.5, 5.25)`, `(3.875, 2.625)`: 3.5. The plane of the
/// recess's west side, a strip between that valley and the hip from
/// `(6.5, 6)`, meets the plane of the west recess's back wall on
/// `x = 3.75` at 8.75, from the south hip `(3.75, 2.75)` to the north one
/// `(3.75, 3.25)`: 0.5. In all 6.75. With `passes` asking whether the
/// passing wall stands back anywhere the ridges came to 6.25.
#[test]
fn a_wall_that_waits_is_passed_by_a_wall_that_stands_back_elsewhere() {
    let pts = [
        (0.0, 0.0),
        (3.0, 0.0),
        (10.0, 0.0),
        (10.0, 6.0),
        (9.5, 6.0),
        (9.5, 5.25),
        (6.5, 5.25),
        (6.5, 6.0),
        (0.0, 6.0),
        (0.0, 4.0),
        (1.0, 4.0),
        (1.0, 3.0),
        (0.0, 3.0),
        (0.0, 2.0),
    ];
    let o = [
        0.5, 0.0, 0.3, 0.0, 0.0, 0.8, 1.5, 0.5, 0.3, 0.3, 0.01, 0.0, 0.0, 0.0,
    ];
    let (length, heights) = plate_ridges(&pts, &o);
    assert!((length - 6.75).abs() <= 1e-9, "ridges {length}");
    assert!(
        heights.iter().all(|z| [7.0, 7.5, 6.25, 8.625, 8.75]
            .iter()
            .any(|h| (z - h).abs() <= 1e-9)),
        "{heights:?}"
    );
}

/// MODEL-012, MODEL-017: where two walls of one line may come in at one
/// corner the one furthest from the overhang that passes them comes
/// first, whichever wall the outline starts at. Every plane is at 6 over its
/// wall line at 45°.
///
/// The house `[0, 10] x [0, 8]` with a bay `[0.5, 1.5] x [-0.5, 0]`, a
/// tower `[7.5, 8] x [8, 10]` and a bay `[-0.5, 0] x [7, 7.5]`: the
/// house's ridge of 2 at 10; the south bay's at 6.5 on `x = 1` from
/// `y = 0` to where the south plane is at 6.5, `y = 0.5`: 0.5; the
/// tower's at 6.25 on `x = 7.75` from `y = 9.75` to where the north plane
/// is at 6.25, `y = 7.75`: 2; the west bay's at 6.25 on `y = 7.25` from
/// `x = -0.25` to `x = 0.25`: 0.5. In all 5. Started at `(0, 7.75)` the
/// ridges came to 5.25 before.
#[test]
fn walls_of_one_line_come_in_alike_from_every_start() {
    let pts = [
        (0.0, 0.0),
        (0.5, 0.0),
        (0.5, -0.5),
        (1.5, -0.5),
        (1.5, 0.0),
        (2.5, 0.0),
        (10.0, 0.0),
        (10.0, 8.0),
        (8.0, 8.0),
        (8.0, 10.0),
        (7.5, 10.0),
        (7.5, 8.0),
        (0.0, 8.0),
        (0.0, 7.75),
        (0.0, 7.5),
        (-0.5, 7.5),
        (-0.5, 7.0),
        (0.0, 7.0),
        (0.0, 6.0),
    ];
    let o = [
        0.8, 0.3, 0.3, 0.3, 1.5, 0.8, 0.5, 0.0, 0.01, 0.0, 0.8, 0.3, 0.3, 0.8, 0.8, 0.3, 0.01,
        0.01, 0.0,
    ];
    let n = pts.len();
    for start in 0..n {
        let p: Vec<_> = (0..n).map(|i| pts[(i + start) % n]).collect();
        let v: Vec<_> = (0..n).map(|i| o[(i + start) % n]).collect();
        let (length, heights) = plate_ridges(&p, &v);
        assert!(
            (length - 5.0).abs() <= 1e-9,
            "from {start}: ridges {length}"
        );
        assert!(
            heights
                .iter()
                .all(|z| [10.0, 6.5, 6.25].iter().any(|h| (z - h).abs() <= 1e-9)),
            "from {start}: {heights:?}"
        );
    }
}

/// MODEL-012, MODEL-017: of a run of walls in one line passed by an
/// overhang round an inside corner at one end, the wall furthest from
/// that overhang comes in first, also where the wall round the outside
/// corner at the other end has an overhang longer than the run: round an
/// outside corner an overhang moves away from the run's line and passes
/// nothing. Every plane is at 6 over its wall line at 45°.
///
/// The house `[0, 6] x [0, 4]` with a bay `[0.5, 1.5] x [-0.5, 0]`. West
/// of the bay the south wall is two walls, `x` 0 to 0.25 with an overhang
/// of 0.01 and 0.25 to 0.5 with one of 0.5; the bay's west wall has an
/// overhang of 1.5 (eave line `x = -1`), its south wall 0.3 (`y = -0.8`),
/// the house's west wall 0.8 (`x = -0.8`), every other wall 0.5.
///
/// Outside the walls (`MODEL-017`; Fable decision 2026-12-22, OPEN-008):
/// every strip is as long as its wall. The eave outline is `[-0.8, 6.5] x
/// [0, 4.5]` (32.85), the bay's strips `[-1, 2] x [-0.8, 0]` (2.4) and the
/// south strip east of them `[2, 6.5] x [-0.5, 0]` (2.25): 37.5. The bay's
/// west plane `5.5 + x` (eave 4.5) lies under three higher eaves, each a
/// plane above it: the wall of 0.5 (`6 + y`, eave 5.5) over `[0.25, 0.5] x
/// [-0.5, 0]` where `y > x - 0.5`, a triangle of 0.03125; the wall of 0.01
/// (eave 5.99) over `[0, 0.25] x [-0.01, 0]`, 0.0025; the house's west
/// overhang (eave 5.2) and the 0.01 round their corner over `[-0.8, 0] x
/// [-0.01, 0]`, 0.008. Twice 0.04175, area `37.54175·√2`. (The sweep left
/// the strips of the two walls out and moved the corner of the west
/// overhang with the bay's: 53.030988, nothing twice.) Above the walls the
/// roof is that of the walls without overhangs: the house's ridge on `y =
/// 2` at 8 from `x = 2` to 4, and the bay's on `x = 1` at 6.5 from `y = 0`
/// to where the south plane is at 6.5, `y = 0.5`: 2.5 in all.
#[test]
fn a_run_passed_round_an_inside_corner_comes_in_alike_from_every_start() {
    let pts = [
        (0.0, 0.0),
        (0.25, 0.0),
        (0.5, 0.0),
        (0.5, -0.5),
        (1.5, -0.5),
        (1.5, 0.0),
        (6.0, 0.0),
        (6.0, 4.0),
        (0.0, 4.0),
    ];
    let o = [0.01, 0.5, 1.5, 0.3, 0.5, 0.5, 0.5, 0.5, 0.8];
    let twice = 0.03125 + 0.0025 + 0.008;
    let area = (37.5 + twice) * 2f64.sqrt();
    let n = pts.len();
    for start in 0..n {
        let p: Vec<_> = (0..n).map(|i| pts[(i + start) % n]).collect();
        let v: Vec<_> = (0..n).map(|i| o[(i + start) % n]).collect();
        let defs: Vec<_> = v.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect();
        let r = roof(&walls(&p, &defs)).unwrap_or_else(|e| panic!("from {start}: {e:?}"));
        assert!(
            (r.area() - area).abs() <= 1e-9,
            "from {start}: area {} for {area}",
            r.area()
        );
        assert!(
            (r.under_overhangs - twice).abs() <= 1e-9,
            "from {start}: roofed twice {}",
            r.under_overhangs
        );
        let (length, heights) = plate_ridges(&p, &v);
        assert!(
            (length - 2.5).abs() <= 1e-9,
            "from {start}: ridges {length}"
        );
        assert!(
            heights
                .iter()
                .all(|z| [8.0, 6.5].iter().any(|h| (z - h).abs() <= 1e-9)),
            "from {start}: {heights:?}"
        );
    }
}

/// MODEL-012, MODEL-021: a wall without length that stays in the front
/// parts the two planes beside it, so a wall waiting between those two
/// planes does not come in across it, whichever wall the outline starts
/// at. Every plane is at 6 over its wall line at 45°.
///
/// The house `[0, 7] x [0, 4]` has a notch `[1, 2] x [0, 0.5]` in its
/// south wall and its south-east part `[6, 7] x [0, 0.5]` cut away. The
/// notch's back wall and the wall `y = 0.5` from 6 to 7 have overhangs of
/// 0.5, so both eave lines lie on `y = 0` with eaves at 5.5: one plane,
/// `z = 5.5 + y`. The south walls `x` 0 to 1 and 2 to 6 have none: one
/// plane, `z = 6 + y`. The wall `x = 6` from 0 to 0.5 is two walls of
/// 0.25, the upper with an overhang of 0.5; the west wall has one of 1
/// (eave at 5), the other walls none. The eave outline is `[-1, 7] x
/// [0, 4]`: the notch's sides (no overhang) are points on `y = 0`, and
/// the two walls on `x = 6` wait between the two planes until the corner
/// of those reaches their line, at `(6, 0)`.
///
/// The notch's back plane reaches its wall line at 6, where the notch's
/// sides start; so above 6 the roof is that of the walls without
/// overhangs. West of the notch the planes of `x = 0` and `x = 1` meet in
/// a ridge on `x = 0.5` at 6.5 from `y = 0.5` (where both meet the south
/// plane) to `y = 1` (where the notch's back plane is at 6.5): 0.5. The
/// planes from `y = 0.5` and `y = 4` meet on `y = 2.25` at 7.75, from
/// where the west plane is that high, `x = 1.75`, to where the east one
/// is, `x = 5.25`, but for the stretch the south plane between the
/// notch and `x = 6` rises above them: its hips from `(2, 0)` and
/// `(6, 0)` meet at `(4, 2)` at 8, and the north plane meets those of
/// `x = 2` and `x = 6` at 7.75 on `x = 3.75` and `x = 4.25`. Ridges 0.5 +
/// 2 + 1 = 3.5 at 6.5 and 7.75; area the outline's 32 times √2. Started
/// at the house's south-west corner the waiting walls came in at the
/// notch's west corner, the notch was lost and the ridge was 3 at 8.
#[test]
fn a_waiting_wall_does_not_come_in_across_a_wall_without_length() {
    let pts = [
        (0.0, 0.0),
        (1.0, 0.0),
        (1.0, 0.5),
        (2.0, 0.5),
        (2.0, 0.0),
        (6.0, 0.0),
        (6.0, 0.25),
        (6.0, 0.5),
        (7.0, 0.5),
        (7.0, 4.0),
        (0.0, 4.0),
    ];
    let o = [0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.5, 0.5, 0.0, 0.0, 1.0];
    let n = pts.len();
    for start in 0..n {
        let p: Vec<_> = (0..n).map(|i| pts[(i + start) % n]).collect();
        let v: Vec<_> = (0..n).map(|i| o[(i + start) % n]).collect();
        let defs: Vec<_> = v.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect();
        let r = roof(&walls(&p, &defs)).unwrap_or_else(|e| panic!("from {start}: {e:?}"));
        assert!(
            (r.area() - 32.0 * 2f64.sqrt()).abs() <= 1e-9,
            "from {start}: area {}",
            r.area()
        );
        let (length, heights) = plate_ridges(&p, &v);
        assert!(
            (length - 3.5).abs() <= 1e-9,
            "from {start}: ridges {length}"
        );
        assert!(
            heights
                .iter()
                .all(|z| [6.5, 7.75].iter().any(|h| (z - h).abs() <= 1e-9)),
            "from {start}: {heights:?}"
        );
    }
}

/// MODEL-017, MODEL-002: the back of a recess that its sides' overhangs
/// close has no plane, however shallow the recess. The house
/// `[0, 10] x [0, 8]` at 45° from 3 with overhangs of 0.5 has a notch
/// `[4, 6] x [8 - d, 8]` in its north wall. The notch's sides have
/// overhangs of 1.2 each, together more than its width of 2, and its back
/// wall an eave at 3.2 with an overhang of 0.3. The sides' eave lines pass
/// each other, so the eave outline is the rectangle `[-0.5, 10.5] x
/// [-0.5, 8.5]`, 11 by 9: a hip roof with a ridge of 2 and an area of
/// `99 sqrt 2`, for a notch 0.31 deep and for one 0.29 deep, shallower
/// than the back wall's overhang.
#[test]
fn a_recess_closed_by_its_sides_overhangs_is_roofed_over_whatever_its_depth() {
    for d in [0.31, 0.29] {
        let pts = [
            (0.0, 0.0),
            (10.0, 0.0),
            (10.0, 8.0),
            (6.0, 8.0),
            (6.0, 8.0 - d),
            (4.0, 8.0 - d),
            (4.0, 8.0),
            (0.0, 8.0),
        ];
        let mut defs = vec![(eave(45.0, 3.0), 0.5); 8];
        defs[3] = (eave(45.0, 3.0), 1.2);
        defs[4] = (eave(45.0, 3.2), 0.3);
        defs[5] = (eave(45.0, 3.0), 1.2);
        let r = build(&pts, &defs).unwrap_or_else(|e| panic!("depth {d}: {e:?}"));
        assert!(
            (r.area() - 99.0 * 2f64.sqrt()).abs() < 1e-9,
            "depth {d}: area {}",
            r.area()
        );
        assert!(
            (r.length(Ridge) - 2.0).abs() < 1e-9,
            "depth {d}: ridge {}",
            r.length(Ridge)
        );
    }
}

/// MODEL-017 (found on a captured roof, 2026-12-16): a wall whose plane
/// has no region in the roof of the eave lines has none below the
/// overhangs either. A house `[0, 12] x [0, 8]` at 45 degrees with gables
/// without overhang east and west and its north eave at 3 with overhang
/// 0.5. In the south wall a notch `[4, 6] x [0, 0.5]`: its back at eave 3
/// with overhang 0.8 (eave line `y = -0.3`, in front of the notch), its
/// west side at eave 2.4 and its east side at eave 3, both with overhang
/// 0.5 (eave lines `x = 4.5` and `x = 5.5`). The south wall west of the
/// notch has its eave at 3, east of it at 2.2, both with overhang 0.5.
/// The low west side makes the back stand on its wall line below the
/// overhangs.
///
/// By hand, east of the notch: the back's plane is `z = 3.3 + y` over
/// `x < 5.5`, the low south plane `z = 2.7 + y` over `x > 5.5`, the north
/// plane `z = 11.5 - y`. The two south planes are parallel, 0.6 apart,
/// and never meet: an upright face on `x = 5.5` stands between them. The
/// east side's eave line `x = 5.5` has only the stretch from `y = -0.5`
/// to `y = -0.3` in the eave outline, at 3; the low plane, starting at
/// 2.2 on `y = -0.5`, is at 2.4 where that stretch ends and comes up to 3
/// only at `y = 0.3`, behind the back's eave line. So its verge passes
/// the whole stretch below it and the east side has no region, and:
/// - east of `x = 5.5` the roof has no line but the low eave on
///   `y = -0.5`, the ridge on `y = 4.4` and the gable's verges on
///   `x = 12`;
/// - ridges on `y = 4.1` (5.5 long, at 7.4) and `y = 4.4` (6.5 long, at
///   7.1): 12;
/// - eaves: the south wall west of the notch from `x = 0` to `x = 3.9`,
///   where the west side's plane `z = 2.4 + (4.5 - x)` comes up to its
///   height; the back's from there to `x = 5.5`: 1.6; the west side's on
///   `x = 4.5` from `y = -0.5` to the back's wall line: 1; the low south
///   wall's 6.5; the north wall's 12. Together 25.
///
/// With the sides' overhangs 0 their eave lines are `x = 4` and `x = 6`
/// and the same holds there: eaves `3.4 + 2.6 + 1 + 6 + 12 = 25`.
///
/// Before, the roof below the overhangs gave the east side an eave from
/// `y = 0.3`, where the low plane reaches its height, to the back's wall
/// line: the upright face stood 0.2 further east beyond `y = 0.5`, with a
/// level edge of 0.2 on that line booked as an eave.
#[test]
fn a_side_wall_under_the_overhang_beside_it_has_no_plane_below_it_either() {
    let pts = [
        (0.0, 0.0),
        (4.0, 0.0),
        (4.0, 0.5),
        (6.0, 0.5),
        (6.0, 0.0),
        (12.0, 0.0),
        (12.0, 8.0),
        (0.0, 8.0),
    ];
    let mut r = Report::default();
    for side in [0.5, 0.0] {
        let defs = [
            (eave(45.0, 3.0), 0.5),
            (eave(45.0, 2.4), side),
            (eave(45.0, 3.0), 0.8),
            (eave(45.0, 3.0), side),
            (eave(45.0, 2.2), 0.5),
            (gable(), 0.0),
            (eave(45.0, 3.0), 0.5),
            (gable(), 0.0),
        ];
        let roof = roof(&walls(&pts, &defs)).unwrap();
        let mut k = Case::new(format!("side overhang {side}"));
        k.len(&roof, Ridge, 12.0);
        k.len(&roof, Eave, 25.0);
        k.eq("top z", max_z(&roof), 7.4);
        let line = 6.0 - side;
        let stray = roof
            .lines
            .iter()
            .filter(|l| {
                let east = |p: &[f64; 3]| p[0] > line + 1e-6 && p[0] < 12.0 - 1e-6;
                let on = |y: f64| (l.a[1] - y).abs() < 1e-6 && (l.b[1] - y).abs() < 1e-6;
                (east(&l.a) || east(&l.b))
                    && !(l.kind == Eave && on(-0.5) || l.kind == Ridge && on(4.4))
            })
            .count();
        k.eq("lines within the low plane", stray as f64, 0.0);
        r.add(k);
    }
    r.finish("a_side_wall_under_the_overhang_beside_it_has_no_plane_below_it_either");
}

/// The house of the test above with a notch `[4, 6] x [0, d]` whose back
/// has an overhang of 0.8 and both sides 0.5, mirrored in `x = 6` when
/// `mirrored` (the outline turned round so that it stays
/// counter-clockwise).
fn notch(d: f64, mirrored: bool) -> Vec<Wall> {
    let pts = [
        (0.0, 0.0),
        (4.0, 0.0),
        (4.0, d),
        (6.0, d),
        (6.0, 0.0),
        (12.0, 0.0),
        (12.0, 8.0),
        (0.0, 8.0),
    ];
    let defs = [
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 2.4), 0.5),
        (eave(45.0, 3.0), 0.8),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 2.2), 0.5),
        (gable(), 0.0),
        (eave(45.0, 3.0), 0.5),
        (gable(), 0.0),
    ];
    let ws = walls(&pts, &defs);
    if !mirrored {
        return ws;
    }
    ws.iter()
        .rev()
        .map(|w| Wall {
            a: V2::new(12.0 - w.b.x, w.b.y),
            b: V2::new(12.0 - w.a.x, w.a.y),
            ..w.clone()
        })
        .collect()
}

/// MODEL-017: a low side wall that the overhang of the back of its notch
/// closes keeps its plane under that overhang, and over it the overhang
/// is the back's own plane (review of the change above, 2026-12-17).
///
/// The notch of the test above `d` deep. Every plane is at 45°, so the
/// area is `√2` times the plan area of the faces, counting what lies
/// under an overhang twice. The south planes are `z = 3.5 + y` (the wall
/// west of the notch, eave line `y = -0.5`), `z = 3.8 - d + y` (the
/// back, eave line `y = d - 0.8`), `z = 2.7 + y` (east of the notch);
/// the west side's is `z = 6.9 - x` (eave 2.4 on `x = 4.5`), the north
/// plane `z = 11.5 - y`.
///
/// `d = 0.29`: the back's eave line `y = -0.51` lies 1 cm in front of the
/// south eave line. In the eave outline the sides come to nothing when
/// their walls have moved `d / 0.3` of their overhangs, on `x = 4 +
/// 5d/3 = 4.48333` and `x = 6 - 5d/3 = 5.51667`; the back's eave line
/// steps out 1 cm between the two. The outline: `12 x 9` and that step,
/// `(2 - 10d/3)·(0.3 - d) = 1.03333·0.01`.
/// - Below the overhangs the back stands on `y = d` up to 3.8. The low
///   west side runs from its eave line west to its hip with the plane
///   west of the notch, `x + y = 3.4` from `(3.9, -0.5)`, and north to the
///   back wall, which it reaches at `x = 3.4 - d = 3.11`, height 3.79:
///   the trapezoid between `y = -0.5` (0.6 wide) and `y = d` (1.39 wide),
///   `0.79·1.99/2 = 0.78605` in plan. Its south side, on the eave line
///   of the wall west of the notch, is a verge.
/// - The plane west of the notch reaches `y = d` there at 3.79, before
///   the back's plane starts at 3.8: an upright face 1 cm high on
///   `x = 3.11` parts the two planes behind the back wall, up to the
///   ridges at 7.5 (`y = 4`) and 7.505 (`y = 3.995`).
/// - The east side, eave 3, is passed by the plane east of the notch
///   (2.2) before it reaches its eave height: no plane. The plane east of
///   the notch ends on `x = 5.5` against the back's plane; the strip
///   `5.5 < x < 5.51667` under the back's overhang does not come in under
///   its edge and goes, as before this change.
/// - The overhang is the back's plane over the notch (`x` to 5.51667)
///   and over the west side's whole plane, which lies 1 cm under it at
///   the hip and lower everywhere else; it ends over the hip in a verge
///   of `0.79·√3 = 1.36832` and on `y = -0.5` from 3.9 to 4.48333 at 3.01
///   in an eave.
///
/// Area `(108 + 0.0103333 + 0.78605)·√2`. Eaves: west of the notch 3.9,
/// the back 0.58333 + 1.03333, the west side 0.79, east of the notch
/// `12 - 5.51667`, north 12: `24.5 + d = 24.79`. Ridges `3.11 + 2.39 +
/// 6.5 = 12`; the top at 7.505. Under the overhang: the west side's plane.
/// No line lies on the back's wall line but the west side's abutment.
///
/// `d = 0.30`: the back's eave line is the south eave line and the back
/// and the wall west of the notch are one plane `z = 3.5 + y`. The west
/// side's plane, `0.8·2.0/2 = 0.8` in plan, lies under it; area
/// `108.8·√2`, eaves 24.8, ridges 12, top 7.5.
///
/// Before, at `d = 0.29` the overhang over the west side was the plane
/// west of the notch, ending on the back's wall line 1 cm below the
/// back's plane in a level edge of 1.373 booked as an eave, and the west
/// side had no plane: area `152.75`, 1.1 below the roof at `d = 0.30`.
///
/// The second roof: a house `[0, 12] x [0, 8]` with a gable west, one
/// east with overhang 0.3 and its north eave at 3 (45°, overhang 0.5); a
/// notch `[4, 7] x [0, 0.8]` with its back at eave 3.4, 45°, overhang 1.2
/// (eave line `y = -0.4`, plane `z = 3.8 + y`), its east side at eave 3,
/// 45°, overhang 0.5 (eave line `x = 6.5`, plane `z = x - 3.5`); the wall
/// east of it at eave 3.4, 30°, no overhang (`z = 3.4 + y·tan 30°`), the
/// wall west of it at eave 2.6, 37°, overhang 0.5, the west side at eave
/// 3, 60°, overhang 0.3. In the eave outline the east side comes to
/// nothing when the walls have moved `0.8 / 1.2 = 2/3` of their
/// overhangs, on `x = 7 - 0.5·2/3 = 6.66667`, where the back's eave line
/// reaches the eave line `y = 0` east of the notch. Its plane runs from `x = 6.5`, `y` 0 to 0.8, to its hip with
/// the plane east of the notch, from `(6.9, 0, 3.4)` to the back's wall
/// line at `x = 3.5 + 3.4 + 0.8·tan 30° = 7.36188`: hip
/// `√(0.46188² + 0.8² + 0.46188²) = 1.03280`, abutment on `y = 0.8`
/// `0.86188·√2 = 1.21889`, its plan `0.8·(0.4 + 0.86188)/2 = 0.50475`,
/// all of it under the back's plane (`3.8 + y > x - 3.5` there).
///
/// Outside the walls the back's overhang is as long as its wall (`x` from 4
/// to 7) and goes on past both ends in front of the stretch of its wall line
/// `y = 0.8` behind which its plane stands (`MODEL-017`, whatever the
/// pitches; decided 2026-12-24):
///
/// - East to `x = 7.36188`, where the east side's plane comes to the step of
///   the plane east of the notch. South of the notch that roof begins on
///   `y = 0`, and there the overhang ends in an eave of 0.36188. The plane
///   east of the notch has the back's eave height, so under the overhang it
///   is no roof and its hip with the east side is no line.
/// - West to the hip of the west side with the front, which is on `y = 0.8`
///   where `3 + (4.3 - x) tan 60 = 2.6 + 1.3 tan 37`: `x = 3.965356`. The
///   front's roof reaches to the west side's eave line `x = 4.3`, so
///   `1.2·(4.3 - 3.965356) = 0.401573` of it lies under the overhang. The
///   hip left is that one, from `y = 0.4 / tan 37 - 0.5 = 0.030818` on the
///   eave line to `y = 0.8`.
///
/// Under the overhang together `0.504752 + 0.401573 = 0.906325`; its ends
/// are square to its eave, so no verge is oblique. Area 143.705429. Until
/// then the overhang ended where the eave outline ends it, at `x = 4.3` and
/// from 6.66667 over the hip: 0.504752 under it, a verge of `√(0.46188² +
/// 0.8² + 0.8²) = 1.22202` over the hip, an eave of 0.23333 on `y = 0` and
/// 142.584524 in all, while with 45 degrees everywhere the same house had its
/// overhang past both ends already.
#[test]
fn a_low_side_closed_by_the_overhang_of_the_back_keeps_its_plane_under_it() {
    let s2 = 2f64.sqrt();
    let mut rep = Report::default();
    for mirrored in [false, true] {
        let hand = if mirrored { "mirrored" } else { "as drawn" };
        let r = roof(&notch(0.29, mirrored)).unwrap();
        let mut k = Case::new(format!("0.29 {hand}"));
        let x = |x: f64| if mirrored { 12.0 - x } else { x };
        let step = (2.0 - 10.0 * 0.29 / 3.0) * 0.01;
        k.eq("area", r.area(), (108.0 + step + 0.78605) * s2);
        k.len(&r, Eave, 24.79);
        k.len(&r, Ridge, 12.0);
        k.eq("top z", max_z(&r), 7.505);
        k.eq("under", r.under_overhangs, 0.78605);
        k.len(&r, Hip, 0.79 * 3f64.sqrt());
        k.len(&r, VergeOblique, 0.79 * 3f64.sqrt());
        k.eq(
            "west side faces",
            r.faces
                .iter()
                .filter(|f| f.wall == if mirrored { 6 } else { 1 })
                .count() as f64,
            1.0,
        );
        // The west side's eave and the back's eave over its hip.
        let has = |kind, a: (f64, f64, f64), b: (f64, f64, f64)| {
            r.lines.iter().any(|l| {
                let near = |p: [f64; 3], q: (f64, f64, f64)| {
                    (p[0] - x(q.0)).abs() < 1e-6
                        && (p[1] - q.1).abs() < 1e-6
                        && (p[2] - q.2).abs() < 1e-6
                };
                l.kind == kind && (near(l.a, a) && near(l.b, b) || near(l.a, b) && near(l.b, a))
            })
        };
        k.eq(
            "west side eave",
            has(Eave, (4.5, -0.5, 2.4), (4.5, 0.29, 2.4)) as u8 as f64,
            1.0,
        );
        k.eq(
            "back eave over the west side",
            has(
                Eave,
                (3.9, -0.5, 3.01),
                (4.0 + 0.29 * 5.0 / 3.0, -0.5, 3.01),
            ) as u8 as f64,
            1.0,
        );
        let level = r
            .lines
            .iter()
            .filter(|l| {
                l.kind == Eave && (l.a[1] - 0.29).abs() < 1e-6 && (l.b[1] - 0.29).abs() < 1e-6
            })
            .count();
        k.eq("eaves on the back's wall line", level as f64, 0.0);
        rep.add(k);

        let r = roof(&notch(0.30, mirrored)).unwrap();
        let mut k = Case::new(format!("0.30 {hand}"));
        k.eq("area", r.area(), 108.8 * s2);
        k.len(&r, Eave, 24.8);
        k.len(&r, Ridge, 12.0);
        k.eq("top z", max_z(&r), 7.5);
        k.eq("under", r.under_overhangs, 0.8);
        rep.add(k);
    }

    let pts = [
        (0.0, 0.0),
        (4.0, 0.0),
        (4.0, 0.8),
        (7.0, 0.8),
        (7.0, 0.0),
        (12.0, 0.0),
        (12.0, 8.0),
        (0.0, 8.0),
    ];
    let defs = [
        (eave(37.0, 2.6), 0.5),
        (eave(60.0, 3.0), 0.3),
        (eave(45.0, 3.4), 1.2),
        (eave(45.0, 3.0), 0.5),
        (eave(30.0, 3.4), 0.0),
        (gable(), 0.3),
        (eave(45.0, 3.0), 0.5),
        (gable(), 0.0),
    ];
    let r = roof(&walls(&pts, &defs)).unwrap();
    let mut k = Case::new("second roof".into());
    let t = tan(30.0);
    let reach = 6.9 + 0.8 * t;
    k.eq(
        "east side faces",
        r.faces.iter().filter(|f| f.wall == 3).count() as f64,
        1.0,
    );
    // Where the front's plane is over the back's wall line and, on the west
    // side's eave line, as high as that eave.
    let front = 2.6 + 1.3 * tan(37.0);
    let west = 4.3 - (front - 3.0) / tan(60.0);
    let foot = 0.4 / tan(37.0) - 0.5;
    // The ridges with the north plane `11.5 - y`: of the front, of the plane
    // of 30 degrees and, at 3.85, of the back. The three meet at steps on
    // `west` and `reach`.
    let (y0, y4) = (8.9 - 0.5 * tan(37.0), 8.1);
    let (y0, y4) = (y0 / (1.0 + tan(37.0)), y4 / (1.0 + t));
    let side = 4.3 - west;
    let plan_37 = west * (y0 + 0.5) + side * ((0.8 + foot) / 2.0 + 0.5);
    let plan_60 = side * (0.8 - foot) / 2.0;
    let plan_30 = (12.3 - reach) * y4;
    let back = (reach - west) * 4.25 - (reach - 7.0) * 0.4;
    let north = west * (8.5 - y0) + (reach - west) * 4.65 + (12.3 - reach) * (8.5 - y4);
    let plan_45 = 0.8 * (0.4 + reach - 6.5) / 2.0 + back + north;
    let area = plan_30 / cos(30.0) + plan_37 / cos(37.0) + plan_60 / cos(60.0) + plan_45 * s2;
    k.eq("area by hand", area, 143.7054292345);
    k.eq("area", r.area(), area);
    k.eq(
        "under",
        r.under_overhangs,
        0.8 * (0.4 + reach - 6.5) / 2.0 + 1.2 * (4.3 - west),
    );
    let hip = V2::new(4.3 - west, 0.8 - foot).len();
    k.len(&r, Hip, hip.hypot(front - 3.0));
    k.len(&r, VergeOblique, 0.0);
    let on =
        |l: &tectora_roof::Line, y: f64| (l.a[1] - y).abs() < 1e-6 && (l.b[1] - y).abs() < 1e-6;
    let abutment = r
        .lines
        .iter()
        .filter(|l| l.kind == WallValley && on(l, 0.8) && l.walls[0] == Some(3))
        .map(|l| l.length())
        .sum::<f64>();
    k.eq("east side's abutment", abutment, (reach - 6.5) * s2);
    let back = r
        .lines
        .iter()
        .filter(|l| l.kind == Eave && on(l, 0.8))
        .count();
    k.eq("eaves on the back's wall line", back as f64, 0.0);
    let east = r
        .lines
        .iter()
        .filter(|l| l.kind == Eave && on(l, 0.0) && l.walls[0] == Some(2))
        .map(|l| l.length())
        .sum::<f64>();
    k.eq("back eave east of the notch", east, reach - 7.0);
    rep.add(k);
    rep.finish("a_low_side_closed_by_the_overhang_of_the_back_keeps_its_plane_under_it");
}

/// The house of `notch` with other definitions for the wall west of the
/// notch (wall 0) and the back (wall 2), as drawn or mirrored.
fn notch_with(d: f64, west: Profile, back: Profile, mirrored: bool) -> Vec<Wall> {
    let mut ws = notch(d, false);
    ws[0].profile = west;
    ws[2].profile = back;
    if !mirrored {
        return ws;
    }
    ws.iter()
        .rev()
        .map(|w| Wall {
            a: V2::new(12.0 - w.b.x, w.b.y),
            b: V2::new(12.0 - w.a.x, w.a.y),
            ..w.clone()
        })
        .collect()
}

/// MODEL-017: where the plane of the wall beyond a notch lies above the
/// back's own plane, it still ends at its hip with the low side wall: it
/// lies beside the overhang, not over the lower roof; the back's plane is
/// over the low side only where it is above it, and between the two the
/// low side is open.
///
/// The notch of `a_low_side_closed_by_the_overhang_of_the_back_keeps_its_plane_under_it`
/// `d` deep (0.29, and 0.2999 to see nothing jump at 0.30), with the
/// wall west of the notch at eave 3.3 instead of 3. Every plane is at
/// 45°. The planes: west of the notch `z = 3.8 + y` (eave line
/// `y = -0.5`), the back `z = 3.8 - d + y`, the west side `z = 6.9 - x`
/// (eave 2.4 on `x = 4.5`), the north `11.5 - y`.
///
/// - The west plane and the west side meet in the hip `x + y = 3.1`, from
///   `(3.6, -0.5, 3.3)` up to the west gable at `(0, 3.1, 6.9)`:
///   `3.6·√3`. East of it the west plane lies above the west side and is
///   no roof there: the wall west of the notch meets the west side round
///   an outside corner.
/// - The back's plane and the west side meet in the valley
///   `x + y = 3.1 + d`, from `(3.6 + d, -0.5)` to `(0, 3.1 + d, 6.9)`:
///   `(3.6 + d)·√3`, east of the hip. Between hip and valley the west
///   side is the roof, open; east of the valley the back's plane lies
///   over it: the trapezoid between `y = -0.5` (`0.9 - d` wide) and
///   `y = d` (1.4 wide), `(0.5 + d)·(2.3 - d)/2` in plan, the area under
///   the overhangs. Its side on the valley is that valley, not a verge.
/// - The outline: `12 x 9` and the back's step of `(2 - 10d/3)·(0.3 - d)`
///   (as in that test).
///
/// Area `(108 + step + under)·√2`. Eaves: west of the notch 3.6, the
/// back over the west side from the valley to `x = 4 + 5d/3`, the back
/// `2 - 10d/3`, the west side `0.5 + d`, east of the notch `6 + 5d/3`,
/// north 12: `24.5` whatever `d`. No oblique verge. Before, the west
/// plane's piece stayed over the west side between hip and valley:
/// `0.29·0.79` too much in plan, an eave of 0.29 over the west side's
/// verge, and the valley's foot booked as an oblique verge; at 0.30 it
/// was gone (0.34 m² and 0.3 m of eave over 0.1 mm of depth).
#[test]
fn the_plane_beyond_a_notch_above_the_backs_ends_at_its_hip_with_the_low_side() {
    let s2 = 2f64.sqrt();
    let s3 = 3f64.sqrt();
    let mut rep = Report::default();
    for mirrored in [false, true] {
        for d in [0.29, 0.2999] {
            let r = roof(&notch_with(d, eave(45.0, 3.3), eave(45.0, 3.0), mirrored)).unwrap();
            let mut k = Case::new(format!("{d} mirrored {mirrored}"));
            let step = (2.0 - 10.0 * d / 3.0) * (0.3 - d);
            let under = (0.5 + d) * (2.3 - d) / 2.0;
            k.eq("area", r.area(), (108.0 + step + under) * s2);
            k.eq("under", r.under_overhangs, under);
            k.len(&r, Eave, 24.5);
            k.len(&r, Hip, 3.6 * s3);
            k.len(&r, Valley, (3.6 + d) * s3);
            k.len(&r, VergeOblique, 0.0);
            rep.add(k);
        }
    }
    rep.finish("the_plane_beyond_a_notch_above_the_backs_ends_at_its_hip_with_the_low_side");
}

/// MODEL-006, MODEL-017: the back's own plane carried over a low side wall
/// keeps the back's pitch break: below the break height the segment of the
/// eave, above it the segment above the break, meeting in the break line.
///
/// The notch of `a_low_side_closed_by_the_overhang_of_the_back_keeps_its_plane_under_it`
/// 0.29 deep, the back breaking from 45° to 60° at 3.4: its plane is
/// `z = 3.51 + y` up to `y = -0.11` and `3.4 + (y + 0.11)·√3` beyond.
/// Over the notch and over the west side (east of its hip with the plane
/// west of the notch, `x + y = 3.4`) the overhang is the back's surface,
/// so the break line `y = -0.11` runs from the hip, `x = 3.51`, to the
/// east end of the back's piece, `x = 6 - 5·0.29/3 = 5.51667`: 2.00667.
/// The verge over the hip: below the break from `(3.9, -0.5, 3.01)` to
/// `(3.51, -0.11, 3.4)`, `0.39·√3`; above it to `(3.11, 0.29, 3.4 + 0.4·√3)`,
/// `√(0.4² + 0.4² + 0.48) = √0.8`. The break is above every eave: the
/// eaves are those of the unbroken roof, 24.79, and none lies on the
/// back's wall line `y = 0.29`, where the back's surface goes on.
/// Before, the piece over the west side was the eave segment's plane
/// alone: 0.275 m² short, the break 1.03333 and an eave of 1.37333 on the
/// back's wall line.
#[test]
fn the_backs_plane_over_a_low_side_keeps_its_pitch_break() {
    let s3 = 3f64.sqrt();
    let mut rep = Report::default();
    for mirrored in [false, true] {
        let back = broken(45.0, 3.0, &[(3.4, 60.0)]);
        let r = roof(&notch_with(0.29, eave(45.0, 3.0), back, mirrored)).unwrap();
        let mut k = Case::new(format!("mirrored {mirrored}"));
        k.len(&r, Break, 2.0 + 0.02 / 3.0);
        k.len(&r, Eave, 24.79);
        k.len(&r, Hip, 0.79 * s3);
        k.len(&r, VergeOblique, 0.39 * s3 + 0.8f64.sqrt());
        let level = r
            .lines
            .iter()
            .filter(|l| {
                l.kind == Eave && (l.a[1] - 0.29).abs() < 1e-6 && (l.b[1] - 0.29).abs() < 1e-6
            })
            .count();
        k.eq("eaves on the back's wall line", level as f64, 0.0);
        rep.add(k);
    }
    rep.finish("the_backs_plane_over_a_low_side_keeps_its_pitch_break");
}

/// MODEL-006, MODEL-013, MODEL-017: where the back's eave segment and the
/// plane beyond are one as drawn, the back's own surface is still carried
/// over the low side segment by segment: "one as drawn" holds for the
/// surfaces, not for the eave segments alone.
///
/// The house of `the_backs_plane_over_a_low_side_keeps_its_pitch_break`
/// with the notch `d` deep: the back's eave segment `z = 3.8 - d + y`
/// reaches the break at 3.4 on `y = d - 0.4`; the hip of the west side
/// with the plane west of the notch is `x + y = 3.4` (with the west wall
/// at 3.3, the valley with the back's plane `x + y = 3.1 + d`), and the
/// back's piece ends east at `x = 6 - 5·d/3`. So the break line runs from
/// `x = 3.8 - d` (west at 3.3: `x = 3.5`) to `6 - 5·d/3`: `2.2 - 2·d/3`,
/// 2.00327 at `d = 0.2951`, 2.00007 at 0.2999 and 2.0 at 0.30 (west at
/// 3.3, `d = 0.29`: 2.01667). Eaves `24.5 + d` (west at 3.3: 24.5), none on
/// the back's wall line, where the back's surface goes on. The eave of the
/// plane west of the notch ends at its hip, `x = 3.9`; the back's piece,
/// within 5 mm above that plane, has its own eave beyond. Before, from
/// `d = 0.2951` on, the unbroken plane west of the notch was carried over
/// the west side: the break about 1.0 long and an eave of 1.4 m on the
/// back's wall line; and with the west wall at 3.3 a strip 4 mm wide of the
/// plane west of the notch lay in the back's own strip, under the back's
/// segment above the break, with an eave of 1.0 on its wall line.
#[test]
fn a_broken_back_one_plane_as_drawn_with_the_wall_beside_it_keeps_its_break() {
    let mut rep = Report::default();
    let back = || broken(45.0, 3.0, &[(3.4, 60.0)]);
    for mirrored in [false, true] {
        for (d, west, brk, eaves) in [
            (0.2951, 3.0, 2.2 - 2.0 * 0.2951 / 3.0, 24.5 + 0.2951),
            (0.2999, 3.0, 2.2 - 2.0 * 0.2999 / 3.0, 24.5 + 0.2999),
            (0.30, 3.0, 2.0, 24.8),
            (0.29, 3.3, 6.0 - 5.0 * 0.29 / 3.0 - 3.5, 24.5),
        ] {
            let r = roof(&notch_with(d, eave(45.0, west), back(), mirrored)).unwrap();
            let mut k = Case::new(format!("{d}, west at {west}, mirrored {mirrored}"));
            k.len(&r, Break, brk);
            k.len(&r, Eave, eaves);
            let level = r
                .lines
                .iter()
                .filter(|l| {
                    l.kind == Eave && (l.a[1] - d).abs() < 1e-6 && (l.b[1] - d).abs() < 1e-6
                })
                .count();
            k.eq("eaves on the back's wall line", level as f64, 0.0);
            rep.add(k);
        }
    }
    rep.finish("a_broken_back_one_plane_as_drawn_with_the_wall_beside_it_keeps_its_break");
}

/// MODEL-013, MODEL-017: two parallel planes no more than `DRAWN_EPS`
/// apart are one plane as drawn, so where the back of a notch and the
/// wall beside it differ by that little the back's overhang over the low
/// side has no verge over the hip under it, and the hip under it is no
/// line, as when the two are one plane.
///
/// The notch of `a_low_side_closed_by_the_overhang_of_the_back_keeps_its_plane_under_it`
/// `d` deep with `d` 0.296 and 0.2999: the back's plane `3.8 - d + y` lies
/// `0.3 - d` (4 mm, 0.1 mm) above the plane west of the notch `3.5 + y`.
/// At `d = 0.30` the two are one plane over the whole west side, which
/// lies under it: no hip, no oblique verge, area `108.8·√2`, eaves 24.8.
/// So here too: no hip and no oblique verge; the area is that of the
/// outline with the step plus the west side under the overhang, the
/// trapezoid between the hip `x + y = 3.4` and the west side's eave line
/// `x = 4.5`, from `y = -0.5` (0.6 wide) to `y = d` (`1.1 + d` wide):
/// `(0.5 + d)·(1.7 + d)/2`; and
/// eaves `24.5 + d`. Before, 1.38 m of hip and of oblique verge were
/// counted at 0.2999 and none at 0.30.
#[test]
fn a_back_as_drawn_one_plane_with_the_wall_beside_it_draws_no_line_between() {
    let s2 = 2f64.sqrt();
    let mut rep = Report::default();
    for mirrored in [false, true] {
        for d in [0.296, 0.2999] {
            let r = roof(&notch(d, mirrored)).unwrap();
            let mut k = Case::new(format!("{d} mirrored {mirrored}"));
            let step = (2.0 - 10.0 * d / 3.0) * (0.3 - d);
            let under = (0.5 + d) * (1.7 + d) / 2.0;
            k.eq("area", r.area(), (108.0 + step + under) * s2);
            k.eq("under", r.under_overhangs, under);
            k.len(&r, Eave, 24.5 + d);
            k.len(&r, Hip, 0.0);
            k.len(&r, VergeOblique, 0.0);
            rep.add(k);
        }
    }
    rep.finish("a_back_as_drawn_one_plane_with_the_wall_beside_it_draws_no_line_between");
}

/// A bay, `x` 6 to 6.5 by `y` 2 to 4, on the east wall of a 6 by 6 house
/// with all eaves at 6 m and 45 degrees and no overhangs, but: the east
/// wall's stretch `y` 0 to 1 has an overhang of 0.5 (eave line `x = 6.5`,
/// eave 5.5, plane `z = 12 - x`), and the bay's south wall an overhang of
/// 1.5 (eave line `y = 0.5`, eave 4.5, plane `z = 4 + y`). The stretch
/// `y` 1 to 2 between them has no overhang. Every plane is at 6 on its
/// wall line, so above the walls the roof is the roof without overhangs,
/// one plane at every point (`MODEL-001`): the house's hip roof to the
/// ridge point `(3, 3, 9)`, and on the bay the south plane `4 + y`, the
/// east plane `12.5 - x` and the north plane `10 - y`, with the ridge
/// `(5, 3)` to `(5.5, 3)` at 7, the hips from the bay's corners to
/// `(5.5, 3)`, and the valleys from `(6, 2)` and `(6, 4)` to `(5, 3)`.
///
/// The bay's south overhang runs past the stretch without overhang and
/// on under the overhang of the stretch `y` 0 to 1 beyond it. Outside the
/// walls the roof is what is drawn (`MODEL-017`): in front of a wall
/// without an overhang there is no roof but a lower roof's own overhang.
/// So the overhang of the stretch `y` 0 to 1 is `[6, 6.5] x [0, 1]` of
/// `12 - x` and ends at `y = 1`, the end of its wall, in a verge from
/// `(6.5, 1, 5.5)` to `(6, 1, 6)` that hangs 0.5 to 1.0 above the bay's
/// south overhang `[6, 6.5] x [0.5, 2]` of `4 + y`. That one runs on
/// under it to the wall: on `x = 6` from `(6, 0.5, 4.5)` to `(6, 2, 6)`
/// it ends on the faces of both stretches (`1.5·√2`), and over `[6, 6.5]
/// x [0.5, 1]` the two overhangs lie over each other: 0.25 under the
/// overhang. The stretch without overhang keeps its eave on its wall line
/// `x = 6` at 6, above the bay's south plane (`4 + y < 6` there).
///
/// Plan: inside the walls 37 (the house 36 and the bay 1), the two strips
/// 0.5 and 0.75: 38.25, all at 45 degrees: area `38.25·√2`. The plane
/// `12 - x` (the three stretches of the house's east wall) has `8` inside
/// the walls (the triangle to `(3, 3, 9)` less the bay's `(6, 2), (5, 3),
/// (6, 4)`) and 0.5 outside; the bay south `0.5 + 0.75`, east 1, north 0.5.
/// Eaves: 6 + 6 + 6 house, 2 the east wall north of the bay, 1 on
/// `x = 6.5` (`y` 0 to 1, at 5.5), 1 the stretch without overhang on
/// `x = 6`, 0.5 the bay's south (`y = 0.5`, at 4.5), 2 and 0.5 the bay's
/// east and north: 25. Ridge 0.5. Valleys `2·√3`, none outside the walls.
/// Verges: the strip of `12 - x` at `y = 0` and at `y = 1`, `√0.5` each;
/// the bay's south strip on `x = 6.5`, `1.5·√2`. Hips `4·3·√3 + 2·√3`.
/// Before, the plane `12 - x` was carried on in front of the stretch
/// without overhang to its valley with `4 + y` (plan 38.625, eaves 24.5).
#[test]
fn a_lower_eave_past_a_wall_without_overhang_runs_under_the_overhang_beyond() {
    let pts = [
        (0.0, 0.0),
        (6.0, 0.0),
        (6.0, 1.0),
        (6.0, 2.0),
        (6.5, 2.0),
        (6.5, 4.0),
        (6.0, 4.0),
        (6.0, 6.0),
        (0.0, 6.0),
    ];
    let mut defs: Vec<(Profile, f64)> = (0..9).map(|_| (eave(45.0, 6.0), 0.0)).collect();
    defs[1] = (eave(45.0, 5.5), 0.5);
    defs[3] = (eave(45.0, 4.5), 1.5);
    let r = roof(&walls(&pts, &defs)).unwrap();
    let s2 = 2f64.sqrt();
    let s3 = 3f64.sqrt();
    let mut k = Case::new("bay".to_string());
    k.eq("area", r.area(), 38.25 * s2);
    k.eq("under", r.under_overhangs, 0.25);
    let (faces, outline) = plan(&r);
    k.eq("faces in plan", faces, 38.25);
    k.eq("outline", outline, 38.0);
    let of = |w: usize| -> f64 {
        r.faces
            .iter()
            .filter(|f| f.wall == w)
            .map(|f| {
                let n = f.polygon.len();
                0.5 * (0..n)
                    .map(|i| {
                        let (a, b) = (f.polygon[i], f.polygon[(i + 1) % n]);
                        a[0] * b[1] - a[1] * b[0]
                    })
                    .sum::<f64>()
            })
            .sum()
    };
    k.eq("east plane", of(1) + of(2) + of(6), 8.5);
    k.eq("bay south", of(3), 1.25);
    k.eq("bay east", of(4), 1.0);
    k.eq("bay north", of(5), 0.5);
    k.len(&r, Eave, 25.0);
    k.len(&r, Ridge, 0.5);
    k.len(&r, Valley, 2.0 * s3);
    k.len(&r, Hip, 14.0 * s3);
    k.eq(
        "verges",
        r.length(VergeLeft) + r.length(VergeRight) + r.length(VergeOblique),
        2.5 * s2,
    );
    k.len(&r, WallValley, 1.5 * s2);
    let ridge = r.lines.iter().find(|l| l.kind == Ridge);
    let at = ridge.map(|l| {
        let (lo, hi) = if l.a[0] < l.b[0] {
            (l.a, l.b)
        } else {
            (l.b, l.a)
        };
        (lo[0], lo[1], lo[2], hi[0], hi[1], hi[2])
    });
    k.eq("ridge from x", at.map_or(f64::NAN, |a| a.0), 5.0);
    k.eq("ridge y", at.map_or(f64::NAN, |a| a.1), 3.0);
    k.eq("ridge z", at.map_or(f64::NAN, |a| a.2), 7.0);
    k.eq("ridge to x", at.map_or(f64::NAN, |a| a.3), 5.5);
    let mut rep = Report::default();
    rep.add(k);
    rep.finish("a_lower_eave_past_a_wall_without_overhang_runs_under_the_overhang_beyond");
}

/// A house `[0, 8] x [0, 8]` with a bay `[-0.5, 0] x [6.5, 7]` on its west
/// wall, all at 45 degrees with the eave at `6 - overhang`, so every plane
/// is at 6 on its wall line. Overhangs from `(0, 0)` anticlockwise: 0.75,
/// 0.4 (from `(3, 0)`), 0, 0.75 (from `(8, 1)`), 0.75, 1 (`(0, 8)` to
/// `(0, 7)`), 1.5, 0.25, 1.5 (the bay's north, west and south walls), 0
/// (`(0, 6.5)` to `(0, 5.5)`), 0.75 (`(0, 5.5)` to `(0, 0)`). The strip of
/// the west wall `(0, 5.5)-(0, 0)` ends at `y = 5.5`, where the wall
/// without an overhang in its line begins (`MODEL-017`); beyond that
/// wall's far end, `y = 6.5`, the bay lies within the strip's band, and
/// its roof within the walls is the roof without overhangs all the same.
///
/// The bay's planes `6 + (7 - y)`, `6 + (x + 0.5)`, `6 + (y - 6.5)` and
/// the house's west plane `6 + x`: hips from `(-0.5, 7, 6)` and
/// `(-0.5, 6.5, 6)` meet at `(-0.25, 6.75, 6.25)`, valleys from `(0, 7, 6)`
/// and `(0, 6.5, 6)` at `(0.25, 6.75, 6.25)`, the ridge between them is
/// 0.5 long; the house is a pyramid with no ridge. With the strip ended
/// for the whole band, the bay's south plane went on over its ridge to
/// `(0, 7, 6.5)` and the ridge was 0.25 (plate probe, seed 3, mode 4,
/// case 3725).
#[test]
fn a_bay_beyond_a_wall_without_overhang_keeps_its_ridge_within_the_walls() {
    let pts = [
        (0.0, 0.0),
        (3.0, 0.0),
        (8.0, 0.0),
        (8.0, 1.0),
        (8.0, 8.0),
        (0.0, 8.0),
        (0.0, 7.0),
        (-0.5, 7.0),
        (-0.5, 6.5),
        (0.0, 6.5),
        (0.0, 5.5),
    ];
    let o = [0.75, 0.4, 0.0, 0.75, 0.75, 1.0, 1.5, 0.25, 1.5, 0.0, 0.75];
    let mut rep = Report::default();
    for (label, r) in plate_poses(&pts, &o) {
        let mut k = Case::new(label);
        let Ok(r) = r else {
            k.eq("refused", 1.0, 0.0);
            rep.add(k);
            continue;
        };
        k.len(&r, Ridge, 0.5);
        if !has_line(&r, Ridge, [-0.25, 6.75, 6.25], [0.25, 6.75, 6.25]) {
            k.eq("bay ridge (-0.25, 6.75)-(0.25, 6.75)", 0.0, 1.0);
        }
        rep.add(k);
    }
    rep.finish("a_bay_beyond_a_wall_without_overhang_keeps_its_ridge_within_the_walls");
}

/// A house `[0, 6] x [0, 8]` with a wing `[2.5, 5.5] x [8, 9]` on its
/// north wall, all at 45 degrees with the eave at `6 - overhang`, so every
/// plane is at 6 on its wall line. Overhangs only on the house wall
/// `(5.75, 8)` to `(5.5, 8)` and the wing's east wall, 0.5 each; the house
/// wall `(6, 8)` to `(5.75, 8)` has none. The wing's east eave line `x = 6`
/// is the line of the house's east wall: the overhang passes the run of
/// the two short walls exactly, and the parallel planes beside the run
/// have no corner that could reach its line (`MODEL-017`).
///
/// Above the walls the roof is the roof without overhangs (every plane
/// at 6 on its wall line): the house's hip roof `z = 6 + y`, `12 - x`,
/// `14 - y`, `6 + x` with the ridge `(3, 3)` to `(3, 5)` at 9 and the hip
/// from `(6, 8, 6)` to `(3, 5, 9)`; the wing's planes `11.5 - x`,
/// `15 - y`, `x + 3.5` with the ridge `(4, 6.5)` to `(4, 7.5)` at 7.5, its
/// hips from `(2.5, 9)` and `(5.5, 9)` and its valleys from `(2.5, 8)` and
/// `(5.5, 8)` to `(4, 6.5)`. The run's plane `14 - y` is the house's north
/// plane: the run comes in on its wall line `y = 8` at 6, where the step
/// between the house's east plane and the wing's east plane stands, and
/// that step is its face below 6.
///
/// Outside the walls only the wing's east overhang, `[5.5, 6] x [8, 9]`
/// in plan (0.5), plane `11.5 - x`: it ends on the house wall `y = 8` in
/// an abutment `(6, 8, 5.5)` to `(5.5, 8, 6)` and passes over the wing's
/// north wall line in a verge `(6, 9, 5.5)` to `(5.5, 9, 6)`, each
/// `√0.5`. In it lies the run's own strip `[5.5, 5.75] x [8, 8.5]`, plane
/// `14 - y`, eave 5.5 as the wing's: of two planes with eaves alike only
/// the higher is roof, the run's where `y < x + 2.5` (`MODEL-017`; Fable decision 2026-12-22, OPEN-008). So the wing's
/// valley goes on from `(5.5, 8, 6)` to `(5.75, 8.25, 5.75)` (`0.25·√3`);
/// from there the run's plane ends on its wall's end `x = 5.75` in a verge
/// up to `(5.75, 8, 6)` (`0.25·√2`) and the wing's plane below it, level at
/// 5.75, against that side (0.25 of wall valley); its abutment on `y = 8`
/// is what is left east of it, `0.25·√2`.
///
/// Plan `48 + 3 + 0.5`: area `51.5·√2`, nothing under an overhang. Ridge
/// 3; hips `4·3·√3 + 2·1.5·√3 = 15·√3`; valleys `3.25·√3`; eaves
/// `6 + 8 + 8 + 2.5 + 1 + 3 + 1 + 0.25 = 29.75` (the house's north eave at
/// 6 over the wall without overhang, 0.25; the sweep, which left the run's
/// strip out, had 0.5 there, valleys `3·√3`, abutment and verge `√0.5`
/// each). Before, the step stayed upright to the
/// top: the house's east plane went on over the wing's east half and the
/// wing's ridge lay at 7.75.
#[test]
fn a_run_passed_exactly_between_eave_lines_in_one_line_comes_in_on_its_wall_line() {
    let pts = [
        (0.0, 0.0),
        (6.0, 0.0),
        (6.0, 8.0),
        (5.75, 8.0),
        (5.5, 8.0),
        (5.5, 9.0),
        (2.5, 9.0),
        (2.5, 8.0),
        (0.0, 8.0),
    ];
    let over = [0.0, 0.0, 0.0, 0.5, 0.5, 0.0, 0.0, 0.0, 0.0];
    let defs: Vec<(Profile, f64)> = over.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect();
    let ws = walls(&pts, &defs);
    let n = ws.len();
    let s2 = 2f64.sqrt();
    let s3 = 3f64.sqrt();
    let mut rep = Report::default();
    for start in 0..n {
        let turned: Vec<Wall> = (0..n).map(|i| ws[(i + start) % n].clone()).collect();
        for mirrored in [false, true] {
            let v: Vec<Wall> = if mirrored {
                turned
                    .iter()
                    .rev()
                    .map(|w| Wall {
                        a: V2::new(-w.b.x, w.b.y),
                        b: V2::new(-w.a.x, w.a.y),
                        ..w.clone()
                    })
                    .collect()
            } else {
                turned.clone()
            };
            let mut k = Case::new(format!("from wall {start}, mirrored {mirrored}"));
            let r = match roof(&v) {
                Ok(r) => r,
                Err(e) => {
                    k.errors.push(format!("{e:?}"));
                    rep.add(k);
                    continue;
                }
            };
            k.eq("area", r.area(), 51.5 * s2);
            k.eq("under", r.under_overhangs, 0.0);
            k.len(&r, Ridge, 3.0);
            k.len(&r, Hip, 15.0 * s3);
            k.len(&r, Valley, 3.25 * s3);
            k.len(&r, Eave, 29.75);
            k.len(&r, WallValley, 0.25 * s2 + 0.25);
            k.eq(
                "verges",
                r.length(VergeLeft) + r.length(VergeRight),
                0.75 * s2,
            );
            k.only(
                &r,
                &[Eave, Ridge, Hip, Valley, VergeLeft, VergeRight, WallValley],
            );
            let wing_ridge = r
                .lines
                .iter()
                .filter(|l| l.kind == Ridge && (l.a[2] - 7.5).abs() < 1e-6)
                .map(|l| l.length())
                .sum::<f64>();
            k.eq("wing ridge at 7.5", wing_ridge, 1.0);
            rep.add(k);
        }
    }
    rep.finish("a_run_passed_exactly_between_eave_lines_in_one_line_comes_in_on_its_wall_line");
}

/// The length of the lines of `kind` above the height `z`.
fn above(r: &Roof, kind: tectora_roof::LineKind, z: f64) -> f64 {
    r.lines
        .iter()
        .filter(|l| l.kind == kind)
        .map(|l| {
            let (lo, hi) = if l.a[2] < l.b[2] {
                (l.a, l.b)
            } else {
                (l.b, l.a)
            };
            if hi[2] <= z + 1e-9 {
                return 0.0;
            }
            let s = if lo[2] >= z {
                0.0
            } else {
                (z - lo[2]) / (hi[2] - lo[2])
            };
            let d = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
            (1.0 - s) * (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .sum()
}

/// A house `[0, 7] x [0, 4]` with a notch `[1, 2] x [0, 0.5]` in its
/// south wall, whose west side is three walls in one line (`y` 0 to 0.2,
/// 0.2 to 0.35, 0.35 to 0.5), and a step `[6, 7] x [0, 0.5]` cut from its
/// south-east corner. All at 45 degrees with the eave at `6 - overhang`,
/// so every plane is at 6 on its wall line; overhangs (from `(0, 0)`
/// anticlockwise) 0.5; 1.5, 0.01, 1.5 (the notch's west side); 1.5 (its
/// back); 0 (its east side); 0.5; 0 (the step's side `x = 6`); 1.5; 0.01;
/// 1.5; 1.5. The notch's west side is one plane, `z = 7 - x`; its
/// overhang of 1.5 closes the notch, which is roofed over as `MODEL-002`
/// has it. The step's side `x = 6` waits too (the overhang of the wall
/// `y = 0.5` beyond it passes it), between the same two planes as the
/// notch's side: `z = 6 + y` and `z = 5.5 + y`.
///
/// By hand, above the walls (above 6): in the west, the south plane
/// `6 + y` over the notch, the west plane `6 + x` and the north plane
/// `10 - y`: hips from `(0, 0)` and `(0, 4)` to `(2, 2, 8)`, `2·√3` each.
/// In the east, the planes of the roof without overhangs: `6 + y`, the
/// step's side `12 - x`, the step's top `5.5 + y`, the east wall
/// `13 - x` and `10 - y`. Hip `6 + y = 12 - x` from `(6, 0, 6)` to
/// `(4, 2, 8)`, `2·√3`; valley `12 - x = 5.5 + y` from `(6, 0.5, 6)` to
/// `(4.25, 2.25, 7.75)`, `1.75·√3`; hips from `(7, 0.5)` and `(7, 4)` to
/// `(5.25, 2.25, 7.75)`, `1.75·√3` each, and from `(4.25, 2.25)` to
/// `(4, 2, 8)`, `0.25·√3`; ridges `y = 2` from `x` 2 to 4 at 8 and
/// `y = 2.25` from `x` 4.25 to 5.25 at 7.75. Hips `9.75·√3`, valley
/// `1.75·√3`, ridges 3, and no eave above 6.
///
/// Before, from the walls `(1, 0.2)` and `(1, 0.35)` on, the step's side
/// came in at the notch's corner (its rank, 0, beat the notch side's 2,
/// though its line lies 4.25 m further): it stood upright to 7 with a
/// level eave there, and the valley was gone (`MODEL-017`).
///
/// That is the sweeps' roof, which this test is about. The notch's sides have
/// their eaves at 4.5 and 6, so the overhang of its west side does not close
/// it any more (decided 2026-12-23, `MODEL-017`, a recess closed over a lower
/// roof): its plane is there, and the plane of the back, `5.5 + y`, equal in
/// eave and higher where `x > 1.5 - y`, meets it in the valley `x + y = 1.5`,
/// which reaches `y = -0.5` at `x = 2`. Two pieces touch what is joined to
/// their walls only in that point `(2, -0.5)`, so rule 2 leaves them out: the
/// west side's Corner zone east of it, `[2, 2.5] x [-0.5, 0]`, 0.25 under the
/// south overhang, and the back's own Front south of it, `[1, 2] x [-1, -0.5]`,
/// 1.0 with nothing over it. The definition leaves both without roof, so the
/// house is refused by name. What it does decide is a plan of 51.5665, 0.0015
/// of it twice: 72.926044. The sweeps' area, 73.100699, is not asserted: it
/// holds a face of the back's plane over `[1.75, 2] x [-1, -0.5]`, 0.176777,
/// that is joined to nothing.
#[test]
fn walls_waiting_between_the_same_planes_come_in_nearest_first() {
    let pts = [
        (0.0, 0.0),
        (1.0, 0.0),
        (1.0, 0.2),
        (1.0, 0.35),
        (1.0, 0.5),
        (2.0, 0.5),
        (2.0, 0.0),
        (6.0, 0.0),
        (6.0, 0.5),
        (7.0, 0.5),
        (7.0, 4.0),
        (0.0, 4.0),
    ];
    let over = [0.5, 1.5, 0.01, 1.5, 1.5, 0.0, 0.5, 0.0, 1.5, 0.01, 1.5, 1.5];
    let defs: Vec<(Profile, f64)> = over.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect();
    let ws = walls(&pts, &defs);
    let n = ws.len();
    let s3 = 3f64.sqrt();
    let mut rep = Report::default();
    for start in 0..n {
        let turned: Vec<Wall> = (0..n).map(|i| ws[(i + start) % n].clone()).collect();
        for mirrored in [false, true] {
            let v: Vec<Wall> = if mirrored {
                turned
                    .iter()
                    .rev()
                    .map(|w| Wall {
                        a: V2::new(-w.b.x, w.b.y),
                        b: V2::new(-w.a.x, w.a.y),
                        ..w.clone()
                    })
                    .collect()
            } else {
                turned.clone()
            };
            let mut k = Case::new(format!("from wall {start}, mirrored {mirrored}"));
            let refused = "the roof outside the walls leaves a piece of an overhang without roof";
            match roof(&v) {
                Err(tectora_roof::RoofError::NotCovered(x)) if x.text() == refused => {}
                other => k.errors.push(format!("{:?}", other.map(|r| r.area()))),
            }
            let r = match roof_with(&v, Path::Sweep) {
                Ok(r) => r,
                Err(e) => {
                    k.errors.push(format!("{e:?}"));
                    rep.add(k);
                    continue;
                }
            };
            k.eq("hips above 6", above(&r, Hip, 6.0), 9.75 * s3);
            k.eq("valleys above 6", above(&r, Valley, 6.0), 1.75 * s3);
            k.eq("ridges", above(&r, Ridge, 6.0), 3.0);
            k.eq("eaves above 6", above(&r, Eave, 6.0), 0.0);
            rep.add(k);
        }
    }
    rep.finish("walls_waiting_between_the_same_planes_come_in_nearest_first");
}

/// A house `[0, 7] x [0, 4]` with a notch `[1, 2] x [0, 0.5]` in its
/// south wall, its west side in two walls, and a step `[6, 7] x [0, 0.5]`
/// cut from the south-east corner, its side `x = 6` in two walls too. All
/// at 45 degrees with the eave at `6 - overhang`, so every plane is at 6
/// on its wall line; overhangs (from `(0, 0)` anticlockwise) 2.5; 0.01,
/// 0.5 (the notch's west side); 1.5 (its back); 0.5 (its east side); 2.5;
/// 0.01, 0.8 (the step's side); 1.5; 0.01; 0.01; 0.
///
/// By hand, above the walls the roof is the roof without overhangs
/// (`MODEL-001`), of the planes `6 + y` (south), `7 - x` (the notch's west
/// side), `5.5 + y` (its back), `4 + x` (its east side), `12 - x` (the
/// step's side), `5.5 + y` (the step's top), `13 - x` (east), `10 - y`
/// (north) and `6 + x` (west). Hips: `(0, 0)` and `(1, 0)` to
/// `(0.5, 0.5, 6.5)`, `0.5·√3` each; `(0.5, 1)` and `(0, 4)` to
/// `(1.75, 2.25, 7.75)`, `1.25·√3` and `1.75·√3`; `(2, 0)` and `(6, 0)` to
/// `(4, 2, 8)`, `2·√3` each; `(3.75, 2.25)` and `(4.25, 2.25)` to
/// `(4, 2, 8)`, `0.25·√3` each; `(7, 0.5)` and `(7, 4)` to
/// `(5.25, 2.25, 7.75)`, `1.75·√3` each: `12·√3`. Valleys `(1, 0.5)` to
/// `(0.5, 1, 6.5)`, `0.5·√3`; `(2, 0.5)` to `(3.75, 2.25, 7.75)` and
/// `(6, 0.5)` to `(4.25, 2.25, 7.75)`, `1.75·√3` each: `4·√3`. Ridges
/// `x = 0.5` from `y` 0.5 to 1 at 6.5, and `y = 2.25` from `x` 1.75 to
/// 3.75 and 4.25 to 5.25 at 7.75: 3.5. The highest point is `(4, 2, 8)`;
/// no verge and no eave lies above 6.
///
/// Before, the step's side `x = 6` (standing back) took the notch's west
/// side `x = 1`, five metres away, as a wall beside its overhang, and put
/// its own plane `12 - x` over the notch's back: a face and a verge at 11
/// over `(1, 0.49)`, with 0.5 m more eave from some start walls.
#[test]
fn a_plane_beside_an_overhang_is_that_of_a_wall_beside_it_not_one_far_off() {
    let pts = [
        (0.0, 0.0),
        (1.0, 0.0),
        (1.0, 0.25),
        (1.0, 0.5),
        (2.0, 0.5),
        (2.0, 0.0),
        (6.0, 0.0),
        (6.0, 0.25),
        (6.0, 0.5),
        (7.0, 0.5),
        (7.0, 4.0),
        (0.0, 4.0),
    ];
    let over = [
        2.5, 0.01, 0.5, 1.5, 0.5, 2.5, 0.01, 0.8, 1.5, 0.01, 0.01, 0.0,
    ];
    let defs: Vec<(Profile, f64)> = over.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect();
    let ws = walls(&pts, &defs);
    let n = ws.len();
    let s3 = 3f64.sqrt();
    let mut rep = Report::default();
    for start in 0..n {
        let turned: Vec<Wall> = (0..n).map(|i| ws[(i + start) % n].clone()).collect();
        for mirrored in [false, true] {
            let v: Vec<Wall> = if mirrored {
                turned
                    .iter()
                    .rev()
                    .map(|w| Wall {
                        a: V2::new(-w.b.x, w.b.y),
                        b: V2::new(-w.a.x, w.a.y),
                        ..w.clone()
                    })
                    .collect()
            } else {
                turned.clone()
            };
            let mut k = Case::new(format!("from wall {start}, mirrored {mirrored}"));
            let r = match roof(&v) {
                Ok(r) => r,
                Err(e) => {
                    k.errors.push(format!("{e:?}"));
                    rep.add(k);
                    continue;
                }
            };
            k.eq("highest point", max_z(&r), 8.0);
            k.eq("hips above 6", above(&r, Hip, 6.0), 12.0 * s3);
            k.eq("valleys above 6", above(&r, Valley, 6.0), 4.0 * s3);
            k.eq("ridges", above(&r, Ridge, 6.0), 3.5);
            k.eq("eaves above 6", above(&r, Eave, 6.0), 0.0);
            let verges = [VergeLeft, VergeRight, VergeOblique]
                .iter()
                .map(|&v| above(&r, v, 6.0))
                .sum::<f64>();
            k.eq("verges above 6", verges, 0.0);
            rep.add(k);
        }
    }
    rep.finish("a_plane_beside_an_overhang_is_that_of_a_wall_beside_it_not_one_far_off");
}

/// MODEL-017: the overhang is built as drawn; the free verge of the
/// back's plane carried over a low notch side is not cut by height,
/// however far it hangs above the plane beyond (decided 2026-12-18).
///
/// The notch of `a_low_side_closed_by_the_overhang_of_the_back_keeps_its_plane_under_it`,
/// `d = 0.29` deep, with the wall west of the notch at eave `w` 2.7 and
/// 2.55 instead of 3 (plane `w + 0.5 + y`). The back's plane
/// `3.8 - d + y` is `3.3 - d - w` above it (0.31 and 0.46 m), parallel.
/// The low west side (plane `6.9 - x`) meets the plane west of the notch
/// in its hip `x + y = 6.4 - w`, from `(6.9 - w, -0.5)` to
/// `(6.4 - w - d, d)`: in plan `(0.5 + d)·√2`, rising `0.5 + d`, so
/// `(0.5 + d)·√3` long. The back's plane goes over the west side's whole
/// face, the trapezoid from its eave line `x = 4.5` west to that hip,
/// between `y = -0.5` (`w - 2.4` wide) and `y = d` (`w - 1.9 + d`
/// wide): `(0.5 + d)·(2w - 4.3 + d)/2` under the overhang. It ends over
/// the hip in a verge of the same `(0.5 + d)·√3` (the back's plane rises
/// as fast along it), and the hip under it is a line too. Eaves as with
/// `w = 3`: the eave west of the notch ends at the hip and the back's
/// overhang takes it on along `y = -0.5` to the same point, `24.5 + d`.
#[test]
fn the_backs_plane_over_a_low_side_ends_in_a_verge_however_high_it_hangs() {
    let s3 = 3f64.sqrt();
    let d = 0.29;
    let mut rep = Report::default();
    for mirrored in [false, true] {
        for w in [2.7, 2.55] {
            let r = roof(&notch_with(d, eave(45.0, w), eave(45.0, 3.0), mirrored)).unwrap();
            let mut k = Case::new(format!("w {w} mirrored {mirrored}"));
            k.eq(
                "under",
                r.under_overhangs,
                (0.5 + d) * (2.0 * w - 4.3 + d) / 2.0,
            );
            k.len(&r, VergeOblique, (0.5 + d) * s3);
            k.len(&r, Hip, (0.5 + d) * s3);
            k.len(&r, Valley, 0.0);
            k.len(&r, Eave, 24.5 + d);
            rep.add(k);
        }
    }
    rep.finish("the_backs_plane_over_a_low_side_ends_in_a_verge_however_high_it_hangs");
}

/// A plate drawn from every corner and mirrored (in the y axis, walls
/// turned round): 45 degrees, eave at `6 - overhang`, so every plane is at
/// 6 on its wall line. With the label of each pose; a mirrored roof's
/// lines are mirrored back.
fn plate_poses(
    pts: &[(f64, f64)],
    o: &[f64],
) -> Vec<(String, Result<Roof, tectora_roof::RoofError>)> {
    let defs: Vec<_> = o.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect();
    let drawn = walls(pts, &defs);
    let mirror = |ws: &[Wall]| -> Vec<Wall> {
        ws.iter()
            .rev()
            .map(|w| Wall {
                a: V2::new(-w.b.x, w.b.y),
                b: V2::new(-w.a.x, w.a.y),
                ..w.clone()
            })
            .collect()
    };
    let back = |mut r: Roof| {
        for l in &mut r.lines {
            l.a[0] = -l.a[0];
            l.b[0] = -l.b[0];
            l.kind = match l.kind {
                VergeLeft => VergeRight,
                VergeRight => VergeLeft,
                k => k,
            };
        }
        r
    };
    let mut out = Vec::new();
    for s in 0..drawn.len() {
        let mut w = drawn.clone();
        w.rotate_left(s);
        out.push((format!("start {s}"), roof(&w)));
        out.push((format!("mirrored, start {s}"), roof(&mirror(&w)).map(back)));
    }
    out
}

/// Whether a line of `kind` runs from `a` to `b` (either way), to the
/// micrometre.
fn has_line(r: &Roof, kind: tectora_roof::LineKind, a: [f64; 3], b: [f64; 3]) -> bool {
    let near = |p: [f64; 3], q: [f64; 3]| (0..3).all(|i| (p[i] - q[i]).abs() <= 1e-6);
    r.lines
        .iter()
        .any(|l| l.kind == kind && (near(l.a, a) && near(l.b, b) || near(l.a, b) && near(l.b, a)))
}

/// The house of
/// `a_run_passed_exactly_between_eave_lines_in_one_line_comes_in_on_its_wall_line`
/// with the wing `[0.5, 5.5] x [8, 9]` across nearly all of the north wall, so
/// that a run passed exactly lies at each end of it in the one line `y = 8`:
/// `(6, 8)-(5.75, 8)` without and `(5.75, 8)-(5.5, 8)` with an overhang of 0.5,
/// and `(0.5, 8)-(0.25, 8)` with and `(0.25, 8)-(0, 8)` without. The wing's
/// east and west walls have overhangs of 0.5, their eave lines `x = 6` and `x =
/// 0` are the wall lines of the house's east and west walls (no overhang); no
/// other overhang. 45 degrees, eaves at `6 - overhang`: every plane is at 6 on
/// its wall line (after the first run comes, the waiting walls of the same
/// plane were dropped all over the building).
///
/// Above the walls the roof without overhangs: the house's ridge `(3, 3)`
/// to `(3, 5)` at 9 and its four hips of `3·√3`; the wing's planes
/// `15 - y`, `5.5 + x`, `11.5 - x` meet the house's north plane `14 - y`
/// in the valleys `x + y = 8.5` from `(0.5, 8, 6)` and `y - x = 2.5` from
/// `(5.5, 8, 6)` to `(3, 5.5, 8.5)`, and have the hips from `(0.5, 9, 6)`
/// and `(5.5, 9, 6)` to `(3, 6.5, 8.5)`, each `2.5·√3`, and the ridge
/// `(3, 5.5)` to `(3, 6.5)` at 8.5. Both runs come in on their wall line
/// at 6 (their plane is the house's north plane).
///
/// Outside the walls the two side overhangs of the wing, `[0, 0.5] x
/// [8, 9]` and `[5.5, 6] x [8, 9]`, each ending on the house wall in an
/// abutment and over the wing's north wall line in a verge, `√0.5` each. In
/// each lies the strip of the run's wall with an overhang, as in the house
/// above: valley `0.25·√3` and verge `0.25·√2` more, the abutment `0.25·√2 +
/// 0.25` instead of `√0.5`, the house's eave 0.25 instead of 0.5
/// (`MODEL-017`; Fable decision 2026-12-22, OPEN-008).
/// Plan 48 + 5 + 1 = 54: area `54·√2`. Ridge 3, hips `17·√3`, valleys
/// `5.5·√3`, eaves 6 + 8 + 8 + 5 + 1 + 1 + 0.25 + 0.25 = 29.5. Before, the second run never came in
/// and the wing's hips and valleys were short (hips `14.75·√3`).
#[test]
fn two_runs_passed_exactly_in_one_line_both_come_in_on_their_wall_line() {
    let pts = [
        (0.0, 0.0),
        (6.0, 0.0),
        (6.0, 8.0),
        (5.75, 8.0),
        (5.5, 8.0),
        (5.5, 9.0),
        (0.5, 9.0),
        (0.5, 8.0),
        (0.25, 8.0),
        (0.0, 8.0),
    ];
    let o = [0.0, 0.0, 0.0, 0.5, 0.5, 0.0, 0.5, 0.5, 0.0, 0.0];
    let s2 = 2f64.sqrt();
    let s3 = 3f64.sqrt();
    let mut rep = Report::default();
    for (label, r) in plate_poses(&pts, &o) {
        let mut k = Case::new(label);
        let Ok(r) = r else {
            k.eq("refused", 1.0, 0.0);
            rep.add(k);
            continue;
        };
        k.eq("area", r.area(), 54.0 * s2);
        k.eq("under", r.under_overhangs, 0.0);
        k.len(&r, Ridge, 3.0);
        k.len(&r, Hip, 17.0 * s3);
        k.len(&r, Valley, 5.5 * s3);
        k.len(&r, Eave, 29.5);
        k.len(&r, WallValley, 0.5 * s2 + 0.5);
        k.eq(
            "verges",
            r.length(VergeLeft) + r.length(VergeRight) + r.length(VergeOblique),
            1.5 * s2,
        );
        k.eq(
            "wing ridge",
            f64::from(u8::from(has_line(
                &r,
                Ridge,
                [3.0, 5.5, 8.5],
                [3.0, 6.5, 8.5],
            ))),
            1.0,
        );
        rep.add(k);
    }
    rep.finish("two_runs_passed_exactly_in_one_line_both_come_in_on_their_wall_line");
}

/// The two plates of the mechanism table whose own planes the sweep does
/// not bring in over their wall lines (it refuses them, "the roof is above
/// a wall's own plane over its wall line"), as the definition outside the
/// walls gives them (`MODEL-017`; decided 2026-12-21, overhang direct4
/// D1,: the expectation was the walls' roof without overhangs, valleys
/// `3·√3` and `2·√3`, or the refusal). 45 degrees, every eave at `6 -
/// overhang`, so every plane is at 6 on its wall line and the roof inside
/// the walls is `6 +` the distance to the outline.
///
/// One (1/9/2905): a house `[0, 8] x [0, 6]` with an east bay `[8, 9] x
/// [0.5, 3.5]`, overhangs from `(0, 0)` anticlockwise 0.5, 1.5, 1.5, 0,
/// 1.5, 0.8, 0, 0.01, 0. Inside: the house ridge `y = 3` from `x` 3 to 5
/// at 9; the bay's sides `5.5 + y` and `9.5 - y` close at `y = 2`, `z =
/// 7.5`, from the front's hips at `x = 7.5` to the house's east plane `14 -
/// x` at `x = 6.5`: ridges 3; valleys from `(8, 0.5, 6)` and `(8, 3.5, 6)`
/// to `(6.5, 2, 7.5)`, `1.5·√3` each. Outside: the strip of `(8,0)-(8,0.5)`
/// (plane `14 - x`, eave 4.5) and the bay's south strip (`5.5 + y`, eave
/// 4.5) meet on their level line `(8, 0.5)-(9, -0.5)`, `√3`, and the bay's
/// north strip (`9.5 - y`, eave 4.5) and the strip of `(8,3.5)-(8,4.5)`
/// (`14 - x`, eave 5.2) on `(8, 3.5)-(8.8, 4.3)`, `0.8·√3`:
/// valleys `4.8·√3`; hips `15.5·√3`; eaves 28.2; verges `4.32·√2`;
/// `WallValley` `1.5·√2`; plan `51` inside and `7.06` outside with `0.48`
/// roofed twice: area `58.06·√2 = 82.109239`. Rule 2 drops the part
/// `[9, 9.5] x [0, 0.5]` of the strip of `(8,0)-(8,0.5)`, which rule 1
/// keeps: the definition leaves the roof undecided (D3a), so `roof()` keeps
/// the sweep's refusal (the next test); here the definition's figures,
/// `Path::Undecided`.
///
/// Two (0/3/1466): a house `[0, 10] x [0, 6]` with an east wing `[10, 13] x
/// [0.5, 2.5]`, the house's east wall split at `(10, 0.25)`; overhangs 0,
/// 1.5, 0, 0.5, 1.5, 1.5, 0.5, 0.01, 0.5. Inside: the house ridge `y = 3`
/// from `x` 3 to 7 at 9; the wing's ridge `y = 1.5` at 7 from its front's
/// hips at `x = 12` to the house's east plane `16 - x` at `x = 9`, 3 long:
/// ridges 7; valleys from `(10, 0.5, 6)` and `(10, 2.5, 6)` to `(9, 1.5,
/// 7)`, `√3` each, and outside `0.75·√3`: `2.75·√3`; hips `16.02·√3`; eaves
/// 41.04 and the wing's south strip's level lower side `y = 0.25`, `x` 10
/// to 10.25 at 5.75, under the end side of the strip of `(10,0)-(10,0.25)`
/// (a level bottom edge outside the walls is an eave, `MODEL-017`; a wall
/// valley before): 41.29; `WallValley` `1.75·√2` and the
/// side `y = 0.25`, `x` 10.25 to 11.5 of the strip of `(10,0)-(10,0.25)`
/// against the wing's south strip above it, `1.25·√2` (Fable decision
/// 2026-12-22, OPEN-008; a verge before): `3·√2`; verges `4.23·√2`; plan `66` inside and `17.01625` outside with
/// `0.90625` roofed twice: area `83.01625·√2 = 117.402707`. `roof` builds
/// it from the definition.
///
/// In every pose (drawn, mirrored, turned; from every wall).
#[test]
fn a_roof_the_sweep_refuses_is_built_from_the_definition() {
    use tectora_roof::testing::{Path, roof_with};
    let (r2, r3) = (2f64.sqrt(), 3f64.sqrt());
    // The outline, its overhangs, the path (`None`: `roof()`), area,
    // twice, and the lines: ridge, hip, valley, eave, wall valley, verges.
    type Plate = (
        &'static str,
        Vec<(f64, f64)>,
        Vec<f64>,
        Option<Path>,
        [f64; 8],
    );
    let cases: [Plate; 2] = [
        (
            "bay 1/9/2905",
            vec![
                (0.0, 0.0),
                (8.0, 0.0),
                (8.0, 0.5),
                (9.0, 0.5),
                (9.0, 3.5),
                (8.0, 3.5),
                (8.0, 4.5),
                (8.0, 6.0),
                (0.0, 6.0),
            ],
            vec![0.5, 1.5, 1.5, 0.0, 1.5, 0.8, 0.0, 0.01, 0.0],
            Some(Path::Undecided),
            [
                82.109239,
                0.48,
                3.0,
                15.5 * r3,
                4.8 * r3,
                28.2,
                1.5 * r2,
                4.32 * r2,
            ],
        ),
        (
            "wing 0/3/1466",
            vec![
                (0.0, 0.0),
                (10.0, 0.0),
                (10.0, 0.25),
                (10.0, 0.5),
                (13.0, 0.5),
                (13.0, 2.5),
                (10.0, 2.5),
                (10.0, 6.0),
                (0.0, 6.0),
            ],
            vec![0.0, 1.5, 0.0, 0.5, 1.5, 1.5, 0.5, 0.01, 0.5],
            None,
            [
                117.402707,
                0.90625,
                7.0,
                16.02 * r3,
                2.75 * r3,
                41.29,
                3.0 * r2,
                4.23 * r2,
            ],
        ),
    ];
    let mut r = Report::default();
    for (name, pts, over, path, fig) in &cases {
        let n = pts.len();
        let defs: Vec<_> = over.iter().map(|o| (eave(45.0, 6.0 - o), *o)).collect();
        let mirrored: Vec<(f64, f64)> = (0..n)
            .map(|i| (-pts[n - 1 - i].0, pts[n - 1 - i].1))
            .collect();
        let mdefs: Vec<_> = (0..n).map(|i| defs[(2 * n - 2 - i) % n].clone()).collect();
        let turned: Vec<(f64, f64)> = pts.iter().map(|p| (-p.1, p.0)).collect();
        for (hand, pts, defs) in [
            ("drawn", pts, &defs),
            ("mirrored", &mirrored, &mdefs),
            ("turned", &turned, &defs),
        ] {
            for start in 0..n {
                let mut c = Case::new(format!("{name} {hand} from wall {start}"));
                let mut ws = walls(pts, defs);
                ws.rotate_left(start);
                let got = match path {
                    None => roof(&ws),
                    Some(p) => roof_with(&ws, *p),
                };
                match got {
                    Ok(got) => {
                        c.eq("area", got.area(), fig[0]);
                        c.eq("twice", got.under_overhangs, fig[1]);
                        c.len(&got, Ridge, fig[2]);
                        c.len(&got, Hip, fig[3]);
                        c.len(&got, Valley, fig[4]);
                        c.len(&got, Eave, fig[5]);
                        c.len(&got, WallValley, fig[6]);
                        c.eq(
                            "verges",
                            got.length(VergeLeft)
                                + got.length(VergeRight)
                                + got.length(VergeOblique),
                            fig[7],
                        );
                        c.only(
                            &got,
                            &[
                                Ridge,
                                Hip,
                                Valley,
                                Eave,
                                WallValley,
                                VergeLeft,
                                VergeRight,
                                VergeOblique,
                            ],
                        );
                        c.eq("ridge z", max_z(&got), 9.0);
                    }
                    Err(e) => c.eq(&format!("{e:?}"), 1.0, 0.0),
                }
                r.add(c);
            }
        }
    }
    r.finish("a_roof_the_sweep_refuses_is_built_from_the_definition");
}

/// A roof above a wall's own plane over its wall line is never given
/// silently: where the definition leaves it undecided as well (1/9/2905
/// above: rule 2 drops a part of a declared overhang that rule 1 keeps,
/// `MODEL-017` D3a), `roof()` refuses it by the sweep's name, in every pose.
#[test]
fn a_roof_above_a_walls_own_plane_the_definition_leaves_undecided_is_refused() {
    let pts = [
        (0.0, 0.0),
        (8.0, 0.0),
        (8.0, 0.5),
        (9.0, 0.5),
        (9.0, 3.5),
        (8.0, 3.5),
        (8.0, 4.5),
        (8.0, 6.0),
        (0.0, 6.0),
    ];
    let over = [0.5, 1.5, 1.5, 0.0, 1.5, 0.8, 0.0, 0.01, 0.0];
    let n = pts.len();
    let defs: Vec<_> = over.iter().map(|o| (eave(45.0, 6.0 - o), *o)).collect();
    let mirrored: Vec<(f64, f64)> = (0..n)
        .map(|i| (-pts[n - 1 - i].0, pts[n - 1 - i].1))
        .collect();
    let mdefs: Vec<_> = (0..n).map(|i| defs[(2 * n - 2 - i) % n].clone()).collect();
    let turned: Vec<(f64, f64)> = pts.iter().map(|p| (-p.1, p.0)).collect();
    let above = "the roof is above a wall's own plane over its wall line";
    let mut r = Report::default();
    for (hand, pts, defs) in [
        ("drawn", &pts[..], &defs),
        ("mirrored", &mirrored[..], &mdefs),
        ("turned", &turned[..], &defs),
    ] {
        for start in 0..n {
            let mut c = Case::new(format!("1/9/2905 {hand} from wall {start}"));
            let mut ws = walls(pts, defs);
            ws.rotate_left(start);
            match roof(&ws) {
                Err(tectora_roof::RoofError::NotCovered(s)) if s.text() == above => {}
                Ok(got) => c.eq("area of a roof given", got.area(), 0.0),
                Err(e) => c.eq(&format!("{e:?}"), 1.0, 0.0),
            }
            r.add(c);
        }
    }
    r.finish("a_roof_above_a_walls_own_plane_the_definition_leaves_undecided_is_refused");
}

/// Walls in one line with one profile carry one plane, labelled with the
/// first of them; which one is first depends on the wall drawn first.
/// Whether a roof is above a wall's own plane over its wall line must not
/// depend on that label (MODEL-017): plate 0/3/105, all 45°, every plane at
/// 6 on its wall line, the south walls `(0, 0)-(1, 0)` and `(4, 0)-(8, 0)`
/// in one plane. Built as the kernel puts it together, the west wall's
/// plane covers the south wall line beside the corner `(0, 0)`: at
/// `(0.02, 0)` it is at 6.02, where the south plane is at 6, so the roof
/// is refused there; it is refused in every pose, or built alike in every
/// pose.
#[test]
fn a_roof_above_a_walls_own_plane_is_found_whichever_wall_labels_the_plane() {
    let pts = [
        (0.0, 0.0),
        (1.0, 0.0),
        (1.0, -0.5),
        (4.0, -0.5),
        (4.0, 0.0),
        (8.0, 0.0),
        (8.0, 1.0),
        (10.0, 1.0),
        (10.0, 1.5),
        (8.0, 1.5),
        (8.0, 2.5),
        (8.0, 6.0),
        (6.0, 6.0),
        (0.0, 6.0),
    ];
    let over = [
        1.5, 1.5, 0.5, 0.0, 1.5, 0.01, 0.5, 0.0, 0.5, 0.0, 0.01, 0.3, 0.5, 0.0,
    ];
    let above = "the roof is above a wall's own plane over its wall line";
    let n = pts.len();
    let defs: Vec<_> = over.iter().map(|o| (eave(45.0, 6.0 - o), *o)).collect();
    let mirrored: Vec<(f64, f64)> = (0..n)
        .map(|i| (-pts[n - 1 - i].0, pts[n - 1 - i].1))
        .collect();
    let mdefs: Vec<_> = (0..n).map(|i| defs[(2 * n - 2 - i) % n].clone()).collect();
    let turned: Vec<(f64, f64)> = pts.iter().map(|p| (-p.1, p.0)).collect();
    let mut outcomes = Vec::new();
    for (hand, pts, defs) in [
        ("drawn", &pts[..], &defs),
        ("mirrored", &mirrored[..], &mdefs),
        ("turned", &turned[..], &defs),
    ] {
        for start in 0..n {
            let mut ws = walls(pts, defs);
            ws.rotate_left(start);
            let got = match roof(&ws) {
                Ok(got) => format!("built {:.6}", got.area()),
                Err(tectora_roof::RoofError::NotCovered(s)) if s.text() == above => {
                    "above".to_string()
                }
                Err(e) => format!("{e:?}"),
            };
            outcomes.push((format!("{hand} from wall {start}"), got));
        }
    }
    let first = &outcomes[0].1;
    let odd: Vec<_> = outcomes.iter().filter(|(_, o)| o != first).collect();
    assert!(
        odd.is_empty() && (first == "above" || first.starts_with("built")),
        "drawn from wall 0: {first}; differing: {odd:?}"
    );
}

/// Whether lines of `kind` lie along the whole of `a`-`b` (in pieces or
/// one), to 1e-6.
fn covered(r: &Roof, kind: tectora_roof::LineKind, a: [f64; 3], b: [f64; 3]) -> bool {
    let on = |p: [f64; 3], s: [f64; 3], t: [f64; 3]| {
        let d = [t[0] - s[0], t[1] - s[1], t[2] - s[2]];
        let l2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        let k = ((p[0] - s[0]) * d[0] + (p[1] - s[1]) * d[1] + (p[2] - s[2]) * d[2]) / l2;
        let q = [s[0] + d[0] * k, s[1] + d[1] * k, s[2] + d[2] * k];
        let e = ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt();
        e <= 1e-6 && (-1e-6..=1.0 + 1e-6).contains(&k)
    };
    (0..=16).all(|i| {
        let t = i as f64 / 16.0;
        let p = [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
        ];
        r.lines.iter().any(|l| l.kind == kind && on(p, l.a, l.b))
    })
}

/// A plate (45 degrees, eaves at `6 - overhang`, so every plane is at 6
/// on its wall line) in every pose: as drawn, mirrored, turned by 33
/// degrees and moved, turned by 90 degrees, each from every start wall.
/// Each roof comes with the map of the drawn plan into its pose and
/// whether the pose is mirrored.
type PlanMap = Box<dyn Fn(f64, f64) -> (f64, f64)>;
type Posed = (String, Result<Roof, tectora_roof::RoofError>, PlanMap, bool);
fn every_pose(pts: &[(f64, f64)], over: &[f64]) -> Vec<Posed> {
    let defs: Vec<_> = over.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect();
    every_pose_of(pts, &defs)
}

/// [`every_pose`] with any walls.
fn every_pose_of(pts: &[(f64, f64)], defs: &[(Profile, f64)]) -> Vec<Posed> {
    every_pose_by(pts, defs, &roof)
}

/// [`every_pose_of`] with each pose built by `built`.
fn every_pose_by(
    pts: &[(f64, f64)],
    defs: &[(Profile, f64)],
    built: &dyn Fn(&[tectora_roof::Wall]) -> Result<Roof, tectora_roof::RoofError>,
) -> Vec<Posed> {
    let n = pts.len();
    let (c, s) = (33f64.to_radians().cos(), 33f64.to_radians().sin());
    let maps: Vec<(&str, bool, PlanMap)> = vec![
        ("drawn", false, Box::new(|x, y| (x, y))),
        ("mirrored", true, Box::new(|x, y| (-x, y))),
        (
            "turned 33",
            false,
            Box::new(move |x, y| (c * x - s * y + 101.3, s * x + c * y - 47.9)),
        ),
        ("turned 90", false, Box::new(|x, y| (-y, x))),
    ];
    let mut out: Vec<Posed> = Vec::new();
    for (name, mirrored, f) in maps {
        let p: Vec<(f64, f64)> = pts.iter().map(|q| f(q.0, q.1)).collect();
        // Mirrored, the outline runs the other way round: walls reversed.
        let (p, d): (Vec<_>, Vec<_>) = if mirrored {
            (
                (0..n).map(|i| p[n - 1 - i]).collect(),
                (0..n).map(|i| defs[(2 * n - 2 - i) % n].clone()).collect(),
            )
        } else {
            (p, defs.to_vec())
        };
        for start in 0..n {
            let mut ws = walls(&p, &d);
            ws.rotate_left(start);
            let g: Box<dyn Fn(f64, f64) -> (f64, f64)> = match name {
                "drawn" => Box::new(|x, y| (x, y)),
                "mirrored" => Box::new(|x, y| (-x, y)),
                "turned 33" => Box::new(move |x, y| (c * x - s * y + 101.3, s * x + c * y - 47.9)),
                _ => Box::new(|x, y| (-y, x)),
            };
            out.push((format!("{name} from wall {start}"), built(&ws), g, mirrored));
        }
    }
    out
}

/// The sweep's roof alone, also where [`roof`] refuses it.
fn swept(ws: &[tectora_roof::Wall]) -> Result<Roof, tectora_roof::RoofError> {
    tectora_roof::testing::roof_with(ws, tectora_roof::testing::Path::Sweep)
}

/// Asserts that [`roof`] refuses the roof in every pose because a piece of
/// a declared overhang would have no roof (`MODEL-017`).
fn refused_bare_in_every_pose(pts: &[(f64, f64)], defs: &[(Profile, f64)]) {
    for (pose, r, _, _) in every_pose_of(pts, defs) {
        match r {
            Err(tectora_roof::RoofError::NotCovered(why))
                if why.text()
                    == "the roof outside the walls leaves a piece of an overhang without roof" => {}
            other => panic!("{pose}: {:?}", other.map(|r| r.area())),
        }
    }
}

/// Checks a plate in every pose: built, its area and what it roofs twice,
/// and the lines expected (drawn plan, heights above ground).
fn plate_lines_in_every_pose(
    pts: &[(f64, f64)],
    over: &[f64],
    area: f64,
    under: f64,
    lines: &[(tectora_roof::LineKind, [f64; 3], [f64; 3])],
) {
    for (pose, r, f, mirrored) in every_pose(pts, over) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        assert!(
            (r.area() - area).abs() <= 1e-9,
            "{pose}: area {} for {area}",
            r.area()
        );
        assert!(
            (r.under_overhangs - under).abs() <= 1e-9,
            "{pose}: roofed twice {} for {under}",
            r.under_overhangs
        );
        for &(kind, a, b) in lines {
            let kind = match (kind, mirrored) {
                (VergeLeft, true) => VergeRight,
                (VergeRight, true) => VergeLeft,
                (k, _) => k,
            };
            let (pa, pb) = (f(a[0], a[1]), f(b[0], b[1]));
            assert!(
                covered(&r, kind, [pa.0, pa.1, a[2]], [pb.0, pb.1, b[2]]),
                "{pose}: no {kind:?} {a:?}-{b:?}"
            );
        }
    }
}

/// MODEL-008, MODEL-017: a wall in the line of another that carries the
/// same plane in space, with another overhang, has no side in the eave
/// outline when the overhang of the wall round its other end passes it:
/// the two waiting walls come in where the plane of the far one reaches
/// the step between the planes beside them, and the near one with it, on
/// its own line. Inside the walls the two in line are one plane; their
/// different overhangs bound only what lies outside the walls (plate
/// 1/1/5494 of the plate probe, the smallest example of its class).
///
/// The house `[0, 6] x [0, 8]` with a bay `[0.5, 1] x [-0.25, 0]` on its
/// south wall. Overhangs from `(0, 0)` anticlockwise: 2.5 on `(0, 0)-(0.25,
/// 0)`, 0 on `(0.25, 0)-(0.5, 0)`, 1.5 on the bay's west wall, 0.3 on its
/// front, 1.5 on its east wall, 0.01 on the south wall east of the bay,
/// 0.5 east, 1.5 north and west. 45 degrees, eaves at `6 - overhang`:
/// every plane is at 6 on its wall line, and the south walls are one
/// plane `z = 6 + y`.
///
/// Above the walls the roof without overhangs: the house's ridge `(3, 3)`
/// to `(3, 5)` at 9 and the hips from its corners; the bay's planes
/// `z = 5.5 + x` (west), `z = 6.25 + y` (front) and `z = 7 - x` (east)
/// have the hips from `(0.5, -0.25)` and `(1, -0.25)` to `(0.75, 0)` at
/// 6.25, the ridge from there to `(0.75, 0.25)` and the valleys from
/// `(0.5, 0)` and `(1, 0)` to it. Before, the bay's west wall never came
/// into the roof: its front plane ran on west to `x = 0.25`, where the
/// main plane came in from the west wall (ridge `(0.5, 0.25)-(0.5, 0.5)`
/// at 6.5).
///
/// Outside the walls the eave outline steps at `x = 0.25` from the main
/// overhang (`y = -2.5`) to the bay's front (`y = -0.55`): the overhang of
/// 2.5 ends there, and in front of the wall without overhang no plane of
/// the south walls lies. The bay's west plane (`5.5 + x`, eave 4.5 on `x =
/// -1`, higher than the main one's 3.5) is the roof wherever it is above
/// the main plane `6 + y`: east of the step, and west of it over the
/// triangle `(0.25, -0.25) (0.25, -0.55) (-0.05, -0.55)`, down to their
/// valley (`MODEL-017`; Fable decision 2026-12-22, OPEN-008).
/// The main plane runs on under it to its own end on `x = 0.25`, a wall
/// valley from `y = -0.55` to `-0.25`. North of `y = -0.25` the main plane
/// is the higher one and no lower eave's plane is left under it, so the
/// west plane ends level on the step at 5.75: an eave from `(0.25, -0.25)`
/// to `(0.25, 0)` below the main plane's verge there (to `(0.25, 0, 6)`);
/// along `y = 0` it runs against the wall without overhang, upright to 6: a
/// wall valley from `(0.25, 0, 5.75)` to `(0.5, 0, 6)`. Its hip with the
/// front runs from the corner of the front's eave line `(0.2, -0.55, 5.7)`
/// to `(0.75, 0, 6.25)`.
///
/// Every plane is at 45 degrees, so the area is the plan over the cosine:
/// the eave outline `[-1.5, 6.5] x [0, 9.5]` (76), the main overhang
/// `[-1.5, 0.25] x [-2.5, 0]` (4.375), the bay's `[0.25, 2.5] x [-0.55, 0]`
/// (1.2375) and the strip `[2.5, 6.5] x [-0.01, 0]` (0.04), 81.6525, and
/// what lies twice: the bay's east plane `7 - x` runs under the overhang
/// of 1 cm east of it, `6 + y`, to the wall line, where it is the lower
/// one (`x > 1 - y`) up to its eave line `x = 2.5`: the integral of
/// `1.5 + y` over `y` from -0.01 to 0, 0.01495; and the main plane under
/// the triangle above, `0.3²/2 = 0.045`.
#[test]
fn a_wall_beside_one_of_its_plane_in_line_comes_in_on_the_step_from_every_pose() {
    let pts = [
        (0.0, 0.0),
        (0.25, 0.0),
        (0.5, 0.0),
        (0.5, -0.25),
        (1.0, -0.25),
        (1.0, 0.0),
        (6.0, 0.0),
        (6.0, 8.0),
        (0.0, 8.0),
    ];
    let over = [2.5, 0.0, 1.5, 0.3, 1.5, 0.01, 0.5, 1.5, 1.5];
    let under = 1.5 * 0.01 - 0.01 * 0.01 / 2.0 + 0.3 * 0.3 / 2.0;
    let area = (81.6525 + under) * 2f64.sqrt();
    plate_lines_in_every_pose(
        &pts,
        &over,
        area,
        under,
        &[
            (Ridge, [3.0, 3.0, 9.0], [3.0, 5.0, 9.0]),
            (Hip, [0.0, 0.0, 6.0], [3.0, 3.0, 9.0]),
            (Hip, [6.0, 0.0, 6.0], [3.0, 3.0, 9.0]),
            (Hip, [0.0, 8.0, 6.0], [3.0, 5.0, 9.0]),
            (Hip, [6.0, 8.0, 6.0], [3.0, 5.0, 9.0]),
            (Ridge, [0.75, 0.0, 6.25], [0.75, 0.25, 6.25]),
            (Hip, [0.5, -0.25, 6.0], [0.75, 0.0, 6.25]),
            (Hip, [1.0, -0.25, 6.0], [0.75, 0.0, 6.25]),
            (Valley, [0.5, 0.0, 6.0], [0.75, 0.25, 6.25]),
            (Valley, [1.0, 0.0, 6.0], [0.75, 0.25, 6.25]),
            (Hip, [0.2, -0.55, 5.7], [0.75, 0.0, 6.25]),
            (Valley, [-0.05, -0.55, 5.45], [0.25, -0.25, 5.75]),
            (WallValley, [0.25, -0.55, 5.45], [0.25, -0.25, 5.75]),
            (Eave, [0.25, -0.25, 5.75], [0.25, 0.0, 5.75]),
            (VergeRight, [0.25, -0.25, 5.75], [0.25, 0.0, 6.0]),
            (WallValley, [0.25, 0.0, 5.75], [0.5, 0.0, 6.0]),
        ],
    );
}

/// MODEL-008, MODEL-017: the same on a larger bay, the wall in line on the
/// far side of the passed wall, and with an overhang of its own (plate
/// 1/1/5935 of the plate probe). The house `[0, 8] x [0, 8]` with a bay
/// `[2, 5] x [-0.75, 0]` on its south wall. Overhangs from `(0, 0)`
/// anticlockwise: 0.3 on `(0, 0)-(2, 0)`, 0.5 on the bay's west wall and
/// front, 2.5 on its east wall, 0.5 on `(5, 0)-(6, 0)`, 2.5 on `(6, 0)-(8,
/// 0)`, 0.5 east, none north and west. 45 degrees, eaves at `6 -
/// overhang`: the south walls are one plane `z = 6 + y`.
///
/// Above the walls the roof without overhangs: the house is a pyramid
/// (hips from its corners to `(4, 4)` at 10); the bay's planes `z = 4 +
/// x` (west), `z = 6.75 + y` (front) and `z = 11 - x` (east) have the hips
/// from `(2, -0.75)` and `(5, -0.75)` to `(3.5, 0.75)` at 7.5, the ridge
/// from there to `(3.5, 1.5)` and the valleys from `(2, 0)` and `(5, 0)` to
/// it.
///
/// Outside the walls: the bay's east wall (eave line `x = 7.5`) and the
/// wall `(5, 0)-(6, 0)` have no side in the eave outline, which steps at
/// `x = 6` from the bay's front (`y = -1.25`) to the overhang of 2.5
/// (`y = -2.5`). The bay's east plane (eave 3.5, as the overhang of 2.5)
/// reaches that step at 5. Of two planes with eaves alike only the higher
/// is roof: east of the step the bay's plane over the triangle `(6, -1) (6,
/// -1.25) (6.25, -1.25)`, down to the valley with the south plane
/// (`MODEL-017`; Fable decision 2026-12-22, OPEN-008), and the south plane
/// north of it, so from `y = -1` to `y = 0` the bay's plane ends level on
/// the step at 5, an eave below the south plane's verge (from `(6, -1, 5)` to `(6,
/// -0.5, 5.5)`; beyond, the overhang of `(5, 0)-(6, 0)` is that plane). A
/// lower eave meets `(5, 0)-(6, 0)` at its inside corner, so it stands on
/// its wall line (MODEL-017): the east plane runs to it, a wall valley
/// from `(6, 0, 5)` to `(5, 0, 6)`, and its overhang lies above from its
/// eave `(5.5, -0.5, 5.5)-(6, -0.5, 5.5)` to the valley with the east
/// plane, `(5.5, -0.5, 5.5)` to `(5, 0, 6)`.
///
/// Area: the eave outline `[0, 8.5] x [0, 8]` (68), `[0, 1.5] x [-0.3, 0]`
/// (0.45), `[1.5, 6] x [-1.25, 0]` (5.625) and `[6, 8.5] x [-2.5, 0]`
/// (6.25), 80.325 in plan, and twice: the bay's east plane `11 - x` under
/// the overhang `6 + y` of `(5, 0)-(6, 0)`, where `x > 5 - y`: the
/// integral of `1 + y` from -0.5 to 0, 0.375; the bay's west plane `4 + x`
/// under the overhang `6 + y` of `(0, 0)-(2, 0)` (eave 5.7 above the bay's
/// 5.5), where `x < 2 + y`, from `x = 1.5`: the integral of `0.5 + y`
/// from -0.3 to 0, 0.105. Over the cosine: `80.805·√2`.
#[test]
fn a_wall_beyond_one_of_its_plane_in_line_comes_in_on_the_step_from_every_pose() {
    let pts = [
        (0.0, 0.0),
        (2.0, 0.0),
        (2.0, -0.75),
        (5.0, -0.75),
        (5.0, 0.0),
        (6.0, 0.0),
        (8.0, 0.0),
        (8.0, 8.0),
        (0.0, 8.0),
    ];
    let over = [0.3, 0.5, 0.5, 2.5, 0.5, 2.5, 0.5, 0.0, 0.0];
    let under = (0.5 - 0.125) + (0.15 - 0.045);
    let area = (80.325 + under) * 2f64.sqrt();
    plate_lines_in_every_pose(
        &pts,
        &over,
        area,
        under,
        &[
            (Hip, [0.0, 0.0, 6.0], [4.0, 4.0, 10.0]),
            (Hip, [8.0, 0.0, 6.0], [4.0, 4.0, 10.0]),
            (Hip, [8.0, 8.0, 6.0], [4.0, 4.0, 10.0]),
            (Hip, [0.0, 8.0, 6.0], [4.0, 4.0, 10.0]),
            (Hip, [2.0, -0.75, 6.0], [3.5, 0.75, 7.5]),
            (Hip, [5.0, -0.75, 6.0], [3.5, 0.75, 7.5]),
            (Ridge, [3.5, 0.75, 7.5], [3.5, 1.5, 7.5]),
            (Valley, [2.0, 0.0, 6.0], [3.5, 1.5, 7.5]),
            (Valley, [5.0, 0.0, 6.0], [3.5, 1.5, 7.5]),
            (Valley, [6.25, -1.25, 4.75], [6.0, -1.0, 5.0]),
            (Eave, [6.0, -1.0, 5.0], [6.0, 0.0, 5.0]),
            (VergeLeft, [6.0, -1.0, 5.0], [6.0, -0.5, 5.5]),
            (WallValley, [6.0, 0.0, 5.0], [5.0, 0.0, 6.0]),
            (Eave, [5.5, -0.5, 5.5], [6.0, -0.5, 5.5]),
            (Valley, [5.5, -0.5, 5.5], [5.0, 0.0, 6.0]),
        ],
    );
}

/// MODEL-012, MODEL-017: a wall that waits between two edges in line and
/// comes in on its own line takes the place of the steps between them
/// alike on either side: the piece of the edge in line it comes in at the
/// end of has no length left, whether that piece lies before it or after
/// it in the front (plate 4/3/1771 of the plate probe, built only as drawn
/// and refused mirrored until 2026-12-19).
///
/// The house `[0, 10] x [0, 8]` with a bay `[1, 2] x [-0.5, 0]` on its
/// south wall. Overhangs from `(0, 0)` anticlockwise: 3 on `(0, 0)-(0.5,
/// 0)`, 0.25 on `(0.5, 0)-(1, 0)`, 1.5 on the bay's west wall, 0.5 on its
/// front, 2.25 on its east wall, 3 on `(2, 0)-(3, 0)`, 1.5 on `(3, 0)-(10,
/// 0)` and on `(10, 0)-(10, 2)`, 2 on `(10, 2)-(10, 8)`, 1 north, 0.4
/// west. 45 degrees, eaves at `6 - overhang`: every plane is at 6 on its
/// wall line. Above the walls the roof without overhangs: the house's
/// ridge `(4, 4)-(6, 4)` at 10 and the hips from its corners; the bay's
/// planes `z = 5 + x` (west), `z = 6.5 + y` (front) and `z = 8 - x` (east)
/// have the hips from `(1, -0.5)` and `(2, -0.5)` to `(1.5, 0)` at 6.5, the
/// ridge from there to `(1.5, 0.5)` and the valleys from `(1, 0)` and `(2,
/// 0)` to it. The sweep's roof is the same in every pose.
///
/// It is short: the strip of the bay's west wall is `[-0.5, 1] x [-0.5, 0]`
/// (overhang 1.5), and the sweep's roof ends at the west wall's eave line
/// `x = -0.4`, so `0.1 * 0.5 = 0.05` m² of declared overhang have no roof
/// and no wall is named. The definition leaves the roof undecided for the
/// same reason (a piece rule 2 drops), so `roof` refuses it by name, in
/// every pose (`MODEL-017`; built until 2026-12-23, 184.758163 m²).
#[test]
fn a_wall_that_comes_in_on_its_line_between_edges_in_line_does_so_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (0.5, 0.0),
        (1.0, 0.0),
        (1.0, -0.5),
        (2.0, -0.5),
        (2.0, 0.0),
        (3.0, 0.0),
        (10.0, 0.0),
        (10.0, 2.0),
        (10.0, 8.0),
        (0.0, 8.0),
    ];
    let over = [3.0, 0.25, 1.5, 0.5, 2.25, 3.0, 1.5, 1.5, 2.0, 1.0, 0.4];
    let lines = [
        (Ridge, [4.0, 4.0, 10.0], [6.0, 4.0, 10.0]),
        (Hip, [0.0, 0.0, 6.0], [4.0, 4.0, 10.0]),
        (Hip, [10.0, 0.0, 6.0], [6.0, 4.0, 10.0]),
        (Hip, [10.0, 8.0, 6.0], [6.0, 4.0, 10.0]),
        (Hip, [0.0, 8.0, 6.0], [4.0, 4.0, 10.0]),
        (Ridge, [1.5, 0.0, 6.5], [1.5, 0.5, 6.5]),
        (Hip, [1.0, -0.5, 6.0], [1.5, 0.0, 6.5]),
        (Hip, [2.0, -0.5, 6.0], [1.5, 0.0, 6.5]),
        (Valley, [1.0, 0.0, 6.0], [1.5, 0.5, 6.5]),
        (Valley, [2.0, 0.0, 6.0], [1.5, 0.5, 6.5]),
    ];
    let defs: Vec<_> = over.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect();
    let mut area = None;
    for (pose, r, f, _) in every_pose_by(&pts, &defs, &swept) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let a = *area.get_or_insert(r.area());
        assert!(
            (r.area() - a).abs() <= 1e-9,
            "{pose}: area {} for {a}",
            r.area()
        );
        for &(kind, a, b) in &lines {
            let (pa, pb) = (f(a[0], a[1]), f(b[0], b[1]));
            assert!(
                covered(&r, kind, [pa.0, pa.1, a[2]], [pb.0, pb.1, b[2]]),
                "{pose}: no {kind:?} {a:?}-{b:?}"
            );
        }
    }
    refused_bare_in_every_pose(&pts, &defs);
}

/// A plate in every pose and from every start: built, the same area in
/// all of them, and the given lines of the walls' roof there.
fn walls_lines_in_every_pose(
    pts: &[(f64, f64)],
    over: &[f64],
    lines: &[(tectora_roof::LineKind, [f64; 3], [f64; 3])],
) {
    let mut area = None;
    for (pose, r, f, _) in every_pose(pts, over) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let a = *area.get_or_insert(r.area());
        assert!(
            (r.area() - a).abs() <= 1e-9,
            "{pose}: area {} for {a}",
            r.area()
        );
        for &(kind, a, b) in lines {
            let (pa, pb) = (f(a[0], a[1]), f(b[0], b[1]));
            assert!(
                covered(&r, kind, [pa.0, pa.1, a[2]], [pb.0, pb.1, b[2]]),
                "{pose}: no {kind:?} {a:?}-{b:?}"
            );
        }
    }
}

/// MODEL-008, MODEL-017: the wall in line beside a passed wall carries the
/// same plane in space, and that plane has come out below the height at
/// which the passed wall's line reaches the step between the planes it
/// waits between: the passed wall takes the step's place there, and the
/// wall in line needs no side of its own (plate 1/3/5799 of the plate
/// probe, the smallest of its class).
///
/// The house `[0, 10] x [0, 6]` with a bay `[10, 11] x [0.5, 1.5]` on its
/// east wall. Overhangs from `(0, 0)` anticlockwise: 0.5 south, 1.5 on
/// `(10, 0)-(10, 0.25)`, 0.5 on `(10, 0.25)-(10, 0.5)`, 0.5 on the bay's
/// south wall, 0.3 on its front, none on its north wall, 0.5 on `(10,
/// 1.5)-(10, 6)`, none north, 0.01 west. 45 degrees, eaves at `6 -
/// overhang`: every plane is at 6 on its wall line, and the east walls of
/// the house are one plane `z = 16 - x`. Above the walls the roof without
/// overhangs: the house's ridge `(3, 3)-(7, 3)` at 9 and the hips from its
/// corners; the bay's planes `z = 5.5 + y` (south), `z = 17 - x` (front)
/// and `z = 7.5 - y` (north) have the hips from `(11, 0.5)` and `(11,
/// 1.5)` to `(10.5, 1)` at 6.5, the ridge from there to `(9.5, 1)`, where
/// the house's east plane is at 6.5 too, and the valleys from `(10, 0.5)`
/// and `(10, 1.5)` to it. Before, the bay's south wall never came in and
/// the house's east plane ran over the bay's south half.
#[test]
fn a_passed_wall_takes_the_step_where_the_plane_in_line_has_come_out() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 0.25),
        (10.0, 0.5),
        (11.0, 0.5),
        (11.0, 1.5),
        (10.0, 1.5),
        (10.0, 6.0),
        (0.0, 6.0),
    ];
    let over = [0.5, 1.5, 0.5, 0.5, 0.3, 0.0, 0.5, 0.0, 0.01];
    walls_lines_in_every_pose(
        &pts,
        &over,
        &[
            (Ridge, [3.0, 3.0, 9.0], [7.0, 3.0, 9.0]),
            (Hip, [0.0, 0.0, 6.0], [3.0, 3.0, 9.0]),
            (Hip, [10.0, 0.0, 6.0], [7.0, 3.0, 9.0]),
            (Hip, [10.0, 6.0, 6.0], [7.0, 3.0, 9.0]),
            (Hip, [0.0, 6.0, 6.0], [3.0, 3.0, 9.0]),
            (Ridge, [9.5, 1.0, 6.5], [10.5, 1.0, 6.5]),
            (Hip, [11.0, 0.5, 6.0], [10.5, 1.0, 6.5]),
            (Hip, [11.0, 1.5, 6.0], [10.5, 1.0, 6.5]),
            (Valley, [10.0, 0.5, 6.0], [9.5, 1.0, 6.5]),
            (Valley, [10.0, 1.5, 6.0], [9.5, 1.0, 6.5]),
        ],
    );
}

/// MODEL-008, MODEL-017: the same on a bay half as wide, with an overhang
/// on its north wall too (plate 1/1/2970 of the plate probe, refused
/// before). The house `[0, 6] x [0, 8]` with a bay `[6, 7] x [0.5, 1]` on
/// its east wall. Overhangs from `(0, 0)` anticlockwise: 0.8 south, 1.5
/// on `(6, 0)-(6, 0.25)`, 0.5 on `(6, 0.25)-(6, 0.5)`, 0.3 on the bay's
/// south wall, none on its front and north wall, 0.5 on `(6, 1)-(6, 2)`,
/// 0.3 on `(6, 2)-(6, 8)`, 1.5 north and west. 45 degrees, eaves at `6 -
/// overhang`. Above the walls: the house's ridge `(3, 3)-(3, 5)` at 9 and
/// the hips from its corners; the bay's ridge from `(6.75, 0.75)` to
/// `(5.75, 0.75)` at 6.25, the hips from `(7, 0.5)` and `(7, 1)` to its
/// east end and the valleys from `(6, 0.5)` and `(6, 1)` to its west end.
#[test]
fn a_passed_wall_takes_the_step_beside_a_narrow_bay_from_every_pose() {
    let pts = [
        (0.0, 0.0),
        (6.0, 0.0),
        (6.0, 0.25),
        (6.0, 0.5),
        (7.0, 0.5),
        (7.0, 1.0),
        (6.0, 1.0),
        (6.0, 2.0),
        (6.0, 8.0),
        (0.0, 8.0),
    ];
    let over = [0.8, 1.5, 0.5, 0.3, 0.0, 0.0, 0.5, 0.3, 1.5, 1.5];
    walls_lines_in_every_pose(
        &pts,
        &over,
        &[
            (Ridge, [3.0, 3.0, 9.0], [3.0, 5.0, 9.0]),
            (Hip, [0.0, 0.0, 6.0], [3.0, 3.0, 9.0]),
            (Hip, [6.0, 0.0, 6.0], [3.0, 3.0, 9.0]),
            (Hip, [6.0, 8.0, 6.0], [3.0, 5.0, 9.0]),
            (Hip, [0.0, 8.0, 6.0], [3.0, 5.0, 9.0]),
            (Ridge, [5.75, 0.75, 6.25], [6.75, 0.75, 6.25]),
            (Hip, [7.0, 0.5, 6.0], [6.75, 0.75, 6.25]),
            (Hip, [7.0, 1.0, 6.0], [6.75, 0.75, 6.25]),
            (Valley, [6.0, 0.5, 6.0], [5.75, 0.75, 6.25]),
            (Valley, [6.0, 1.0, 6.0], [5.75, 0.75, 6.25]),
        ],
    );
}

/// MODEL-017: a wall without an overhang that a lower eave meets passes
/// standing back on to the wall beside it, but not where a wall in that
/// wall's line with its definition stands back already: the two would be
/// one plane across the wing between them (plate 0/3/3613 of the plate
/// probe). The house `[0, 10] x [0, 6]` with a bay `[1, 4] x [-0.5, 0]`
/// south, a bump `[10, 10.5] x [2, 4]` east, a wing `[6, 9] x [6, 8]`
/// north and a wing `[-1, 0] x [2.5, 5.5]` west, whose twin walls in the
/// house's west line, `(0, 5.75)-(0, 5.5)` and `(0, 1.5)-(0, 0)`, have
/// 1 cm of overhang each. 45 degrees, eaves at `6 - overhang`: every plane
/// is at 6 on its wall line. Above the walls the roof without overhangs:
/// the house's ridge `(3, 3)-(7, 3)` at 9; the west wing's planes `z = 7 +
/// x` (west), `z = 3.5 + y` (south) and `z = 11.5 - y` (north) have the
/// hips from `(-1, 2.5)` and `(-1, 5.5)` to `(0.5, 4)` at 7.5 and the ridge
/// from there to `(1.5, 4)`, where the house's west plane `z = 6 + x` is at
/// 7.5 too, with the valleys from `(0, 2.5)` and `(0, 5.5)` to it. Standing
/// back together, the twin walls put the house's north plane over the
/// wing.
#[test]
fn twin_walls_in_the_line_of_a_wing_do_not_stand_back_together() {
    let pts = [
        (0.0, 0.0),
        (1.0, 0.0),
        (1.0, -0.5),
        (4.0, -0.5),
        (4.0, 0.0),
        (5.0, 0.0),
        (10.0, 0.0),
        (10.0, 2.0),
        (10.5, 2.0),
        (10.5, 4.0),
        (10.0, 4.0),
        (10.0, 6.0),
        (9.5, 6.0),
        (9.0, 6.0),
        (9.0, 8.0),
        (6.0, 8.0),
        (6.0, 6.0),
        (5.0, 6.0),
        (0.0, 6.0),
        (0.0, 5.75),
        (0.0, 5.5),
        (-1.0, 5.5),
        (-1.0, 2.5),
        (0.0, 2.5),
        (0.0, 1.5),
    ];
    let over = [
        0.01, 0.0, 0.8, 0.5, 1.5, 1.5, 0.8, 0.8, 1.5, 0.0, 0.01, 1.5, 0.3, 0.8, 0.8, 1.5, 0.01,
        0.0, 0.0, 0.01, 0.5, 0.0, 1.5, 0.0, 0.01,
    ];
    walls_lines_in_every_pose(
        &pts,
        &over,
        &[
            (Ridge, [3.0, 3.0, 9.0], [7.0, 3.0, 9.0]),
            (Hip, [-1.0, 2.5, 6.0], [0.5, 4.0, 7.5]),
            (Hip, [-1.0, 5.5, 6.0], [0.5, 4.0, 7.5]),
            (Ridge, [0.5, 4.0, 7.5], [1.5, 4.0, 7.5]),
            (Valley, [0.0, 2.5, 6.0], [1.5, 4.0, 7.5]),
            (Valley, [0.0, 5.5, 6.0], [1.5, 4.0, 7.5]),
        ],
    );
}

/// MODEL-012, MODEL-017: the side walls of a notch whose overhangs meet in
/// its middle, exactly where the back's plane comes into the line of the
/// eaves beside the notch, both come into the overhangs' sweep there, at
/// one point and one height, with the back's piece between them: that
/// piece has no length yet, but it grows from there. Until 2026-12-19 the
/// clean-up after the second side took the back's piece and the first
/// side out again, so which side kept its overhang depended on the pose,
/// and here, where neither came out, the roof was refused ("the overhang
/// of a higher eave has no plane").
///
/// The house `[0, 8] x [0, 6]` with a notch `[2, 4] x [0, 1.5]` in its
/// south wall, every wall at 45 degrees. The house walls have their eaves
/// at 4 with an overhang of 0.5 (eave lines `y = -0.5`, `x = -0.5`,
/// `x = 8.5`, `y = 6.5`), the notch's sides at 3.5 with 1 (both eave lines
/// on `x = 3`), its back at 3 with 2.5 (eave line `y = -1`). Every plane
/// but the back's is at 4.5 on its wall line, the back's at 5.5. By hand,
/// heights above ground:
///
/// - Inside the walls: south `z = 4.5 + y`, west `4.5 + x`, east
///   `12.5 - x`, north `10.5 - y`, the notch's west side `6.5 - x`, its
///   east side `x + 0.5`, the back `4 + y`. Ridges west/west side `x = 1`
///   (0.5 long), east/east side `x = 6` (0.5), back/north `y = 3.25` from
///   `x = 2.75` to `5.25` (2.5): 3.5 in all. Hips 17·√3 (west/south 1.5,
///   south/west side 1.5, west/back 1.75, north/west 3.25, back/east 0.75,
///   east/north 3.25, south/east side 2.5, east/south 2.5, as plan
///   diagonals of 45-degree planes).
/// - In the notch: the back's plane rises from its eave `y = -1` (3) and
///   comes into the line `y = -0.5` of the south eaves at 3.5, at the
///   height of both sides' eaves on `x = 3`. Each side's plane meets the
///   back's in a valley from `(3, -0.5, 3.5)` to the side's wall line at
///   4.5: to `(2, 0.5)` and `(4, 0.5)`, and goes on inside the walls (the
///   valleys west side/back to `(1, 1.5, 5.5)`, east side/back to
///   `(6, 2.5, 6.5)`: valleys 5·√3). Each side's overhang meets the south
///   plane round the outside corner in a hip from the south eave line,
///   `x + y = 2` from `(2.5, -0.5, 4)` and `x - y = 4` from `(3.5, -0.5,
///   4)`, and ends on the south eave line beside the corner in a verge,
///   from `(3, -0.5, 3.5)` to `(2.5, -0.5, 4)` and to `(3.5, -0.5, 4)`. The
///   back's overhang past the south eave line ends in verges on `x = 2`
///   and `x = 4` from `y = -1` to `y = -0.5`. Verges `4·√0.5`.
/// - Eaves: south `-0.5..2.5` and `3.5..8.5` (8), back `2..4` (2), west,
///   north and east 7, 9, 7: 33. The back's plane runs under no overhang
///   along a stretch of a side's eave line (it is above both from `y =
///   -0.5` on), so nothing is roofed twice: plan 9·7 + 2·0.5 = 64, area
///   `64·√2`.
#[test]
fn notch_sides_that_come_in_with_the_back_at_one_point_keep_their_overhangs_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (2.0, 0.0),
        (2.0, 1.5),
        (4.0, 1.5),
        (4.0, 0.0),
        (8.0, 0.0),
        (8.0, 6.0),
        (0.0, 6.0),
    ];
    let house = (eave(45.0, 4.0), 0.5);
    let side = (eave(45.0, 3.5), 1.0);
    let defs = [
        house.clone(),
        side.clone(),
        (eave(45.0, 3.0), 2.5),
        side,
        house.clone(),
        house.clone(),
        house.clone(),
        house,
    ];
    let r3 = 3f64.sqrt();
    let h = 0.5f64.sqrt();
    let lines = [
        (Valley, [3.0, -0.5, 3.5], [1.0, 1.5, 5.5]),
        (Valley, [3.0, -0.5, 3.5], [6.0, 2.5, 6.5]),
        (Hip, [2.5, -0.5, 4.0], [1.0, 1.0, 5.5]),
        (Hip, [3.5, -0.5, 4.0], [6.0, 2.0, 6.5]),
        (VergeLeft, [3.0, -0.5, 3.5], [2.5, -0.5, 4.0]),
        (VergeRight, [3.0, -0.5, 3.5], [3.5, -0.5, 4.0]),
        (VergeLeft, [2.0, -1.0, 3.0], [2.0, -0.5, 3.5]),
        (VergeRight, [4.0, -1.0, 3.0], [4.0, -0.5, 3.5]),
        (Eave, [2.0, -1.0, 3.0], [4.0, -1.0, 3.0]),
        (Eave, [-0.5, -0.5, 4.0], [2.5, -0.5, 4.0]),
        (Eave, [3.5, -0.5, 4.0], [8.5, -0.5, 4.0]),
        (Ridge, [2.75, 3.25, 7.25], [5.25, 3.25, 7.25]),
    ];
    let totals = [
        (Eave, 33.0),
        (Hip, 17.0 * r3),
        (Ridge, 3.5),
        (Valley, 5.0 * r3),
    ];
    for (pose, r, f, mirrored) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let area = 64.0 * 2f64.sqrt();
        assert!(
            (r.area() - area).abs() <= 1e-9,
            "{pose}: area {} for {area}",
            r.area()
        );
        assert!(r.under_overhangs.abs() <= 1e-9, "{pose}: roofed twice");
        for (kind, want) in totals {
            let got = r.length(kind);
            assert!(
                (got - want).abs() <= 1e-9,
                "{pose}: {kind:?} {got} for {want}"
            );
        }
        let verges = r.length(VergeLeft) + r.length(VergeRight);
        assert!((verges - 4.0 * h).abs() <= 1e-9, "{pose}: verges {verges}");
        for &(kind, a, b) in &lines {
            let kind = match (kind, mirrored) {
                (VergeLeft, true) => VergeRight,
                (VergeRight, true) => VergeLeft,
                (k, _) => k,
            };
            let (pa, pb) = (f(a[0], a[1]), f(b[0], b[1]));
            assert!(
                covered(&r, kind, [pa.0, pa.1, a[2]], [pb.0, pb.1, b[2]]),
                "{pose}: no {kind:?} {a:?}-{b:?}"
            );
        }
    }
}

/// MODEL-012: the notch above with sides of two pitches (60 and 30
/// degrees): the two still come in at one point and one height with the
/// back's piece between them, and the roof is one roof in every pose. On
/// the sides' line `x = 3` the back's plane is at 3.5 where it comes into
/// the line of the south eaves, so its valleys with the sides still start
/// at `(3, -0.5, 3.5)`, and they reach the sides' wall lines where each
/// side's plane is over its wall: the west side's at `3.5 + tan 60` on
/// `x = 2`, `y = tan 60 - 0.5`; the east side's at `3.5 + tan 30` on
/// `x = 4`, `y = tan 30 - 0.5`.
#[test]
fn notch_sides_of_two_pitches_that_come_in_at_one_point_give_one_roof_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (2.0, 0.0),
        (2.0, 1.5),
        (4.0, 1.5),
        (4.0, 0.0),
        (8.0, 0.0),
        (8.0, 6.0),
        (0.0, 6.0),
    ];
    let house = (eave(45.0, 4.0), 0.5);
    let defs = [
        house.clone(),
        (eave(60.0, 3.5), 1.0),
        (eave(45.0, 3.0), 2.5),
        (eave(30.0, 3.5), 1.0),
        house.clone(),
        house.clone(),
        house.clone(),
        house,
    ];
    let (t60, t30) = (tan(60.0), tan(30.0));
    let lines = [
        (Valley, [3.0, -0.5, 3.5], [2.0, t60 - 0.5, 3.5 + t60]),
        (Valley, [3.0, -0.5, 3.5], [4.0, t30 - 0.5, 3.5 + t30]),
    ];
    let mut first: Option<(f64, f64)> = None;
    for (pose, r, f, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let (a, u) = *first.get_or_insert((r.area(), r.under_overhangs));
        // The plan is that of the notch at 45 degrees, 64, nothing twice;
        // the area of the faces by their pitches is 90.458830 by the hand
        // reading (T2), not re-derived here.
        assert!((a - 90.458830).abs() <= 1e-6, "{pose}: area {a}");
        assert!(u.abs() <= 1e-9, "{pose}: roofed twice {u}");
        assert!(
            (r.area() - a).abs() <= 1e-9,
            "{pose}: area {} for {a}",
            r.area()
        );
        assert!(
            (r.under_overhangs - u).abs() <= 1e-9,
            "{pose}: roofed twice {} for {u}",
            r.under_overhangs
        );
        for &(kind, a, b) in &lines {
            let (pa, pb) = (f(a[0], a[1]), f(b[0], b[1]));
            assert!(
                covered(&r, kind, [pa.0, pa.1, a[2]], [pb.0, pb.1, b[2]]),
                "{pose}: no {kind:?} {a:?}-{b:?}"
            );
        }
    }
}

/// A notch `[0.5, 3.5] x [0, 1.5]` whose sides' eave lines lie on each
/// other (`x = 2`, overhangs 1.5, eave 3.5) and come in at one point,
/// `(2, -0.5)`, at 3.5, where the back's plane (45 degrees, eave 3 on
/// `y = -1`, `4 + y`) reaches the line of the eaves beside the notch. The
/// west side (60 degrees) would be over its wall line `x = 0.5` at
/// `3.5 + 1.5·tan 60 = 6.098`, but the roof along that line closes far
/// below it: the house's west plane (eave 3.5 on `x = -0.3`, `3.8 + x`) is
/// at 4.3 there and the back's plane at `4 + y`, 4 to 5.5. So it carries
/// no plane and is taken without its overhang (MODEL-017), whichever of
/// the two sides came in first (MODEL-012). The east side (30 degrees) is
/// over its wall line `x = 3.5` at `3.5 + 1.5·tan 30 = 4.366`, below the
/// back's plane for `y > 0.366`: it keeps its overhang, which meets the
/// back's plane in a valley from `(2, -0.5, 3.5)` to
/// `(3.5, 1.5·tan 30 - 0.5, 4.366)`. By hand round the west side: the
/// west plane ends on `x = 0.5` in a shed top at 4.3, from where the
/// south wall's plane (60 degrees, eave 4 on `y = -0.5`) is as high,
/// `y = 0.3/tan 60 - 0.5`, to where the back's is, `y = 0.3`; the back's
/// plane runs along the wall below it in a wall valley from
/// `(0.5, -0.5, 3.5)`; the west plane meets the south wall's in a hip from
/// `(0.2, -0.5, 4)` (its eave 0.3 long) and the back's in a hip on
/// `y = x - 0.2` from `(0.5, 0.3, 4.3)` to where the east house plane
/// (30 degrees, eave 3 on `x = 6.8`) is as high, `x + 0.8 = (6.8 - x)·tan 30`.
/// The back's eave is `(0.5, -1)-(3.5, -1)` at 3. Mixed roof 2/21/3133.
#[test]
fn the_notch_side_its_roof_closes_below_has_no_overhang_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (0.5, 0.0),
        (0.5, 1.5),
        (3.5, 1.5),
        (3.5, 0.0),
        (6.0, 0.0),
        (6.0, 2.0),
        (6.0, 6.0),
        (5.0, 6.0),
        (4.0, 6.0),
        (4.0, 5.75),
        (3.0, 5.75),
        (3.0, 6.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(60.0, 4.0), 0.5),
        (eave(60.0, 3.5), 1.5),
        (eave(45.0, 3.0), 2.5),
        (eave(30.0, 3.5), 1.5),
        (gable(), 0.5),
        (eave(30.0, 3.0), 0.8),
        (eave(45.0, 4.0), 0.01),
        (eave(30.0, 3.5), 1.5),
        (eave(30.0, 3.0), 0.5),
        (eave(45.0, 3.5), 0.01),
        (eave(30.0, 3.5), 1.5),
        (eave(45.0, 3.0), 0.0),
        (eave(30.0, 4.0), 0.5),
        (eave(45.0, 3.5), 0.3),
    ];
    let n = pts.len();
    let (t60, t30) = (tan(60.0), tan(30.0));
    let shed = 0.3 / t60 - 0.5;
    let hx = (6.8 * t30 - 0.8) / (1.0 + t30);
    let lines = [
        (
            Valley,
            [2.0, -0.5, 3.5],
            [3.5, 1.5 * t30 - 0.5, 3.5 + 1.5 * t30],
        ),
        (ShedTop, [0.5, shed, 4.3], [0.5, 0.3, 4.3]),
        (WallValley, [0.5, -0.5, 3.5], [0.5, 0.3, 4.3]),
        (Hip, [0.2, -0.5, 4.0], [0.5, shed, 4.3]),
        (Hip, [0.5, 0.3, 4.3], [hx, hx - 0.2, hx + 3.8]),
        (Eave, [0.2, -0.5, 4.0], [0.5, -0.5, 4.0]),
        (Eave, [0.5, -1.0, 3.0], [3.5, -1.0, 3.0]),
    ];
    let mut first: Option<(f64, f64)> = None;
    for (i, (pose, r, f, mirrored)) in every_pose_of(&pts, &defs).into_iter().enumerate() {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let start = i % n;
        let west = if mirrored { n - 3 } else { 1 };
        assert_eq!(
            r.without_overhang,
            vec![(west + n - start) % n],
            "{pose}: taken without overhang"
        );
        let (a, u) = *first.get_or_insert((r.area(), r.under_overhangs));
        assert!(
            (r.area() - a).abs() <= 1e-9,
            "{pose}: area {} for {a}",
            r.area()
        );
        assert!(
            (r.under_overhangs - u).abs() <= 1e-9,
            "{pose}: roofed twice {} for {u}",
            r.under_overhangs
        );
        for &(kind, a, b) in &lines {
            let (pa, pb) = (f(a[0], a[1]), f(b[0], b[1]));
            assert!(
                covered(&r, kind, [pa.0, pa.1, a[2]], [pb.0, pb.1, b[2]]),
                "{pose}: no {kind:?} {a:?}-{b:?}"
            );
        }
    }
}

/// A plate (45 degrees, every eave at `6 - overhang`, so every plane at 6
/// on its wall line): a bay `[10, 11] x [0.5, 1.5]` east of a house
/// `[0, 10] x [0, 6]`, with the house's east wall in two pieces,
/// `(10, 0)-(10, 0.25)` (overhang 1.5) and `(10, 0.25)-(10, 0.5)` (0.5),
/// mode 1, seed 3, case 5799. Outside the walls (`MODEL-017`; Fable decision 2026-12-22, OPEN-008) each
/// strip is as long as its wall: the long overhang `[10, 11.5] x [-0.5,
/// 0.25]` and the bay's south one `[10, 11.3] x [0, 0.5]` lie over each
/// other on `[10, 11.3] x [0, 0.25]`. The bay's plane `5.5 + y` (eave 5.5)
/// is above the east plane `16 - x` (eave 4.5) where `x > 10.5 - y`, and the
/// east plane goes on under it: twice `∫ (0.8 + y) dy` over 0.25, 0.23125;
/// west of that line the bay's plane is the lower one, its eave the higher,
/// and is no roof. Plan once `10.01·6.5` (house with its south and west
/// overhangs) `+ 1.5·0.75 + 1.3·0.25 + 1 + 0.3 + 0.5·4.5 = 70.065`: area
/// `70.29625·√2 = 99.413910`. (The sweep put the step at `y = 1/12`, a wall
/// passed by its own neighbours: 99.039733, nothing twice.) Ridges: the
/// house's `(3, 3)-(7, 3)` at 9 and the bay's `y = 1` from the front's hips
/// (`x = 10.5`) to its valley with the house's east plane (`x = 9.5`), 5 in
/// all. Valleys: the bay's south plane with the east plane, `y = 10.5 - x`
/// from its eave line `(10.5, 0)` to `(9.5, 1)`, and its north plane `7.5 -
/// y` with the house's east plane from `(10, 1.5)` to `(9.5, 1)`: `1.5·√3`.
/// Wall valleys: the east plane's end `y = 0.25` under the bay's strip, from
/// the valley (`x = 10.25`) to that strip's end `x = 11.3`, and the house's
/// east plane along the bay's north wall without overhang from `(10.5, 1.5,
/// 5.5)` to `(10, 1.5, 6)`: `(1.05 + 0.5)·√2`. The bay's own eave is on `y
/// = 0` from `x = 10.5` to 11.3 at 5.5.
#[test]
fn the_plane_beside_a_step_lies_over_the_long_overhang_from_its_own_eave() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 0.25),
        (10.0, 0.5),
        (11.0, 0.5),
        (11.0, 1.5),
        (10.0, 1.5),
        (10.0, 6.0),
        (0.0, 6.0),
    ];
    let over = [0.5, 1.5, 0.5, 0.5, 0.3, 0.0, 0.5, 0.0, 0.01];
    let defs: Vec<_> = over.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect();
    let r = build(&pts, &defs).unwrap();
    let (s2, s3) = (2f64.sqrt(), 3f64.sqrt());
    let mut c = Case::new("1/3/5799".into());
    c.eq("area", r.area(), (70.065 + 0.23125) * s2);
    c.eq("twice", r.under_overhangs, 0.23125);
    c.len(&r, Ridge, 5.0);
    c.len(&r, Valley, 1.5 * s3);
    c.len(&r, WallValley, 1.55 * s2);
    let mut rep = Report::default();
    rep.add(c);
    rep.finish("1/3/5799");
    // The same in every pose.
    let area = (70.065 + 0.23125) * s2;
    for (pose, r, f, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        assert!((r.area() - area).abs() <= 1e-6, "{pose}: area {}", r.area());
        assert!(
            (r.under_overhangs - 0.23125).abs() <= 1e-9,
            "{pose}: roofed twice {}",
            r.under_overhangs
        );
        for (kind, a, b) in [
            (Eave, [10.5, 0.0, 5.5], [11.3, 0.0, 5.5]),
            (WallValley, [11.3, 0.25, 4.7], [10.25, 0.25, 5.75]),
        ] {
            let (pa, pb) = (f(a[0], a[1]), f(b[0], b[1]));
            assert!(
                covered(&r, kind, [pa.0, pa.1, a[2]], [pb.0, pb.1, b[2]]),
                "{pose}: no {kind:?} {a:?}-{b:?}"
            );
        }
    }
}

/// The east side of 1/3/5799 above (the strip of `(10, 0)-(10, 0.25)` ends
/// on `y = 0.25` under the bay's south strip, a wall valley from `x = 10.25`
/// to 11.3, `1.05·√2`), on a house with a gabled wing `[1, 4]` at the south,
/// six metres to the west, whose front wall or whose eave line (overhang
/// 0.3, front on `y = 0.55`) is on that line prolonged. A gable ends its own
/// roof, not that of a strip elsewhere (`MODEL-017`; math review
/// own-core-71, MATH-003): the side stays a wall valley. The house's west
/// wing and the wall at `y = 2` change nothing east of `x = 10`: there the
/// planes are 1/3/5799's.
#[test]
fn a_gable_in_line_with_a_strips_end_elsewhere_does_not_make_it_a_verge() {
    for (what, y) in [("its front", 0.25), ("its eave line", 0.55)] {
        let pts = [
            (0.0, 2.0),
            (1.0, 2.0),
            (1.0, y),
            (4.0, y),
            (4.0, 2.0),
            (6.0, 2.0),
            (6.0, 0.0),
            (10.0, 0.0),
            (10.0, 0.25),
            (10.0, 0.5),
            (11.0, 0.5),
            (11.0, 1.5),
            (10.0, 1.5),
            (10.0, 6.0),
            (0.0, 6.0),
        ];
        let over = [
            0.2, 0.2, 0.3, 0.2, 0.2, 0.2, 0.5, 1.5, 0.5, 0.5, 0.3, 0.0, 0.5, 0.0, 0.01,
        ];
        let mut defs: Vec<_> = over.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect();
        defs[2].0 = gable();
        for (pose, r, f, _) in every_pose_of(&pts, &defs) {
            let r = r.unwrap_or_else(|e| panic!("{what}, {pose}: {e:?}"));
            let (pa, pb) = (f(11.3, 0.25), f(10.25, 0.25));
            let (a, b) = ([pa.0, pa.1, 4.7], [pb.0, pb.1, 5.75]);
            assert!(
                covered(&r, WallValley, a, b),
                "{what}, {pose}: no wall valley"
            );
            for verge in [VergeLeft, VergeRight, VergeOblique] {
                assert!(!covered(&r, verge, a, b), "{what}, {pose}: {verge:?}");
            }
        }
    }
}

/// Plate 1/1/2970: a bay `[6, 7] x [0.5, 1]` east of a house `[0, 6] x
/// [0, 8]` whose east wall is in pieces, the first `(6, 0)-(6, 0.25)` with
/// an overhang of 1.5 (eave 4.5), the next `(6, 0.25)-(6, 0.5)` with 0.5
/// (eave 5.5), the bay's south wall 0.3 (eave 5.7). The eave outline's plan
/// `7.8·10.3 + 1.2·1.05 + 0.7·0.75 + 0.2·1 = 82.325`. The bay's south plane
/// `5.5 + y` lies over its strip `[6, 7] x [0.2, 0.5]` where it is above the
/// east plane `12 - x`, east of the valley `x = 6.5 - y`: its eave is on `y =
/// 0.2` from `x = 6.3` to 7 at 5.7 (`MODEL-017`; Fable decision 2026-12-22, OPEN-008).
///
/// Roofed twice: under it the strips of both pieces of the east wall go on,
/// their eaves being lower: the second's to `x = 6.5`, `∫ y dy` over
/// `[0.25, 0.5]` = 0.09375, the first's to the bay's end `x = 7`, `∫ (0.5 +
/// y) dy` over `[0.2, 0.25]` = 0.03625. In all 0.13: area `(82.325 +
/// 0.13)·√2 = 116.608979`. (The sweep ended the bay's plane on the step `y =
/// 0.25`: 116.557714, 0.09375.) The first strip ends on `y = 0.25` under the
/// bay's plane, beyond the second's eave line, in a wall valley from `x =
/// 6.5` to 7.
#[test]
fn the_plane_of_a_narrow_bay_lies_over_both_strips_beside_it_from_its_own_eave() {
    let pts = [
        (0.0, 0.0),
        (6.0, 0.0),
        (6.0, 0.25),
        (6.0, 0.5),
        (7.0, 0.5),
        (7.0, 1.0),
        (6.0, 1.0),
        (6.0, 2.0),
        (6.0, 8.0),
        (0.0, 8.0),
    ];
    let over = [0.8, 1.5, 0.5, 0.3, 0.0, 0.0, 0.5, 0.3, 1.5, 1.5];
    let defs: Vec<_> = over.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect();
    let r = build(&pts, &defs).unwrap();
    let mut c = Case::new("1/1/2970".into());
    c.eq("area", r.area(), (82.325 + 0.13) * 2f64.sqrt());
    c.eq("twice", r.under_overhangs, 0.13);
    let mut rep = Report::default();
    rep.add(c);
    rep.finish("1/1/2970");
    assert!(
        covered(&r, Eave, [6.3, 0.2, 5.7], [7.0, 0.2, 5.7]),
        "no eave on the bay's own eave line"
    );
    // The same in every pose.
    for (pose, r, f, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let area = (82.325 + 0.13) * 2f64.sqrt();
        assert!((r.area() - area).abs() <= 1e-6, "{pose}: area {}", r.area());
        assert!(
            (r.under_overhangs - 0.13).abs() <= 1e-9,
            "{pose}: roofed twice {}",
            r.under_overhangs
        );
        let (pa, pb) = (f(6.3, 0.2), f(7.0, 0.2));
        let (wa, wb) = (f(6.5, 0.25), f(7.0, 0.25));
        assert!(
            covered(&r, Eave, [pa.0, pa.1, 5.7], [pb.0, pb.1, 5.7])
                && covered(&r, WallValley, [wa.0, wa.1, 5.5], [wb.0, wb.1, 5.0]),
            "{pose}: no eave on the bay's own eave line"
        );
    }
}

/// A notch `[9.6, 10] x [1, 3]` in the east side whose sides' eave lines
/// lie on each other (`y = 1.5`: the south side `(10, 1)-(9.6, 1)` at 60
/// degrees with an overhang of 0.5, the north side `(9.6, 3)-(10, 3)` at
/// 45 with 1.5, both eaves at 3.5) and whose back is a gable with an
/// overhang of 0.8, longer than the sides: they come in at one point, and
/// neither has a face in the roof below the overhangs. Just inside the
/// south side the roof closes below the start of its plane over its wall
/// line, `3.5 + 0.5·tan 60 = 4.366`: the east wall's plane (60 degrees,
/// eave 3.5 on `x = 10.3`) is at 4.02 to 4.71 there and the south wall's
/// (30 degrees, eave 3.5 on `y = -0.01`) at `3.5 + 1.01·tan 30 = 4.083`, so
/// below 4.366 all along: it is taken without its overhang (MODEL-017). Just
/// inside the north side the roof is not below the start of its plane,
/// `3.5 + 1.5 = 5`, all along (the plane of `(10, 3)-(10, 4)`, 60 degrees,
/// eave 4 on `x = 10.5`, is at 4.87 to 5.56): it keeps its overhang. One
/// roof in every pose. Mixed roof 2/1/2345.
#[test]
fn of_two_notch_sides_only_the_one_its_roof_closes_below_loses_its_overhang_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 1.0),
        (9.6, 1.0),
        (9.6, 3.0),
        (10.0, 3.0),
        (10.0, 4.0),
        (10.0, 6.0),
        (0.0, 6.0),
        (0.0, 5.5),
        (-1.0, 5.5),
        (-1.0, 5.0),
        (0.0, 5.0),
        (0.0, 4.0),
    ];
    let defs = [
        (eave(30.0, 3.5), 0.01),
        (eave(60.0, 3.5), 0.3),
        (eave(60.0, 3.5), 0.5),
        (gable(), 0.8),
        (eave(45.0, 3.5), 1.5),
        (eave(60.0, 4.0), 0.5),
        (eave(60.0, 3.0), 2.5),
        (gable(), 0.3),
        (eave(30.0, 4.0), 0.0),
        (eave(45.0, 3.0), 0.01),
        (eave(60.0, 3.5), 0.8),
        (eave(45.0, 3.5), 0.01),
        (eave(45.0, 3.5), 0.3),
        (eave(30.0, 3.0), 0.3),
    ];
    let n = pts.len();
    let mut first: Option<(f64, f64)> = None;
    for (i, (pose, r, _, mirrored)) in every_pose_of(&pts, &defs).into_iter().enumerate() {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let south = if mirrored { n - 4 } else { 2 };
        assert_eq!(
            r.without_overhang,
            vec![(south + n - i % n) % n],
            "{pose}: taken without overhang"
        );
        let (a, u) = *first.get_or_insert((r.area(), r.under_overhangs));
        assert!(
            (r.area() - a).abs() <= 1e-9,
            "{pose}: area {} for {a}",
            r.area()
        );
        assert!(
            (r.under_overhangs - u).abs() <= 1e-9,
            "{pose}: roofed twice {} for {u}",
            r.under_overhangs
        );
    }
}

/// Plate 1/1/5494 (45 degrees, every eave at `6 - overhang`) with the bay
/// front's overhang 0.001 and 0: the bay `[0.5, 1] x [-0.25, 0]` west of
/// which the house wall `(0.25, 0)-(0.5, 0)` has no overhang and `(0, 0)-
/// (0.25, 0)` one of 2.5. The bay's west plane `5.5 + x` (overhang 1.5)
/// reaches the step `x = 0.25` at 5.75, where the main plane `6 + y` is at
/// `y = -0.25`, the line of the front. With an overhang of 0.001 the
/// front's eave line `y = -0.251` leaves the step a millimetre of length
/// there and the west wall comes in on it: above the walls the bay has its
/// ridge `(0.75, 0)-(0.75, 0.25)` at 6.25 (the front's hips meet 0.25
/// inside it; the main plane is at 6.25 at `y = 0.25`) and the valley
/// `(0.5, 0, 6)-(0.75, 0.25, 6.25)`. With an overhang of 0 the step has
/// just lost its length at that height: a step of no length is the corner
/// itself, and the wall comes in at that corner, `(0.25, -0.25)` at 5.75,
/// where the line of the front and that of the main plane meet on its
/// line, with the same roof above the walls; before, the roof was built
/// without the bay's west plane.
#[test]
fn a_passed_wall_whose_step_has_no_length_where_its_line_reaches_it_comes_in_at_the_corner() {
    let pts = [
        (0.0, 0.0),
        (0.25, 0.0),
        (0.5, 0.0),
        (0.5, -0.25),
        (1.0, -0.25),
        (1.0, 0.0),
        (6.0, 0.0),
        (6.0, 8.0),
        (0.0, 8.0),
    ];
    for front in [0.001, 0.0] {
        let over = [2.5, 0.0, 1.5, front, 1.5, 0.01, 0.5, 1.5, 1.5];
        let defs: Vec<_> = over.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect();
        for (pose, r, f, _) in every_pose_of(&pts, &defs) {
            let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
            for (kind, a, b) in [
                (Ridge, [0.75, 0.0, 6.25], [0.75, 0.25, 6.25]),
                (Valley, [0.5, 0.0, 6.0], [0.75, 0.25, 6.25]),
            ] {
                let (pa, pb) = (f(a[0], a[1]), f(b[0], b[1]));
                assert!(
                    covered(&r, kind, [pa.0, pa.1, a[2]], [pb.0, pb.1, b[2]]),
                    "{pose}: front {front}: no {kind:?} {a:?}-{b:?}"
                );
            }
        }
    }
}

/// MODEL-017: a passed wall that waits to come in with an edge in line does
/// not come in at a corner where the edges it waits between meet in line
/// while its own plane is still upright there: it waits for the step (plate
/// 4/1/4406 of the plate probe, refused by an attempt at that let it come in
/// there). The house `[0, 10] x [0, 6]` with a bay `[6, 8] x [6, 6.25]`
/// north; the bay's west wall (overhang 1, eave 5) waits beside `(6, 6)-(5,
/// 6)` (overhang 0.25), which is one plane with `(5, 6)-(0, 6)` (overhang
/// 1.5); at 4.75 the line of `(5, 6)-(0, 6)` meets the bay's north eave line
/// `y = 7.25`, where the west wall is still upright below its eave. 45
/// degrees, eaves at `6 - overhang`: every plane is at 6 on its wall line.
/// Above the walls the roof without overhangs: the house's ridge `(3, 3)-(7,
/// 3)` at 9 and the hips from its corners; the bay's fronts close at offset
/// 1, where its west and east sides (0.25 long, `z = x` and `z = 14 - x`)
/// meet on `x = 7`: the ridge `(7, 5)-(7, 5.25)` at 7, the hips from `(6,
/// 6.25)` and `(8, 6.25)` and the valleys from `(6, 6)` and `(8, 6)` to its
/// ends.
#[test]
fn a_passed_wall_still_upright_where_the_edges_beside_it_meet_in_line_waits_for_the_step() {
    let pts = [
        (0.0, 0.0),
        (1.0, 0.0),
        (10.0, 0.0),
        (10.0, 3.0),
        (10.0, 6.0),
        (8.0, 6.0),
        (8.0, 6.25),
        (6.0, 6.25),
        (6.0, 6.0),
        (5.0, 6.0),
        (0.0, 6.0),
        (0.0, 3.0),
    ];
    let over = [3.0, 0.25, 0.5, 1.5, 1.0, 0.5, 1.0, 1.0, 0.25, 1.5, 0.5, 0.0];
    walls_lines_in_every_pose(
        &pts,
        &over,
        &[
            (Ridge, [3.0, 3.0, 9.0], [7.0, 3.0, 9.0]),
            (Hip, [0.0, 0.0, 6.0], [3.0, 3.0, 9.0]),
            (Hip, [10.0, 0.0, 6.0], [7.0, 3.0, 9.0]),
            (Hip, [10.0, 6.0, 6.0], [7.0, 3.0, 9.0]),
            (Hip, [0.0, 6.0, 6.0], [3.0, 3.0, 9.0]),
            (Ridge, [7.0, 5.0, 7.0], [7.0, 5.25, 7.0]),
            (Hip, [6.0, 6.25, 6.0], [7.0, 5.25, 7.0]),
            (Hip, [8.0, 6.25, 6.0], [7.0, 5.25, 7.0]),
            (Valley, [6.0, 6.0, 6.0], [7.0, 5.0, 7.0]),
            (Valley, [8.0, 6.0, 6.0], [7.0, 5.0, 7.0]),
        ],
    );
}

/// MODEL-010, MODEL-017: one edge is one line. The house `[0, 8] x [0, 6]`
/// with a notch `[0.5, 2.5] x [0, 0.5]` in its south wall; 45 degrees, the
/// house's eaves at 4 with overhangs of 0.5, the notch's west side at 3.5
/// with 1.5, its east side at 3.5 with 0.5, its back at 3 with 1.5. The
/// west side's plane is at 5 on its wall line `x = 0.5` and rises west,
/// `5.5 - x`; the house's west plane is `4.5 + x`: the two are at one
/// height, 5, all along `x = 0.5`, and meet there in a level line from the
/// back's wall line `y = 0.5` to where the back's plane `4 + y` reaches 5,
/// `y = 1`. That is a ridge between two planes, and the wall that stands
/// back below it gives no shed top there as well (before, the same 0.5 m
/// was booked as both).
#[test]
fn a_ridge_on_the_line_of_a_wall_that_stands_back_is_booked_once_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (0.5, 0.0),
        (0.5, 0.5),
        (2.5, 0.5),
        (2.5, 0.0),
        (8.0, 0.0),
        (8.0, 6.0),
        (0.0, 6.0),
    ];
    let h = (eave(45.0, 4.0), 0.5);
    let defs = [
        h.clone(),
        (eave(45.0, 3.5), 1.5),
        (eave(45.0, 3.0), 1.5),
        (eave(45.0, 3.5), 0.5),
        h.clone(),
        h.clone(),
        h.clone(),
        h,
    ];
    for (pose, r, f, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let (pa, pb) = (f(0.5, 0.5), f(0.5, 1.0));
        let (a, b) = ([pa.0, pa.1, 5.0], [pb.0, pb.1, 5.0]);
        assert!(covered(&r, Ridge, a, b), "{pose}: no ridge on x = 0.5");
        assert!(
            !covered(&r, ShedTop, a, b),
            "{pose}: a shed top on the ridge"
        );
    }
}

/// Both sides of a notch come in on their own line at one point and one
/// height, and which of them the sweep meets first must not decide the roof
/// (`MODEL-009`, `MODEL-012`; the east notch of mixed roof 3/21/2135 on its
/// own). House `[0, 8] x [0, 8]`, notch `[7.5, 8] x [2, 2.5]` in the east
/// wall; the east walls have no overhang and their eaves at 3.5. The
/// notch's south side (60 degrees, eave 3.5) has an overhang of 0.5, so its
/// eave line is `y = 2.5`, the line of the north side (30 degrees, eave
/// 3.501, no overhang): the two eave lines lie on each other. The back (45
/// degrees, eave 2.997) has an overhang of 0.8, its eave line `x = 8.3`. At
/// 2.997 + 0.3 = 3.297 the back's line reaches `x = 8`, the line of the
/// east walls, which stand upright to 3.5: the steps between them and the
/// back lose their length, and both sides come in on their own line at `(8,
/// 2.5)` in one event. The back between them grows from there as they part
/// (it is lower than both), so it stays. From there the roof is refused by
/// name, as the same notch with all pitches 45 is in every pose. Before,
/// the side met first came in alone and cleared the back, and the roof was
/// built in some poses (6 drawn and 2 mirrored of 16) and refused in the
/// others.
#[test]
fn both_sides_of_a_notch_that_come_in_at_one_point_are_one_event_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (8.0, 0.0),
        (8.0, 2.0),
        (7.5, 2.0),
        (7.5, 2.5),
        (8.0, 2.5),
        (8.0, 8.0),
        (0.0, 8.0),
    ];
    let defs = [
        (eave(45.0, 3.5), 0.0),
        (eave(45.0, 3.5), 0.0),
        (eave(60.0, 3.5), 0.5),
        (eave(45.0, 2.997), 0.8),
        (eave(30.0, 3.501), 0.0),
        (eave(30.0, 3.5), 0.0),
        (eave(45.0, 3.5), 0.0),
        (eave(45.0, 3.5), 0.0),
    ];
    let name = "the overhang of a higher eave has no plane";
    for (pose, r, _, _) in every_pose_of(&pts, &defs) {
        match r {
            Err(tectora_roof::RoofError::NotCovered(s)) if s.text() == name => {}
            other => panic!("{pose}: {:?}", other.map(|r| r.area())),
        }
    }
}

/// Plate 4/3/5000 (45 degrees, every plane at 6 on its wall line): a
/// house `[0, 8] x [0, 6]` with a bay `[2, 4] x [-0.5, 0]` in the south,
/// a notch `[7.5, 8] x [2, 2.5]` in the east, a recess `[3, 6] x [5.75,
/// 6]` in the north and a bay `[-1, 0] x [2.5, 5.5]` in the west, twenty
/// one walls with overhangs from 0 to 2.25. Mirrored it was refused (the
/// overhang of a higher eave has no plane) where it is built as drawn:
/// the east notch's sides come in at one point in one event, and which
/// of them the sweep met first decided the roof. It is now one roof in
/// every pose: built from every start, as drawn, mirrored and turned,
/// with the same area, the same area roofed twice and the same lengths
/// of every kind of line (left and right verges trading places in the
/// mirror).
#[test]
fn a_plate_with_a_notch_whose_sides_come_in_at_one_point_is_one_roof_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (1.0, 0.0),
        (2.0, 0.0),
        (2.0, -0.5),
        (4.0, -0.5),
        (4.0, 0.0),
        (8.0, 0.0),
        (8.0, 2.0),
        (7.5, 2.0),
        (7.5, 2.5),
        (8.0, 2.5),
        (8.0, 6.0),
        (6.0, 6.0),
        (6.0, 5.75),
        (3.0, 5.75),
        (3.0, 6.0),
        (0.0, 6.0),
        (0.0, 5.5),
        (-1.0, 5.5),
        (-1.0, 2.5),
        (0.0, 2.5),
    ];
    let over = [
        0.25, 0.75, 0.5, 0.25, 0.4, 1.5, 0.0, 0.0, 0.75, 0.5, 0.0, 0.0, 2.0, 1.0, 0.5, 0.0, 0.0,
        0.75, 2.25, 1.0, 0.0,
    ];
    let kinds = [Eave, Ridge, Hip, Valley, WallValley, VergeOblique, Break];
    let figures = |r: &Roof, mirrored: bool| {
        let (faces, outline) = plan(r);
        let (left, right) = (r.length(VergeLeft), r.length(VergeRight));
        let mut v = vec![r.area(), faces - outline];
        v.extend(kinds.iter().map(|&k| r.length(k)));
        v.extend(if mirrored {
            [right, left]
        } else {
            [left, right]
        });
        v
    };
    let mut first: Option<(String, Vec<f64>)> = None;
    for (pose, r, _, mirrored) in every_pose(&pts, &over) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let got = figures(&r, mirrored);
        match &first {
            None => first = Some((pose, got)),
            Some((p0, want)) => {
                for (g, w) in got.iter().zip(want) {
                    assert!((g - w).abs() <= 1e-6, "{pose}: {got:?}, {p0}: {want:?}");
                }
            }
        }
    }
}

/// Plate 4/3/1625 (45 degrees, every plane at 6 on its wall line): a
/// house `[0, 6] x [0, 8]` with a bay `[6, 6.5] x [2, 4]` in the east, a
/// bay `[3, 4] x [8, 8.75]` in the north and a notch `[0, 1.5] x [5, 7]`
/// in the west, twenty walls with overhangs from 0 to 3. Which wall is
/// drawn first must not decide the roof (MODEL-017, one result in every
/// pose). Before, it was built (118.4457) from two of the twenty drawn starts
/// and refused from the others, later refused from all; now every pose gives
/// the one roof of the definition.
///
/// Area: the plan of the eave outline, in strips along x: `y` -0.4 to 1: 9.4
/// x 1.4; to 4: 7.9 x 3; to 5: 6.4; to 6: 7.4; to 11: 35 without `[4, 5] x
/// [10.25, 11]` and `[3, 4] x [9.5, 11]`: 83.41. Twice: in the notch the
/// south side over `[0, 0.5] x [5, 6]` (0.5) and it and the back over `x` 0.5
/// to 1.5 up to `y = 5.5 + x` (1.5); at the north bay its west side over the
/// house's north overhang, `x` 2.75 to 3, `y` from `11 - x` to 9.5
/// (0.34375), and its east side, `x` 4 to 5.5, `y` from `4 + x` to 9.5
/// (1.125): 3.46875. All at 45 degrees: `86.87875·√2 = 122.8651`.
///
/// Lines, every plane being 6 at its wall line and rising 1 per metre, the
/// plans of the sloping ones read off where two planes are equal. Eave:
/// south 6.8 (up to `x = 6.4`, where the low overhang of 3 takes over with
/// 1.4), then along the outline 1, 2 (bay east), 0.5, 0.5 and 1 (bay sides
/// and the wall north of it), 4, 2, 1, 0.75 (bay west), 2 (bay north), 3, 1
/// (`x = 0`, `y` 7 to 8), 0.4, 5.8: 33.15. Hip along x: east bay 1 + 1,
/// north-east corner 2, north bay 1.25 + 0.75, north-west 0.5, the notch's
/// north corner 0.5, the south-west corner 2.9 twice, the south eave with the
/// low overhang 1.4, and up to the ridges 1.5 + 1.25 + 1.5 + 0.25 + 0.25:
/// 18.95. Valley along x: east bay 1 + 1, north bay 1.5 + 0.75 and 0.5 over
/// the overhang, notch 1.5 + 3.25: 9.5; and the level one where the notch's
/// south eave at 5 lies on its north side's plane, 0.5. Ridge: bays 0.5 and
/// 0.75, the arm between notch and north eave 1.5, the house `x = 3.75` from
/// 2.75 to 5.75 and `y = 2.5` from 2.5 to 3.5: 6.75.
///
/// Along walls, slopes 1.5 each at the north bay's sides and east at `y =
/// 2`, 2 at the notch's back and 1 at `x = 0`: `7.5·√2`, and level 1.5 at the
/// notch's south wall. Verges (their plan), left: east bay 1, east 1, north
/// overhang 2 and 1.5, notch 1, low south overhang 2.6: 9.1; right: east bay
/// 1, north overhang 0.75 and 3, the short wall beside the bay 0.75, the bay
/// 0.75 and 0.5, notch 0.6, low overhang 1.5: 8.85.
#[test]
fn the_wall_drawn_first_does_not_decide_the_roof() {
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
    let (r2, r3) = (2f64.sqrt(), 3f64.sqrt());
    let close = |what: String, got: f64, want: f64| {
        assert!((got - want).abs() <= 1e-6, "{what}: {got}, not {want}");
    };
    for (pose, r, _, mirrored) in every_pose(&pts, &over) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let (left, right) = if mirrored { (8.85, 9.1) } else { (9.1, 8.85) };
        let want = [
            (Eave, 33.15),
            (Hip, 18.95 * r3),
            (Valley, 9.5 * r3 + 0.5),
            (Ridge, 6.75),
            (WallValley, 7.5 * r2 + 1.5),
            (VergeLeft, left * r2),
            (VergeRight, right * r2),
            (VergeOblique, 0.0),
            (Break, 0.0),
        ];
        close(format!("{pose}: area"), r.area(), 86.87875 * r2);
        close(format!("{pose}: twice"), r.under_overhangs, 3.46875);
        for (kind, len) in want {
            close(format!("{pose}: {kind:?}"), r.length(kind), len);
        }
    }
}

/// The notch of mixed roof 2/21/3133 with its sides' overhangs passing
/// each other: the west side (60 degrees, eave 3.5) on `x = 0.5`, the east
/// side (30 degrees, eave 3.5) on `x = 3.5`, the back's plane (eave 3,
/// overhang 2.5) reaching the line of the south eaves `y = -0.5` at 3.5.
/// With overhangs 1.6 and 1.5 the eave lines are `x = 2.1` and `x = 2`,
/// with 1.5 and 1.6 `x = 2` and `x = 1.9`: both sides come in at 3.5 on
/// their own lines, which pass each other by 0.1, and the back between
/// them would run backwards. Which side the sweep met first decided the
/// roof: built from two drawn starts, refused in the other 26 poses. Now
/// the nearer line comes in first in every pose and the other, whose line
/// lies beyond the back's far end, does not come in there: the roof is
/// refused by name in every pose, as the overhangs' passing is a spec
/// question still open (MODEL-017). With both 1.5 the lines lie on each
/// other and the roof is built in every pose (the test above).
#[test]
fn notch_sides_whose_overhangs_pass_each_other_give_one_result_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (0.5, 0.0),
        (0.5, 1.5),
        (3.5, 1.5),
        (3.5, 0.0),
        (6.0, 0.0),
        (6.0, 2.0),
        (6.0, 6.0),
        (5.0, 6.0),
        (4.0, 6.0),
        (4.0, 5.75),
        (3.0, 5.75),
        (3.0, 6.0),
        (0.0, 6.0),
    ];
    let name = "the overhang of a higher eave has no plane";
    for (west, east) in [(1.6, 1.5), (1.5, 1.6)] {
        let defs = [
            (eave(60.0, 4.0), 0.5),
            (eave(60.0, 3.5), west),
            (eave(45.0, 3.0), 2.5),
            (eave(30.0, 3.5), east),
            (gable(), 0.5),
            (eave(30.0, 3.0), 0.8),
            (eave(45.0, 4.0), 0.01),
            (eave(30.0, 3.5), 1.5),
            (eave(30.0, 3.0), 0.5),
            (eave(45.0, 3.5), 0.01),
            (eave(30.0, 3.5), 1.5),
            (eave(45.0, 3.0), 0.0),
            (eave(30.0, 4.0), 0.5),
            (eave(45.0, 3.5), 0.3),
        ];
        for (pose, r, _, _) in every_pose_of(&pts, &defs) {
            match r {
                Err(tectora_roof::RoofError::NotCovered(s)) if s.text() == name => {}
                other => panic!("{west}/{east} {pose}: {:?}", other.map(|r| r.area())),
            }
        }
    }
}

/// Mixed roof 2/22/2279: an east notch `[7.75, 8] x [2, 4]` whose sides'
/// eave lines lie on each other on `y = 3.5` at 3.5, the south side (45
/// degrees) with an overhang of 1.5, the north side (45 degrees) with 0.5;
/// the back (60 degrees, eave 3, overhang 0.3, eave line `x = 8.05`).
/// Along the south side's wall line the roof is the back's plane at 3.51
/// to 3.76, below where the south side's plane `3.5 + (3.5 - y)` stands on
/// it (5): the south side has no plane its overhang would be the lower end
/// of and is taken without it (MODEL-017). Taken so together with the
/// north side, the north side's plane comes out above its wall line: it
/// keeps its overhang. Its plane `3.5 + (y - 3.5)` meets the back's `3 +
/// (8.05 - x)·tan 60` in a valley from `(8.05 - 0.5/tan 60, 3.5, 3.5)` to
/// `(8.05 - 1/tan 60, 4, 4)`, and its overhang lies over the back's plane
/// from that valley to the east walls' eave line `x = 8.01`: a trapezoid
/// of height 0.5 roofed twice, `0.25·(2·(8.01 - 8.05) + 1.5/tan 60)` =
/// 0.196506. The area 88.081859 is the review's; it was built so before
/// the one-event wake, and refused in every pose after it, both sides
/// having been taken without overhangs.
#[test]
fn a_notch_side_that_carries_a_plane_without_its_overhang_keeps_it_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (8.0, 0.0),
        (8.0, 1.0),
        (8.0, 2.0),
        (7.75, 2.0),
        (7.75, 4.0),
        (8.0, 4.0),
        (8.0, 5.0),
        (8.0, 6.0),
        (7.0, 6.0),
        (0.0, 6.0),
        (0.0, 5.75),
        (0.0, 5.5),
        (-0.5, 5.5),
        (-0.5, 2.5),
        (0.0, 2.5),
    ];
    let defs = [
        (eave(30.0, 4.0), 0.0),
        (eave(60.0, 3.5), 0.5),
        (eave(45.0, 3.5), 0.01),
        (eave(45.0, 3.5), 1.5),
        (eave(60.0, 3.0), 0.3),
        (eave(45.0, 3.5), 0.5),
        (gable(), 0.01),
        (eave(45.0, 3.5), 2.5),
        (eave(45.0, 3.0), 1.5),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 4.0), 0.3),
        (gable(), 0.5),
        (eave(45.0, 4.0), 0.01),
        (gable(), 0.5),
        (eave(45.0, 3.5), 1.5),
        (eave(45.0, 3.5), 0.0),
    ];
    let t60 = tan(60.0);
    let under = 0.25 * (2.0 * (8.01 - 8.05) + 1.5 / t60);
    let (a, b) = ([8.05 - 0.5 / t60, 3.5, 3.5], [8.05 - 1.0 / t60, 4.0, 4.0]);
    for (pose, r, f, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        assert!(
            (r.area() - 88.081859).abs() <= 1e-6,
            "{pose}: area {}",
            r.area()
        );
        assert!(
            (r.under_overhangs - under).abs() <= 1e-9,
            "{pose}: roofed twice {} for {under}",
            r.under_overhangs
        );
        let (pa, pb) = (f(a[0], a[1]), f(b[0], b[1]));
        assert!(
            covered(&r, Valley, [pa.0, pa.1, a[2]], [pb.0, pb.1, b[2]]),
            "{pose}: no valley {a:?}-{b:?}"
        );
    }
}

/// Mixed roof 2/22/1657: a house `[0, 6] x [0, 6]` with a bay `[2, 4] x
/// [-0.75, 0]` in the south and a notch `[0, 1.5] x [4.5, 5.5]` in the
/// west. The bay's west side `(2, 0)-(2, -0.75)` (45 degrees, eave 3.5,
/// overhang 0.8) and the notch's east side `(1.5, 5.5)-(1.5, 4.5)` (45
/// degrees, eave 3.5, overhang 0.3) both face west and have their eave
/// lines on `x = 1.2`: one plane in space, `3.5 + (x - 1.2)`. A lower
/// roof runs into each at the inside corner at its north end (over the
/// gable `(0, 0)-(2, 0)` the west plane, eave 3; the notch's back, eave
/// 3), so below the overhangs each stands on its own wall line until that
/// plane is over it: `x = 2` up to 4.3 and `x = 1.5` up to 3.8
/// (`MODEL-017`). There they are two edges, not one:
/// taken as one, the corner of the bay's west side was put on `x = 1.5`
/// and the sweep stopped with an internal error ("a corner is not where
/// its lines meet") as drawn, and refused it by name mirrored. Taken as
/// two, the bay's east side `(4, -0.75)-(4, 0)` (eave 3.5, overhang 0.8)
/// is left with no plane in the sweep of its height, and without its
/// overhang it carries one: the roof is refused by name in every pose,
/// as it was mirrored.
#[test]
fn walls_of_one_plane_that_stand_back_on_two_wall_lines_are_two_edges_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (2.0, 0.0),
        (2.0, -0.75),
        (4.0, -0.75),
        (4.0, 0.0),
        (5.0, 0.0),
        (6.0, 0.0),
        (6.0, 1.0),
        (6.0, 6.0),
        (0.0, 6.0),
        (0.0, 5.75),
        (0.0, 5.5),
        (1.5, 5.5),
        (1.5, 4.5),
        (0.0, 4.5),
    ];
    let defs = [
        (gable(), 0.5),
        (eave(45.0, 3.5), 0.8),
        (eave(60.0, 3.0), 0.5),
        (eave(45.0, 3.5), 0.8),
        (gable(), 2.5),
        (eave(45.0, 3.0), 0.0),
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 3.0), 1.5),
        (eave(30.0, 3.5), 0.8),
        (eave(60.0, 4.0), 2.5),
        (eave(30.0, 4.0), 0.3),
        (eave(30.0, 3.0), 2.5),
        (eave(45.0, 3.5), 0.3),
        (gable(), 1.5),
        (eave(45.0, 3.0), 2.5),
    ];
    let name = "the overhang of a higher eave has no plane";
    for (pose, r, _, _) in every_pose_of(&pts, &defs) {
        match r {
            Err(tectora_roof::RoofError::NotCovered(s)) if s.text() == name => {}
            other => panic!("{pose}: {:?}", other.map(|r| r.area())),
        }
    }
}

/// Mixed roof 2/1/2393: a house `[0, 10] x [0, 8]` with a bay `[10, 11]
/// x [0.5, 3.5]` in the east; the west, north and the house's east wall
/// south of the bay are gables. Every plane is at 45 degrees but the bay's
/// south wall (60): the house's south plane `z = 4.5 + y` (eave 4 on
/// `y = -0.5`), and the bay's front `(11, 0.5)-(11, 3.5)` (eave 3, no
/// overhang) and the house's east wall north of the bay (eave 3.5 on
/// `x = 10.5`) carry one plane in space, `z = 14 - x`. The two meet in
/// the hip `x + y = 9.5` from `(10, -0.5, 4)` to `(1, 8.5, 13)`, `9·√3`
/// long, and the eave outline (`(0, -0.5)`, `(10.8, -0.5)`, `(10.8, 0.5)`,
/// `(11, 0.5)`, `(11, 4)`, `(10.5, 4)`, `(10.5, 8.5)`, `(0, 8.5)`) has the
/// plan `10.5·9 + 0.3·1 + 0.5·3.5 = 96.55`: area `96.55·√2`. East of the
/// hip the plane `14 - x` is one connected piece: south of `y = 4` the
/// front's and north of it the house wall's, three faces in all. The
/// sweep has the two in one line once the house wall's plane starts on its
/// wall line at 4, with the gable `(10, 0)-(10, 0.5)` between them, and
/// the gable's side went to whichever of the two came last in the order of
/// the front: as drawn to the house wall, a triangle `(10, -0.5)`,
/// `(10, 0.5)`, `(9, 0.5)` of its plane that touches none of its face
/// (four faces), mirrored to the front (three). It goes to the one nearest
/// to it along the line (MODEL-012).
#[test]
fn a_side_two_planes_in_one_line_could_take_goes_to_the_nearer_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 0.5),
        (11.0, 0.5),
        (11.0, 3.5),
        (10.0, 3.5),
        (10.0, 8.0),
        (0.0, 8.0),
    ];
    let defs = [
        (eave(45.0, 4.0), 0.5),
        (gable(), 0.8),
        (eave(60.0, 3.5), 0.0),
        (eave(45.0, 3.0), 0.0),
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 3.5), 0.5),
        (gable(), 0.5),
        (gable(), 0.0),
    ];
    let area = 96.55 * 2f64.sqrt();
    let hip = 9.0 * 3f64.sqrt();
    for (pose, r, _, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        assert!((r.area() - area).abs() <= 1e-9, "{pose}: area {}", r.area());
        assert!(
            (r.length(Hip) - hip).abs() <= 1e-9,
            "{pose}: hips {}",
            r.length(Hip)
        );
        assert_eq!(r.faces.len(), 3, "{pose}: faces");
    }
}

/// The height of the lowest face over the plan point `(x, y)`, from the
/// plane through its outline (Newell's normal); `None` where no face
/// with a plan lies over it.
fn height_at(r: &Roof, x: f64, y: f64) -> Option<f64> {
    r.faces
        .iter()
        .filter_map(|f| {
            let p = &f.polygon;
            let n = p.len();
            let mut inside = false;
            let mut nm = [0.0; 3];
            for i in 0..n {
                let (a, b) = (p[i], p[(i + 1) % n]);
                if (a[1] > y) != (b[1] > y) && x < a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
                {
                    inside = !inside;
                }
                nm[0] += (a[1] - b[1]) * (a[2] + b[2]);
                nm[1] += (a[2] - b[2]) * (a[0] + b[0]);
                nm[2] += (a[0] - b[0]) * (a[1] + b[1]);
            }
            if !inside || nm[2].abs() <= 1e-9 {
                return None;
            }
            let c = p[0];
            Some(c[2] - (nm[0] * (x - c[0]) + nm[1] * (y - c[1])) / nm[2])
        })
        .min_by(f64::total_cmp)
}

/// Mixed roof 2/1/2960: a house `[0, 6] x [0, 6]` with a bay `[6, 6.5] x
/// [2, 4]` in the east. The house wall south of the bay `(6, 1)-(6, 2)`
/// (45 degrees, eave 3.5, overhang 0.5) and the bay's front `(6.5, 2)-(6.5,
/// 4)` (45 degrees, eave 3, overhang 0.5) carry one plane in space,
/// `z = 10 - x`: 3.5 on `x = 6.5`, 3 on `x = 7`. The house wall north of
/// the bay `(6, 4)-(6, 6)` (45 degrees, eave 4, overhang 0.5) has the plane
/// `10.5 - x`, half a metre higher, and stands on its wall line `x = 6` from 4 to
/// 4.5; the house wall `(6, 0)-(6, 1)` (eave 3.5, overhang 2.5) has `12 - x`
/// and stands to 6. At 4 the plane `10 - x` is on `x = 6` over the bay and
/// over the south wall's own line, where that wall's plane starts: it has
/// not come in over that wall, so no higher building lies behind it there,
/// and it goes on west over the house (`MODEL-017`). Every other plane is
/// higher at `(5.9, 3)` (the west `4 + 6.4·tan 30 = 7.7`, the south 7.5 and `3.5 + 4.5·tan 30 = 6.1`,
/// the north `3.5 + 3.8·tan 60 = 10.1`, the house wall north of the bay
/// 4.6), so the roof there is at `10 - 5.9 = 4.1`, and no wall front stands
/// on `x = 6`. As drawn the run was judged by the bay's plane, the last of
/// the two in the order of the front, which had come in: the north wall's
/// upright face went on across the bay to 4.5 (a wall front 3.1 long, area
/// 76.9795); mirrored and turned by the house wall's plane, which had not
/// (area 77.3269).
#[test]
fn planes_alike_in_one_line_are_judged_together_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (2.0, 0.0),
        (6.0, 0.0),
        (6.0, 1.0),
        (6.0, 2.0),
        (6.5, 2.0),
        (6.5, 4.0),
        (6.0, 4.0),
        (6.0, 6.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(30.0, 3.5), 1.5),
        (eave(45.0, 4.0), 0.5),
        (eave(45.0, 3.5), 2.5),
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 3.5), 0.3),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 3.5), 0.8),
        (eave(45.0, 4.0), 0.5),
        (eave(60.0, 3.5), 0.8),
        (eave(30.0, 4.0), 0.5),
    ];
    let mut area = None;
    for (pose, r, f, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let (x, y) = f(5.9, 3.0);
        let z = height_at(&r, x, y);
        assert!(
            z.is_some_and(|z| (z - 4.1).abs() <= 1e-9),
            "{pose}: height {z:?}"
        );
        assert!(
            r.length(WallFront) <= 1e-9,
            "{pose}: wall front {}",
            r.length(WallFront)
        );
        let a = *area.get_or_insert(r.area());
        assert!(
            (r.area() - a).abs() <= 1e-6 * a,
            "{pose}: area {} for {a}",
            r.area()
        );
    }
}

/// Mixed roof 2/21/787: a house `[0, 6] x [0, 6]` with a notch `[3, 5] x
/// [5.25, 6]` in the north. Its sides are at one eave height, 3.5: the east
/// side `(5, 6)-(5, 5.25)` (45 degrees, overhang 0.8) has its eave line on
/// `x = 4.2`, the west side `(3, 5.25)-(3, 6)` (30 degrees, overhang 0.3) on
/// `x = 3.3`. The two overhangs leave 0.9 of the notch open between them,
/// so their eave lines do not lie on each other and do not close the notch
/// (`MODEL-002`): neither is one of the two sides of a recess its roof
/// closes below, and each plane rises from its eave line into the house,
/// so each keeps its overhang (`MODEL-017`), in every pose.
#[test]
fn notch_sides_whose_eave_lines_leave_the_notch_open_keep_their_overhangs_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (6.0, 0.0),
        (6.0, 6.0),
        (5.0, 6.0),
        (5.0, 5.25),
        (3.0, 5.25),
        (3.0, 6.0),
        (0.0, 6.0),
        (0.0, 4.0),
    ];
    let defs = [
        (eave(60.0, 3.5), 0.8),
        (eave(30.0, 3.5), 0.0),
        (eave(30.0, 4.0), 0.0),
        (eave(45.0, 3.5), 0.8),
        (eave(60.0, 3.0), 0.0),
        (eave(30.0, 3.5), 0.3),
        (gable(), 0.0),
        (eave(60.0, 3.5), 0.0),
        (eave(60.0, 3.5), 0.8),
    ];
    for (pose, r, _, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        assert!(
            r.without_overhang.is_empty(),
            "{pose}: taken without overhang {:?}",
            r.without_overhang
        );
    }
}

/// The roof of the walls of a plate whose plan is drawn in axis-parallel
/// walls (45 degrees, every plane at 6 on its wall line): inside the walls
/// the roof is `6 +` the Chebyshev distance of the point to the walls,
/// the closed form of the straight skeleton of an axis-parallel outline
/// with all pitches 45 degrees (each plane rises by the distance from its
/// wall line, and the nearest wall line in the maximum norm is the one
/// whose plane is lowest there). Checks a grid of 0.083 m inside the
/// walls (drawn plan) in a posed roof: exactly one face over each sample,
/// at that height.
fn the_walls_roof_inside(pose: &str, r: &Roof, pts: &[(f64, f64)], f: &PlanMap) {
    let inside = |q: &[(f64, f64)], x: f64, y: f64| {
        let n = q.len();
        let mut c = false;
        for i in 0..n {
            let (a, b) = (q[i], q[(i + 1) % n]);
            if (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0) {
                c = !c;
            }
        }
        c
    };
    let cheb = |x: f64, y: f64| {
        let n = pts.len();
        (0..n)
            .map(|i| {
                let (a, b) = (pts[i], pts[(i + 1) % n]);
                let cx = x.clamp(a.0.min(b.0), a.0.max(b.0));
                let cy = y.clamp(a.1.min(b.1), a.1.max(b.1));
                (x - cx).abs().max((y - cy).abs())
            })
            .fold(f64::INFINITY, f64::min)
    };
    let z_of = |q: &[[f64; 3]], x: f64, y: f64| {
        let n = q.len();
        let (mut nn, mut c) = ([0.0; 3], [0.0; 3]);
        for i in 0..n {
            let (a, b) = (q[i], q[(i + 1) % n]);
            nn[0] += (a[1] - b[1]) * (a[2] + b[2]);
            nn[1] += (a[2] - b[2]) * (a[0] + b[0]);
            nn[2] += (a[0] - b[0]) * (a[1] + b[1]);
            for k in 0..3 {
                c[k] += a[k] / n as f64;
            }
        }
        c[2] - nn[0] / nn[2] * (x - c[0]) - nn[1] / nn[2] * (y - c[1])
    };
    let plans: Vec<Vec<(f64, f64)>> = r
        .faces
        .iter()
        .map(|g| g.polygon.iter().map(|p| (p[0], p[1])).collect())
        .collect();
    let (x0, x1) = pts
        .iter()
        .fold((f64::MAX, f64::MIN), |m, p| (m.0.min(p.0), m.1.max(p.0)));
    let (y0, y1) = pts
        .iter()
        .fold((f64::MAX, f64::MIN), |m, p| (m.0.min(p.1), m.1.max(p.1)));
    let mut x = x0 + 0.0137;
    while x < x1 {
        let mut y = y0 + 0.0211;
        while y < y1 {
            if inside(pts, x, y) {
                let want = 6.0 + cheb(x, y);
                let (px, py) = f(x, y);
                let zs: Vec<f64> = r
                    .faces
                    .iter()
                    .zip(&plans)
                    .filter(|(_, q)| inside(q, px, py))
                    .map(|(g, _)| z_of(&g.polygon, px, py))
                    .collect();
                assert!(
                    zs.len() == 1 && (zs[0] - want).abs() <= 1e-6,
                    "{pose}: at ({x:.3}, {y:.3}) faces at {zs:?}, the walls' roof at {want}"
                );
            }
            y += 0.083;
        }
        x += 0.083 * 1.0731;
    }
}

/// MODEL-002, MODEL-017 (keeps): the sides of a recess whose eave lines
/// lie on each other keep the back's side between them where it grows,
/// also where only one of them comes in there and the other stood on that
/// line already (plate 1/1/5427 of the plate probe, refused before as "the
/// overhang of a higher eave has no plane").
///
/// The house `[0, 8] x [0, 8]` with a notch `[1, 1.5] x [0, 0.5]` in its
/// south wall. 45 degrees, eaves at `6 - overhang`, so every plane is at 6
/// on its wall line. Overhangs from `(0, 0)` anticlockwise: 2.5 on `(0,
/// 0)-(0.5, 0)` and `(0.5, 0)-(1, 0)`, 0 on the notch's west side `(1,
/// 0)-(1, 0.5)` (plane `7 - x`), 2.5 on the back `(1, 0.5)-(1.5, 0.5)`
/// (plane `5.5 + y`, eave 3.5 on `y = -2`), 0.5 on the east side `(1.5,
/// 0.5)-(1.5, 0)` (plane `4.5 + x`, eave 5.5 on `x = 1`), 0 on `(1.5,
/// 0)-(8, 0)`, 2.5 on `(8, 0)-(8, 1)`, 0 on `(8, 1)-(8, 8)`, 0.8 on the
/// two north walls and 0.3 on the west wall.
///
/// The two sides' eave lines lie on each other on `x = 1`: the west side
/// stands there from the start, and the east side comes in there at its
/// eave 5.5, where the back's plane has come into the line `y = 0` of the
/// south wall beside the notch. Between the two the back's side grows
/// from that point (the west side falls back east, the east side rises
/// east, the back rises north), so it stays, and the back has its plane.
///
/// Inside the walls the walls' roof (the closed form of
/// [`the_walls_roof_inside`]): the ridges `(0.5, 0.5)-(0.5, 1)` at 6.5
/// (between the west wall and the notch's west side), `(3.75, 4.25)-(4.25,
/// 4.25)` at 9.75 (north wall, west and east walls and the notch's
/// corner `(1.5, 0.5)` all 3.75 away) and `(4.75, 3.25)-(4.75, 3.75)` at
/// 9.25 (east wall, south wall and that corner 3.25 away): 1.5 in all;
/// the valley of the back and the east side from the corner `(1.5, 0.5)`
/// to `(4.75, 3.75, 9.25)`.
///
/// Outside the walls: the east side (eave 5.5) stands back for the back
/// (eave 3.5) and is shorter (0.5) than the back's overhang (2.5), so the
/// back's overhang ends square on the east side's wall line `x = 1.5`; the
/// west side has no overhang, so its face goes on as the cheek `x = 1` the
/// back's plane runs along (wall valley from `(1, -2, 3.5)` to `(1, 0.5,
/// 6)`), and the south-west plane `6 + y` ends above it on `x = 1`. Over
/// the notch the east side's overhang is above the back's plane where `y <
/// x - 1`, the back above it elsewhere: their valley from `(1, 0, 5.5)` to
/// `(1.5, 0.5, 6)`. The back's plane meets the east side's eave line `x =
/// 1` only at the corner `(1, 0)`, so it does not come in under that
/// overhang and nothing is roofed twice (reading A, in force: MODEL-017).
///
/// The eave outline: `[-0.3, 8] x [0, 8.8]` (73.04), the south overhang
/// `[-0.3, 1] x [-2.5, 0]` (3.25), the back's `[1, 1.5] x [-2, 0]` (1.0) and
/// the east overhang `[8, 10.5] x [0, 1]` (2.5): 79.79, every plane at 45
/// degrees, area `79.79·√2`. Eaves: south `-0.3..1` (1.3), the back (0.5),
/// `(1.5, 0)-(8, 0)` (6.5), the notch's west side (0.5), east 1 and 7,
/// north `-0.3..8` (8.3), west from `y = -0.3` (where the plane `6 + y`
/// comes up to its eave 5.7) to 8.3: 8.6; 33.7.
#[test]
fn a_back_between_sides_whose_eave_lines_lie_on_each_other_keeps_its_plane_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (0.5, 0.0),
        (1.0, 0.0),
        (1.0, 0.5),
        (1.5, 0.5),
        (1.5, 0.0),
        (8.0, 0.0),
        (8.0, 1.0),
        (8.0, 8.0),
        (7.0, 8.0),
        (0.0, 8.0),
    ];
    let o = [2.5, 2.5, 0.0, 2.5, 0.5, 0.0, 2.5, 0.0, 0.8, 0.8, 0.3];
    let lines = [
        (Ridge, [0.5, 0.5, 6.5], [0.5, 1.0, 6.5]),
        (Ridge, [3.75, 4.25, 9.75], [4.25, 4.25, 9.75]),
        (Ridge, [4.75, 3.25, 9.25], [4.75, 3.75, 9.25]),
        (Valley, [1.0, 0.0, 5.5], [1.5, 0.5, 6.0]),
        (Valley, [1.5, 0.5, 6.0], [4.75, 3.75, 9.25]),
        (WallValley, [1.0, -2.0, 3.5], [1.0, 0.5, 6.0]),
        (Eave, [1.0, -2.0, 3.5], [1.5, -2.0, 3.5]),
    ];
    for (pose, r, f, _) in every_pose(&pts, &o) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let area = 79.79 * 2f64.sqrt();
        assert!(
            (r.area() - area).abs() <= 1e-9,
            "{pose}: area {} for {area}",
            r.area()
        );
        assert!(
            r.under_overhangs.abs() <= 1e-9,
            "{pose}: roofed twice {}",
            r.under_overhangs
        );
        assert!(
            (r.length(Ridge) - 1.5).abs() <= 1e-9,
            "{pose}: ridges {}",
            r.length(Ridge)
        );
        assert!(
            (r.length(Eave) - 33.7).abs() <= 1e-9,
            "{pose}: eaves {}",
            r.length(Eave)
        );
        for &(kind, a, b) in &lines {
            let (pa, pb) = (f(a[0], a[1]), f(b[0], b[1]));
            assert!(
                covered(&r, kind, [pa.0, pa.1, a[2]], [pb.0, pb.1, b[2]]),
                "{pose}: no {kind:?} {a:?}-{b:?}"
            );
        }
        the_walls_roof_inside(&pose, &r, &pts, &f);
    }
}

/// The same rule on plate 4/1/2388 of the plate probe, built before with
/// the north-west plane over the back of the north notch (a ridge
/// `(2.875, 4.5)-(2.875, 5)` at 8.875 inside the walls, ridges 4.25 for
/// 3.75).
///
/// The house `[0, 6] x [0, 8]` with an east notch `[5.75, 6] x [2, 5]` and
/// a north notch `[1, 4] x [6.5, 8]`. 45 degrees, eaves at `6 - overhang`.
/// Overhangs from `(0, 0)` anticlockwise: 1.5, 3, 1.5, 3, 0.5, 0.25, 0.75,
/// 2 on `(6, 8)-(4, 8)`, 1 on the north notch's east side `(4, 8)-(4,
/// 6.5)` (eave line `x = 3`, eave 5), 2.25 on its back (eave 3.75), 2 on
/// its west side `(1, 6.5)-(1, 8)` (eave line `x = 3`, eave 4), 0.5, 2,
/// 1.5. The two sides' eave lines lie on each other on `x = 3`; the west
/// side comes in there at 4, where the east side stands on that line
/// below its eave 5, and the back's side between the two grows from
/// there (west side `7 - x`, east side `2 + x` once out, back `12.5 - y`):
/// it stays.
///
/// Inside the walls the walls' roof (closed form of
/// [`the_walls_roof_inside`]); its ridges by the Chebyshev distance:
/// `(2.875, 2.875)-(2.875, 3.625)` at 8.875 (west wall and the notch's
/// back `x = 5.75` 2.875 away, up to the south wall and the north notch's
/// back `y = 6.5`), `(4.75, 1)-(5, 1)` at 7 (south wall, east wall and the
/// east notch's south side 1 away), `(5, 6)-(5, 7)` at 7 (east wall and
/// the north notch's east side `x = 4`, from the east notch's north side
/// to the north wall), `(4.875, 5.625)-(4.875, 5.875)` at 6.875 (the
/// corners `(5.75, 5)` and `(4, 6.5)`, 1.75 apart in `x` and 1.5 in `y`:
/// their bisector is upright for `0.875 - 0.75` either side of `y =
/// 5.75`), and `(0.5, 6)-(0.5, 7.5)` at 6.5 (west wall and the north
/// notch's west side): 3.75 in all. Outside the walls no ridge: there two
/// planes meet only between facing walls' overhangs, which rise away from
/// each other towards their walls.
#[test]
fn a_back_between_sides_whose_eave_lines_lie_on_each_other_stays_under_the_house_roof() {
    let pts = [
        (0.0, 0.0),
        (6.0, 0.0),
        (6.0, 2.0),
        (5.75, 2.0),
        (5.75, 5.0),
        (6.0, 5.0),
        (6.0, 6.0),
        (6.0, 8.0),
        (4.0, 8.0),
        (4.0, 6.5),
        (1.0, 6.5),
        (1.0, 8.0),
        (0.0, 8.0),
        (0.0, 5.0),
    ];
    let o = [
        1.5, 3.0, 1.5, 3.0, 0.5, 0.25, 0.75, 2.0, 1.0, 2.25, 2.0, 0.5, 2.0, 1.5,
    ];
    let ridges = [
        ([2.875, 2.875, 8.875], [2.875, 3.625, 8.875]),
        ([4.75, 1.0, 7.0], [5.0, 1.0, 7.0]),
        ([5.0, 6.0, 7.0], [5.0, 7.0, 7.0]),
        ([4.875, 5.625, 6.875], [4.875, 5.875, 6.875]),
        ([0.5, 6.0, 6.5], [0.5, 7.5, 6.5]),
    ];
    for (pose, r, f, _) in every_pose(&pts, &o) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        assert!(
            (r.length(Ridge) - 3.75).abs() <= 1e-9,
            "{pose}: ridges {}",
            r.length(Ridge)
        );
        for &(a, b) in &ridges {
            let (pa, pb) = (f(a[0], a[1]), f(b[0], b[1]));
            assert!(
                covered(&r, Ridge, [pa.0, pa.1, a[2]], [pb.0, pb.1, b[2]]),
                "{pose}: no ridge {a:?}-{b:?}"
            );
        }
        the_walls_roof_inside(&pose, &r, &pts, &f);
    }
}

/// The heights of every face over the plan point `(x, y)`, lowest first,
/// from the plane through each outline (Newell's normal).
fn heights_over(r: &Roof, x: f64, y: f64) -> Vec<f64> {
    let mut zs: Vec<f64> = r
        .faces
        .iter()
        .filter_map(|f| {
            let p = &f.polygon;
            let n = p.len();
            let mut inside = false;
            let mut nm = [0.0; 3];
            for i in 0..n {
                let (a, b) = (p[i], p[(i + 1) % n]);
                if (a[1] > y) != (b[1] > y) && x < a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
                {
                    inside = !inside;
                }
                nm[0] += (a[1] - b[1]) * (a[2] + b[2]);
                nm[1] += (a[2] - b[2]) * (a[0] + b[0]);
                nm[2] += (a[0] - b[0]) * (a[1] + b[1]);
            }
            if !inside || nm[2].abs() <= 1e-9 {
                return None;
            }
            let c = p[0];
            Some(c[2] - (nm[0] * (x - c[0]) + nm[1] * (y - c[1])) / nm[2])
        })
        .collect();
    zs.sort_by(f64::total_cmp);
    zs
}

/// Math, (the smallest roof of mixed roof 2/22/2998): a house `[0, 10] x
/// [0, 8]` with a bay `[1, 2] x [-2, 0]` on its south wall and a wing
/// `[-1, 0] x [4.5, 7.5]` on its west wall. Wall 0 `(0, 0)-(1, 0)`: 30
/// degrees, eave 3, no overhang, the plane `z = 3 + y·tan 30`. Wall 1,
/// the bay's west wall `(1, 0)-(1, -2)`: 45 degrees, eave 3.5, overhang
/// 1.5, eave line `x = -0.5`, the plane `z = 4 + x`; wall 7 `(0, 8)-(0,
/// 7.5)` (45 degrees, eave 3.5, overhang 0.5) has the same eave line and
/// the same plane on another wall line. Wall 12 `(0, 3.5)-(0, 0)`: 60
/// degrees, eave 3.5, overhang 1.5, eave line `x = -1.5`, the plane `z =
/// 3.5 + (x + 1.5)·tan 60`.
///
/// At the inside corner `(1, 0)` wall 0's eave (3) is below wall 1's
/// (3.5): its plane runs on under wall 1's overhang to the wall line
/// `x = 1` (MODEL-017) and meets wall 1's plane in the valley from its
/// eave line, `(-0.5, 0.5·√3, 3.5)`, to the wall line, `(1, 2·√3, 5)`.
/// Roofed twice: the trapezoid `(-0.5, 0)`, `(1, 0)`, `(1, 2·√3)`,
/// `(-0.5, 0.5·√3)`, `1.5·(0.5·√3 + 2·√3)/2 = 3.247595` in plan. At its
/// sample points two faces lie, wall 0's plane under wall 1's. West of
/// `x = -0.5` wall 0's plane passes over wall 12 (an outside corner) and
/// ends in a verge on `x = -1.5`, so its face is the plan polygon
/// `(-1.5, 0)`, `(1, 0)`, `(1, 2·√3)`,
/// `(1.020726, 3.5)`: where its valley with wall 1's plane reaches the
/// shed top `y = 3.5` (both at `3 + 3.5/√3 = 5.020726`), `(-0.622008,
/// 3.5)` on its hip with wall 12's plane, `(-1.5, 0.5·√3)` where it is at
/// 3.5 on wall 12's eave line: plan 7.594068 by the shoelace, area
/// `7.594068 / cos 30 = 8.768875`. Its eave runs from `(-1.5, 0)` to the
/// wall line `(1, 0)`, 2.5, and its abutment on wall 1's face from
/// `(1, 0, 3)` to `(1, 2·√3, 5)`, 4. Before, the lower roof under wall 1's
/// overhang was lost (3.75 m² less, wall 0's plane ending on `x = -0.5`):
/// wall 12, whose overhang passes the short wall 11 `(0, 4.5)-(0, 3.5)`
/// (eave 4) beside it, stood back for it, upright on `x = 0`, and the
/// sweep of the eaves at 3.5 had wall 1 upright on its eave line, so no
/// sweep carried wall 0's plane under wall 1's overhang west of `x = 0`.
#[test]
fn a_lower_roof_runs_under_an_overhang_beside_a_wall_that_stands_back_for_a_short_wall() {
    let pts = [
        (0.0, 0.0),
        (1.0, 0.0),
        (1.0, -2.0),
        (2.0, -2.0),
        (2.0, 0.0),
        (10.0, 0.0),
        (10.0, 8.0),
        (0.0, 8.0),
        (0.0, 7.5),
        (-1.0, 7.5),
        (-1.0, 4.5),
        (0.0, 4.5),
        (0.0, 3.5),
    ];
    let defs = [
        (eave(30.0, 3.0), 0.0),
        (eave(45.0, 3.5), 1.5),
        (eave(45.0, 3.0), 0.01),
        (eave(45.0, 3.5), 0.01),
        (eave(60.0, 3.5), 0.5),
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 4.0), 0.5),
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 3.5), 0.8),
        (eave(45.0, 3.0), 2.5),
        (eave(60.0, 3.5), 0.5),
        (eave(30.0, 4.0), 0.3),
        (eave(60.0, 3.5), 1.5),
    ];
    let (s3, t30) = (3f64.sqrt(), tan(30.0));
    let low = |y: f64| 3.0 + y * t30;
    let high = |x: f64| 4.0 + x;
    let samples = [(-0.4, 0.1), (-0.3, 0.8), (0.5, 0.5), (0.9, 3.0)];
    for (pose, r, f, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        for &(x, y) in &samples {
            let (px, py) = f(x, y);
            let zs = heights_over(&r, px, py);
            let want = [low(y), high(x)];
            assert!(
                zs.len() == 2 && zs.iter().zip(want).all(|(z, w)| (z - w).abs() <= 1e-6),
                "{pose}: at ({x}, {y}) faces at {zs:?} for {want:?}"
            );
        }
        assert!(
            r.under_overhangs >= 1.5 * (0.5 * s3 + 2.0 * s3) / 2.0 - 1e-6,
            "{pose}: roofed twice {}",
            r.under_overhangs
        );
    }
    let r = build(&pts, &defs).unwrap();
    let own: f64 = r
        .faces
        .iter()
        .filter(|f| f.wall == r.lead[0])
        .map(|f| f.area)
        .sum();
    let plan = [
        (-1.5, 0.0),
        (1.0, 0.0),
        (1.0, 2.0 * s3),
        (1.0 + (3.0 + 3.5 / s3 - 5.0), 3.5),
        (-1.5 + (3.0 + 3.5 / s3 - 3.5) / s3, 3.5),
        (-1.5, 0.5 * s3),
    ];
    let shoelace = 0.5
        * (0..6)
            .map(|i| plan[i].0 * plan[(i + 1) % 6].1 - plan[(i + 1) % 6].0 * plan[i].1)
            .sum::<f64>();
    let mut k = Case::new("lower roof under a twin's overhang".into());
    k.eq("wall 0's face", own, shoelace / cos(30.0));
    k.eq("wall 0's plan", shoelace, 7.594068);
    let mut r2 = Report::default();
    r2.add(k);
    r2.finish("lower roof under a twin's overhang");
    assert!(
        has_line(&r, Eave, [-1.5, 0.0, 3.0], [1.0, 0.0, 3.0]),
        "eave of wall 0"
    );
    assert!(
        has_line(&r, WallValley, [1.0, 0.0, 3.0], [1.0, 2.0 * s3, 5.0]),
        "abutment on wall 1's face"
    );
}

/// A wall stands back for a short wall only on a roof that comes out
/// (MODEL-017). Plate 1/9/1219 of the generated plates: a house `[0, 8] x
/// [0, 6]` with a bay `[1, 1.5] x [-0.75, 0]` on its south side, notches
/// in its north side, a bay `[-1, 0] x [4, 5]` on its west side, every
/// wall 45 degrees with its eave line at 6 (eave plus overhang 6). Two
/// walls stand back for a short wall beside them; with the one of them
/// that by itself keeps what the roof without either has roofed twice
/// the sweep comes out, but that roof is above a wall's own plane over
/// its wall line and is refused. Such a roof keeps no wall standing back,
/// so the roof on which none does is the roof, as it was before each wall
/// was decided by itself; it was refused in every pose after. Pinned: the
/// sweep builds it, and the same, in every pose (the figures are not
/// derived).
///
/// That roof is short: the strip of the wall `(0, 0)-(1, 0)` (overhang 2.5)
/// is `[0, 1] x [-2.5, 0]`, and the sweep's eave outline turns in from `y =
/// -2.5` to `-1.25` at `x = 0.0625`, so `0.9375 * 1.25 = 1.171875` m² of
/// declared overhang have no roof and no wall is named. The definition
/// leaves the roof undecided (a piece rule 2 drops), so `roof` refuses it by
/// name, in every pose (`MODEL-017`; built until 2026-12-23, 102.676324 m²).
#[test]
fn a_wall_does_not_stand_back_for_a_short_wall_on_a_roof_that_is_refused_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (1.0, 0.0),
        (1.0, -0.75),
        (1.5, -0.75),
        (1.5, 0.0),
        (8.0, 0.0),
        (8.0, 1.0),
        (8.0, 6.0),
        (7.75, 6.0),
        (7.5, 6.0),
        (7.5, 6.5),
        (4.5, 6.5),
        (4.5, 6.0),
        (3.5, 6.0),
        (0.0, 6.0),
        (0.0, 5.5),
        (0.0, 5.0),
        (-1.0, 5.0),
        (-1.0, 4.0),
        (0.0, 4.0),
        (0.0, 3.0),
    ];
    let over = [
        2.5, 2.5, 0.5, 0.5, 0.5, 0.0, 0.0, 2.5, 0.3, 0.5, 0.8, 0.8, 0.8, 0.3, 0.0, 0.5, 1.5, 0.0,
        0.8, 0.5, 1.5,
    ];
    let defs: Vec<(Profile, f64)> = over.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect();
    let posed = every_pose_by(&pts, &defs, &swept);
    let mut first = None;
    for (pose, r, _, _) in posed {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let a = *first.get_or_insert(r.area());
        assert!(
            (r.area() - a).abs() <= 1e-6 * a,
            "{pose}: area {} against {a}",
            r.area()
        );
    }
    refused_bare_in_every_pose(&pts, &defs);
}

/// Math,: what lies under an overhang is decided at that overhang, whatever
/// another wall does (MODEL-017). The roof of
/// `a_lower_roof_runs_under_an_overhang_beside_a_wall_that_stands_back_for_a_short_wall`
/// (place A, south-west) with a bay `[10, 11] x [2, 4]` on its east wall
/// (place B). At B the bay's north wall `(11, 4)-(10, 4)` (45 degrees, eave
/// 2.5, overhang 1.5: eave line `y = 5.5`, the plane `z = 8 - y`) meets the 1
/// m wall `(10, 4)-(10, 5)` (eave 4, no overhang) at an inside corner; in its
/// line `(10, 5)-(10, 8)` has eave 3.2 and overhang 0.8 (eave line `x = 10.8`,
/// the plane `z = 14 - x`). The bay's overhang (1.5) is longer than the short
/// wall (1) and its eave is below 3.2, so the lower roof runs on past the
/// short wall and under the overhang of `(10, 5)-(10, 8)` to its wall line; in
/// front of the wall without an overhang there is only the lower roof, and the
/// overhang ends square at `y = 5` in a verge from `(10, 5, 4)` to `(10.8, 5,
/// 3.2)` (MODEL-017, "a wall in the line of one that stands back"). So over
/// `x` in `[10, 10.8]`, `y` in `[5, 5.5]` two faces lie, `8 - y` (2.5 to 3)
/// under `14 - x` (3.2 to 4): plan `0.8 · 0.5 = 0.4` roofed twice; south of `y
/// = 5` only the lower plane, and no valley `(10.8, 4.8)-(10, 4)`. The eave of
/// `(10, 5)-(10, 8)` runs from `(10.8, 5)` to `(10.8, 8.5)`, 3.5. At A the
/// samples of that test still have the lower plane `3 + y·tan 30` under `4 +
/// x`. Nothing else differs from the 13-wall roof, so what is roofed twice is
/// that roof's and the 0.4 of B. Before, the roof was built with every wall
/// that stands back for a short wall or with none: with none, B carried the
/// overhang on to the valley (0.4 m² less in plan roofed twice, 0.5657 m² less
/// roof); with all, A lost 3.75 m².
#[test]
fn an_overhang_beside_a_short_wall_is_decided_at_that_overhang_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (1.0, 0.0),
        (1.0, -2.0),
        (2.0, -2.0),
        (2.0, 0.0),
        (10.0, 0.0),
        (10.0, 2.0),
        (11.0, 2.0),
        (11.0, 4.0),
        (10.0, 4.0),
        (10.0, 5.0),
        (10.0, 8.0),
        (0.0, 8.0),
        (0.0, 7.5),
        (-1.0, 7.5),
        (-1.0, 4.5),
        (0.0, 4.5),
        (0.0, 3.5),
    ];
    let defs = [
        (eave(30.0, 3.0), 0.0),
        (eave(45.0, 3.5), 1.5),
        (eave(45.0, 3.0), 0.01),
        (eave(45.0, 3.5), 0.01),
        (eave(60.0, 3.5), 0.5),
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 4.0), 0.0),
        (eave(45.0, 2.5), 1.5),
        (eave(45.0, 4.0), 0.0),
        (eave(45.0, 3.2), 0.8),
        (eave(45.0, 4.0), 0.5),
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 3.5), 0.8),
        (eave(45.0, 3.0), 2.5),
        (eave(60.0, 3.5), 0.5),
        (eave(30.0, 4.0), 0.3),
        (eave(60.0, 3.5), 1.5),
    ];
    // The 13-wall roof: the same without the bay.
    let mut pts13: Vec<(f64, f64)> = pts[..6].to_vec();
    pts13.extend_from_slice(&pts[11..]);
    let mut defs13: Vec<_> = defs[..5].to_vec();
    defs13.push(defs[5].clone());
    defs13.extend_from_slice(&defs[11..]);
    let under13 = build(&pts13, &defs13).unwrap().under_overhangs;
    let t30 = tan(30.0);
    let twice = [
        ((-0.4, 0.1), [3.0 + 0.1 * t30, 3.6]),
        ((-0.3, 0.8), [3.0 + 0.8 * t30, 3.7]),
        ((0.5, 0.5), [3.0 + 0.5 * t30, 4.5]),
        ((0.9, 3.0), [3.0 + 3.0 * t30, 4.9]),
        ((10.4, 5.25), [8.0 - 5.25, 14.0 - 10.4]),
        ((10.7, 5.45), [8.0 - 5.45, 14.0 - 10.7]),
    ];
    let once = [((10.4, 4.6), 8.0 - 4.6), ((10.7, 4.9), 8.0 - 4.9)];
    let mut area = None;
    for (pose, r, f, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        for &((x, y), want) in &twice {
            let (px, py) = f(x, y);
            let zs = heights_over(&r, px, py);
            assert!(
                zs.len() == 2 && zs.iter().zip(want).all(|(z, w)| (z - w).abs() <= 1e-6),
                "{pose}: at ({x}, {y}) faces at {zs:?} for {want:?}"
            );
        }
        for &((x, y), want) in &once {
            let (px, py) = f(x, y);
            let zs = heights_over(&r, px, py);
            assert!(
                zs.len() == 1 && (zs[0] - want).abs() <= 1e-6,
                "{pose}: at ({x}, {y}) faces at {zs:?} for {want}"
            );
        }
        let at = |x: f64, y: f64, z: f64| {
            let (px, py) = f(x, y);
            [px, py, z]
        };
        let near = |p: [f64; 3], q: [f64; 3]| (0..3).all(|i| (p[i] - q[i]).abs() <= 1e-6);
        let any = |a: [f64; 3], b: [f64; 3]| {
            r.lines
                .iter()
                .any(|l| near(l.a, a) && near(l.b, b) || near(l.a, b) && near(l.b, a))
        };
        assert!(
            any(at(10.0, 5.0, 4.0), at(10.8, 5.0, 3.2)),
            "{pose}: the verge of the overhang on y = 5"
        );
        assert!(
            has_line(&r, Eave, at(10.8, 5.0, 3.2), at(10.8, 8.5, 3.2)),
            "{pose}: the eave of (10, 5)-(10, 8)"
        );
        assert!(
            !any(at(10.8, 4.8, 3.2), at(10.0, 4.0, 4.0)),
            "{pose}: a valley in front of the wall without an overhang"
        );
        assert!(
            (r.under_overhangs - (under13 + 0.4)).abs() <= 1e-6,
            "{pose}: roofed twice {} for {} + 0.4",
            r.under_overhangs,
            under13
        );
        let a = *area.get_or_insert(r.area());
        assert!(
            (r.area() - a).abs() <= 1e-6 * a,
            "{pose}: area {} for {a}",
            r.area()
        );
    }
}

/// Math, (mixed roof 2/23/1474 of the plate probe): a house `[0, 10] x
/// [0, 8]` with a bay `[10, 10.5] x [2, 4]` in the east. The south wall
/// `(0, 0)-(10, 0)`: 60 degrees, eave 3.5, no overhang, the plane `z =
/// 3.5 + y·tan 60`; `(10, 0)-(10, 1)` a gable without an overhang. The
/// house wall `(10, 1)-(10, 2)` (45 degrees, eave 4, overhang 0.5, eave
/// line `x = 10.5`) and the bay's front `(10.5, 2)-(10.5, 4)` (45
/// degrees, eave 3.5, overhang 0.5, eave line `x = 11`) carry one plane
/// in space, `z = 14.5 - x`. The house wall stands back (the bay's south
/// wall, eave 3.5, is lower at the inside corner `(10, 2)`) and is
/// upright on `x = 10` up to 4.5, where its plane is over its wall line;
/// the bay's plane has come in from `x = 11` and reaches `x = 10` at 4.5
/// too. The plane `14.5 - x` has caught up with the gable's line there
/// (MODEL-008, the second case): it goes on over the gable's top, an eave
/// on the gable from where the south plane is at 4.5, `y = 1/tan 60 =
/// 0.577350`, to `y = 1` (`1 - 0.577350 = 0.422650` long), and meets the
/// south plane in a hip that starts at `(10, 0.577350, 4.5)` and runs
/// along both planes, direction `(-1, 1/tan 60, 1)` per metre west. No
/// step stands on `y = 1` west of the gable. Before, which of the two
/// walls of the plane came last in the front decided it: mirrored, the
/// house wall came last, upright before 4.5 like the gable, and a step
/// stood on `y = 1` (a shed top and a wall valley to `x = 9.268`) with
/// the triangle beside it on the 60 degree plane (area 0.0906 more).
#[test]
fn a_plane_of_two_walls_that_catches_up_with_a_gables_line_goes_on_over_it_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 1.0),
        (10.0, 2.0),
        (10.5, 2.0),
        (10.5, 4.0),
        (10.0, 4.0),
        (10.0, 5.0),
        (10.0, 8.0),
        (9.5, 8.0),
        (9.0, 8.0),
        (9.0, 8.5),
        (7.0, 8.5),
        (7.0, 8.0),
        (6.0, 8.0),
        (0.0, 8.0),
        (0.0, 6.0),
        (-3.0, 6.0),
        (-3.0, 4.0),
        (0.0, 4.0),
        (0.0, 3.0),
    ];
    let e = |p: f64, z: f64, o: f64| (eave(p, z), o);
    let defs = [
        e(60.0, 3.5, 0.0),
        (gable(), 0.0),
        e(45.0, 4.0, 0.5),
        e(45.0, 3.5, 0.5),
        e(45.0, 3.5, 0.5),
        (gable(), 0.8),
        e(45.0, 3.5, 0.5),
        e(60.0, 3.0, 0.8),
        e(60.0, 3.0, 0.5),
        e(45.0, 3.5, 0.01),
        e(45.0, 3.5, 0.5),
        e(45.0, 3.0, 1.5),
        e(45.0, 3.5, 1.5),
        e(45.0, 3.0, 0.01),
        e(45.0, 3.0, 1.5),
        e(45.0, 3.5, 0.5),
        e(45.0, 4.0, 0.0),
        e(60.0, 3.0, 0.5),
        e(45.0, 4.0, 1.5),
        e(30.0, 3.5, 0.0),
        e(45.0, 3.5, 0.0),
    ];
    let c = 1.0 / tan(60.0);
    let mut area = None;
    for (pose, r, f, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let at = |x: f64, y: f64, z: f64| {
            let (px, py) = f(x, y);
            [px, py, z]
        };
        assert!(
            has_line(&r, Eave, at(10.0, c, 4.5), at(10.0, 1.0, 4.5)),
            "{pose}: no eave on the gable's top"
        );
        assert!(
            covered(&r, Hip, at(10.0, c, 4.5), at(9.0, c + c, 5.5)),
            "{pose}: no hip from the gable's top"
        );
        assert!(
            !r.lines.iter().any(|l| {
                let (p, q) = (at(9.6, 1.0, 0.0), at(9.4, 1.0, 0.0));
                let on = |a: [f64; 3]| {
                    let (d, w) = (
                        [l.b[0] - l.a[0], l.b[1] - l.a[1]],
                        [a[0] - l.a[0], a[1] - l.a[1]],
                    );
                    let len = d[0].hypot(d[1]);
                    len > 1e-9
                        && (d[0] * w[1] - d[1] * w[0]).abs() / len <= 1e-6
                        && (d[0] * w[0] + d[1] * w[1]) / len >= -1e-6
                        && (d[0] * w[0] + d[1] * w[1]) / len <= len + 1e-6
                };
                on(p) && on(q)
            }),
            "{pose}: a line on y = 1 west of the gable"
        );
        let a = *area.get_or_insert(r.area());
        assert!(
            (r.area() - a).abs() <= 1e-6 * a,
            "{pose}: area {} for {a}",
            r.area()
        );
    }
}

/// Math, (MODEL-008, MODEL-006): the roof of
/// `a_plane_of_two_walls_that_catches_up_with_a_gables_line_goes_on_over_it_in_every_pose`
/// with its gable `(10, 0)-(10, 1)` an eave wall: 45 degrees, eave 3.5,
/// overhang 1 (eave line `x = 11`), 60 degrees from 4.5, one metre above its
/// eave, which is where its plane is over its wall line `x = 10`. Below 4.5 its
/// plane is `z = 14.5 - x`, the plane of the house wall `(10, 1)-(10, 2)` (eave
/// 4, overhang 0.5) and the bay's front; at 4.5 it turns to 60 degrees, `z =
/// 4.5 + √3·(10 - x)`, and so parts from that plane: a step on `y = 1`, and its
/// own plane over its stretch of the line `x = 10` above 4.5, `y` from `1/√3`
/// (where the south plane `z = 3.5 + √3·y` is at 4.5) to 1, a break line `1 -
/// 1/√3 = 0.422650` long. Its plane meets the south plane in the hip `y = 10 +
/// 1/√3 - x`, at 45 degrees in plan, from `(10, 1/√3)` to `(9.577350, 1)`. So
/// at `(9.9, 0.9)` the roof is that plane, `4.5 + 0.1·√3`, and at `(9.5,
/// 0.95)`, west of the hip and below `y = 1`, the south plane, `3.5 + 0.95·√3`.
/// Before, the 45 degree plane `14.5 - x` went on over all of it (4.6 and 5.0
/// there), with no break.
#[test]
fn a_wall_that_parts_from_a_plane_of_two_walls_at_its_pitch_break_keeps_its_pitch_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 1.0),
        (10.0, 2.0),
        (10.5, 2.0),
        (10.5, 4.0),
        (10.0, 4.0),
        (10.0, 5.0),
        (10.0, 8.0),
        (9.5, 8.0),
        (9.0, 8.0),
        (9.0, 8.5),
        (7.0, 8.5),
        (7.0, 8.0),
        (6.0, 8.0),
        (0.0, 8.0),
        (0.0, 6.0),
        (-3.0, 6.0),
        (-3.0, 4.0),
        (0.0, 4.0),
        (0.0, 3.0),
    ];
    let e = |p: f64, z: f64, o: f64| (eave(p, z), o);
    let defs = [
        e(60.0, 3.5, 0.0),
        (broken(45.0, 3.5, &[(4.5, 60.0)]), 1.0),
        e(45.0, 4.0, 0.5),
        e(45.0, 3.5, 0.5),
        e(45.0, 3.5, 0.5),
        (gable(), 0.8),
        e(45.0, 3.5, 0.5),
        e(60.0, 3.0, 0.8),
        e(60.0, 3.0, 0.5),
        e(45.0, 3.5, 0.01),
        e(45.0, 3.5, 0.5),
        e(45.0, 3.0, 1.5),
        e(45.0, 3.5, 1.5),
        e(45.0, 3.0, 0.01),
        e(45.0, 3.0, 1.5),
        e(45.0, 3.5, 0.5),
        e(45.0, 4.0, 0.0),
        e(60.0, 3.0, 0.5),
        e(45.0, 4.0, 1.5),
        e(30.0, 3.5, 0.0),
        e(45.0, 3.5, 0.0),
    ];
    let s3 = 3f64.sqrt();
    let mut area = None;
    for (pose, r, f, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        for ((x, y), want) in [((9.9, 0.9), 4.5 + 0.1 * s3), ((9.5, 0.95), 3.5 + 0.95 * s3)] {
            let (px, py) = f(x, y);
            let zs = heights_over(&r, px, py);
            assert!(
                zs.len() == 1 && (zs[0] - want).abs() <= 1e-6,
                "{pose}: at ({x}, {y}) faces at {zs:?} for {want}"
            );
        }
        let (a, b) = (f(10.0, 1.0 / s3), f(10.0, 1.0));
        assert!(
            has_line(&r, Break, [a.0, a.1, 4.5], [b.0, b.1, 4.5]),
            "{pose}: the break of (10, 0)-(10, 1)"
        );
        let a = *area.get_or_insert(r.area());
        assert!(
            (r.area() - a).abs() <= 1e-6 * a,
            "{pose}: area {} for {a}",
            r.area()
        );
    }
}

/// Math, (MODEL-002, decided 2026-12-20): a recess or a courtyard that
/// the overhangs leave narrower than `DRAWN_EPS` is closed, in every
/// pose. The house `[0, 8] x [0, 6]`, a notch `[3, 5] x [0, 3]` in its
/// south side; every wall 45 degrees with its eave at 3. Courtyard: the
/// notch's sides `(3, 0)-(3, 1)` and `(5, 1)-(5, 0)` have overhangs of
/// 1 and close its mouth on `x = 4`; `(3, 1)-(3, 3)` and `(5, 3)-(5,
/// 1)` have `1 - w/2` and leave a slot `w` wide between `x = 4 - w/2`
/// and `4 + w/2`; the back `(3, 3)-(4, 3)` and `(4, 3)-(5, 3)` has 0
/// and 0.1, the house 0.5. Open slot: the notch `[3, 5] x [0, 2]`, its
/// west side's overhang 1 (eave line `x = 4`), its east side's `1 - g`
/// (eave line `x = 4 + g`), the back `(3, 2)-(4, 2)` and `(4, 2)-(5,
/// 2)` with 0 and 0.1. For `w` and `g` from a micrometre to 4 mm the
/// eave outline is the rectangle `[-0.5, 8.5] x [-0.5, 6.5]`, 9 by 7,
/// with one pitch and one eave height: its hipped roof, area `63·√2`,
/// eaves `2·(9 + 7) = 32`, the ridge `9 - 7 = 2` long at `3 + 3.5`.
/// Before, from 2e-7 m on the slot was built as a recess or a courtyard
/// (eaves 35.9 or 36.8).
#[test]
fn a_recess_or_courtyard_narrower_than_drawn_eps_is_closed_in_every_pose() {
    let s2 = 2f64.sqrt();
    for w in [1e-6, 1e-4, 4e-3] {
        let pts = [
            (0.0, 0.0),
            (3.0, 0.0),
            (3.0, 1.0),
            (3.0, 3.0),
            (4.0, 3.0),
            (5.0, 3.0),
            (5.0, 1.0),
            (5.0, 0.0),
            (8.0, 0.0),
            (8.0, 6.0),
            (0.0, 6.0),
        ];
        let o = [
            0.5,
            1.0,
            1.0 - w / 2.0,
            0.0,
            0.1,
            1.0 - w / 2.0,
            1.0,
            0.5,
            0.5,
            0.5,
            0.5,
        ];
        let defs: Vec<_> = o.iter().map(|&v| (eave(45.0, 3.0), v)).collect();
        for (pose, r, _, _) in every_pose_of(&pts, &defs) {
            let r = r.unwrap_or_else(|e| panic!("courtyard {w}, {pose}: {e:?}"));
            let mut k = Case::new(format!("courtyard {w}, {pose}"));
            k.eq("area", r.area(), 63.0 * s2);
            k.len(&r, Eave, 32.0);
            k.len(&r, Ridge, 2.0);
            let mut rep = Report::default();
            rep.add(k);
            rep.finish("courtyard narrower than DRAWN_EPS");
        }
        let g = w;
        let pts = [
            (0.0, 0.0),
            (3.0, 0.0),
            (3.0, 2.0),
            (4.0, 2.0),
            (5.0, 2.0),
            (5.0, 0.0),
            (8.0, 0.0),
            (8.0, 6.0),
            (0.0, 6.0),
        ];
        let o = [0.5, 1.0, 0.0, 0.1, 1.0 - g, 0.5, 0.5, 0.5, 0.5];
        let defs: Vec<_> = o.iter().map(|&v| (eave(45.0, 3.0), v)).collect();
        for (pose, r, _, _) in every_pose_of(&pts, &defs) {
            let r = r.unwrap_or_else(|e| panic!("slot {g}, {pose}: {e:?}"));
            let mut k = Case::new(format!("slot {g}, {pose}"));
            k.eq("area", r.area(), 63.0 * s2);
            k.len(&r, Eave, 32.0);
            k.len(&r, Ridge, 2.0);
            let mut rep = Report::default();
            rep.add(k);
            rep.finish("slot narrower than DRAWN_EPS");
        }
    }
}

/// Math, (MODEL-010, decided 2026-12-20): two eaves out of parallel by
/// less than a point over the ridge between them still close in that
/// ridge, in every pose. The house `[0, 8] x [0, 6]` with its south-east
/// corner raised by `d` (or a step wall `d` long halfway along the south
/// side, which is no wall, `MODEL-021`); every wall 45 degrees, eave 3,
/// overhang 0.5. The eave outline is the rectangle `[-0.5, 8.5] x [-0.5,
/// 6.5]` to within `d`: its hipped roof has area `9·7·√2 = 63·√2`, eaves
/// `2·(9 + 7) = 32`, four hips each from an eave corner up to `3.5` above
/// it, `3.5·√3` long, and the ridge `9 - 7 = 2` long at `3 + 3.5`. The
/// south plane is out of parallel with the north one by `d / 8`, so its
/// two hips' tops are `2·d/8` apart in height: less than a point. Before,
/// for `d` from 1e-8 to 1e-7 the front closed without the ridge (the two
/// sides not parallel to `PARALLEL_EPS`, yet ending at one point), and the
/// roof had no ridge.
#[test]
fn a_ridge_between_eaves_out_of_parallel_by_less_than_a_point_is_kept_in_every_pose() {
    let s2 = 2f64.sqrt();
    let quads =
        [2e-8, 5e-8, 9e-8, 3e-7, 1e-6].map(|d| vec![(0.0, 0.0), (8.0, d), (8.0, 6.0), (0.0, 6.0)]);
    let step = vec![
        (0.0, 0.0),
        (4.0, 0.0),
        (4.0, 9e-8),
        (8.0, 9e-8),
        (8.0, 6.0),
        (0.0, 6.0),
    ];
    for pts in quads.iter().chain([&step]) {
        let defs: Vec<_> = pts.iter().map(|_| (eave(45.0, 3.0), 0.5)).collect();
        for (pose, r, _, _) in every_pose_of(pts, &defs) {
            let r = r.unwrap_or_else(|e| panic!("{pts:?}, {pose}: {e:?}"));
            let mut k = Case::new(format!("{pts:?}, {pose}"));
            k.eq("area", r.area(), 63.0 * s2);
            k.len(&r, Eave, 32.0);
            k.len(&r, Hip, 4.0 * 3.5 * 3f64.sqrt());
            k.len(&r, Ridge, 2.0);
            let mut rep = Report::default();
            rep.add(k);
            rep.finish("ridge between eaves out of parallel by less than a point");
        }
    }
}

/// Math, (MODEL-002): within `DRAWN_EPS` is the same place for any two
/// walls that face each other across open plan, in every shape of the
/// recess. House `[0, 8] x [0, 6]`, a notch `x` in `[3, 5]` in its south
/// side, every wall 45 degrees, eave 3, the house's overhangs 0.5. Jog:
/// the back `(3, 2)-(4, 2)`, `(4, 2)-(4, 2.1)`, `(4, 2.1)-(5, 2.1)`
/// without overhangs, the sides `(3, 0)-(3, 2)` and `(5, 2.1)-(5, 0)` with
/// `h` each: at `h = 1` their eave lines lie on each other on `x = 4` and
/// close the notch over its whole depth, so the eave outline is the
/// rectangle `[-0.5, 8.5] x [-0.5, 6.5]`: area `63·√2`, eaves 32, the
/// ridge `9 - 7 = 2`. Mouth: the sides `(3, 0)-(3, 1)` and `(5, 1)-(5, 0)`
/// with `h`, `(3, 1)-(3, 2)` and `(5, 2)-(5, 1)` with 0.6, the back `(3,
/// 2)-(5, 2)` with none: at `h = 1` the mouth closes on `x = 4` and leaves
/// the courtyard `[3.6, 4.4] x [1, 2]`, whose eaves run on `x = 3.6`, `x =
/// 4.4` and `y = 2`: eaves `32 + 1 + 1 + 0.8 = 34.8`. For `h` from `1 - 2
/// mm` to `1 + 0.5 mm` (the pair from 4 mm short to 1 mm past) the roof is
/// the one at `h = 1`. Before, the walls beside a back that is one line
/// were the only pair put on each other: these were built as a recess
/// (eaves 37, 37.8).
#[test]
fn a_recess_with_a_jog_or_a_facing_pair_at_its_mouth_closes_within_drawn_eps_in_every_pose() {
    let s2 = 2f64.sqrt();
    let jog = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, 2.0),
        (4.0, 2.0),
        (4.0, 2.1),
        (5.0, 2.1),
        (5.0, 0.0),
        (8.0, 0.0),
        (8.0, 6.0),
        (0.0, 6.0),
    ];
    let mouth = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, 1.0),
        (3.0, 2.0),
        (5.0, 2.0),
        (5.0, 1.0),
        (5.0, 0.0),
        (8.0, 0.0),
        (8.0, 6.0),
        (0.0, 6.0),
    ];
    let mouth_at = |h: f64| -> Vec<_> {
        [0.5, h, 0.6, 0.0, 0.6, h, 0.5, 0.5, 0.5, 0.5]
            .iter()
            .map(|&o| (eave(45.0, 3.0), o))
            .collect()
    };
    let closed = build(&mouth, &mouth_at(1.0)).unwrap();
    for h in [1.0 - 5e-7, 1.0 - 5e-4, 1.0 - 2e-3, 1.0 + 5e-4] {
        let defs: Vec<_> = [0.5, h, 0.0, 0.0, 0.0, h, 0.5, 0.5, 0.5, 0.5]
            .iter()
            .map(|&o| (eave(45.0, 3.0), o))
            .collect();
        for (pose, r, _, _) in every_pose_of(&jog, &defs) {
            let r = r.unwrap_or_else(|e| panic!("jog {h}, {pose}: {e:?}"));
            let mut k = Case::new(format!("jog {h}, {pose}"));
            k.eq("area", r.area(), 63.0 * s2);
            k.len(&r, Eave, 32.0);
            k.len(&r, Ridge, 2.0);
            let mut rep = Report::default();
            rep.add(k);
            rep.finish("back with a jog");
        }
        for (pose, r, _, _) in every_pose_of(&mouth, &mouth_at(h)) {
            let r = r.unwrap_or_else(|e| panic!("mouth {h}, {pose}: {e:?}"));
            let mut k = Case::new(format!("mouth {h}, {pose}"));
            k.eq("area", r.area(), closed.area());
            k.len(&r, Eave, 34.8);
            let mut rep = Report::default();
            rep.add(k);
            rep.finish("facing pair at the mouth");
        }
    }
}

/// Math, GAP-MATH-K2 (MODEL-008, decided 2026-12-20): a wall whose own
/// plane starts on a line at the height another plane arrives there has
/// been caught up with, and the steeper of the two ends on the line.
/// House `[0, 10] x [0, 6]`, gables without overhangs on `x = 0` and `x =
/// 10`; the south wall 45 degrees, eave 3, overhang 1: `z = 4 + y`. On
/// the north side two walls in one line: `(10, 6)-(5, 6)` at 45 degrees,
/// eave 3, overhang 1 (eave line `y = 7`, the plane `z = 10 - y`, at 4
/// over `y = 6`), and `(5, 6)-(0, 6)` at 60 degrees with no overhang and
/// its eave at 4, so its plane starts on `y = 6` at the height the plane
/// `10 - y` arrives there. The 60 degree plane ends; `10 - y` goes on
/// over its stretch too and meets the south plane in the ridge `y = 3` at
/// 7, from `x = 0` to 10. Plan: the south plane `10 x 4 = 40`, the north
/// plane `5 x 4 + 5 x 3 = 35`; area `75·√2`. With the eave a millimetre
/// lower the 60 degree plane is caught up with just above its eave (the
/// same plane `10 - y` above a sliver); a millimetre higher it is still
/// upright when the other arrives: a step, and it keeps its plane.
///
/// The edge of `10 - y` on `y = 6` at 4 over `x` in `[0, 5]` lies on the
/// top of the 60 degree wall, upright up to 4 and without a face: the
/// plane's lower edge on an upright face, an eave (MODEL-008, second
/// case). Eaves: the south `y = -1` 10, the north `y = 7` over `x` in
/// `[5, 10]` 5, and that edge 5: 20, as on both sides of the tie (a
/// millimetre lower the eave of the sliver, a millimetre higher that of
/// the 60 degree plane).
#[test]
fn a_plane_that_starts_on_a_line_at_the_height_another_arrives_is_caught_up_with_in_every_pose() {
    let pts = [(0.0, 0.0), (10.0, 0.0), (10.0, 6.0), (5.0, 6.0), (0.0, 6.0)];
    let defs = [
        (eave(45.0, 3.0), 1.0),
        (gable(), 0.0),
        (eave(45.0, 3.0), 1.0),
        (eave(60.0, 4.0), 0.0),
        (gable(), 0.0),
    ];
    let s2 = 2f64.sqrt();
    for (pose, r, f, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let mut k = Case::new(pose.clone());
        k.eq("area", r.area(), 75.0 * s2);
        k.len(&r, Ridge, 10.0);
        k.len(&r, Eave, 20.0);
        let mut rep = Report::default();
        rep.add(k);
        rep.finish("a plane that starts at the height another arrives");
        let (c, d) = (f(0.0, 6.0), f(5.0, 6.0));
        assert!(
            has_line(&r, Eave, [c.0, c.1, 4.0], [d.0, d.1, 4.0]),
            "{pose}: the eave on the top of the 60 degree wall"
        );
        let (a, b) = (f(0.0, 3.0), f(10.0, 3.0));
        assert!(
            has_line(&r, Ridge, [a.0, a.1, 7.0], [b.0, b.1, 7.0]),
            "{pose}: the ridge on y = 3"
        );
        for (x, y) in [(2.5, 4.5), (2.5, 5.9)] {
            let (px, py) = f(x, y);
            let zs = heights_over(&r, px, py);
            assert!(
                zs.len() == 1 && (zs[0] - (10.0 - y)).abs() <= 1e-6,
                "{pose}: at ({x}, {y}) faces at {zs:?}"
            );
        }
    }
}

/// Math (mutant N15, the check `o.met` in `closing`): a house `[0, 8] x
/// [0, 6]` with a chamber `[3, 5] x [1, 2]` behind a tongue `[3.1, 5] x
/// [0, 1]` across its mouth; the house walls 30 degrees, eave 3, no
/// overhang. What is roofed twice, by the reviewer's hand derivation:
/// wall 1's plane (`(3, 0)-(3, 2)`, 45 degrees, eave 3) under the south
/// plane between `y = 1.616` and 2, 0.2904, and under the strip of wall
/// 2 (`(3, 2)-(5, 2)`, 75 degrees, eave 3.5, overhang 0.5), 0.1076 and
/// 0.0831: 0.4812 in every pose. Without the check nothing was roofed
/// twice. The area (56.3787 as built) is not pinned: over the chamber
/// the south plane starts on `y = 1.5` at 3.866, above wall 2's own
/// plane there, an edge that is no line (to be decided).
#[test]
fn a_wall_facing_the_back_of_a_notch_across_a_tongue_keeps_what_lies_under_it_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, 2.0),
        (5.0, 2.0),
        (5.0, 1.0),
        (3.1, 1.0),
        (3.1, 0.0),
        (8.0, 0.0),
        (8.0, 6.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(30.0, 3.0), 0.0),
        (eave(45.0, 3.0), 0.0),
        (eave(75.0, 3.5), 0.5),
        (eave(45.0, 3.5), 0.3),
        (eave(30.0, 3.5), 0.5),
        (eave(60.0, 4.0), 0.0),
        (eave(30.0, 3.0), 0.0),
        (eave(30.0, 3.0), 0.0),
        (eave(30.0, 3.0), 0.0),
        (eave(30.0, 3.0), 0.0),
    ];
    for (pose, r, _, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        assert!(
            (r.under_overhangs - (0.2904 + 0.1076 + 0.0831)).abs() <= 1e-4,
            "{pose}: roofed twice {}",
            r.under_overhangs
        );
    }
}

/// Math (mutant N12, the check `!has_face(&below, g)` in `closing`): a
/// house `[0, 8] x [0, 6]`, 45 degrees, eave 3.5, overhang 0.8, with a
/// notch `[2, 3.5] x [0, 0.5]` in its south side whose west side is two
/// walls of other eaves and pitches. It is built in every pose; without
/// the check it was refused. Only that is pinned: the figures (103.4575
/// as built) are not derived, and wall 2's plane starts on `x = 2`
/// between `y = 0.866` and 1.116, off its own wall `y` 0.375 to 0.5 (to
/// be decided).
#[test]
fn a_notch_whose_side_is_two_walls_of_other_eaves_is_built_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (2.0, 0.0),
        (2.0, 0.375),
        (2.0, 0.5),
        (3.5, 0.5),
        (3.5, 0.0),
        (8.0, 0.0),
        (8.0, 6.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(45.0, 3.5), 0.8),
        (eave(45.0, 4.0), 0.5),
        (eave(30.0, 3.5), 0.25),
        (eave(30.0, 3.0), 0.5),
        (eave(45.0, 3.5), 1.25),
        (eave(45.0, 3.5), 0.8),
        (eave(45.0, 3.5), 0.8),
        (eave(45.0, 3.5), 0.8),
        (eave(45.0, 3.5), 0.8),
    ];
    for (pose, r, _, _) in every_pose_of(&pts, &defs) {
        assert!(r.is_ok(), "{pose}: {:?}", r.err());
    }
}

/// Code (the checks of `grows` taken out of `keeps` and `woken`): a notch
/// whose two sides are gables, upright for good, and whose overhangs just
/// close it. House `[0, 8] x [0, 6]`, 45 degrees, eave 3, overhang 0.5;
/// the notch `[3, 5] x [0, 2]`, its sides `(3, 0)-(3, 2)` and `(5, 2)-(5,
/// 0)` gables with overhangs of 1, its back `(3, 2)-(5, 2)` an eave wall
/// without one. The sides' overhangs lie on each other on `x = 4` and
/// close the notch (MODEL-002): the eave outline is the rectangle `[-0.5,
/// 8.5] x [-0.5, 6.5]` and the roof is its hipped roof, area `63·√2`,
/// eaves `2·(9 + 7) = 32`, the ridge `9 - 7 = 2`, in every pose.
#[test]
fn a_notch_whose_gable_sides_just_close_it_is_roofed_over_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, 2.0),
        (5.0, 2.0),
        (5.0, 0.0),
        (8.0, 0.0),
        (8.0, 6.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(45.0, 3.0), 0.5),
        (gable(), 1.0),
        (eave(45.0, 3.0), 0.0),
        (gable(), 1.0),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 3.0), 0.5),
    ];
    for (pose, r, _, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let mut k = Case::new(pose.clone());
        k.eq("area", r.area(), 63.0 * 2f64.sqrt());
        k.len(&r, Eave, 32.0);
        k.len(&r, Ridge, 2.0);
        let mut rep = Report::default();
        rep.add(k);
        rep.finish("gable sides that just close a notch");
    }
}

/// A silently wrong roof is refused by name or built right (MODEL-017).
/// Plate 4/1/186 of the generated plates: a house `[0, 10] x [0, 6]` with
/// a bay `[-0.4, 0] x [2, 4]` on its west side, every wall 45 degrees with
/// its plane at 6 on its wall line; the bay's north side `(0, 4)-(-0.4,
/// 4)` has an overhang of 3, the west walls `(0, 6)-(0, 5)` 0.4 and
/// `(0, 5)-(0, 4)` none. Inside the walls the roof is the walls' roof: at
/// `(-0.2, 3.9)`, 0.1 from the bay's north wall and farther from every
/// other, `6 + 0.1 = 6.1`; at `(0.05, 5.5)`, 0.05 from the wall `(0, 6)-
/// (0, 5)`, `6 + 0.05 = 6.05`. The roof on which no wall stands back for
/// the short wall gave neither wall a face and carried the bay's west
/// plane (6.2) and the north plane `12 - y` (6.5) there: above the two
/// walls' own planes over their wall lines, which was asked only of a
/// wall with a face of its own.
#[test]
fn a_roof_above_the_own_plane_of_a_wall_without_a_face_is_refused_by_name_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 6.0),
        (8.0, 6.0),
        (0.0, 6.0),
        (0.0, 5.0),
        (0.0, 4.0),
        (-0.4, 4.0),
        (-0.4, 2.0),
        (0.0, 2.0),
    ];
    let over = [1.5, 0.0, 3.0, 1.0, 0.4, 0.0, 3.0, 0.0, 0.25, 1.5];
    for (pose, r, g, _) in every_pose(&pts, &over) {
        match r {
            Ok(r) => {
                for (x, y, want) in [(-0.2, 3.9, 6.1), (0.05, 5.5, 6.05)] {
                    let (px, py) = g(x, y);
                    let z = height_at(&r, px, py);
                    assert!(
                        z.is_some_and(|z| (z - want).abs() < 1e-6),
                        "{pose}: at ({x}, {y}) {z:?}, want {want}"
                    );
                }
            }
            Err(tectora_roof::RoofError::NotCovered(_)) => {}
            Err(e) => panic!("{pose}: {e:?}"),
        }
    }
}

/// A lower wall's own roof lies under an overhang that passes it wherever
/// that overhang's face covers it (MODEL-017, reading B). Mixed roof
/// 2/22/3807: the wall `(8, 6)-(6, 6)` (45 degrees, eave 3, overhang 0.5,
/// plane `9.5 - y`) is beside `(6, 6)-(6, 7)` (30 degrees, eave 3.5,
/// overhang 2.5, eave line `x = 8.5`, one plane with `(8, 0)-(8, 1)`),
/// whose overhang passes the whole of its eave line. That plane's face
/// has its edge on `x = 8` up to the step `y = 6.4` and on `x = 8.5`
/// beyond; the lower wall's strip `y` in `[6.4, 6.5]` east of the hip `y
/// = 7.5 - (8.5 - x)·tan 30` with the plane of `(6, 7)-(3, 7)` lies under
/// it too: the quadrilateral `(8.5 - 1.1·√3, 6.4) (8, 6.4) (8, 6.5) (8.5 -
/// √3, 6.5)`, a trapezoid 0.1 high with sides `1.1·√3 - 0.5` on `y = 6.4`
/// and `√3 - 0.5` on `y = 6.5`: plan `0.1·(2.1·√3 - 1)/2 = 0.131865`.
/// Reading A left it out (99.5236, roofed twice
/// 4.4502); now `99.5236 + 0.131865·√2 = 99.7101`, roofed twice `4.4502 +
/// 0.1319 = 4.5821`, and the lower face's eave on `y = 6.5` from `x =
/// 8.5 - √3` to 8 adds to the eaves (44.7040), in every pose.
#[test]
fn a_lower_walls_own_strip_lies_under_the_overhang_that_passes_it_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (2.0, 0.0),
        (8.0, 0.0),
        (8.0, 1.0),
        (8.25, 1.0),
        (8.25, 1.5),
        (8.0, 1.5),
        (8.0, 6.0),
        (6.0, 6.0),
        (6.0, 7.0),
        (3.0, 7.0),
        (3.0, 6.0),
        (0.0, 6.0),
        (0.0, 5.5),
        (-0.5, 5.5),
        (-0.5, 3.5),
        (0.0, 3.5),
    ];
    let d = [
        (60.0, 3.0, 2.5),
        (30.0, 4.0, 0.01),
        (30.0, 3.5, 0.5),
        (45.0, 3.5, 0.5),
        (45.0, 3.5, 1.5),
        (45.0, 3.5, 0.0),
        (45.0, 3.5, 0.0),
        (45.0, 3.0, 0.5),
        (30.0, 3.5, 2.5),
        (45.0, 3.5, 0.5),
        (30.0, 3.5, 0.3),
        (45.0, 4.0, 2.5),
        (45.0, 3.5, 0.0),
        (45.0, 3.0, 0.01),
        (30.0, 3.5, 1.5),
        (45.0, 3.0, 0.0),
        (30.0, 3.5, 0.0),
    ];
    let defs: Vec<(Profile, f64)> = d.iter().map(|&(p, e, o)| (eave(p, e), o)).collect();
    let strip = 0.1 * ((1.1 * 3f64.sqrt() - 0.5) + (3f64.sqrt() - 0.5)) / 2.0;
    assert!((strip - 0.131865).abs() < 1e-6, "{strip}");
    for (pose, r, _, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        assert!(
            (r.area() - 99.7101).abs() < 1e-4,
            "{pose}: area {}",
            r.area()
        );
        assert!(
            (r.under_overhangs - 4.5821).abs() < 1e-4,
            "{pose}: under {}",
            r.under_overhangs
        );
        let eaves = r.length(tectora_roof::LineKind::Eave);
        assert!((eaves - 44.7040).abs() < 1e-4, "{pose}: eaves {eaves}");
    }
}

/// How many faces of the roof lie over `p` in plan.
fn layers_at(r: &Roof, p: (f64, f64)) -> usize {
    let over = |f: &&tectora_roof::Face| {
        let q = &f.polygon;
        (0..q.len()).fold(false, |inside, i| {
            let (a, b) = (q[i], q[(i + 1) % q.len()]);
            let crosses = (a[1] > p.1) != (b[1] > p.1)
                && p.0 < a[0] + (p.1 - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            inside != crosses
        })
    };
    r.faces.iter().filter(over).count()
}

/// What the sweep has too much in one place does not make up for a roof it
/// lacks in another (`MODEL-017`): plates at 45 degrees with all wall lines at
/// 6, where the overhang of a wall with a lower eave goes on under that of the
/// wall it meets at an inside corner, as far as it is the lower of the two.
///
/// Plate 4/9/1453, at `(6, 6)`: `z = 12 - x` of the wall `(6, 6)-(6, 7.5)`, eave
/// 3, under `z = 12 - y` of the wall `(8, 6)-(6, 6)`, eave 3.75, up to the end
/// `x = 8` of that wall: the triangle `(6, 6) (8, 8) (8, 6)`, 2 m² of plan, has
/// two roofs, the sweep's one. The definition's roof: the eave outline in
/// strips along x is `4.75 · 0.75 + 10.75 · 2.5 + 13 · 2.5 + 12.65 · 1.5 +
/// 10.25 · 1.5 + 12 + 9 · 3 + 4.5 · 0.5 = 138.5375`; twice, in the same order
/// round the walls, `0.06875 + 1.125 + 0.2 + 1 + 0.21875 + 0.03125 + 2.5 + 1 =
/// 6.14375`: 144.68125·√2 = 204.610186. The sweep has 2.25 m² more of it twice
/// on the south side and none of the triangle, 6.39375.
///
/// On 0/9/1703 and 0/1/4835 the same piece is missing in the notch, 0.05 wide
/// and `(0.2 + 0.25)/2` deep to the diagonal of the inside corner, 0.01125. The sweep has
/// 0.0005 too much elsewhere on the one and 0.375 on the other: one answer.
///
/// `roof()` gives the definition's roof on all three, though the sweep has faces
/// that it lacks: only a piece of an overhang that rule 2 drops leaves it
/// undecided, and it leaves nothing bare (refused until 2026-12-24).
#[test]
fn a_roof_lacking_in_one_place_is_not_made_up_for_in_another_in_every_pose() {
    let plate_1453 = (
        vec![
            (0.0, 0.0),
            (0.25, 0.0),
            (0.5, 0.0),
            (0.5, -0.75),
            (3.5, -0.75),
            (3.5, 0.0),
            (8.0, 0.0),
            (8.0, 2.0),
            (8.4, 2.0),
            (8.4, 2.5),
            (8.0, 2.5),
            (8.0, 6.0),
            (6.0, 6.0),
            (6.0, 7.5),
            (5.5, 7.5),
            (5.5, 6.0),
            (4.5, 6.0),
            (0.0, 6.0),
            (0.0, 5.5),
            (-1.5, 5.5),
            (-1.5, 5.0),
            (0.0, 5.0),
        ],
        vec![
            0.5, 0.4, 0.25, 3.0, 1.5, 3.0, 3.0, 0.5, 2.25, 1.0, 0.25, 2.25, 3.0, 2.0, 1.0, 1.5,
            3.0, 0.0, 0.5, 2.25, 0.0, 2.0,
        ],
    );
    let plate_1703 = (
        vec![
            (0.0, 0.0),
            (0.5, 0.0),
            (0.5, -3.0),
            (1.0, -3.0),
            (1.0, 0.0),
            (6.0, 0.0),
            (6.0, 0.5),
            (9.0, 0.5),
            (9.0, 3.5),
            (6.0, 3.5),
            (6.0, 4.5),
            (6.0, 8.0),
            (5.75, 8.0),
            (5.5, 8.0),
            (5.5, 8.5),
            (2.5, 8.5),
            (2.5, 8.0),
            (0.0, 8.0),
            (0.0, 6.0),
        ],
        vec![
            0.0, 0.0, 0.5, 0.3, 0.5, 0.8, 0.8, 0.01, 0.5, 0.8, 0.3, 0.5, 0.01, 0.3, 0.0, 0.3, 1.5,
            0.3, 0.8,
        ],
    );
    let plate_4835 = (
        vec![
            (0.0, 0.0),
            (0.5, 0.0),
            (0.5, -0.5),
            (3.5, -0.5),
            (3.5, 0.0),
            (10.0, 0.0),
            (10.0, 8.0),
            (9.75, 8.0),
            (9.5, 8.0),
            (9.5, 8.5),
            (7.5, 8.5),
            (7.5, 8.0),
            (6.5, 8.0),
            (0.0, 8.0),
            (0.0, 7.0),
            (-3.0, 7.0),
            (-3.0, 6.5),
            (0.0, 6.5),
            (0.0, 5.5),
        ],
        vec![
            0.5, 1.5, 0.5, 0.8, 0.8, 1.5, 0.5, 0.0, 0.3, 1.5, 0.5, 1.5, 0.0, 1.5, 0.8, 0.01, 1.5,
            0.0, 0.5,
        ],
    );
    let once = 4.75 * 0.75 + 23.75 * 2.5 + 22.9 * 1.5 + 12.0 + 27.0 + 2.25;
    let twice = 0.06875 + 1.125 + 0.2 + 1.0 + 0.21875 + 0.03125 + 2.5 + 1.0;
    let direct = |w: &[Wall]| roof_with(w, Path::Undecided);
    let swept = |w: &[Wall]| roof_with(w, Path::Sweep);
    for ((pts, over), at) in [
        (plate_1453, (7.5, 6.5)),
        (plate_1703, (5.78, 8.4)),
        (plate_4835, (9.77, 8.4)),
    ] {
        let defs: Vec<_> = over.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect();
        let given = every_pose(&pts, &over);
        for (pose, r, f, _) in (every_pose_by(&pts, &defs, &direct).into_iter()).chain(given) {
            let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
            assert_eq!(layers_at(&r, f(at.0, at.1)), 2, "{pose} at {at:?}");
            if pts.len() == 22 {
                let area = (once + twice) * 2f64.sqrt();
                assert!((r.area() - area).abs() < 1e-6, "{pose}: {}", r.area());
                assert!((r.under_overhangs - twice).abs() < 1e-6, "{pose}");
            }
        }
        for (pose, r, f, _) in every_pose_by(&pts, &defs, &swept) {
            let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
            assert_eq!(layers_at(&r, f(at.0, at.1)), 1, "{pose} at {at:?}");
        }
    }
}

/// Plate 4/3/610 stays right where a lower wall's own strip lies under the
/// overhang that passes it (MODEL-017): the roof with the house wall
/// `(3.5, 6)-(0, 6)` standing back for the short wall `(0, 6)-(0, 5.5)`
/// has more plan roofed twice now, but carries the plane `12 - y` of
/// that wall over the short wall's line, 6.418 at `(0.028, 5.582)`, where
/// the walls' roof is `6 + 0.028` (the short wall, 0.028 away, is the
/// nearest). The short wall is passed by the overhang of `(0, 5.5)-
/// (-1.5, 5.5)` (eave 5.25 over its 5); a roof chosen for its plan roofed
/// twice is asked the bound of its own plane over its wall line for such
/// a wall too.
///
/// `roof()` gives the definition's roof (`MODEL-017`): the sweep has 1.20375 m²
/// roofed twice, the definition 1.77375. In the notch the wall `(2, 0)-(2, 0.4)`
/// (overhang 1) and the south wall beside it (0.4) run past its line where the back
/// (eave 4.5, overhang 1.5) is roof too: the triangle `(2, 0.4) (2, -0.4) (2.8,
/// -0.4)`, 0.32 m², where the sweep has only one of the two. The other side of the
/// notch `0.4 · 0.4 + 0.4²/2 = 0.24`; at the bay in the north `0.5 · 0.5` west of it
/// and `0.5 · 0.4 - 0.4²/2 = 0.12` east; at the bay in the west `0.75 - 0.75²/2 =
/// 0.46875` north of it and `0.5 - 0.5²/2 = 0.375` south. The eave outline in strips
/// along x: `0.5 · 2.25 + 4 · 6.9 + 2 · 0.7 + 2 · 7.05 + 7.4 + 3 · 7.15 = 73.075`.
/// `(73.075 + 1.77375)·√2 = 105.852117`. Until 2026-12-24 the plate was refused.
#[test]
fn a_wall_does_not_stand_back_for_a_short_wall_whose_plane_it_would_cover_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (2.0, 0.0),
        (2.0, 0.4),
        (4.0, 0.4),
        (4.0, 0.0),
        (5.0, 0.0),
        (6.0, 0.0),
        (6.0, 6.0),
        (5.5, 6.0),
        (5.5, 6.25),
        (4.5, 6.25),
        (4.5, 6.0),
        (3.5, 6.0),
        (0.0, 6.0),
        (0.0, 5.5),
        (-1.5, 5.5),
        (-1.5, 4.5),
        (0.0, 4.5),
    ];
    let over = [
        0.4, 1.0, 1.5, 0.4, 0.4, 0.75, 3.0, 0.4, 0.5, 0.4, 1.5, 0.0, 0.5, 1.0, 0.75, 0.0, 0.5, 1.0,
    ];
    let defs: Vec<_> = over.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect();
    let outline = 0.5 * 2.25 + 4.0 * 6.9 + 2.0 * 0.7 + 2.0 * 7.05 + 7.4 + 3.0 * 7.15;
    let twice = 0.32 + 0.24 + 0.25 + 0.12 + 0.46875 + 0.375;
    for (pose, r, _, _) in every_pose(&pts, &over) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let area = (outline + twice) * 2f64.sqrt();
        assert!((r.area() - area).abs() < 1e-6, "{pose}: {}", r.area());
        assert!((r.under_overhangs - twice).abs() < 1e-6, "{pose}");
    }
    let sweep = |ws: &[tectora_roof::Wall]| roof_with(ws, Path::Sweep);
    for (pose, r, g, _) in every_pose_by(&pts, &defs, &sweep) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let (px, py) = g(0.028, 5.582);
        let z = height_at(&r, px, py);
        assert!(
            z.is_some_and(|z| (z - 6.028).abs() < 1e-6),
            "{pose}: at (0.028, 5.582) {z:?}, want 6.028"
        );
    }
}

/// Mixed roof 2/21/4393: a house `[0, 10] x [0, 6]` with a bay `[10, 10.75]
/// x [0.5, 1.5]` on its east side. The bay's south wall `(10, 0.5)-(10.75,
/// 0.5)` (60 degrees, eave 3, overhang 0.5, eave line `y = 0`, plane `3 +
/// √3·y`) meets the house pieces `(10, 0)-(10, 0.25)` (a gable, overhang
/// 0.5) and `(10, 0.25)-(10, 0.5)` (45 degrees, eave 4, overhang 0.5) at an
/// inside corner, and runs in under the verge of the gable and the overhang
/// beside it to the wall line `x = 10` (MODEL-017), up to its hip with the
/// house's south plane `3.5 + tan 30·(y + 0.5)` at `√3·y - y/√3 = 0.5·(1 +
/// 1/√3)`, `y = 0.25·(√3 + 1) = 0.6830`, `z = 4.1830`. Roofed twice over
/// `x` in `[10, 10.5]`: under the plane `3.5 + √3·y` of the south wall `(3,
/// 0)-(10, 0)` carried over the gable for `y` in `[0, 0.25]`, 0.125, and
/// under the house's south plane for `y` in `[0.5, 0.6830]`, `0.5·(0.6830 -
/// 0.5)`: together `0.125·√3 = 0.216506`. The roof on which the bay's wall
/// stands back for the short wall beside it is chosen whatever the roof is
/// above a passed wall's plane at another wall, where the roof on which no
/// wall stands back is above it as well; the whole roof is the review's
/// 104.6206 m². It was refused that choice (104.0819 m², nothing twice) by
/// the place `(10.75, 1.5)-(10, 1.5)` at z 4.3747 over its own 4.3661,
/// which the roof without the choice has too.
#[test]
fn a_wall_stands_back_for_a_short_wall_whatever_a_defect_at_another_wall_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (3.0, 0.0),
        (10.0, 0.0),
        (10.0, 0.25),
        (10.0, 0.5),
        (10.75, 0.5),
        (10.75, 1.5),
        (10.0, 1.5),
        (10.0, 2.5),
        (10.0, 6.0),
        (8.0, 6.0),
        (0.0, 6.0),
        (0.0, 3.0),
    ];
    let d = |p: f64, e: f64, o: f64| (eave(p, e), o);
    let defs = [
        d(30.0, 3.5, 0.5),
        d(60.0, 3.5, 0.0),
        (gable(), 0.5),
        d(45.0, 4.0, 0.5),
        d(60.0, 3.0, 0.5),
        d(60.0, 3.5, 0.5),
        d(30.0, 3.5, 1.5),
        d(45.0, 3.5, 1.5),
        d(60.0, 4.0, 2.5),
        d(30.0, 3.5, 0.5),
        d(30.0, 3.5, 0.8),
        d(45.0, 4.0, 0.5),
        d(45.0, 3.5, 0.3),
    ];
    let y = 0.25 * (3f64.sqrt() + 1.0);
    let twice = 0.125 * 3f64.sqrt();
    for (pose, r, f, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        assert!(
            (r.area() - 104.6206).abs() < 1e-4,
            "{pose}: area {}",
            r.area()
        );
        assert!(
            (r.under_overhangs - twice).abs() < 1e-6,
            "{pose}: roofed twice {}",
            r.under_overhangs
        );
        let (pa, pb) = (f(10.0, 0.0), f(10.0, y));
        assert!(
            covered(
                &r,
                WallValley,
                [pa.0, pa.1, 3.0],
                [pb.0, pb.1, 3.0 + 3f64.sqrt() * y]
            ),
            "{pose}: the bay's south plane does not run to the house wall"
        );
    }
}

/// Two eaves at 45 degrees from height 0 whose walls run `2·θ` apart, gables
/// at `x = 0` and `x = 20` (`MODEL-010`): the planes meet over the line that
/// halves the angle, from `(0, 10 / (1 + s))` in direction `θ`, where `z =
/// y`. It rises `sin θ` of its plan length, whatever the walls' heights; with
/// `sin θ = g` its plan is `20 / cos θ` long and it is `√(1 + g²)` times
/// that. Below 5 % it is a ridge, from 5 % on a hip, in every pose.
#[test]
fn a_line_that_rises_five_per_cent_is_a_hip_and_just_below_a_ridge_in_every_pose() {
    for (g, ridge) in [
        (0.03, true),
        (0.0499, true),
        (0.05 - 1e-5, true),
        (0.05, false),
        (0.05 + 1e-5, false),
        (0.0501, false),
    ] {
        let theta = f64::asin(g);
        let pts = [
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 10.0 + 20.0 * (2.0 * theta).tan()),
            (0.0, 10.0),
        ];
        let up = (eave(45.0, 0.0), 0.0);
        let defs = [up.clone(), (gable(), 0.0), up, (gable(), 0.0)];
        let len = 20.0 / theta.cos() * (1.0 + g * g).sqrt();
        for (pose, r, _, _) in every_pose_of(&pts, &defs) {
            let r = r.unwrap_or_else(|e| panic!("{g}, {pose}: {e:?}"));
            let want = if ridge { [len, 0.0] } else { [0.0, len] };
            for (got, want) in [r.length(Ridge), r.length(Hip)].iter().zip(want) {
                assert!((got - want).abs() <= 1e-6, "{g}, {pose}: {got}, not {want}");
            }
        }
    }
}

/// Two eaves at height 0 whose walls run `t` apart, the south one along `x`,
/// with planes at `p` and `q` degrees, gables at `x = 0` and `x = 20`
/// (`MODEL-010`). The planes meet where the distances from the two walls are
/// as `tan q` to `tan p`: a line at `φ` to the south wall with `tan φ = tan q
/// sin t / (tan p + tan q cos t)`, and `t - φ` to the north one. It is a ridge
/// while both are below `asin 0.05`, whatever the pitch: at 60 degrees it then
/// rises up to 8.7 %. Its plan is `20 / cos φ`, its rise `tan p sin φ` of that.
#[test]
fn a_ridge_runs_along_both_its_walls_whatever_the_pitch_in_every_pose() {
    let limit = f64::asin(0.05);
    let near = 1e-5;
    let mut cases = Vec::new();
    for pitch in [5.0, 20.0, 60.0] {
        cases.push((pitch, pitch, 2.0 * (limit - near), true));
        cases.push((pitch, pitch, 2.0 * (limit + near), false));
    }
    // Nearer to the wall with the steeper plane: at 3.5 degrees it is 2.62
    // off the other, at 4 it is 3.0, though 1.0 off the steeper one's.
    cases.push((30.0, 60.0, 3.5f64.to_radians(), true));
    cases.push((30.0, 60.0, 4.0f64.to_radians(), false));
    cases.push((60.0, 30.0, 4.0f64.to_radians(), false));
    for (p, q, t, ridge) in cases {
        let (tp, tq) = (tan(p), tan(q));
        let phi = (tq * t.sin() / (tp + tq * t.cos())).atan();
        let grade = tp * phi.sin();
        let len = 20.0 / phi.cos() * (1.0 + grade * grade).sqrt();
        let pts = [
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 10.0 + 20.0 * t.tan()),
            (0.0, 10.0),
        ];
        let defs = [
            (eave(p, 0.0), 0.0),
            (gable(), 0.0),
            (eave(q, 0.0), 0.0),
            (gable(), 0.0),
        ];
        for (pose, r, _, _) in every_pose_of(&pts, &defs) {
            let name = format!("{p} and {q} degrees, {t} apart, {pose}");
            let r = r.unwrap_or_else(|e| panic!("{name}: {e:?}"));
            let want = if ridge { [len, 0.0] } else { [0.0, len] };
            for (got, want) in [r.length(Ridge), r.length(Hip)].iter().zip(want) {
                assert!((got - want).abs() <= 1e-6, "{name}: {got}, not {want}");
            }
        }
    }
}

/// An L house, `12 x 6` with a wing `4 x 4` on its north, one pitch and one
/// eave height, no overhang (`MODEL-010`). The ridges are 6 (`y = 3`) and 4
/// (`x = 2`), and from the lower one's end `(2, 4)` a hip goes up to the higher
/// one's at `(3, 3)`, square in plan between the west and the north eave as
/// every other. The hips are 3, 3, 3, 2, 2 and 1 along `x`, 14, the valley 2,
/// each `√(2 + tan² p)` long for one of these: at 3 degrees hips 19.8126. A
/// hip that rises less than 5 %, as all of them do below 4.05 degrees, is a hip.
#[test]
fn an_l_house_has_the_same_hips_and_ridges_at_every_pitch() {
    let pts = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 6.0),
        (4.0, 6.0),
        (4.0, 10.0),
        (0.0, 10.0),
    ];
    for pitch in [3.0, 4.0, 5.0, 30.0] {
        let per = (2.0 + tan(pitch) * tan(pitch)).sqrt();
        for (pose, r, _, _) in every_pose_of(&pts, &vec![(eave(pitch, 3.0), 0.0); 6]) {
            let r = r.unwrap_or_else(|e| panic!("{pitch}, {pose}: {e:?}"));
            for (kind, want) in [(Hip, 14.0 * per), (Valley, 2.0 * per), (Ridge, 10.0)] {
                let got = r.length(kind);
                assert!(
                    (got - want).abs() <= 1e-6,
                    "{pitch}, {pose}: {kind:?} {got}, by hand {want}"
                );
            }
        }
    }
}

/// MODEL-017: a bay `[-0.25, 0] x [5, 5.5]` before the west wall of a house of
/// 6 x 6 m, between two pieces of that wall whose overhangs of 0.8 have their
/// eaves at 3.497 (south of `y = 5`) and at 3.5 (north of `y = 5.5`). The bay's
/// own west wall has 45 degrees from an eave at 3.001 on `x = -1.05`, its south
/// wall 60 degrees from an eave at 3 on `y = 5`. Both are 0.5 m below the two
/// overhangs, and their roof runs under them to the house wall `x = 0`.
///
/// By hand, with the bay's planes `3 + √3 (y - 5)` and `3.001 + x + 1.05` and
/// the house's north plane `3 + 6.5 - y`:
///
/// - the south plane reaches the north plane at
///   `y1 = (6.5 + 5 √3) / (1 + √3) = 5.5490`, and the hip between the bay's
///   planes, `y = 5 + (0.001 + x + 1.05) / √3`, does so at `x1 = -0.1000`;
/// - so the south plane has the plan between `y = 5` and the hip from
///   `x = -1.05` to `x1` and up to `y1` from there to the wall, 0.31598 m², at
///   60 degrees 0.63196 m²;
/// - the west plane has the plan `(-1.05, 5.0006)`, `(x1, y1)`,
///   `(-0.351, 5.8)`, `(-1.05, 5.8)` (5.8 is the verge of the bay's gable, and
///   at -0.351 the north plane is as high as it), 0.46742 m², at 45 degrees
///   0.66103 m².
///
/// The overhangs are laid over the bay by their eave heights. The south plane
/// comes in under the edge of the one at 3.497 as far as `y = 5.1449`; what of
/// it lies beyond, under the one at 3.5, has no edge of that overhang over it
/// and was cut off, with 0.3637 m² of roof (generated roof 3/21/2408, math
/// review own-core-86, MATH-002).
#[test]
fn a_plane_goes_on_from_under_one_overhang_to_the_next_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (1.0, 0.0),
        (2.0, 0.0),
        (2.0, 0.75),
        (4.0, 0.75),
        (4.0, 0.0),
        (5.0, 0.0),
        (6.0, 0.0),
        (6.0, 2.0),
        (6.0, 6.0),
        (0.0, 6.0),
        (0.0, 5.5),
        (-0.25, 5.5),
        (-0.25, 5.0),
        (0.0, 5.0),
        (0.0, 4.0),
    ];
    let defs = [
        (eave(60.0, 3.006), 0.5),
        (eave(60.0, 3.0), 0.5),
        (broken(60.0, 3.006, &[(3.406, 70.0)]), 0.3),
        (eave(30.0, 3.004), 0.8),
        (eave(45.0, 3.0), 0.0),
        (eave(60.0, 2.997), 0.5),
        (gable(), 0.5),
        (gable(), 0.5),
        (broken(30.0, 3.5, &[(4.7, 70.0)]), 1.0),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 3.5), 0.8),
        (gable(), 0.3),
        (eave(45.0, 3.001), 0.8),
        (broken(60.0, 3.0, &[(4.2, 70.0)]), 0.0),
        (eave(45.0, 3.497), 0.8),
        (eave(30.0, 3.001), 1.5),
    ];
    let root = 3f64.sqrt();
    let y1 = (6.5 + 5.0 * root) / (1.0 + root);
    let x1 = root * (y1 - 5.0) - 1.051;
    let foot = 0.001 / root;
    let south = (x1 + 1.05) * (foot + y1 - 5.0) / 2.0 - x1 * (y1 - 5.0);
    let corners = [(-1.05, 5.0 + foot), (x1, y1), (-0.351, 5.8), (-1.05, 5.8)];
    let west = 0.5
        * (0..4)
            .map(|i| {
                let (a, b) = (corners[i], corners[(i + 1) % 4]);
                a.0 * b.1 - b.0 * a.1
            })
            .sum::<f64>();
    let by_hand = [south * 2.0, west * 2f64.sqrt()];
    for (got, rounded) in by_hand.iter().zip([0.63196, 0.66103]) {
        assert!((got - rounded).abs() < 1e-5, "{got}, not {rounded}");
    }
    for (pose, r, f, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        // The faces that start on the bay's two eave lines.
        for (at, want) in [((-0.5, 5.0), by_hand[0]), ((-1.05, 5.4), by_hand[1])] {
            let at = f(at.0, at.1);
            let starts_there = |face: &&tectora_roof::Face| {
                let p = &face.polygon;
                (0..p.len()).any(|i| {
                    let (a, b) = (p[i], p[(i + 1) % p.len()]);
                    let (a, b) = (V2::new(a[0], a[1]), V2::new(b[0], b[1]));
                    let q = V2::new(at.0, at.1);
                    (q - a).len() + (b - q).len() < (b - a).len() + 1e-9
                })
            };
            let got: f64 = (r.faces.iter().filter(starts_there)).map(|f| f.area).sum();
            assert!((got - want).abs() < 1e-6, "{pose}: {got}, by hand {want}");
        }
    }
}

/// MODEL-017: what has come in under one overhang does not go on under the
/// overhang of an eave at its own height. All planes have 45 degrees. The front
/// `y = 1`, `x` in `[6, 7]`, has its eave at 4 and an overhang of 2, so its
/// plane is `5 + y`. Behind it stands the wall `x = 6`, `y` in `[0, 1]`, with
/// its eave at 4.5 and an overhang of 1.5, `12 - x`, and round the corner
/// `(6, 0)` the wall `y = 0` with its eave at 4 too and an overhang of 2,
/// `6 + y`. By hand:
///
/// - the hip of the last two is `x + y = 6`. On its far side the plane over the
///   front's is the wall `x = 6`'s, from a higher eave: the front's runs under
///   it to that wall. On the near side it is that of the wall `y = 0`, from an
///   eave at the same height: the front's plane ends on the hip;
/// - it meets `12 - x` of the wall `x = 6`, `y > 2`, and `8 - y` of the wall
///   `y = 2` at `(5.5, 1.5)`, and that and `13 - x` of the wall `x = 7` at
///   `(6.5, 1.5)`.
///
/// So its plan is `(6, 0)`, `(7, -1)`, `(7.5, -1)`, `(7.5, 0.5)`,
/// `(6.5, 1.5)`, `(5.5, 1.5)`, `(6, 1)`: 2.875 m².
#[test]
fn a_plane_does_not_go_on_under_the_overhang_of_a_level_eave_in_any_pose() {
    let pts = [
        (0.0, 0.0),
        (6.0, 0.0),
        (6.0, 1.0),
        (7.0, 1.0),
        (7.0, 2.0),
        (6.0, 2.0),
        (6.0, 6.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(45.0, 4.0), 2.0),
        (eave(45.0, 4.5), 1.5),
        (eave(45.0, 4.0), 2.0),
        (eave(45.0, 5.5), 0.5),
        (eave(45.0, 3.75), 2.25),
        (eave(45.0, 5.0), 1.0),
        (eave(45.0, 3.0), 3.0),
        (eave(45.0, 6.0), 0.0),
    ];
    for (pose, r, f, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        // The face with the corner of the front's eave line.
        let (x, y) = f(7.5, -1.0);
        let has_it = |face: &&tectora_roof::Face| {
            (face.polygon.iter())
                .any(|p| (p[0] - x).hypot(p[1] - y) < 1e-6 && (p[2] - 4.0).abs() < 1e-6)
        };
        let got: f64 = r.faces.iter().filter(has_it).map(|f| f.area).sum();
        assert!((got - 2.875 * 2f64.sqrt()).abs() < 1e-6, "{pose}: {got}");
    }
}

/// MODEL-017, rule 1 outside the walls: a plane does not stay under the
/// overhang of a level eave there, also where it has come in under a higher
/// overhang beside it and the point lies behind the wall line of the level
/// eave (math review own-core-87, MATH-001; generated roof 3/23/1222). Before
/// the west wall `x = 0` of the house stands a bay `[-0.75, 0] x [6, 7]`; its
/// north wall `y = 7` has 45 degrees from an eave at 3.0 on `y = 7.5`. North of
/// it the house's north wall `y = 8` has 30 degrees from an eave at 3.005 on
/// `y = 8.5`, and round the corner `(0, 8)` its plane is lower than the two of
/// the west wall there, so it wraps round it.
///
/// By hand, over `(-0.25, 7.3)` in front of the bay's north wall: that wall's
/// plane is at 3.2, the wrap at `3.005 + 1.2 tan 30 = 3.698`, in the overhang of
/// the west wall with its eave at 3.004, level with 3.0. Two level eaves have one
/// roof over a point, the upper:
/// the plane at 3.2 is no surface there. So too over `(-0.1, 7.2)`.
#[test]
fn a_plane_does_not_stay_under_the_wrap_of_a_level_eave_outside_the_walls_in_any_pose() {
    let pts = [
        (0.0, 0.0),
        (1.0, 0.0),
        (10.0, 0.0),
        (10.0, 2.0),
        (10.0, 8.0),
        (9.0, 8.0),
        (9.0, 7.5),
        (6.0, 7.5),
        (6.0, 8.0),
        (0.0, 8.0),
        (0.0, 7.5),
        (0.0, 7.0),
        (-0.75, 7.0),
        (-0.75, 6.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(30.0, 3.004), 0.0),
        (eave(45.0, 3.0), 0.8),
        (eave(45.0, 3.006), 1.0),
        (gable(), 1.5),
        (broken(45.0, 2.997, &[(4.197, 70.0)]), 0.8),
        (eave(45.0, 3.501), 0.3),
        (eave(45.0, 3.0), 0.0),
        (eave(45.0, 2.997), 0.8),
        (eave(30.0, 3.005), 0.5),
        (eave(60.0, 3.504), 0.5),
        (eave(45.0, 3.004), 1.0),
        (eave(45.0, 3.0), 0.5),
        (eave(60.0, 3.005), 1.0),
        (eave(60.0, 3.005), 1.5),
        (eave(60.0, 3.5), 0.5),
    ];
    let north = |y: f64| 3.005 + (8.5 - y) * 30f64.to_radians().tan();
    layers_in_every_pose(
        &pts,
        &defs,
        &[((-0.25, 7.3), &[north(7.3)]), ((-0.1, 7.2), &[north(7.2)])],
    );
}

/// MODEL-017, rule 2: a plane that has passed the line of another wall is not
/// carried on under the overhangs beside it (math review own-core-87, MATH-002;
/// generated roof 2/21/4858). Before the east wall `x = 8` stands a bay
/// `[8, 9] x [2, 3]`. The plane of its north wall `y = 3` falls from the south
/// to its eave at 3.0; south of the bay's own south wall `y = 2` it is no roof:
/// nothing there is in front of its wall.
///
/// By hand, over `(8.1, 1.8)`: in front of the bay's south wall (eave 3.5 on
/// `y = -0.5`, 30 degrees) at `3.5 + 2.3 tan 30 = 4.828`, and of the house's
/// east wall (eave 4 on `x = 8.8`) at 4.404. The higher of the two has the lower
/// eave, so it alone is roof. The north wall's plane would be at 4.559.
#[test]
fn a_plane_past_another_walls_line_is_not_carried_on_in_any_pose() {
    let pts = [
        (0.0, 0.0),
        (8.0, 0.0),
        (8.0, 2.0),
        (9.0, 2.0),
        (9.0, 3.0),
        (8.0, 3.0),
        (8.0, 6.0),
        (0.0, 6.0),
        (0.0, 5.0),
    ];
    let defs = [
        (eave(45.0, 3.5), 0.0),
        (eave(30.0, 4.0), 0.8),
        (eave(30.0, 3.5), 2.5),
        (eave(30.0, 4.0), 0.8),
        (eave(30.0, 3.0), 1.5),
        (eave(45.0, 3.5), 1.5),
        (eave(30.0, 3.0), 1.5),
        (eave(45.0, 3.5), 0.0),
        (gable(), 0.0),
    ];
    let south = |y: f64| 3.5 + (y + 0.5) * 30f64.to_radians().tan();
    layers_in_every_pose(
        &pts,
        &defs,
        &[((8.1, 1.8), &[south(1.8)]), ((8.05, 1.7), &[south(1.7)])],
    );
}

/// MODEL-017, MODEL-008: a plane that comes in between two walls that stand back
/// ends on them also where the one of the line whose plane starts lowest stands
/// farther off, beyond one of the two (generated roof 2/21/2575). All at 45
/// degrees: in the north side `y = 8` of a house, whose south eave is at 3, stand
/// from the west a wall with an eave at 4.5, a bay 0.5 m deep with an eave at 3, a
/// wall with an eave at 4, one with 3.5, the three with 1 m of overhang, and a bay
/// 0.25 m deep at 3.
///
/// By hand: the first bay's plane is at 3.5 on `y = 8`, where the walls stand up to
/// 5.5, 5 and 4.5. The lowest of them is not beside the bay, so the face behind the
/// bay is that of the wall beside it that starts lower: over `(5.5, 6)` at
/// `4 + 3 = 7`, as over `(8, 6)`. The bay's plane would be at 5.5 there. Over
/// `(5.5, 8.2)` it is, `3 + 0.3`. The area is the eave outline's plan over cos 45:
/// 12 x 8, the bays' 3 x 0.5 and 1 x 0.25, and 4 x 1, 2 x 1 and 2 x 1 of overhang,
/// `105.75 √2`.
#[test]
fn a_plane_between_two_standing_walls_ends_on_the_one_beside_it_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 8.25),
        (11.0, 8.25),
        (11.0, 8.0),
        (9.0, 8.0),
        (7.0, 8.0),
        (7.0, 8.5),
        (4.0, 8.5),
        (4.0, 8.0),
        (0.0, 8.0),
    ];
    let defs = [
        (eave(45.0, 3.0), 0.0),
        (gable(), 0.0),
        (eave(45.0, 3.0), 0.0),
        (gable(), 0.0),
        (eave(45.0, 3.5), 1.0),
        (eave(45.0, 4.0), 1.0),
        (gable(), 0.0),
        (eave(45.0, 3.0), 0.0),
        (gable(), 0.0),
        (eave(45.0, 4.5), 1.0),
        (gable(), 0.0),
    ];
    layers_in_every_pose(
        &pts,
        &defs,
        &[
            ((5.5, 6.0), &[7.0]),
            ((8.0, 6.0), &[7.0]),
            ((5.5, 8.2), &[3.3]),
        ],
    );
    for (pose, r, _, _) in every_pose_of(&pts, &defs) {
        let area = r.unwrap_or_else(|e| panic!("{pose}: {e:?}")).area();
        assert!((area - 105.75 * 2f64.sqrt()).abs() < 1e-6, "{pose}: {area}");
    }
}

/// MODEL-024: a wall is named for plan of its overhang without any roof, not for
/// a piece that the plane of the wall across from it roofs (math review
/// own-core-95, MATH-001). By hand, all at 30 degrees, `t = tan 30`: a house of
/// 10 x 1 m between gables, 2.5 m of overhang south from an eave at 3.5 and 1.5 m
/// north from 3.0. The two planes would close on `y = -0.25 / t = -0.433`, outside
/// the south wall, where the north plane is at `3 + 2.5 t = 4.443` under the start
/// of the south one at 4.943: the roof is the north plane over the house and its
/// own overhang, `10 x 2.5 / cos 30 = 28.867513` m², nothing lies over the
/// `10 x 2.5` m² south of the house, and the wall is named. With both eaves at 3
/// and 0.2 m of overhang north they close on `y = -0.65` and are the roof of the
/// eave outline, `10 x 3.7 / cos 30`, and nothing is said. The bay of generated
/// roof 2/21/4858 is the first house at the end of a greater one: its planes close
/// on `y = 2 - 0.25 / t = 1.567`, and the north plane roofs the strip between there
/// and its south wall `y = 2`. No plan of the 2.5 m² of overhang is bare, and
/// nothing is said.
#[test]
fn an_overhang_is_named_where_it_is_bare_and_not_where_the_wall_across_roofs_it() {
    let shallow = [(0.0, 0.0), (10.0, 0.0), (10.0, 1.0), (0.0, 1.0)];
    let house = |z: f64, north: f64| {
        [
            (eave(30.0, z), 2.5),
            (gable(), 0.0),
            (eave(30.0, 3.0), north),
            (gable(), 0.0),
        ]
    };
    let bay = [
        (0.0, 0.0),
        (8.0, 0.0),
        (8.0, 2.0),
        (9.0, 2.0),
        (9.0, 3.0),
        (8.0, 3.0),
        (8.0, 6.0),
        (0.0, 6.0),
        (0.0, 5.0),
    ];
    let defs = [
        (eave(45.0, 3.5), 0.0),
        (eave(30.0, 4.0), 0.8),
        (eave(30.0, 3.5), 2.5),
        (eave(30.0, 4.0), 0.8),
        (eave(30.0, 3.0), 1.5),
        (eave(45.0, 3.5), 1.5),
        (eave(30.0, 3.0), 1.5),
        (eave(45.0, 3.5), 0.0),
        (gable(), 0.0),
    ];
    let c = 30f64.to_radians().cos();
    let named = |pts: &[(f64, f64)], defs: &[(Profile, f64)], area: f64, wall: Option<usize>| {
        let n = pts.len();
        for (i, (pose, r, _, mirrored)) in every_pose_of(pts, defs).into_iter().enumerate() {
            let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
            assert!((r.area() - area).abs() < 1e-5, "{pose}: {}", r.area());
            let drawn = |w: usize| if mirrored { 2 * n - 2 - w } else { w };
            let want: Vec<usize> = (wall.iter().map(|&w| (drawn(w) + n - i % n) % n)).collect();
            assert_eq!(r.without_overhang, want, "{pose}");
        }
    };
    named(&shallow, &house(3.5, 1.5), 25.0 / c, Some(0));
    named(&shallow, &house(3.0, 0.2), 37.0 / c, None);
    named(&bay, &defs, 94.477335, None);
    let drawn = |pts: &[(f64, f64)], defs: &[(Profile, f64)]| {
        let first = every_pose_of(pts, defs).swap_remove(0);
        first.1.expect("the roof as drawn")
    };
    let (bays, one) = (drawn(&bay, &defs), drawn(&shallow, &house(3.5, 1.5)));
    for (i, j) in (0..20).flat_map(|i| (0..50).map(move |j| (i, j))) {
        let (x, y) = (0.025 + 0.05 * f64::from(i), 0.025 + 0.05 * f64::from(j));
        assert!(layers_at(&bays, (8.0 + x, 2.0 - y)) > 0, "bare at {x}, {y}");
        assert_eq!(layers_at(&one, (10.0 * x, -y)), 0, "roof at {x}, {y}");
    }
    let north = |y: f64| 3.0 + (4.5 - y) * 30f64.to_radians().tan();
    layers_in_every_pose(&bay, &defs, &[((8.5, 1.8), &[north(1.8)])]);
}

/// MODEL-008, MODEL-004: a roof in which a lower roof runs in through a wall
/// that still stands upright is refused by name (math review own-core-87,
/// MATH-003; generated roof 3/22/2685, until then 118.175 m²). In the north side
/// `y = 8` of the house stand a bay `[6.5, 7.5] x [8, 8.4]`, whose front has 30
/// degrees from an eave at 3.006, a wall of 0.25 m with 45 degrees from 3.006
/// and, `x` in `[7.75, 8]`, one of 60 degrees from an eave at 3.5 on `y = 8.5`.
///
/// By hand: that last wall stands upright on `y = 8` up to
/// `3.5 + 0.5 tan 60 = 4.366`. The bay front's plane is there at
/// `3.006 + 0.9 tan 30 = 3.526`, 0.84 m below. It ends the plane of the 0.25 m
/// wall where the two are level, `8 - y = 0.9 tan 30 / (1 - tan 30) = 1.2294`,
/// z = 4.235, and stops there on the line `x = 7.75`, on which the last wall's
/// roof stands higher still. The sweeps gave it on out to `x = 8.063`.
#[test]
fn a_lower_roof_through_an_upright_wall_is_refused_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (2.0, 0.0),
        (2.0, 0.75),
        (4.0, 0.75),
        (4.0, 0.0),
        (5.0, 0.0),
        (8.0, 0.0),
        (8.0, 1.0),
        (7.6, 1.0),
        (7.6, 4.0),
        (8.0, 4.0),
        (8.0, 8.0),
        (7.75, 8.0),
        (7.5, 8.0),
        (7.5, 8.4),
        (6.5, 8.4),
        (6.5, 8.0),
        (0.0, 8.0),
        (0.0, 5.0),
    ];
    let defs = [
        (broken(45.0, 3.004, &[(3.404, 30.0)]), 1.0),
        (eave(60.0, 3.0), 0.3),
        (eave(45.0, 3.501), 0.0),
        (eave(45.0, 3.0), 0.0),
        (eave(45.0, 3.0), 0.8),
        (broken(60.0, 3.5, &[(4.3, 70.0)]), 1.0),
        (eave(45.0, 3.006), 0.3),
        (eave(45.0, 3.504), 0.5),
        (eave(45.0, 3.004), 0.0),
        (eave(45.0, 3.497), 0.8),
        (eave(45.0, 3.5), 1.0),
        (eave(60.0, 3.5), 0.5),
        (eave(45.0, 3.006), 0.0),
        (broken(45.0, 3.0, &[(3.8, 60.0)]), 0.8),
        (eave(30.0, 3.006), 0.5),
        (eave(30.0, 3.005), 0.5),
        (eave(30.0, 3.505), 0.5),
        (broken(60.0, 3.001, &[(3.401, 70.0)]), 0.3),
        (broken(60.0, 3.004, &[(3.404, 70.0)]), 0.5),
    ];
    for (pose, r, _, _) in every_pose_of(&pts, &defs) {
        let why = tectora_roof::RoofError::NotCovered(tectora_roof::Refusal::Through);
        assert_eq!(r.map(|r| r.area()), Err(why), "{pose}");
    }
}

/// Checks the heights of the roof over plan points, lowest first, in every
/// pose.
fn layers_in_every_pose(
    pts: &[(f64, f64)],
    defs: &[(Profile, f64)],
    want: &[((f64, f64), &[f64])],
) {
    for (pose, r, f, _) in every_pose_of(pts, defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        for &((x, y), heights) in want {
            let at = f(x, y);
            let got = heights_over(&r, at.0, at.1);
            let same = got.len() == heights.len()
                && got.iter().zip(heights).all(|(g, w)| (g - w).abs() < 1e-6);
            assert!(
                same,
                "{pose}, over ({x}, {y}): {got:?}, by hand {heights:?}"
            );
        }
    }
}

/// MODEL-002: the sides of a recess that are level as drawn close it, and its
/// back has no eave and no plane, also where the walls beyond the mouth are not
/// one wall (math review own-core-87, GAP-MATH-003; generated roof 3/21/2891).
/// The recess is `[0, 0.75] x [6, 7]`; its sides have their eaves at 3.497 and
/// 3.5, its back one at 3.001. The sides stood back for that eave and the back
/// carried a plane under their overhangs, 125.196145 m².
///
/// By hand the roof is that of the eave outline and the strip of the lower west
/// plane under the higher overhangs beside the mouth (math review own-core-90,
/// GAP-MATH-002), face by face below: `x1` and `x2` are where the bay's 60 degree planes reach the 30
/// degree one of the west wall `y in [0, 5]`, `r` the ridge of that one with
/// the east plane, `(h, -0.3)` the start of its hip with the 60 degree south
/// plane and `v` where the hip on the 70 degree north plane ends on `x = 5`.
#[test]
fn a_recess_between_sides_level_as_drawn_has_no_plane_of_its_back_in_any_pose() {
    let pts = [
        (0.0, 0.0),
        (0.25, 0.0),
        (0.5, 0.0),
        (0.5, -1.0),
        (2.5, -1.0),
        (2.5, 0.0),
        (3.5, 0.0),
        (6.0, 0.0),
        (6.0, 8.0),
        (5.0, 8.0),
        (0.0, 8.0),
        (0.0, 7.0),
        (0.75, 7.0),
        (0.75, 6.0),
        (0.0, 6.0),
        (0.0, 5.0),
    ];
    let defs = [
        (gable(), 0.0),
        (gable(), 0.3),
        (eave(60.0, 3.0), 0.0),
        (gable(), 0.8),
        (eave(60.0, 3.0), 0.5),
        (gable(), 0.3),
        (eave(60.0, 3.5), 1.5),
        (eave(45.0, 3.0), 1.5),
        (broken(45.0, 2.997, &[(4.197, 70.0)]), 0.0),
        (gable(), 1.5),
        (eave(45.0, 3.0), 0.8),
        (eave(45.0, 3.497), 0.8),
        (eave(45.0, 3.001), 0.3),
        (eave(45.0, 3.5), 1.5),
        (eave(45.0, 3.0), 1.5),
        (eave(30.0, 3.504), 0.3),
    ];
    let (t, s) = (30f64.to_radians().tan(), 3f64.sqrt());
    let plan = |p: &[(f64, f64)]| {
        let twice: f64 = (0..p.len())
            .map(|i| (p[i], p[(i + 1) % p.len()]))
            .map(|(a, b)| a.0 * b.1 - b.0 * a.1)
            .sum();
        twice.abs() / 2.0
    };
    // 3 + (x - 0.5) s, 3 + (3 - x) s, 10.5 - x and 3.5 + 1.2 s against
    // 3.504 + (x + 0.3) t.
    let west = 0.504 + 0.3 * t;
    let x1 = (west + 0.5 * s) / (s - t);
    let x2 = (3.0 * s - west) / (s + t);
    let r = (7.5 - west) / (1.0 + t);
    let h = (1.2 * s - 0.004) / t - 0.3;
    let south = |x: f64| (7.0 - x) / s - 1.5;
    let v = 6.8 - (5.5 - 4.197) / 70f64.to_radians().tan();
    let ridge = 3.35;
    let at45 = [
        // The east plane 10.5 - x.
        plan(&[
            (7.5, 7.997),
            (6.303, 6.8),
            (5.0, v),
            (5.0, 9.5),
            (ridge, 9.5),
            (ridge, 5.0),
            (r, 5.0),
            (r, south(r)),
            (7.0, -1.5),
            (7.5, -1.5),
        ]),
        // The north plane below its break.
        plan(&[
            (5.0, 8.0),
            (5.0, 6.8),
            (6.303, 6.8),
            (7.5, 7.997),
            (7.5, 8.0),
        ]),
        // The west planes from -0.8 and -1.5 and the north plane between.
        plan(&[
            (-0.8, 7.5),
            (-0.3, 7.5),
            (2.2, 5.0),
            (ridge, 5.0),
            (ridge, 9.5),
            (-0.8, 9.5),
        ]),
        plan(&[(-1.0, 7.5), (1.5, 5.0), (2.2, 5.0), (-0.3, 7.5)]),
        plan(&[(-1.5, 5.0), (1.5, 5.0), (-1.0, 7.5), (-1.5, 7.5)]),
    ];
    let at60 = [
        1.5 * (x1 - 0.5),
        1.5 * (3.0 - x2),
        plan(&[
            (7.0, -1.5),
            (r, south(r)),
            (h, -0.3),
            (3.5, -0.3),
            (3.5, -1.5),
        ]),
    ];
    let at30 = plan(&[
        (-0.3, 0.0),
        (0.25, 0.0),
        (0.25, -0.3),
        (x1, -0.3),
        (x1, -1.8),
        (x2, -1.8),
        (x2, -0.3),
        (h, -0.3),
        (r, south(r)),
        (r, 5.0),
        (-0.3, 5.0),
    ]);
    let at70 = plan(&[(5.0, 6.8), (5.0, v), (6.303, 6.8)]);
    // Beside the closed mouth the plane `3.8 + x` is roof under the higher
    // overhangs too, as MODEL-017 asks it of the front of its wall beyond the
    // mouth: under the south side's `11 - y` between their hip `x + y = 6.5` and
    // the valley `x + y = 7.2` with the sides' plane `4.5 + x`, and round the
    // corner, over `y < 7`, where it is lower than the house's `y - 2.703`.
    let under = plan(&[
        (-0.5, 7.0),
        (0.0, 7.0),
        (0.0, 7.2),
        (-0.3, 7.5),
        (-0.8, 7.5),
        (-0.8, 7.3),
    ]) + plan(&[(0.0, 6.503), (0.0, 7.0), (-0.5, 7.0), (-0.0015, 6.5015)]);
    let area = (at45.iter().sum::<f64>() + under) * 2f64.sqrt()
        + at60.iter().sum::<f64>() * 2.0
        + at30 * 2.0 / s
        + at70 / 70f64.to_radians().cos();
    assert!((area - 118.426908).abs() < 1e-5, "by hand {area}");
    for (pose, r, _, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        assert!((r.area() - area).abs() < 1e-5, "{pose}: {}", r.area());
        assert!(
            (r.under_overhangs - under).abs() < 1e-6,
            "{pose}: {}",
            r.under_overhangs
        );
    }
}

/// The plan area of a polygon.
fn plan_of(p: &[(f64, f64)]) -> f64 {
    let twice: f64 = (0..p.len())
        .map(|i| (p[i], p[(i + 1) % p.len()]))
        .map(|(a, b)| a.0 * b.1 - b.0 * a.1)
        .sum();
    twice.abs() / 2.0
}

/// MODEL-002, MODEL-008: with a closed recess between them the plane of a lower
/// eave ends on the upright wall of a higher one in its line (math review
/// own-core-90, MATH-001; generated roof 3/21/1159). The recess
/// `[8.5, 10] x [1, 1.5]` parts the east wall `y in [0, 1]`, 30 degrees from 3.0
/// on `x = 11.5`, from the gable `y in [1.5, 2.5]` and the wall `y in [2.5, 8]`,
/// 45 degrees from 3.504 on `x = 10.5`. The lower plane comes to `x = 10` at
/// 3.866 and the second wall stands to 4.004, so it goes on over the gable and
/// ends in a step on `y = 2.5`; it had gone on through the wall for 5.5 m,
/// 158.671908 m².
///
/// By hand, each corner where the drawn planes are level: south `4.006 + y`,
/// low east `3 + (11.5 - x) tan 30`, high east `14.004 - x`, west
/// `3.501 + x tan 60`, the two north walls 45 degrees to a break of 0.4 m, then
/// 70 degrees, and the short south wall `3.305 + y`.
#[test]
fn a_lower_plane_beyond_a_closed_recess_ends_on_the_higher_wall_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (1.0, 0.0),
        (10.0, 0.0),
        (10.0, 1.0),
        (8.5, 1.0),
        (8.5, 1.5),
        (10.0, 1.5),
        (10.0, 2.5),
        (10.0, 8.0),
        (9.0, 8.0),
        (0.0, 8.0),
    ];
    let defs = [
        (eave(45.0, 3.005), 0.3),
        (eave(45.0, 3.006), 1.0),
        (eave(30.0, 3.0), 1.5),
        (broken(45.0, 3.506, &[(3.906, 70.0)]), 1.5),
        (eave(60.0, 3.005), 1.5),
        (eave(60.0, 3.505), 0.0),
        (gable(), 1.0),
        (eave(45.0, 3.504), 0.5),
        (broken(45.0, 2.997, &[(3.397, 70.0)]), 1.5),
        (broken(45.0, 3.504, &[(3.904, 70.0)]), 0.8),
        (eave(60.0, 3.501), 0.0),
    ];
    let (t, s, steep) = (
        30f64.to_radians().tan(),
        3f64.sqrt(),
        70f64.to_radians().tan(),
    );
    // On the low east plane, the high one and the west one at a height.
    let low = |z: f64| 11.5 - (z - 3.0) / t;
    let high = |z: f64| 14.004 - z;
    let west = |z: f64| (z - 3.501) / s;
    // Where the south plane is level with the long north one, with the low east
    // one on `y = 2.5`, with the west one on `x = 1`; where the north planes are
    // level with the high east one on `x = 9` and 10.5.
    let top = (3.904 + 8.4 * steep - 4.006) / (1.0 + steep);
    let (step, on_west) = (6.506, 3.501 + s - 4.006);
    let long = 8.4 - (5.004 - 3.904) / steep;
    let short = |z: f64| 9.1 - (z - 3.397) / steep;
    let at45 = [
        // The south plane.
        plan_of(&[
            (1.0, -1.0),
            (low(3.006), -1.0),
            (low(step), 2.5),
            (high(step), 2.5),
            (high(4.006 + top), top),
            (west(4.006 + top), top),
            (1.0, on_west),
        ]),
        // The high east plane.
        plan_of(&[
            (10.5, 2.5),
            (10.5, short(3.504)),
            (9.0, short(5.004)),
            (9.0, long),
            (high(4.006 + top), top),
            (high(step), 2.5),
        ]),
        // The short south wall's, and the north planes below their breaks.
        plan_of(&[(0.0, -0.3), (1.0, -0.3), (1.0, 0.196 + s), (0.0, 0.196)]),
        1.5 * 0.4,
        plan_of(&[
            (9.0, 8.8),
            (west(3.504), 8.8),
            (west(3.904), 8.4),
            (9.0, 8.4),
        ]),
    ];
    let at30 = plan_of(&[
        (11.5, -1.0),
        (11.5, 2.5),
        (low(step), 2.5),
        (low(3.006), -1.0),
    ]);
    let at60 = plan_of(&[
        (0.0, 0.196),
        (1.0, 0.196 + s),
        (1.0, on_west),
        (west(4.006 + top), top),
        (west(3.904), 8.4),
        (west(3.504), 8.8),
        (0.0, 8.8),
    ]);
    let at70 = [
        plan_of(&[
            (west(3.904), 8.4),
            (west(4.006 + top), top),
            (high(4.006 + top), top),
            (9.0, long),
            (9.0, 8.4),
        ]),
        plan_of(&[
            (10.5, 9.1),
            (9.0, 9.1),
            (9.0, short(5.004)),
            (10.5, short(3.504)),
        ]),
    ];
    let area = at45.iter().sum::<f64>() * 2f64.sqrt()
        + at30 * 2.0 / s
        + at60 * 2.0
        + at70.iter().sum::<f64>() / 70f64.to_radians().cos();
    assert!((area - 175.300771).abs() < 1e-5, "by hand {area}");
    for (pose, r, _, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        assert!((r.area() - area).abs() < 1e-5, "{pose}: {}", r.area());
        assert!(r.under_overhangs.abs() < 1e-6, "{pose}");
    }
    // The high wall's own plane down to its eave line, and the low one over the
    // gable; both sides of the step.
    layers_in_every_pose(
        &pts,
        &defs,
        &[
            ((10.2, 5.0), &[3.804]),
            ((9.0, 5.0), &[5.004]),
            ((9.0, 2.0), &[3.0 + 2.5 * t]),
        ],
    );
}

/// The corners of an outline and the walls between them.
type House = (Vec<(f64, f64)>, Vec<(Profile, f64)>);

/// A plane in plan, `z = a x + b y + c`, or the line on which that is zero.
type Flat = [f64; 3];

/// The line in plan on which the planes `p` and `q` are level.
fn level_on(p: Flat, q: Flat) -> Flat {
    [p[0] - q[0], p[1] - q[1], p[2] - q[2]]
}

/// The sloped area of the piece of the plane `p` that the lines `round` bound,
/// one after the other.
fn piece_between(p: Flat, round: &[Flat]) -> f64 {
    let n = round.len();
    let corners: Vec<(f64, f64)> = (0..n)
        .map(|i| (round[i], round[(i + 1) % n]))
        .map(|(s, t)| {
            let det = s[0] * t[1] - s[1] * t[0];
            let x = (s[1] * t[2] - t[1] * s[2]) / det;
            (x, (t[0] * s[2] - s[0] * t[2]) / det)
        })
        .collect();
    plan_of(&corners) * (1.0 + p[0] * p[0] + p[1] * p[1]).sqrt()
}

/// The walls of the generated roof 3/23/4389, the sides of its notch
/// `[0.5, 1.5] x [0, 0.75]` with the overhang `sides`, and without the notch.
fn house_4389(sides: Option<f64>) -> House {
    let mut pts = vec![(0.0, 0.0)];
    let mut defs = Vec::new();
    if let Some(o) = sides {
        pts.extend([
            (0.25, 0.0),
            (0.5, 0.0),
            (0.5, 0.75),
            (1.5, 0.75),
            (1.5, 0.0),
            (2.5, 0.0),
        ]);
        defs.extend([
            (eave(30.0, 3.0), 0.5),
            (eave(60.0, 3.5), 0.5),
            (eave(45.0, 3.0), o),
            (eave(30.0, 3.505), 0.0),
            (eave(45.0, 3.0), o),
            (broken(45.0, 3.004, &[(4.204, 30.0)]), 0.5),
        ]);
    }
    pts.extend([
        (10.0, 0.0),
        (10.0, 1.0),
        (10.25, 1.0),
        (10.25, 2.0),
        (10.0, 2.0),
        (10.0, 3.0),
        (10.0, 8.0),
        (0.0, 8.0),
    ]);
    defs.extend([
        (eave(45.0, 2.997), 0.8),
        (broken(45.0, 2.997, &[(4.197, 60.0)]), 0.0),
        (eave(45.0, 3.5), 1.0),
        (eave(45.0, 3.5), 0.3),
        (eave(60.0, 3.0), 0.5),
        (eave(60.0, 3.0), 1.0),
        (broken(30.0, 3.004, &[(4.204, 70.0)]), 1.5),
        (gable(), 0.5),
        (broken(45.0, 3.004, &[(3.404, 70.0)]), 0.0),
    ]);
    (pts, defs)
}

/// MODEL-002, MODEL-008: a closed recess says nothing of walls that are not
/// beside it (math review own-core-93, MATH-001; generated roof 3/23/4389). The
/// notch in the south wall is 8.5 m from the bump `[10, 10.25] x [1, 2]` on the
/// east one. There the plane of 30 degrees from 3.004 on `x = 11.5` catches up
/// at `x = 10.426`, in front of the wall, with the 45 degree one of the bump's
/// front from 3.5 on `x = 10.55`, and goes on over it: the front keeps a strip
/// of 0.372 m², with the notch closed (0.5 m of overhang at its sides), open
/// (0.4 m) or not drawn. It had 40.73 m² only where the notch is closed.
///
/// By hand, every piece between the lines on which the drawn planes are level;
/// 172.562806 m² for the closed notch.
#[test]
fn a_closed_recess_does_not_change_the_walls_far_from_it_in_any_pose() {
    let (up, half) = (3f64.sqrt(), 1.0 / 3f64.sqrt());
    let t70 = 70f64.to_radians().tan();
    let (x, y) = (|at: f64| [1.0, 0.0, -at], |at: f64| [0.0, 1.0, -at]);
    // The planes round the house, above a pitch break by themselves.
    let south_first = [0.0, half, 3.0 + 0.5 * half];
    let south_second = [0.0, up, 3.5 + 0.5 * up];
    let west = [1.0, 0.0, 3.004];
    let west_top = [t70, 0.0, 3.404 - 0.4 * t70];
    let mouth = [0.0, 1.0, 3.504];
    let mouth_top = [0.0, half, 4.204 - 0.7 * half];
    let south = [0.0, 1.0, 3.797];
    let corner = [-1.0, 0.0, 12.997];
    let corner_top = [-up, 0.0, 4.197 + 8.8 * up];
    let bump_south = [0.0, 1.0, 3.5];
    let bump = [-1.0, 0.0, 14.05];
    let beside = [-up, 0.0, 3.0 + 11.0 * up];
    let east = [-half, 0.0, 3.004 + 11.5 * half];
    let broke = 11.5 - 1.2 * up;
    let east_top = [-t70, 0.0, 4.204 + broke * t70];
    // The eave lines of the bump's front and of the wall `x = 10` beyond it, out
    // together from `x = 10.25` and 10, meet over the wall `y = 2` between them.
    let end = 2.0 + 0.5 * 0.25 / 0.7;
    let on = level_on;
    let at_east = [
        (
            bump,
            vec![x(10.55), y(end), on(bump, east), on(bump, bump_south)],
        ),
        (beside, vec![x(11.0), y(3.0), on(beside, east), y(end)]),
        (
            east,
            vec![
                x(11.5),
                y(8.5),
                x(broke),
                on(east, bump_south),
                on(east, bump),
                y(end),
                on(beside, east),
                y(3.0),
            ],
        ),
    ];
    let strip = piece_between(at_east[0].0, &at_east[0].1);
    assert!((strip - 0.371677).abs() < 1e-6, "by hand {strip}");
    let closed = [
        (east_top, vec![x(broke), y(8.5), on(east_top, bump_south)]),
        (
            bump_south,
            vec![
                on(east, bump_south),
                on(east_top, bump_south),
                y(8.5),
                on(corner_top, bump_south),
                on(corner, bump_south),
                y(0.0),
                on(bump, bump_south),
            ],
        ),
        (corner, vec![y(1.0), x(8.8), on(corner, south), x(10.0)]),
        (
            corner_top,
            vec![
                x(8.8),
                on(corner_top, bump_south),
                y(8.5),
                on(corner_top, south),
            ],
        ),
        (
            south,
            vec![
                y(-0.8),
                on(corner, south),
                on(corner_top, south),
                y(8.5),
                x(2.5),
            ],
        ),
        (mouth, vec![y(-0.5), x(2.5), y(0.7), x(1.0)]),
        (
            mouth_top,
            vec![y(0.7), x(2.5), y(8.5), on(west_top, mouth_top), x(1.0)],
        ),
        (
            south_second,
            vec![y(-0.5), x(1.0), on(west_top, south_second)],
        ),
        (
            south_first,
            vec![y(-0.5), x(0.25), on(west, south_first), x(0.0)],
        ),
        // Beside 0.25 the west plane lies under the 60 degree one's eave line.
        (west, vec![on(west, south_first), x(0.25), y(8.5), x(0.0)]),
        (west, vec![y(-0.5), x(0.4), y(8.5), x(0.25)]),
        (
            west_top,
            vec![
                y(-0.5),
                on(west_top, south_second),
                x(1.0),
                on(west_top, mouth_top),
                y(8.5),
                x(0.4),
            ],
        ),
    ];
    let area: f64 = (at_east.iter().chain(&closed))
        .map(|(p, round)| piece_between(*p, round))
        .sum();
    assert!((area - 172.562806).abs() < 1e-6, "by hand {area}");
    for (sides, whole) in [(Some(0.5), Some(area)), (Some(0.4), None), (None, None)] {
        let (pts, defs) = house_4389(sides);
        for (pose, r, _, _) in every_pose_of(&pts, &defs) {
            let r = r.unwrap_or_else(|e| panic!("{sides:?} {pose}: {e:?}"));
            assert!(
                whole.is_none_or(|w| (r.area() - w).abs() < 1e-5),
                "{pose}: {}",
                r.area()
            );
        }
        // The strip of the front, its plane above it no more, the bump's south
        // plane and the east one beside them.
        layers_in_every_pose(
            &pts,
            &defs,
            &[
                ((10.5, 1.0), &[3.55]),
                ((10.3, 1.0), &[3.004 + 1.2 * half]),
                ((10.1, 0.2), &[3.7]),
                ((9.6, 5.0), &[3.004 + 1.9 * half]),
            ],
        );
    }
}

/// MODEL-008: a lower roof is said to run in through a wall only where it does
/// (math review own-core-93, MATH-003). On generated roof 3/21/4685 the west
/// and the east plane, 30 and 45 degrees from 3.005 on `x = -0.3` and 2.997 on
/// `x = 11`, meet the 60 degree one of the south wall, 3.5 on `y = -0.8`, in
/// hips that cross its wall line below 4.886: they go out over it, as on the
/// roof of the walls, whose notch `[9, 10] x [1, 1.5]` the south plane before
/// it closes over the lower one.
///
/// On 2/23/2237 the plane of the bump `[6, 6.5] x [2, 2.5]`, 45 degrees from
/// 3.0 on `x = 6.8`, is drawn to the end of the bump's overhang of 1 cm at
/// `y = 2.51` and so 1 cm along the wall `x = 6` beside it, upright to 4.0.
#[test]
fn a_plane_that_only_goes_out_over_a_wall_does_not_run_in_through_it() {
    let pts = [
        (0.0, 0.0),
        (0.25, 0.0),
        (0.5, 0.0),
        (0.5, 1.5),
        (1.5, 1.5),
        (1.5, 0.0),
        (2.5, 0.0),
        (10.0, 0.0),
        (10.0, 1.0),
        (9.0, 1.0),
        (9.0, 1.5),
        (10.0, 1.5),
        (10.0, 8.0),
        (7.0, 8.0),
        (0.0, 8.0),
        (0.0, 7.75),
        (0.0, 7.5),
        (1.5, 7.5),
        (1.5, 6.5),
        (0.0, 6.5),
        (0.0, 5.5),
    ];
    let defs = [
        (eave(30.0, 3.497), 0.0),
        (broken(60.0, 3.005, &[(3.405, 30.0)]), 0.5),
        (eave(60.0, 3.0), 0.3),
        (eave(45.0, 3.006), 1.0),
        (broken(45.0, 2.997, &[(3.797, 60.0)]), 1.5),
        (eave(45.0, 3.005), 0.5),
        (eave(60.0, 3.5), 0.8),
        (eave(60.0, 3.0), 0.5),
        (eave(45.0, 3.5), 0.0),
        (eave(30.0, 3.0), 0.0),
        (broken(45.0, 3.005, &[(4.205, 60.0)]), 1.5),
        (eave(45.0, 2.997), 1.0),
        (eave(60.0, 3.504), 0.5),
        (eave(60.0, 3.5), 0.0),
        (gable(), 1.0),
        (eave(45.0, 3.005), 0.0),
        (eave(45.0, 3.001), 0.5),
        (eave(60.0, 3.5), 0.0),
        (eave(60.0, 3.0), 0.8),
        (broken(45.0, 2.997, &[(4.197, 70.0)]), 0.0),
        (eave(30.0, 3.005), 0.3),
    ];
    let half = 1.0 / 3f64.sqrt();
    layers_in_every_pose(
        &pts,
        &defs,
        &[
            ((9.6, 0.1), &[2.997 + 1.4]),
            ((9.6, -0.1), &[2.997 + 1.4]),
            ((2.6, 0.1), &[3.005 + 2.9 * half]),
            ((2.6, -0.1), &[3.005 + 2.9 * half]),
            ((5.0, -0.1), &[3.5 + 0.7 * 3f64.sqrt()]),
        ],
    );
    let pts = [
        (0.0, 0.0),
        (0.5, 0.0),
        (0.5, 0.5),
        (1.0, 0.5),
        (1.0, 0.0),
        (2.0, 0.0),
        (6.0, 0.0),
        (6.0, 1.0),
        (6.0, 2.0),
        (6.5, 2.0),
        (6.5, 2.5),
        (6.0, 2.5),
        (6.0, 6.0),
        (0.0, 6.0),
        (0.0, 3.0),
    ];
    let defs = [
        (eave(45.0, 3.0), 0.0),
        (eave(45.0, 3.5), 0.8),
        (eave(45.0, 3.5), 0.0),
        (eave(30.0, 3.5), 0.01),
        (eave(45.0, 3.0), 0.5),
        (eave(30.0, 3.5), 0.3),
        (eave(30.0, 3.0), 2.5),
        (gable(), 0.01),
        (gable(), 0.8),
        (eave(45.0, 3.0), 0.3),
        (eave(45.0, 4.0), 0.01),
        (eave(45.0, 4.0), 0.0),
        (eave(60.0, 3.5), 0.3),
        (eave(30.0, 4.0), 1.5),
        (eave(60.0, 3.5), 0.5),
    ];
    layers_in_every_pose(
        &pts,
        &defs,
        &[
            ((5.9, 2.3), &[3.9]),
            ((5.9, 2.505), &[3.9]),
            ((5.9, 3.0), &[4.1]),
        ],
    );
}

/// MODEL-012, MODEL-008: of upright walls that lie in the line of a plane that
/// comes in between them, each is asked on its own hand (math review
/// own-core-93, MATH-002; generated roof 2/23/1372). The plane of the bump's
/// front `x = 8.5`, 45 degrees from 3.5, comes to `x = 8` at 4.0. There the wall
/// `y in [4, 5]`, 45 degrees from 3.5 on `x = 8.8`, stands to 4.3, and so does
/// the short stretch of it south of the bump's own back: the plane ends on the
/// wall, which goes on over the gap to `y = 2.5`. As drawn only the far stretch
/// was asked and the bump's plane had gone on instead.
#[test]
fn a_plane_between_two_stretches_of_one_wall_ends_on_it_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (0.5, 0.0),
        (0.5, -0.5),
        (2.5, -0.5),
        (2.5, 0.0),
        (8.0, 0.0),
        (8.0, 1.0),
        (8.0, 2.0),
        (8.5, 2.0),
        (8.5, 4.0),
        (8.0, 4.0),
        (8.0, 5.0),
        (8.0, 8.0),
        (7.0, 8.0),
        (7.0, 11.0),
        (5.0, 11.0),
        (5.0, 8.0),
        (0.0, 8.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(30.0, 3.0), 0.5),
        (gable(), 0.01),
        (eave(30.0, 3.5), 0.5),
        (eave(45.0, 3.0), 0.0),
        (eave(30.0, 3.5), 0.01),
        (eave(45.0, 3.5), 0.8),
        (eave(45.0, 3.0), 1.5),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 3.5), 0.0),
        (gable(), 0.0),
        (eave(45.0, 3.5), 0.8),
        (eave(45.0, 3.5), 0.3),
        (eave(45.0, 4.0), 1.5),
        (eave(30.0, 4.0), 0.5),
        (eave(45.0, 3.0), 2.5),
        (eave(30.0, 3.5), 1.5),
        (eave(60.0, 3.5), 0.0),
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 4.0), 0.0),
    ];
    let areas: Vec<f64> = (every_pose_of(&pts, &defs).into_iter())
        .map(|(pose, r, _, _)| r.unwrap_or_else(|e| panic!("{pose}: {e:?}")).area())
        .collect();
    assert!((areas[0] - 126.217911).abs() < 1e-5, "{}", areas[0]);
    assert!(
        areas.iter().all(|a| (a - areas[0]).abs() < 1e-6),
        "{areas:?}"
    );
    layers_in_every_pose(
        &pts,
        &defs,
        &[
            // The wall's plane behind it, the bump's before.
            ((7.5, 3.0), &[12.3 - 7.5]),
            ((7.9, 3.9), &[12.3 - 7.9]),
            ((8.2, 3.0), &[12.0 - 8.2]),
        ],
    );
}

/// MODEL-010, MODEL-012: a lower plane that goes on beneath the overhang beside
/// a closed recess has its eave there too (math review own-core-93, MATH-002;
/// generated roof 3/21/648). The wall `x = 6`, `y in [1, 2]`, has 1 m of
/// overhang at 3.0 beside the recess `[4.5, 6] x [2, 3]`; its neighbour in the
/// recess, `y = 2`, has 0.3 m, so its eave line on `x = 7` runs from 1.0 to 2.3.
/// The overhang from 3.504 across the recess begins at `y = 2 + 0.3 / 1.3`, where
/// those of the two sides meet; the 0.069 m under it were left out as drawn.
#[test]
fn a_lower_eave_goes_on_under_the_overhang_beside_a_closed_recess_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (6.0, 0.0),
        (6.0, 1.0),
        (6.0, 2.0),
        (4.5, 2.0),
        (4.5, 3.0),
        (6.0, 3.0),
        (6.0, 8.0),
        (5.75, 8.0),
        (5.5, 8.0),
        (5.5, 9.0),
        (2.5, 9.0),
        (2.5, 8.0),
        (0.0, 8.0),
        (0.0, 6.0),
        (-0.75, 6.0),
        (-0.75, 5.0),
        (0.0, 5.0),
    ];
    let defs = [
        (eave(30.0, 3.0), 0.3),
        (eave(45.0, 3.501), 0.8),
        (eave(45.0, 3.0), 1.0),
        (eave(30.0, 3.001), 0.3),
        (broken(45.0, 3.0, &[(3.4, 60.0)]), 0.3),
        (eave(45.0, 3.006), 1.0),
        (eave(30.0, 3.504), 1.0),
        (eave(30.0, 3.505), 1.0),
        (broken(45.0, 3.5, &[(4.7, 30.0)]), 0.8),
        (eave(45.0, 3.501), 0.5),
        (eave(45.0, 3.505), 1.0),
        (eave(45.0, 3.505), 0.0),
        (broken(45.0, 3.004, &[(3.804, 30.0)]), 1.0),
        (eave(30.0, 3.001), 0.5),
        (gable(), 1.5),
        (eave(45.0, 3.505), 0.0),
        (eave(60.0, 3.5), 0.5),
        (eave(30.0, 3.0), 0.5),
    ];
    let mut whole = Vec::new();
    for (pose, r, f, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let at = |x: f64, y: f64| f(x, y);
        let (from, to) = (at(7.0, 1.0), at(7.0, 2.3));
        let near = |p: [f64; 3], q: (f64, f64)| (p[0] - q.0).hypot(p[1] - q.1) < 1e-6;
        let eaves: Vec<_> = r.lines.iter().filter(|l| l.kind == Eave).collect();
        let low: Vec<_> = (eaves.iter())
            .filter(|l| (l.a[2] - 3.0).abs() < 1e-6)
            .filter(|l| near(l.a, from) || near(l.b, from))
            .collect();
        assert_eq!(low.len(), 1, "{pose}");
        assert!(
            near(low[0].a, to) || near(low[0].b, to),
            "{pose}: {:?}",
            low[0]
        );
        whole.push(eaves.iter().map(|l| l.length()).sum::<f64>());
    }
    assert!(
        whole.iter().all(|w| (w - whole[0]).abs() < 1e-6),
        "{whole:?}"
    );
}

/// The walls of the generated roof 3/23/470, its recess `[0, 0.5] x [5.5, 6]`
/// just closed by an overhang of 0.5 and a side without one; the back of the
/// recess with the definition `back`.
fn house_470(back: Profile) -> House {
    let pts = vec![
        (0.0, 0.0),
        (3.0, 0.0),
        (8.0, 0.0),
        (8.0, 0.5),
        (8.0, 1.0),
        (7.0, 1.0),
        (7.0, 1.5),
        (8.0, 1.5),
        (8.0, 8.0),
        (6.0, 8.0),
        (6.0, 7.6),
        (5.5, 7.6),
        (5.5, 8.0),
        (4.5, 8.0),
        (0.0, 8.0),
        (0.0, 7.0),
        (0.0, 6.0),
        (0.5, 6.0),
        (0.5, 5.5),
        (0.0, 5.5),
    ];
    let defs = vec![
        (eave(30.0, 3.5), 0.8),
        (eave(60.0, 3.505), 0.0),
        (eave(45.0, 3.505), 0.5),
        (eave(45.0, 3.497), 0.5),
        (eave(30.0, 3.0), 0.3),
        (eave(30.0, 3.004), 0.3),
        (gable(), 0.5),
        (broken(45.0, 3.501, &[(4.301, 70.0)]), 1.5),
        (eave(60.0, 3.497), 0.5),
        (eave(45.0, 3.5), 0.0),
        (eave(60.0, 3.0), 0.5),
        (eave(45.0, 3.001), 0.8),
        (eave(30.0, 2.997), 1.0),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 3.505), 0.5),
        (eave(45.0, 3.004), 0.5),
        (eave(45.0, 3.5), 0.5),
        (back, 0.5),
        (eave(60.0, 3.5), 0.0),
        (eave(60.0, 3.501), 0.0),
    ];
    (pts, defs)
}

/// MODEL-002, MODEL-008: a roof with a closed recess in which a lower plane still
/// comes in through a higher wall is refused by name (generated roof 3/23/470).
/// By hand: the plane of the north wall `x in [4.5, 5.5]`, 30 degrees from 2.997
/// on `y = 9`, is at `2.997 + tan 30 = 3.574` on `y = 8`; the wall `x in [6, 8]`
/// on that line stands to `3.497 + 0.5 tan 60 = 4.363`. The sweep carried that
/// plane under it to `x = 6.015`, over the roof of the wall `x = 6` between.
#[test]
fn a_lower_plane_through_a_wall_of_a_house_with_a_closed_recess_is_refused_in_every_pose() {
    let (pts, defs) = house_470(broken(60.0, 3.0, &[(3.8, 70.0)]));
    for (pose, r, _, _) in every_pose_of(&pts, &defs) {
        let why = tectora_roof::RoofError::NotCovered(tectora_roof::Refusal::Through);
        assert_eq!(r.map(|r| r.area()), Err(why), "{pose}");
    }
}

/// MODEL-002: a recess that its overhangs just close leaves nothing in the eave
/// outline, whatever eave its back is given (math review own-core-90, MATH-002).
/// The recess `[0, 0.5] x [4.5, 5]` of a 12 x 8 m house, one side with an
/// overhang of 0.5 and one with none: all three sides came down to the one point
/// `(0, 4.5)` of the outline and stayed there, and from an eave a millimetre
/// above its sides on the back had a plane.
///
/// By hand, all other planes at 40 degrees from 3.5: the outline is
/// `12.5 x 9 + 0.5 x 4 = 114.5`; the west wall south of the recess has 60 degrees
/// from `x = 0` and is level with the one north of it, from `x = -0.5`, at
/// `w = 0.5 tan 40 / (tan 60 - tan 40)`, along 5 m.
#[test]
fn the_back_of_a_just_closed_recess_gives_one_roof_whatever_its_eave() {
    let pts = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 8.0),
        (0.0, 8.0),
        (0.0, 5.0),
        (0.5, 5.0),
        (0.5, 4.5),
        (0.0, 4.5),
    ];
    let (tan, cos) = (40f64.to_radians().tan(), 40f64.to_radians().cos());
    let w = 0.5 * tan / (3f64.sqrt() - tan);
    let area = (114.5 - 5.0 * w) / cos + 5.0 * w * 2.0;
    assert!((area - 151.100894).abs() < 1e-5, "by hand {area}");
    let backs = [2.9, 3.3, 3.495, 3.5, 3.501, 3.5049, 3.506, 4.0].map(|z| eave(60.0, z));
    for (k, back) in backs.into_iter().chain([gable()]).enumerate() {
        let defs = [
            (eave(40.0, 3.5), 0.5),
            (eave(40.0, 3.5), 0.5),
            (eave(40.0, 3.5), 0.5),
            (eave(40.0, 3.5), 0.5),
            (eave(40.0, 3.5), 0.5),
            (back, 0.5),
            (eave(60.0, 3.5), 0.0),
            (eave(60.0, 3.5), 0.0),
        ];
        for (pose, r, _, _) in every_pose_of(&pts, &defs) {
            let r = r.unwrap_or_else(|e| panic!("back {k}, {pose}: {e:?}"));
            assert!(
                (r.area() - area).abs() < 1e-5,
                "back {k}, {pose}: {}",
                r.area()
            );
            assert!(r.under_overhangs.abs() < 1e-6, "back {k}, {pose}");
        }
    }
}

/// The same of the generated roof 3/23/470 (MATH-002): its back at 3.5, 3.501,
/// 3.5049 and 3.506 gave 119.565, 117.101, 119.264 and 118.671 m². The answer is
/// one now: the refusal of the lower plane above.
#[test]
fn house_470_gives_one_answer_whatever_the_eave_of_its_back() {
    let backs =
        [3.0, 3.499, 3.5, 3.501, 3.5049, 3.506, 4.5].map(|z| broken(60.0, z, &[(z + 0.8, 70.0)]));
    for (k, back) in backs.into_iter().chain([gable()]).enumerate() {
        let (pts, defs) = house_470(back);
        for (pose, r, _, _) in every_pose_of(&pts, &defs) {
            let why = tectora_roof::RoofError::NotCovered(tectora_roof::Refusal::Through);
            assert_eq!(r.map(|r| r.area()), Err(why), "back {k}, {pose}");
        }
    }
}

/// MODEL-013: a height is the same as another or above or below it, also where the
/// two are one tolerance apart (math review own-core-90, MATH-007). With one eave
/// a nanometre off the others the sweep neither met it at their height nor came to
/// it later, and 12 x 8 m with 0.5 m of overhang had 31 or 13 m of eaves for the
/// `2 (13 + 9) = 44` round its outline; an L-shaped house has the same 44, and one
/// with gables at its ends 26.
#[test]
fn an_eave_a_nanometre_off_keeps_every_eave_line_in_every_pose() {
    let whole = [(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)];
    let ell = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 5.0),
        (6.0, 5.0),
        (6.0, 8.0),
        (0.0, 8.0),
    ];
    type House<'a> = (&'a [(f64, f64)], bool, f64);
    let houses: [House<'_>; 3] = [
        (&whole, false, 44.0),
        (&whole, true, 26.0),
        (&ell, false, 44.0),
    ];
    for (pts, gables, eaves) in houses {
        for off in [-2.0, -1.1, -1.0, -0.9, -0.5, 0.5, 0.9, 1.0, 1.1, 2.0] {
            for wall in 0..pts.len() {
                let defs: Vec<(Profile, f64)> = (0..pts.len())
                    .map(|k| match gables && k % 2 == 1 {
                        true => (gable(), 0.5),
                        false if k == wall => (eave(40.0, 3.0 + off * 1e-9), 0.5),
                        false => (eave(40.0, 3.0), 0.5),
                    })
                    .collect();
                for (pose, r, _, _) in every_pose_of(pts, &defs) {
                    let r = r.unwrap_or_else(|e| panic!("wall {wall} {off} nm, {pose}: {e:?}"));
                    let got = r.length(tectora_roof::LineKind::Eave);
                    assert!(
                        (got - eaves).abs() < 1e-6,
                        "wall {wall} {off} nm, {pose}: {got}"
                    );
                }
            }
        }
    }
}

/// MODEL-008: an eave is level with the lowest of its group and with no other,
/// so no eave moves more than 5 mm however many walls stand in the line (math
/// review own-core-90, GAP-MATH-001, MATH-004). The south side of a 12 x 8 m
/// house of 40 degrees with gables at its ends, its walls 40 degrees but for one
/// of 25 whose eave is the highest: `flat` is the height of the group of that one,
/// `long` its length in the eave line. 5 mm are 5 mm whatever the digits after them
/// say: 3.005 - 3, 3.015 - 3.01 and 8.005 - 8 lie on both sides of it as binary
/// numbers.
///
/// By hand, `s` the depth from the south eave line: beyond 5 mm as within them each
/// wall keeps its pitch and a step parts it from the next, for on their wall line
/// the planes are 18 cm apart (`3 + 0.5 tan 40 = 3.4195`, `3.0051 + 0.5 tan 25 =
/// 3.2383`) and none is caught up there (`MODEL-008`, decided 2026-12-24). The flat
/// plane goes up to the north one at `(9 tan 40 + 3 - flat) / (tan 40 + tan 25)`,
/// over `long`; all else of the 13 x 9 m is at 40 degrees, at whatever height:
/// 145.145787 m², 148.062574, 149.357617 and 145.140758 for the rows that are not
/// all one group (until then the flat plane went on across the whole side,
/// 137.594147, 137.593916, 137.715906 and 137.566480).
#[test]
fn eaves_in_line_are_level_with_the_lowest_of_their_group_in_every_pose() {
    let (t, c) = (|d: f64| d.to_radians().tan(), |d: f64| d.to_radians().cos());
    let apart = |long: f64, flat: f64| {
        let top = (9.0 * t(40.0) + 3.0 - flat) / (t(40.0) + t(25.0));
        (117.0 - long * top) / c(40.0) + long * top / c(25.0)
    };
    // Level walls part at a step: each rises to the north plane by itself.
    let level = |flat: f64| {
        let top = 9.0 * t(40.0) / (t(40.0) + t(25.0));
        (117.0 - flat * top) / c(40.0) + flat * top / c(25.0)
    };
    let steps = |n: usize, by: f64| (0..n).map(|k| 3.0 + by * k as f64).collect::<Vec<_>>();
    let cases = [
        // Two groups of two; the last walls 3 and 3.5 m in the eave line.
        (vec![3.0, 3.005, 3.01, 3.015], vec![2, 3], apart(6.5, 3.01)),
        // 3.004 is level with 3 and 3.008 is not.
        (vec![3.0, 3.008, 3.004], vec![1], apart(4.0, 3.008)),
        // Five groups of two.
        (steps(10, 0.004), vec![8, 9], apart(2.9, 3.032)),
        (vec![3.0, 3.005], vec![1], level(6.5)),
        (vec![3.01, 3.015], vec![1], level(6.5)),
        (vec![8.0, 8.005], vec![1], level(6.5)),
        (vec![8.0, 8.005 + 1e-6], vec![1], apart(6.5, 3.005001)),
    ];
    for (eaves, flat, area) in cases {
        let n = eaves.len();
        let low = eaves[0];
        let mut pts: Vec<(f64, f64)> = (0..n).map(|k| (12.0 * k as f64 / n as f64, 0.0)).collect();
        pts.extend([(12.0, 0.0), (12.0, 8.0), (0.0, 8.0)]);
        let mut defs: Vec<(Profile, f64)> = (eaves.iter().enumerate())
            .map(|(k, z)| (eave(if flat.contains(&k) { 25.0 } else { 40.0 }, *z), 0.5))
            .collect();
        defs.extend([(gable(), 0.5), (eave(40.0, low), 0.5), (gable(), 0.5)]);
        for (pose, r, _, _) in every_pose_of(&pts, &defs) {
            let r = r.unwrap_or_else(|e| panic!("{eaves:?}, {pose}: {e:?}"));
            assert!(
                (r.area() - area).abs() < 1e-5,
                "{eaves:?}, {pose}: {}, by hand {area}",
                r.area()
            );
        }
    }
}

/// MODEL-008: walls in one line whose eaves are no more than 5 mm apart are
/// level as drawn and lie on the lowest (math review own-core-87,
/// GAP-MATH-001). A 12 x 8 m house of 40 degrees, eaves at 3 and 0.5 m of
/// overhang, whose south wall has the pitch `p` east of `x = 6`: 25 degrees
/// with its eave up to 5 mm higher, or 55 up to 5 mm lower. As drawn 2 nm
/// apart the flatter plane took the other's whole stretch.
///
/// By hand, `u` the depth from the south eave line and `t = tan p`: the east
/// half rises to the north plane at `u1 = 9 tan 40 / (tan 40 + t)`, the hips
/// at its ends run `t / tan 40` along the eave per metre of depth, and a step
/// parts the two halves on `x = 6`. The plan at `p` is `6.5 u1`, less the
/// triangle `u1² t / (2 tan 40)` where the east end is a hip; all else of the
/// 13 x 9 m is at 40 degrees. More than 5 mm apart it is the same roof, moved by as
/// much: on the wall line the two planes are 18 cm apart (at 25 degrees; 29 cm at
/// 55), and neither catches the other up (`MODEL-008`, decided 2026-12-24). With the
/// eave `e` higher `u1 = (9 tan 40 - e) / (tan 40 + t)`, and the hip begins `e / tan
/// 40` in from the corner, or, `e` lower, at the depth `e / t`: 5.1 mm apart
/// 147.024146 m² with 25 degrees and hips, 145.140858 with gables, 158.090391 and
/// 162.222887 with 55 (until then the flatter plane went on along the whole side,
/// 141.296254 m² for the first).
#[test]
fn eaves_in_line_within_drawn_eps_are_level_in_every_pose() {
    let pts = [(0.0, 0.0), (6.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)];
    let (tan, cos) = (|d: f64| d.to_radians().tan(), |d: f64| d.to_radians().cos());
    let a = tan(40.0);
    let area = |plan: f64, p: f64| (117.0 - plan) / cos(40.0) + plan / cos(p);
    for (p, up) in [(25.0, 1.0), (55.0, -1.0)] {
        for hipped in [true, false] {
            let end = if hipped { eave(40.0, 3.0) } else { gable() };
            let house = |d: f64| {
                [
                    (eave(40.0, 3.0), 0.5),
                    (eave(p, 3.0 + up * d), 0.5),
                    (end.clone(), 0.5),
                    (eave(40.0, 3.0), 0.5),
                    (end.clone(), 0.5),
                ]
            };
            let ends = if hipped { 1.0 } else { 0.0 };
            let u1 = 9.0 * a / (a + tan(p));
            let level = area(6.5 * u1 - ends * u1 * u1 * tan(p) / (2.0 * a), p);
            // Beyond the threshold too each has its own.
            let e = up * 0.0051;
            let u2 = (9.0 * a - e) / (a + tan(p));
            let cut = if e > 0.0 {
                e * u2 / a + u2 * u2 * tan(p) / (2.0 * a)
            } else {
                (u2 + e / tan(p)).powi(2) * tan(p) / (2.0 * a)
            };
            let apart = area(6.5 * u2 - ends * cut, p);
            for d in [0.0, 2e-9, 1e-7, 1e-6, 1e-3, 0.0049, 0.0051] {
                let want = if d < 0.005 { level } else { apart };
                for (pose, r, _, _) in every_pose_of(&pts, &house(d)) {
                    let r = r.unwrap_or_else(|e| panic!("{pose} {p} {d}: {e:?}"));
                    // Eaves `d` apart move the planes' ends by as much; those
                    // that are not level are where they are drawn.
                    assert!(
                        (r.area() - want).abs() < 1e-6 + if d < 0.005 { 10.0 * d } else { 0.0 },
                        "{pose}, {p} degrees, hipped {hipped}, {d}: {}, by hand {want}",
                        r.area()
                    );
                    let eaves = if hipped { 44.0 } else { 26.0 };
                    let got = r.length(tectora_roof::LineKind::Eave);
                    assert!((got - eaves).abs() < 1e-6 + 10.0 * d, "{pose} {d}: {got}");
                }
            }
        }
    }
}

/// MODEL-008: a plane goes on over the side beside it only, not over one that
/// lies beyond a wall in their line that keeps its own (math review own-core-90,
/// MATH-005; generated roof 3/23/1123). East side of the house: a wall `y in
/// [0.5, 1]` of 30 degrees from 3.0 on `x = 7.5`, a bay `[6, 7] x [1, 3]`, a
/// wall `y in [3, 4]` of 60 degrees from 3.5 on `x = 6.5` and a gable
/// `y in [4, 6]`. The first wall's plane was handed the gable's side behind the
/// second one's back.
///
/// By hand, with `t = tan 30`: over `(5.8, 5)`, behind the gable, only the
/// north wall's plane from 3.504 on `y = 6.5` at 45 degrees, 5.004; the first
/// wall's would be there at `3 + 1.7 t = 3.98`. That plane ends where the bay's
/// side planes, 30 degrees from 3.004 on `y = 1` and 45 from 3.004 on `y = 3`,
/// meet: `y - 1 = 2 / (1 + t)`, `y = 2.268`. Over `(5.5, 2.2)` it is alone at
/// `3 + 2 t`; over `(5.5, 2.35)` the south wall's is, 45 degrees from 3.5 on
/// `y = 0` or its upper part of 60 degrees from 4.205 at `y = 1.2 / t`.
/// The faces inside the walls are those of the house without overhangs.
#[test]
fn a_plane_does_not_go_on_beyond_a_wall_that_keeps_its_side_in_any_pose() {
    let pts = [
        (0.0, 0.0),
        (3.0, 0.0),
        (6.0, 0.0),
        (6.0, 0.5),
        (6.0, 1.0),
        (7.0, 1.0),
        (7.0, 3.0),
        (6.0, 3.0),
        (6.0, 4.0),
        (6.0, 6.0),
        (5.0, 6.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(30.0, 3.5), 0.0),
        (broken(30.0, 3.005, &[(4.205, 60.0)]), 0.0),
        (eave(45.0, 3.506), 1.0),
        (eave(30.0, 3.0), 1.5),
        (eave(30.0, 3.004), 0.0),
        (broken(60.0, 3.006, &[(3.806, 70.0)]), 0.5),
        (eave(45.0, 3.004), 0.0),
        (eave(60.0, 3.5), 0.5),
        (gable(), 1.0),
        (eave(45.0, 3.504), 0.5),
        (gable(), 0.0),
        (eave(45.0, 3.004), 0.5),
    ];
    let t = 30f64.to_radians().tan();
    layers_in_every_pose(
        &pts,
        &defs,
        &[
            ((5.8, 5.0), &[5.004]),
            ((5.5, 2.2), &[3.0 + 2.0 * t]),
            ((5.5, 2.35), &[4.205 + (2.35 - 1.2 / t) / t]),
        ],
    );
}

/// MODEL-017: what has come in under an overhang goes on beside it as far as
/// the ridge with the wall across from its own, or that wall's line (math
/// review own-core-90, MATH-005; generated roof 2/22/4965). The east side of
/// the house has a recess `x > 8.5, y in [0.5, 3.5]` under the 1.5 m overhang
/// of its back (45 degrees from 3.0 on `x = 10`), and north of it a wing whose
/// north wall `y = 5.25, x in [8.5, 9]` has 30 degrees from 3.0 on `y = 5.55`
/// and whose south wall `y = 3.5` has 30 degrees from 3.5 on `y = 3`.
///
/// By hand, `t = tan 30`: the two planes of the wing meet where
/// `3 + (5.55 - y) t = 3.5 + (y - 3) t`, at `y = 3.842`. So over `(8.8, 4)`
/// the north one lies at `3 + 1.55 t` under the back's overhang at 4.2; over
/// `(8.8, 3.7)` and `(8.7, 3.4)` there is none of it. Over the first it went on, at
/// 4.068, to the line of the south wall.
#[test]
fn a_plane_goes_on_no_farther_than_the_wall_across_in_any_pose() {
    let pts = [
        (0.0, 0.0),
        (0.5, 0.0),
        (1.0, 0.0),
        (1.0, 0.25),
        (1.5, 0.25),
        (1.5, 0.0),
        (2.5, 0.0),
        (10.0, 0.0),
        (10.0, 0.25),
        (10.0, 0.5),
        (8.5, 0.5),
        (8.5, 3.5),
        (10.0, 3.5),
        (10.0, 4.5),
        (10.0, 6.0),
        (9.0, 6.0),
        (9.0, 5.25),
        (8.5, 5.25),
        (8.5, 6.0),
        (7.5, 6.0),
        (0.0, 6.0),
        (0.0, 5.0),
    ];
    let defs = [
        (eave(30.0, 4.0), 0.5),
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 3.0), 0.3),
        (eave(45.0, 3.5), 0.8),
        (eave(30.0, 4.0), 0.0),
        (eave(45.0, 3.5), 0.5),
        (eave(30.0, 4.0), 0.8),
        (eave(60.0, 3.0), 2.5),
        (eave(45.0, 3.0), 1.5),
        (eave(45.0, 4.0), 0.0),
        (eave(45.0, 3.0), 1.5),
        (eave(30.0, 3.5), 0.5),
        (eave(60.0, 4.0), 0.8),
        (eave(45.0, 3.5), 2.5),
        (eave(45.0, 3.0), 1.5),
        (eave(30.0, 4.0), 0.8),
        (eave(30.0, 3.0), 0.3),
        (gable(), 0.01),
        (eave(30.0, 3.5), 0.5),
        (eave(45.0, 4.0), 2.5),
        (eave(60.0, 3.5), 0.5),
        (eave(45.0, 4.0), 0.0),
    ];
    let north = |y: f64| 3.0 + (5.55 - y) * 30f64.to_radians().tan();
    for (pose, r, f, _) in every_pose_of(&pts, &defs) {
        let r = r.unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        for (x, y, there) in [(8.8, 4.0, true), (8.8, 3.7, false), (8.7, 3.4, false)] {
            let at = f(x, y);
            let got = heights_over(&r, at.0, at.1);
            let has = got.iter().any(|z| (z - north(y)).abs() < 1e-6);
            assert_eq!(has, there, "{pose}, over ({x}, {y}): {got:?}");
        }
    }
}
