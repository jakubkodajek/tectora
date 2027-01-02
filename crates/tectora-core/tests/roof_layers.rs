//! MODEL-002, MODEL-012, MODEL-017, MODEL-024: one building whose overhangs
//! close a recess, lie over a lower roof or end at a neighbour's eave line, by
//! hand and in every pose with the corners stored to a millimetre.

mod support;

use std::collections::BTreeMap;

use support::*;
use tectora_core::check::WarningKind;
use tectora_core::geom::Point2;
use tectora_core::model::HalfHip;
use tectora_core::{EdgeDef, Project};

/// `p` with every corner where `to` puts it.
fn put(p: &Project, to: impl Fn(f64, f64) -> (f64, f64)) -> Project {
    let mut out = p.clone();
    for e in out.parts.iter_mut().flat_map(|q| &mut q.edges) {
        let (x, y) = to(e.start.x, e.start.y);
        e.start = Point2::new(x, y);
    }
    out
}

/// `p` drawn again turned by `deg`, the corners stored to the millimetre.
fn turned(p: &Project, deg: f64) -> Project {
    let (sin, cos) = deg.to_radians().sin_cos();
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    put(p, |x, y| (mm(x * cos - y * sin), mm(x * sin + y * cos)))
}

/// Every 5 degrees round, 30 among them, and 37.3.
fn degrees() -> impl Iterator<Item = f64> {
    (1..72).map(|k| 5.0 * f64::from(k)).chain([37.3])
}

/// `p` in every pose that leaves its lengths as they are but for the
/// arithmetic, with how far its figures may be off: as drawn, from another
/// corner on, moved, mirrored and turned.
fn exact_poses(p: &Project) -> Vec<(String, Project, f64)> {
    let mut mirrored = put(p, |x, y| (-x, y));
    mirrored.parts[0].normalize_ccw();
    let mut from_another = p.clone();
    from_another.parts[0].edges.rotate_left(2);
    let mut out = vec![
        ("as drawn".to_string(), p.clone()),
        ("from another corner".to_string(), from_another),
        ("mirrored".to_string(), mirrored),
    ];
    for (dx, dy) in [
        (3.7, 8.1),
        (50.0, 50.0),
        (137.31, -52.77),
        (1999.123, 1777.777),
    ] {
        out.push((format!("moved {dx} {dy}"), put(p, |x, y| (x + dx, y + dy))));
    }
    for deg in degrees() {
        let (sin, cos) = deg.to_radians().sin_cos();
        let q = put(p, |x, y| (x * cos - y * sin, x * sin + y * cos));
        out.push((format!("turned {deg}, not rounded"), q));
    }
    out.into_iter().map(|(n, q)| (n, q, 1e-4)).collect()
}

/// [`exact_poses`], and `p` and its mirror image turned with the corners stored
/// to the millimetre, whose figures may be off by what that leaves.
fn poses(p: &Project) -> Vec<(String, Project, f64)> {
    let mut out = exact_poses(p);
    let mirrored = out[2].1.clone();
    for deg in degrees() {
        out.push((format!("turned {deg}"), turned(p, deg), 0.03));
        let q = turned(&mirrored, deg);
        out.push((format!("mirrored, turned {deg}"), q, 0.03));
    }
    out
}

/// The lines of `roof` by code, the verges on the left and on the right, which a
/// mirror image has the other way round, together as `O`.
fn codes(roof: &Roof) -> BTreeMap<&str, f64> {
    let mut out = BTreeMap::new();
    for (code, len) in &roof.lines {
        let code = match code.as_str() {
            "OL" | "OR" => "O",
            code => code,
        };
        *out.entry(code).or_insert(0.0) += len;
    }
    out
}

/// A roof by hand: its area, its highest point and its lines by code; the codes
/// not named have none.
struct Meant<'a> {
    area: f64,
    top: f64,
    lines: Vec<(&'a str, f64)>,
}

/// The warnings of `roof` that say that some of an overhang has no roof.
fn left_out(roof: &Roof) -> impl Iterator<Item = WarningKind> {
    let says = |k: &WarningKind| {
        matches!(
            k,
            WarningKind::OverhangLeftOut | WarningKind::LayerLeftOut | WarningKind::OutsideOutline
        )
    };
    kinds(roof, 0).into_iter().filter(says)
}

/// What is wrong with the roof of `p` against its area, some of its lines and its
/// highest point (`top`) by hand, and in any other pose against that roof as drawn.
fn by_hand(name: &str, p: &Project, area: f64, lines: &[(&str, f64)]) -> Vec<String> {
    let roof = calc(p);
    if let Some(e) = &roof.geos[0].error {
        return vec![format!("{name}: {e:?}")];
    }
    let mut wrong = Vec::new();
    let mut ask = |what: &str, got: f64, want: f64| {
        if (got - want).abs() > 1e-3 {
            wrong.push(format!("{name}: {what} {got:.4} by hand {want:.4}"));
        }
    };
    ask("area", roof.area, area);
    for (code, len) in lines {
        let got = match *code {
            "top" => roof.max_z(),
            code => codes(&roof).get(code).copied().unwrap_or(0.0),
        };
        ask(code, got, *len);
    }
    let drawn = Meant {
        area: roof.area,
        top: roof.max_z(),
        lines: codes(&roof).into_iter().collect(),
    };
    wrong.extend(against(name, poses(p), &drawn));
    wrong
}

/// What is wrong with the roof in any of `poses` against `want`.
fn against(name: &str, poses: Vec<(String, Project, f64)>, want: &Meant<'_>) -> Vec<String> {
    let mut wrong = Vec::new();
    for (pose, q, slack) in poses {
        let roof = calc(&q);
        if let Some(e) = &roof.geos[0].error {
            wrong.push(format!("{name} {pose}: {e:?}"));
            continue;
        }
        let mut ask = |what: &str, got: f64, want: f64| {
            if (got - want).abs() > slack {
                wrong.push(format!("{name} {pose}: {what} {got:.4} by hand {want:.4}"));
            }
        };
        ask("area", roof.area, want.area);
        ask("top", roof.max_z(), want.top);
        let got = codes(&roof);
        for (code, len) in &want.lines {
            ask(code, got.get(code).copied().unwrap_or(0.0), *len);
        }
        for (code, len) in &got {
            if !want.lines.iter().any(|(c, _)| c == code) {
                ask(code, *len, 0.0);
            }
        }
        wrong.extend(left_out(&roof).map(|k| format!("{name} {pose}: told {k:?}")));
    }
    wrong
}

fn none(wrong: &[String]) {
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// A wall of `walls`: `x`, `y`, pitch, eave height, overhang.
type Drawn = (f64, f64, f64, f64, f64);

fn walls(of: &[Drawn]) -> Vec<EdgeDef> {
    of.iter()
        .map(|&(x, y, pitch, eave, over)| edge(x, y, pitch, eave, over))
        .collect()
}

/// An 11 x 8 m hipped house, 35 degrees from 3.0, overhang 0.5, with a recess
/// 2 m deep and `wide` in the south from `x = 5` on, whose sides have the
/// overhangs `left` and `right`.
fn with_recess(left: f64, right: f64, wide: f64) -> Project {
    let far = 5.0 + wide;
    project(walls(&[
        (0.0, 0.0, 35.0, 3.0, 0.5),
        (5.0, 0.0, 35.0, 3.0, left),
        (5.0, 2.0, 35.0, 3.0, 0.5),
        (far, 2.0, 35.0, 3.0, right),
        (far, 0.0, 35.0, 3.0, 0.5),
        (11.0, 0.0, 35.0, 3.0, 0.5),
        (11.0, 8.0, 35.0, 3.0, 0.5),
        (0.0, 8.0, 35.0, 3.0, 0.5),
    ]))
}

/// MODEL-002, MODEL-012 (MATH-R1-01): two facing overhangs 5 mm short of each
/// other are `DRAWN_EPS` apart and meet, whatever the last digits of the corners.
/// The closed recess leaves the hip roof of the eave outline, `12 x 9`: the area
/// `108 / cos 35 = 131.8437`, the eaves `2 (12 + 9) = 42`, the ridge `12 - 9 = 3`
/// at `3 + 4.5 tan 35 = 6.1509`, and four hips over `4.5 x 4.5` of plan. Where the
/// corners are whole centimetres and the 5 mm are in the overhangs a drawing
/// turned and stored to the millimetre gives them back (`MODEL-026`), and the
/// recess is closed there too. 6 mm short it stays open: the slit `0.006 x 2` is
/// no roof and its two sides are eaves, `42 + 2 · 2 = 46`.
#[test]
fn overhangs_five_millimetres_short_of_each_other_close_a_recess_in_every_pose() {
    let hip = slant(4.5f64.hypot(4.5), 4.5 * tan(35.0));
    let want = Meant {
        area: 108.0 / cos(35.0),
        top: 3.0 + 4.5 * tan(35.0),
        lines: vec![("F", 3.0), ("G", 4.0 * hip), ("T", 42.0)],
    };
    let mut wrong = Vec::new();
    for (left, right) in [
        (0.5, 0.5),
        (0.3, 0.3),
        (0.4, 0.6),
        (0.25, 0.35),
        (0.8, 0.2),
        (0.5, 0.0),
        (0.0, 0.33),
    ] {
        let p = with_recess(left, right, left + right + 0.005);
        wrong.extend(against(
            &format!("{left} + {right}"),
            exact_poses(&p),
            &want,
        ));
    }
    for (left, right) in [(0.5, 0.495), (0.3, 0.295), (0.595, 0.4), (0.495, 0.0)] {
        let p = with_recess(left, right, left + right + 0.005);
        wrong.extend(against(&format!("{left} + {right}"), poses(&p), &want));
    }
    none(&wrong);
    let open = calc(&with_recess(0.5, 0.5, 1.006));
    assert!(
        (open.area - 107.988 / cos(35.0)).abs() < 1e-4,
        "{}",
        open.area
    );
    assert!((open.line("T") - 46.0).abs() < 1e-4, "{}", open.line("T"));
}

/// A house `(0, 0) (12, 0) (10, 8) (0, 8)` at 40 degrees, its eaves south and
/// north with overhangs of `over`, its gables with one of `verge`.
fn oblique_end(over: f64, verge: f64) -> Project {
    project(walls(&[
        (0.0, 0.0, 40.0, 3.0, over),
        (12.0, 0.0, G, 3.0, verge),
        (10.0, 8.0, 40.0, 3.0, over),
        (0.0, 8.0, G, 3.0, verge),
    ]))
}

/// MODEL-024, GEO-010 (ROOF-R1-04): a plane that passes over a gable ends in a
/// verge on the gable's eave line, and where that line cuts the end off the strip
/// of the eave beside it nothing of the overhang is missing. The oblique gable
/// runs by `x = 12 - y / 4`, its eave line `w = v sqrt(1 + 1 / 16)` farther out, so
/// the roof is `11 + w + v` wide at half its depth, where the ridge is, and its
/// eaves are twice that together. Its plan is `(8 + 2 o)` times as much, and its
/// verges go up over `4 + o` of depth, on the oblique end over
/// `(4 + o) sqrt(1 + 1 / 16)`. Flush, with overhangs of 0.5: 99 / cos 40 = 129.235.
#[test]
fn a_gable_that_cuts_an_overhang_at_an_oblique_corner_leaves_nothing_out() {
    let askew = 1.0625f64.sqrt();
    let mut wrong = Vec::new();
    for (over, verge) in [(0.5, 0.0), (0.5, 0.1), (0.5, 0.5), (0.2, 1.0), (0.0, 1.0)] {
        let wide = 11.0 + verge * askew + verge;
        let (deep, rise) = (4.0 + over, (4.0 + over) * tan(40.0));
        let want = Meant {
            area: wide * 2.0 * deep / cos(40.0),
            top: 3.0 + rise,
            lines: vec![
                ("F", wide),
                ("T", 2.0 * wide),
                ("O", 2.0 * slant(deep, rise)),
                ("OS", 2.0 * slant(deep * askew, rise)),
            ],
        };
        let name = format!("{over} beside {verge}");
        wrong.extend(against(&name, poses(&oblique_end(over, verge)), &want));
    }
    // With the eave beyond the gable 10 cm lower or higher, or a half-hip in
    // the gable, the planes end on the same line and the plan is the same.
    let area = 99.0 / cos(40.0);
    for (wall, eave, hip) in [(0, 2.9, None), (2, 2.9, None), (0, 3.0, Some(5.0))] {
        let mut p = oblique_end(0.5, 0.0);
        let edges = &mut p.parts[0].edges;
        edges[wall].eave_height = eave;
        edges[1].half_hip = hip.map(|height| HalfHip {
            height,
            pitch_deg: 40.0,
        });
        for (pose, q, slack) in poses(&p) {
            let roof = calc(&q);
            if (roof.area - area).abs() > slack || left_out(&roof).next().is_some() {
                let told = left_out(&roof).collect::<Vec<_>>();
                let area = roof.area;
                wrong.push(format!(
                    "{wall} at {eave}, {hip:?}, {pose}: {area} {told:?}"
                ));
            }
        }
    }
    none(&wrong);
}

/// A 12 x 8 m house whose north-east corner is cut off at 45 degrees from
/// `(12, 6)` to `(10, 8)`: every wall 35 degrees from 3.0 with an overhang of 0.5,
/// the cut one with one of `cut`, and the west wall `west`.
fn cut_corner(cut: f64, west: EdgeDef) -> Project {
    let mut of = walls(&[
        (0.0, 0.0, 35.0, 3.0, 0.5),
        (12.0, 0.0, 35.0, 3.0, 0.5),
        (12.0, 6.0, 35.0, 3.0, cut),
        (10.0, 8.0, 35.0, 3.0, 0.5),
    ]);
    of.push(west);
    project(of)
}

/// The plan of the eave outline of [`cut_corner`] and its length round: of the
/// rectangle `13 x 9` the line `x + y = 18 + cut sqrt(2)` cuts a triangle of legs
/// `3 - cut sqrt(2)` off.
fn cut_outline(cut: f64) -> (f64, f64) {
    let leg = 3.0 - cut * 2f64.sqrt();
    (
        117.0 - leg * leg / 2.0,
        44.0 - 2.0 * leg + leg * 2f64.sqrt(),
    )
}

/// MODEL-002, MODEL-017, Front (ROOF-R1-03): round an outside corner wider than a
/// right angle the eave line of the wall with the smaller overhang cuts the end
/// off the other's strip, also in a house with eaves at two heights. A half-hip at
/// 4.5 of 45 degrees in the west gable: its plane starts on `x = -0.5` where the
/// south and the north one are below it, `4.5 - 1.5 / tan 35` on each side of the
/// middle, and comes `4.5 tan 35 - 1.5` in to the ridge. The rest of the plan is at
/// 35 degrees. The eaves are the outline but for the west side, and the half-hip's.
#[test]
fn a_cut_corner_has_the_roof_of_the_eave_outline_with_eaves_at_two_heights() {
    let mut wrong = Vec::new();
    let half = 4.5 - 1.5 / tan(35.0);
    let hip = half * (4.5 * tan(35.0) - 1.5);
    for cut in [0.0, 0.2, 0.3, 0.45, 0.5, 0.8] {
        let (plan, round) = cut_outline(cut);
        let mut west = edge(0.0, 8.0, G, 3.0, 0.5);
        west.half_hip = Some(HalfHip {
            height: 4.5,
            pitch_deg: 45.0,
        });
        let area = (plan - hip) / cos(35.0) + hip / cos(45.0);
        let eaves = round - 9.0 + 2.0 * half;
        let name = format!("half-hip, {cut}");
        wrong.extend(by_hand(
            &name,
            &cut_corner(cut, west),
            area,
            &[("T", eaves)],
        ));
        // Another eave than the others': all planes have one pitch.
        for (wall, eave) in [(4, 3.01), (4, 3.5), (2, 2.9), (2, 3.1), (1, 3.2)] {
            let mut p = cut_corner(cut, edge(0.0, 8.0, 35.0, 3.0, 0.5));
            p.parts[0].edges[wall].eave_height = eave;
            let name = format!("wall {wall} at {eave}, {cut}");
            wrong.extend(by_hand(&name, &p, plan / cos(35.0), &[]));
        }
    }
    none(&wrong);
}

/// A 12 x 14 m house, every wall 30 degrees from 3.0 without an overhang but the
/// north one at `north` degrees and the northern 6 m of the west side, a gable
/// `back` behind the wall beside it with an overhang of `over`.
fn set_back(back: f64, over: f64, north: f64) -> Project {
    project(walls(&[
        (0.0, 0.0, 30.0, 3.0, 0.0),
        (12.0, 0.0, 30.0, 3.0, 0.0),
        (12.0, 14.0, north, 3.0, 0.0),
        (back, 14.0, G, 3.0, over),
        (back, 8.0, 30.0, 3.0, 0.0),
        (0.0, 8.0, 30.0, 3.0, 0.0),
    ]))
}

/// MODEL-017, a gable at an inside corner beside level eaves (ROOF-R1-01): the
/// roof is the one of the gable upright on its eave line, here `d = over - back`
/// outside the wall beside it, inside the walls as over its overhang. South of
/// `y = 8` the west, south and east planes are a hip roof with its ridge on
/// `x = 6` from `y = 6` to 8; north of it the east plane goes on to the gable, up
/// to `3 + (12 + d) tan 30`, and ends with the north one on the hip from `(12, 14)`.
/// At 30 degrees that hip ends at `(6, 8)` and the north plane stands at 6 m over
/// its eave along `y = 8`: a shed top of `6 + d`, the step to the west plane.
/// The eaves are `8 + 12 + 14 + 12 + d`.
#[test]
fn a_gable_set_back_by_no_more_than_its_overhang_has_one_roof() {
    let (rise, slope) = (tan(30.0), 1.0 / cos(30.0));
    let mut wrong = Vec::new();
    for (back, over) in [
        (0.5, 0.5),
        (0.03, 0.03),
        (0.3, 0.3),
        (0.5, 0.6),
        (0.5, 1.0),
        (0.03, 0.5),
    ] {
        let d = over - back;
        let plan = 168.0 + 6.0 * d;
        let lines = [
            ("top", 3.0 + 6.0 * rise),
            ("F", 2.0),
            ("G", 3.0 * slant(6.0 * 2f64.sqrt(), 6.0 * rise)),
            ("T", 46.0 + d),
            ("O", 6.0 * slope),
            ("WS", 6.0 * slope),
            ("P", 6.0 + d),
        ];
        let name = format!("{back} back, {over}");
        let p = set_back(back, over, 30.0);
        wrong.extend(by_hand(&name, &p, plan * slope, &lines));
        // The steeper north plane ends on the hip with the east one before
        // `y = 8`, a triangle `12 + d` long, where that is short enough.
        let long = 12.0 + d;
        let deep = long * rise / tan(50.0);
        if deep > 6.0 {
            continue;
        }
        let steep = long * deep / 2.0;
        let area = (plan - steep) * slope + steep / cos(50.0);
        let lines = [("top", 3.0 + long * rise), ("T", 46.0 + d)];
        let p = set_back(back, over, 50.0);
        wrong.extend(by_hand(&format!("{name}, 50"), &p, area, &lines));
    }
    // The wall between cuts the corner from `(0.5, 8)` to `(0, 7.5)`: the gable's
    // eave line covers it all the same, and the west eave ends half a metre
    // earlier. Its triangle of plan is under the verge.
    let mut p = set_back(0.5, 0.5, 30.0);
    p.parts[0].edges[5].start = Point2::new(0.0, 7.5);
    wrong.extend(by_hand("oblique", &p, 168.0 * slope, &[("T", 45.5)]));
    none(&wrong);
}

/// A 10 x 8 m house with its ridge running north, its eaves at `main` with an
/// overhang of 0.5 and its gables with one of `verge`; in front of the north
/// gable a wing 5 m wide from `x = 1` on and `deep` deep, its eaves at 3.0 with an
/// overhang of 0.5 and its end at `end` degrees. All else has `pitch`.
fn wing_before_a_gable(deep: f64, verge: f64, pitch: f64, end: f64, main: f64) -> Project {
    project(walls(&[
        (0.0, 0.0, G, main, verge),
        (10.0, 0.0, pitch, main, 0.5),
        (10.0, 8.0, G, main, verge),
        (6.0, 8.0, pitch, 3.0, 0.5),
        (6.0, 8.0 + deep, end, 3.0, 0.5),
        (1.0, 8.0 + deep, pitch, 3.0, 0.5),
        (1.0, 8.0, G, main, verge),
        (0.0, 8.0, pitch, main, 0.5),
    ]))
}

/// MODEL-017, a lower roof in front of a gable (ROOF-R1-02): the wing has its
/// whole roof up to the gable's wall, under the verge, and the house has its own
/// out to the gable's eave line over it. The house is `11 x (8 + 2 v)` of plan with
/// a ridge as long and the wing `6 x (deep + 0.5)`. Its end plane closes `h = 3
/// tan pitch / tan end` from its eave, before the gable's wall and, in all but the
/// cases with a verge of 0.1 and the wing 3 m deep, behind its eave line; from there
/// on the wing has a ridge. The eaves are the house's two and three of the wing's.
/// At 35 degrees, 2.6 m deep with a verge of 0.5: `(99 + 18.6) / cos 35 = 143.563`,
/// `18 + 6 + 6.2 = 30.20` of eaves, `9 + 0.1` of ridge, two hips of
/// `sqrt(9 + 9 + (3 tan 35)²) = 4.734` and four verges of `5.5 / cos 35`.
#[test]
fn a_hipped_wing_runs_under_the_verge_of_the_gable_behind_it() {
    let mut wrong = Vec::new();
    for (deep, verge, pitch, end, main) in [
        (2.6, 0.5, 35.0, 35.0, 4.0),
        (2.6, 0.1, 35.0, 35.0, 4.0),
        (3.0, 0.5, 35.0, 35.0, 4.0),
        (2.55, 0.3, 35.0, 35.0, 4.0),
        (2.6, 1.0, 35.0, 35.0, 4.0),
        (2.6, 0.5, 45.0, 45.0, 4.0),
        (2.6, 0.5, 35.0, 35.0, 3.01),
        (2.6, 0.5, 35.0, 35.0, 5.5),
        (5.0, 0.3, 40.0, 25.0, 4.0),
    ] {
        let long = 8.0 + 2.0 * verge;
        let out = deep + 0.5;
        let closes = 3.0 * tan(pitch) / tan(end);
        let plan = 11.0 * long + 6.0 * out - 3.0 * closes;
        let area = plan / cos(pitch) + 3.0 * closes / cos(end);
        let lines = [
            ("top", main + 5.5 * tan(pitch)),
            ("T", 2.0 * long + 6.0 + 2.0 * out),
            ("F", long + out - closes),
            ("G", 2.0 * slant(closes.hypot(3.0), 3.0 * tan(pitch))),
            ("O", 4.0 * 5.5 / cos(pitch)),
        ];
        let p = wing_before_a_gable(deep, verge, pitch, end, main);
        let name = format!("{deep} deep, {verge}, {pitch}, {end}, {main}");
        wrong.extend(by_hand(&name, &p, area, &lines));
    }
    none(&wrong);
}

/// An L at 40 degrees from 3.0 with overhangs of 0.5: a house 12 m wide and `deep`
/// deep with a wing 8 m wide on its west side that ends at `y = 20`. The wing's
/// east wall is a gable with a half-hip at 9.8 of 45 degrees and an overhang of
/// `over`.
fn half_hip_at_an_inside_corner(deep: f64, over: f64) -> Project {
    let mut of = walls(&[
        (0.0, 0.0, 40.0, 3.0, 0.5),
        (12.0, 0.0, 40.0, 3.0, 0.5),
        (12.0, deep, 40.0, 3.0, 0.5),
        (8.0, deep, G, 3.0, over),
        (8.0, 20.0, 40.0, 3.0, 0.5),
        (0.0, 20.0, 40.0, 3.0, 0.5),
    ]);
    of[3].half_hip = Some(HalfHip {
        height: 9.8,
        pitch_deg: 45.0,
    });
    project(of)
}

/// MODEL-017, a half-hip at an inside corner (GABLE-R1-01): its overhang goes on
/// over the lower roof past the gable's end at every overhang, also where the
/// half-hip's plane lies wholly in it. Once the plan is `13 (deep + 1)` and
/// `(8.5 + v) (20 - deep)`. Twice it is over `v` of width from the lower eave at
/// `deep + 0.5` down to `deep - 4`, where the lower roof's hip from `(12.5, deep +
/// 0.5)` comes to the line `x = 8` and the step there ends: `4.5 v`. The half-hip's
/// plane is a trapezoid: on its eave, `x = 8 + v`, between the two planes that are
/// 9.8 high at `c = 6.8 / tan 40 - 0.5` from the walls, `20 - 2 c` long; where it
/// meets the west plane, `i` from the west wall, `20 - 2 i` long. With `deep = 9`
/// the area is 297.982 at 0.30 and 299.004 at 0.35, until then 297.12.
#[test]
fn a_half_hips_overhang_goes_on_over_the_lower_roof_at_every_overhang() {
    let rise = tan(40.0);
    let mut wrong = Vec::new();
    for deep in [8.0, 8.5, 9.0] {
        let mut last = 0.0;
        for over in [0.2, 0.3, 0.35, 0.4, 0.5, 0.6, 0.8] {
            let c = 6.8 / rise - 0.5;
            let i = (6.8 + 8.0 + over - 0.5 * rise) / (1.0 + rise);
            let hip = (20.0 - c - i) * (8.0 + over - i);
            let plan = 13.0 * (deep + 1.0) + (8.5 + over) * (20.0 - deep) + 4.5 * over;
            let area = (plan - hip) / cos(40.0) + hip / cos(45.0);
            let p = half_hip_at_an_inside_corner(deep, over);
            wrong.extend(by_hand(&format!("{deep} deep, {over}"), &p, area, &[]));
            if area <= last {
                wrong.push(format!("{deep} deep, {over}: {area} after {last}"));
            }
            last = area;
        }
    }
    none(&wrong);
}
