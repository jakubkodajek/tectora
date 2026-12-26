//! Tectora's own departures for roofs DACAD's core stops on: buildings with
//! several low wings joined to the house, centimetre-rounded turns
//! straightened back, stepped planes merged, and the budget of core runs
//! the ways tried share (slug `core-leftovers`, plan acceptance criteria 1
//! to 11 and the fix-round-1 findings).
//!
//! Expected figures are closed forms, not copied outputs. Wing roofs are
//! Tectora's own departure (Jakub's decision 2026-11-14): the roof is
//! DACAD's join of the buildings a roofer would draw. The straightening of
//! centimetre-rounded turns is `src/straighten.rs` (unit tests there).

mod support;
use support::wings::*;
use support::*;
use tectora_core::Project;
use tectora_core::check::WarningKind;
use tectora_core::geom::{Point2, signed_area};

/// Wings in front and at the back (criterion 3).
fn wings_front_and_back(front: f64, side: Side) -> Project {
    let sd = |h: f64| match side {
        Side::Gable => (G, 5.0),
        Side::Hip => (40.0, h),
    };
    let (sp, sh) = sd(front);
    let defs: Vec<(f64, f64, f64, f64)> = vec![
        (2.5, 0.0, 40.0, front),
        (7.5, 0.0, sp, sh),
        (7.5, 2.5, 40.0, 5.0),
        (20.0, 2.5, G, 5.0),
        (20.0, 7.5, 40.0, 5.0),
        (17.5, 7.5, sp, sh),
        (17.5, 10.0, 40.0, front),
        (12.5, 10.0, sp, sh),
        (12.5, 7.5, 40.0, 5.0),
        (0.0, 7.5, G, 5.0),
        (0.0, 2.5, 40.0, 5.0),
        (2.5, 2.5, sp, sh),
    ];
    has_height(project(
        defs.iter()
            .map(|&(x, y, p, h)| edge(x, y, p, h, 0.5))
            .collect(),
    ))
}

/// Three wings in front of a 30 m house (criterion 4).
fn three_wings() -> Project {
    wings_front(30.0, &[2.5, 12.5, 22.5], &[2.0, 2.0, 2.0], Side::Gable)
}

fn turned(p: &Project, deg: f64) -> Project {
    let (s, c) = deg.to_radians().sin_cos();
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    let mut out = p.clone();
    for e in out.parts.iter_mut().flat_map(|part| part.edges.iter_mut()) {
        let (x, y) = (e.start.x, e.start.y);
        e.start = Point2::new(mm(x * c - y * s), mm(x * s + y * c));
    }
    out
}

/// Turned and rounded to centimetres, as a drawing by hand comes.
fn turned_cm(p: &Project, deg: f64) -> Project {
    let (s, c) = deg.to_radians().sin_cos();
    let cm = |v: f64| (v * 100.0).round() / 100.0;
    let mut out = p.clone();
    for e in out.parts.iter_mut().flat_map(|part| part.edges.iter_mut()) {
        let (x, y) = (e.start.x, e.start.y);
        e.start = Point2::new(cm(x * c - y * s), cm(x * s + y * c));
    }
    out
}

// ---------------------------------------------------- structure checks

fn eave_plan(p: &Project) -> f64 {
    let part = &p.parts[0];
    let d: Vec<f64> = part.edges.iter().map(|e| e.overhang).collect();
    signed_area(&offset_each(&part.outline(), &d))
}

/// The structure of a roof against the plan the faces must have: the eave
/// plan plus the house's overhang strip over each low wing (wing widths incl.
/// overhang times the house overhang), because a wing's roof runs on under
/// the house's eave to the house wall (`overcover.md`: 162 for two wings,
/// 240 for three).
fn assert_sound_plan(name: &str, roof: &Roof, plan: f64) {
    let mut roof = Roof {
        geos: roof.geos.clone(),
        lines: roof.lines.clone(),
        area: roof.area,
    };
    for g in &mut roof.geos {
        g.warnings.retain(|w| w.kind != WarningKind::MergedPlanes);
    }
    let mut rep = Report::default();
    let mut c = rep.case();
    no_error(&mut c, &roof);
    check_structure_fit(&mut c, &roof, plan, Fit::Exact);
    c.done(name.to_string());
    rep.finish(name);
}

/// Calculates `p` and checks the joined-wings result: no error, no
/// warning, the area, WV, no P and K, faces on walls of the drawn part,
/// structure against the closed-form plan (`wings` low wings, each 6 m wide
/// with overhangs, under the house's 0.5 m overhang).
/// `ws` is the wall abutment of the wing sides, `g` the hips.
#[allow(clippy::too_many_arguments)]
fn check_wings(
    name: &str,
    p: &Project,
    area: f64,
    wv: f64,
    wings: usize,
    ws: Option<f64>,
    g: Option<f64>,
) -> Roof {
    let roof = calc(p);
    assert!(
        roof.geos[0].error.is_none(),
        "{name}: {:?}",
        roof.geos[0].error
    );
    let w = &roof.geos[0].warnings;
    assert_eq!(
        w.iter().map(|w| w.kind).collect::<Vec<_>>(),
        vec![],
        "{name}: {w:?}"
    );

    near(&format!("{name} area"), roof.area, area, 0.01);
    near(&format!("{name} WV"), roof.line("WV"), wv, 0.01);
    near(&format!("{name} P"), roof.line("P"), 0.0, 1e-6);
    near(&format!("{name} K"), roof.line("K"), 0.0, 1e-6);
    if let Some(g) = g {
        near(&format!("{name} G"), roof.line("G"), g, 0.02);
    }
    if let Some(ws) = ws {
        near(&format!("{name} WS"), roof.line("WS"), ws, 0.02);
    }
    let n = p.parts[0].edges.len();
    for f in roof.faces() {
        assert!(f.edge < n, "{name}: face on wall {} of {n}", f.edge);
    }
    let plan = eave_plan(p) + wings as f64 * 6.0 * 0.5;
    assert_sound_plan(name, &roof, plan);
    roof
}

// ------------------------------------------------------ criteria 1 to 4

/// Criterion 1: two low wings in front of the house.
#[test]
fn two_low_wings_in_front_are_lean_tos_joined_to_the_house() {
    let want = (21.0 * 6.0 + 2.0 * 6.0 * 3.0) / cos(40.0);
    for front in [2.0, 1.5, 2.5] {
        let p = two_wings(front, Side::Gable);
        check_wings(
            &format!("two wings gable, front {front}"),
            &p,
            want,
            12.0,
            2,
            None,
            None,
        );
    }
}

/// Criterion 2: the same wings with hipped sides.
#[test]
fn two_hipped_low_wings_in_front_are_joined_to_the_house() {
    let want = (21.0 * 6.0 + 2.0 * 6.0 * 3.0) / cos(40.0);
    let p = two_wings(2.0, Side::Hip);
    check_wings(
        "two wings hip",
        &p,
        want,
        // Each wing is 5 m wide and 3 m deep: the two hips meet on the house
        // wall, the front face is a triangle touching it in a point, so no
        // WV; the side faces meet the wall along 4 x 3/cos 40 = 15.665 (overcover.md).
        0.0,
        2,
        Some(4.0 * 3.0 / cos(40.0)),
        Some(19.733),
    );
}

/// Criterion 3: one wing in front, one at the back.
#[test]
fn a_wing_in_front_and_one_at_the_back_are_joined_to_the_house() {
    let want = (21.0 * 6.0 + 2.0 * 6.0 * 3.0) / cos(40.0);
    for front in [2.0, 1.5, 2.5] {
        let p = wings_front_and_back(front, Side::Gable);
        check_wings(
            &format!("front and back gable {front}"),
            &p,
            want,
            12.0,
            2,
            None,
            None,
        );
    }
    let p = wings_front_and_back(2.0, Side::Hip);
    check_wings(
        "front and back hip",
        &p,
        want,
        0.0,
        2,
        Some(4.0 * 3.0 / cos(40.0)),
        Some(19.733),
    );
}

/// Criterion 4: three wings, within the peel's bounds.
#[test]
fn three_low_wings_are_joined_to_the_house() {
    let want = (31.0 * 6.0 + 3.0 * 18.0) / cos(40.0);
    let p = three_wings();
    check_wings("three wings", &p, want, 18.0, 3, None, None);
}

// ----------------------------------------------------------- criterion 5

/// Criterion 5: the same buildings turned (millimetre rounding) get the
/// same notice and the same roof.
#[test]
fn turned_buildings_with_two_low_wings_get_the_same_roof() {
    for (name, p) in [
        ("A", two_wings(2.0, Side::Gable)),
        ("B", wings_front_and_back(2.0, Side::Gable)),
    ] {
        let straight = calc(&p);
        assert!(straight.geos[0].error.is_none(), "{name} unturned");
        for deg in [17.3, 45.0, 200.0] {
            let t = turned(&p, deg);
            let roof = calc(&t);
            let n = format!("{name} turned {deg}");
            assert!(
                roof.geos[0].error.is_none(),
                "{n}: {:?}",
                roof.geos[0].error
            );
            assert_eq!(kinds(&roof, 0), vec![], "{n}");
            near(&format!("{n} area"), roof.area, straight.area, 0.15);
            for code in ["T", "F", "WV"] {
                near(
                    &format!("{n} {code}"),
                    roof.line(code),
                    straight.line(code),
                    0.05,
                );
            }
            assert_eq!(
                roof.geos[0].faces.len(),
                straight.geos[0].faces.len(),
                "{n}"
            );
        }
    }
}

// ------------------------------------------------------- criteria 6, 7, 9

/// Criterion 6 (pin, passes today): one L-shaped low wing between two inner
/// corners. All planes are at 40 degrees, so the area is the plan over
/// cos 40: the house 16 x 6 = 96 m2, the wing's front arm 11 x 5 = 55 m2
/// (x 4.5 to 15.5, y -5.5 to -0.5) and its arm to the house wall
/// 6 x 3 = 18 m2 (x 4.5 to 10.5, y -0.5 to 2.5), 169 m2.
#[test]
fn one_l_shaped_low_wing_is_joined_to_the_house() {
    let p = l_wing();
    let roof = calc(&p);
    assert!(roof.geos[0].error.is_none(), "{:?}", roof.geos[0].error);
    assert_eq!(kinds(&roof, 0), vec![]);
    near("area", roof.area, 220.615, 0.01);
    near("area", roof.area, 169.0 / cos(40.0), 0.01);
    // The arm to the house wall runs 0.5 m under the house's overhang.
    assert_sound_plan("L wing", &roof, eave_plan(&p) + 6.0 * 0.5);
}

/// Criterion 7 (pin): one low wing still gives the single wing's roof with
/// one notice naming the wing's walls.
#[test]
fn one_low_wing_keeps_its_single_wing_result() {
    let p = wings_front(15.0, &[5.0], &[2.0], Side::Gable);
    let roof = calc(&p);
    assert!(roof.geos[0].error.is_none(), "{:?}", roof.geos[0].error);
    assert_eq!(kinds(&roof, 0), vec![]);

    near(
        "area",
        roof.area,
        (16.0 * 6.0 + 6.0 * 3.0) / cos(40.0),
        0.01,
    );
    // The wing runs 0.5 m under the house's overhang.
    assert_sound_plan("one wing", &roof, eave_plan(&p) + 6.0 * 0.5);
}

/// Criterion 9 (pin): a low wing next to a wing in the house's plane (wall 0
/// at 2.9, wall 4 at 2.0) either keeps the core's error or is sound,
/// never a wrong roof. Today the error stays; if that changes the roof
/// must be sound with one notice at most per kind.
#[test]
fn a_low_wing_and_a_wing_in_the_house_plane_keep_the_error_or_are_sound() {
    let mut p = two_wings(2.0, Side::Gable);
    p.parts[0].edges[0].eave_height = 2.9;
    let roof = calc(&p);
    match &roof.geos[0].error {
        Some(_) => {}
        None => {
            // The plane wing's 6 x 2.5 m go on from the house's eave line,
            // the low wing's 6 x 3 m run 0.5 m under its overhang.
            near("area", roof.area, (126.0 + 15.0 + 18.0) / cos(40.0), 1e-6);
            assert_eq!(kinds(&roof, 0), vec![WarningKind::MergedPlanes]);
            assert_eq!(roof.geos[0].faces.len(), 3);
            assert_sound_plan("merge and lean-to", &roof, eave_plan(&p) + 6.0 * 0.5);
        }
    }
}

// --------------------------------------------------- criteria 10 and 11

const CM_ANGLES: [f64; 7] = [1.0, 5.0, 17.3, 33.0, 45.0, 61.7, 200.0];

/// Criterion 10: Jakub's T turned and rounded to centimetres gets the roof
/// of the unturned one (the straightening, owner-approved 2026-11-15).
#[test]
fn jakub_t_turned_and_rounded_to_centimetres_gets_the_unturned_roof() {
    let merged = calc(&jakub_t(2.9));
    near("unturned merged area", merged.area, 144.900, 0.01);
    let lean = calc(&jakub_t(2.0));
    assert!(lean.geos[0].error.is_none(), "{:?}", lean.geos[0].error);
    for deg in CM_ANGLES {
        let n = format!("merged, turned {deg}");
        let roof = calc(&turned_cm(&jakub_t(2.9), deg));
        assert!(
            roof.geos[0].error.is_none(),
            "{n}: {:?}",
            roof.geos[0].error
        );
        assert_eq!(kinds(&roof, 0), vec![WarningKind::MergedPlanes], "{n}");
        assert_eq!(roof.geos[0].faces.len(), 2, "{n}");
        near(&format!("{n} area"), roof.area, 144.900, 0.15);
        near(&format!("{n} K"), roof.line("K"), 0.0, 1e-6);
        near(&format!("{n} P"), roof.line("P"), 0.0, 1e-6);

        let n = format!("lean-to, turned {deg}");
        let roof = calc(&turned_cm(&jakub_t(2.0), deg));
        assert!(
            roof.geos[0].error.is_none(),
            "{n}: {:?}",
            roof.geos[0].error
        );
        assert_eq!(kinds(&roof, 0), vec![], "{n}");
        assert_eq!(roof.geos[0].faces.len(), 3, "{n}");
        near(&format!("{n} area"), roof.area, lean.area, 0.2);
        near(&format!("{n} WV"), roof.line("WV"), 6.0, 0.1);
        near(&format!("{n} K"), roof.line("K"), 0.0, 1e-6);
        near(&format!("{n} P"), roof.line("P"), 0.0, 1e-6);
    }
}

// ============================================================ fix round 1
// Findings of review core-leftovers-r1 (math.md, errors.md, test.md) and of
// the bug hunt (findings-bugs.md). Each test names its finding.

/// `p` moved on the site plan by (`dx`, `dy`) metres, to the millimetre.
fn moved(p: &Project, dx: f64, dy: f64) -> Project {
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    let mut out = p.clone();
    for e in out.parts.iter_mut().flat_map(|part| part.edges.iter_mut()) {
        e.start = Point2::new(mm(e.start.x + dx), mm(e.start.y + dy));
    }
    out
}

/// `p` moved by (`dx`, `dy`) metres as they are.
fn shifted(p: &Project, dx: f64, dy: f64) -> Project {
    let mut out = p.clone();
    for e in out.parts.iter_mut().flat_map(|part| part.edges.iter_mut()) {
        e.start = Point2::new(e.start.x + dx, e.start.y + dy);
    }
    out
}

/// Area of a 3D polygon from its own corners (Newell, taken from its first
/// corner so a position far from the origin costs no digits).
fn polygon_area(poly: &[[f64; 3]]) -> f64 {
    let o = poly[0];
    let rel: Vec<[f64; 3]> = poly.iter().map(|v| sub(*v, o)).collect();
    norm(area_vector(&rel))
}

fn own_polygons_area(roof: &Roof) -> f64 {
    roof.faces().map(|f| polygon_area(&f.polygon)).sum()
}

/// MATH-001 (S1): a turned building drawn far from the origin gets the roof
/// it has at the origin: the reported area is the area of the roof's own
/// faces (the merged roof took it from float32 core runs at the position).
#[test]
fn departed_roofs_far_from_the_origin_keep_their_area() {
    let mut bad = Vec::new();
    // (name, building, turn in degrees, rounding to centimetres, offset).
    // Merged-plane roofs report the area of their own f64 polygons, so the
    // two must agree. A wing joined as a lean-to reports the core's exact
    // face areas while its polygons sit on the join's 1 cm grid (about
    // 0.03 m2 apart even at the origin), so for those only far == origin
    // is asserted.
    let merged: [(&str, Project, f64, bool, f64); 6] = [
        ("T 2.9", jakub_t(2.9), 33.0, false, 1000.0),
        ("T 2.9", jakub_t(2.9), 61.7, false, 2000.0),
        ("T 2.9", jakub_t(2.9), 17.3, false, 1000.0),
        ("T 2.9", jakub_t(2.9), 17.3, false, 200.0),
        ("T 2.9", jakub_t(2.9), 17.3, true, 1000.0),
        ("T 2.9", jakub_t(2.9), 17.3, true, 500.0),
    ];
    let joined: [(&str, Project, f64, bool, f64); 2] = [
        ("T 2.0", jakub_t(2.0), 33.0, true, 1000.0),
        (
            "two wings",
            two_wings(2.0, Side::Gable),
            33.0,
            false,
            1000.0,
        ),
    ];
    let cases = merged
        .into_iter()
        .map(|c| (c, true))
        .chain(joined.into_iter().map(|c| (c, false)));
    for ((name, p, deg, cm, off), polygons_exact) in cases {
        let at_origin = if cm {
            turned_cm(&p, deg)
        } else {
            turned(&p, deg)
        };
        let near_origin = calc(&at_origin);
        let far = calc(&moved(&at_origin, off, off));
        let n = format!("{name} turned {deg} cm {cm} at +{off}");
        if let Some(e) = &far.geos[0].error {
            bad.push(format!("{n}: error {e:?}"));
            continue;
        }
        let own = own_polygons_area(&far);
        if polygons_exact && (far.area - own).abs() > 0.01 {
            bad.push(format!("{n}: reported {:.4}, own faces {own:.4}", far.area));
        }
        if (far.area - near_origin.area).abs() > 0.01 {
            bad.push(format!(
                "{n}: {:.4} against {:.4} at the origin",
                far.area, near_origin.area
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Verge length (DACAD codes OL, OR, OS).
fn verge(roof: &Roof) -> f64 {
    roof.line("OL") + roof.line("OR") + roof.line("OS")
}

/// MATH-002 (S1): where the drawn outline of a centimetre-rounded T gets a
/// merged roof with three faces (two front planes a few millimetres apart),
/// it has a stray valley (K) and extra verge (G). The roof is the unturned one.
#[test]
fn a_cm_rounded_t_has_no_stray_valley_at_any_of_these_angles() {
    let straight = calc(&jakub_t(2.9));
    near("unturned K", straight.line("K"), 0.0, 1e-6);
    let mut bad = Vec::new();
    for deg in [2.1, 4.2, 6.5, 7.5, 12.2] {
        let roof = calc(&turned_cm(&jakub_t(2.9), deg));
        let n = format!("turned {deg}");
        if let Some(e) = &roof.geos[0].error {
            bad.push(format!("{n}: error {e:?}"));
            continue;
        }
        let (k, o) = (roof.line("K"), verge(&roof));
        let faces = roof.geos[0].faces.len();
        if k.abs() > 1e-6
            || (o - verge(&straight)).abs() > 0.05
            || faces != straight.geos[0].faces.len()
        {
            bad.push(format!(
                "{n}: K {k:.3} (want 0), verge {o:.3} (want {:.3}), faces {faces}",
                verge(&straight)
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// MATH-004 (S3): the centimetre-rounded T at 4.9 degrees calculates like
/// the unturned one (a line's corners fell into two clusters).
#[test]
fn a_cm_rounded_t_turned_4_9_degrees_calculates() {
    let straight = calc(&jakub_t(2.9));
    let roof = calc(&turned_cm(&jakub_t(2.9), 4.9));
    assert!(roof.geos[0].error.is_none(), "{:?}", roof.geos[0].error);
    assert_eq!(kinds(&roof, 0), vec![WarningKind::MergedPlanes]);
    assert_eq!(roof.geos[0].faces.len(), straight.geos[0].faces.len());
    near("area", roof.area, straight.area, 0.15);
    near("K", roof.line("K"), 0.0, 1e-6);
}

/// TEST-001 (S1): a wing whose roof reaches above the house's roof at the
/// house wall is no lean-to. The low wing (eave 2.0) ends level on the house
/// wall over its 6 m (eave overhangs included), the high one (3.5) goes on
/// into the house's roof and has no such line.
#[test]
fn a_wing_reaching_above_the_house_wall_is_not_joined_as_a_lean_to() {
    for fronts in [[2.0, 3.5], [3.5, 2.0]] {
        let p = wings_front(20.0, &[2.5, 12.5], &fronts, Side::Gable);
        let roof = calc(&p);
        let n = format!("fronts {fronts:?}");
        assert!(
            roof.geos[0].error.is_none(),
            "{n}: {:?}",
            roof.geos[0].error
        );
        assert_eq!(kinds(&roof, 0), vec![WarningKind::PlaneOverWall], "{n}");
        near(&format!("{n} WV"), roof.line("WV"), 6.0, 0.01);
        near(&format!("{n} T"), roof.line("T"), 48.0, 0.01);
    }
    let roof = calc(&wings_front(20.0, &[2.5, 12.5], &[3.5, 3.5], Side::Gable));
    near("two high wings WV", roof.line("WV"), 0.0, 1e-6);
}

/// The own core has no bound of wings to peel off: the same five wings are
/// five lean-tos. House 51 x 6 m, each wing 6 x 3 m in plan (overhangs
/// included, up to the house wall), all at 40 degrees; each wing ends level
/// on the house wall over its 6 m.
#[test]
fn five_low_wings_are_lean_tos_by_the_own_core() {
    let p = wings_front(50.0, &[2.5, 12.5, 22.5, 32.5, 42.5], &[2.0; 5], Side::Gable);
    let want = (51.0 * 6.0 + 5.0 * 6.0 * 3.0) / cos(40.0);
    check_wings("five wings", &p, want, 30.0, 5, None, None);
}

/// The corners of a wing building as literal `(x, y, pitch, eave)` rows
/// (overhang 0.5, height 5.0), copied from the bug hunt's reproducers.
fn literal(rows: &[(f64, f64, f64, f64)]) -> Project {
    has_height(project(
        rows.iter()
            .map(|&(x, y, p, h)| edge(x, y, p, h, 0.5))
            .collect(),
    ))
}

/// BUG-2 (S3): three low wings in front of a house, turned 15 degrees and
/// rounded to centimetres, calculate like the unturned building.
#[test]
fn three_wings_turned_15_degrees_and_rounded_calculate_like_the_unturned_one() {
    let unturned = literal(&[
        (0.0, 0.0, 40.0, 5.0),
        (4.0, 0.0, 90.0, 5.0),
        (4.0, -2.5, 40.0, 2.0),
        (9.0, -2.5, 90.0, 5.0),
        (9.0, 0.0, 40.0, 5.0),
        (12.0, 0.0, 90.0, 5.0),
        (12.0, -2.5, 40.0, 2.0),
        (17.0, -2.5, 90.0, 5.0),
        (17.0, 0.0, 40.0, 5.0),
        (20.0, 0.0, 90.0, 5.0),
        (20.0, -2.5, 40.0, 2.0),
        (25.0, -2.5, 90.0, 5.0),
        (25.0, 0.0, 40.0, 5.0),
        (29.0, 0.0, 90.0, 5.0),
        (29.0, 9.0, 40.0, 5.0),
        (0.0, 9.0, 90.0, 5.0),
    ]);
    let turned15 = literal(&[
        (0.0, 0.0, 40.0, 5.0),
        (3.86, 1.04, 90.0, 5.0),
        (4.51, -1.38, 40.0, 2.0),
        (9.34, -0.09, 90.0, 5.0),
        (8.69, 2.33, 40.0, 5.0),
        (11.59, 3.11, 90.0, 5.0),
        (12.24, 0.69, 40.0, 2.0),
        (17.07, 1.99, 90.0, 5.0),
        (16.42, 4.4, 40.0, 5.0),
        (19.32, 5.18, 90.0, 5.0),
        (19.97, 2.76, 40.0, 2.0),
        (24.8, 4.06, 90.0, 5.0),
        (24.15, 6.47, 40.0, 5.0),
        (28.01, 7.51, 90.0, 5.0),
        (25.68, 16.2, 40.0, 5.0),
        (-2.33, 8.69, 90.0, 5.0),
    ]);
    let straight = calc(&unturned);
    assert!(
        straight.geos[0].error.is_none(),
        "{:?}",
        straight.geos[0].error
    );
    assert_eq!(kinds(&straight, 0), vec![]);
    let roof = calc(&turned15);
    assert!(
        roof.geos[0].error.is_none(),
        "turned 15: {:?}",
        roof.geos[0].error
    );
    assert_eq!(kinds(&roof, 0), vec![]);
    near("area", roof.area, straight.area, 0.5);
    near("T", roof.line("T"), straight.line("T"), 0.1);
}

/// BUG-1 (S2): a turned comb building (36 walls, wings on the front side,
/// cm-rounded) must give a result or an error, never a panic (index out of
/// bounds in `drop_short_junction_hips`, reached through the sweep).
#[test]
fn a_turned_comb_building_gives_a_result_or_an_error_and_never_panics() {
    let rows: &[(f64, f64, f64, f64)] = &[
        (0.0, 0.0, 40.0, 5.0),
        (2.1, 0.06, 12.91770491962296, 1.6561418681328373),
        (2.22, -3.89, 12.91770491962296, 1.6561418681328373),
        (14.38, -3.54, 12.91770491962296, 1.6561418681328373),
        (14.26, 0.41, 40.0, 5.0),
        (25.18, 0.73, 27.76335139090779, 1.5210112030146732),
        (25.27, -2.54, 27.76335139090779, 1.5210112030146732),
        (35.45, -2.24, 27.76335139090779, 1.5210112030146732),
        (35.36, 1.02, 40.0, 5.0),
        (39.28, 1.13, 90.0, 5.0),
        (39.18, 4.54, 90.0, 5.0),
        (41.03, 4.6, 58.823945531022325, 4.744635913197156),
        (40.99, 5.88, 90.0, 5.0),
        (39.15, 5.83, 90.0, 5.0),
        (38.94, 12.83, 90.0, 5.0),
        (42.1, 12.92, 29.892683270974988, 3.8296573962249707),
        (42.05, 14.52, 90.0, 5.0),
        (38.9, 14.43, 90.0, 5.0),
        (38.89, 14.83, 40.0, 5.0),
        (33.93, 14.69, 37.496201914704216, 2.0449269293662784),
        (33.83, 18.12, 37.496201914704216, 2.0449269293662784),
        (22.09, 17.78, 37.496201914704216, 2.0449269293662784),
        (22.19, 14.35, 40.0, 5.0),
        (-0.39, 13.7, 90.0, 5.0),
        (-0.36, 12.59, 22.68455010830401, 1.3632346894249725),
        (-3.59, 12.49, 22.68455010830401, 1.3632346894249725),
        (-3.52, 10.21, 22.68455010830401, 1.3632346894249725),
        (-0.3, 10.3, 90.0, 5.0),
        (-0.24, 8.16, 41.5368681166465, 1.3042488280676645),
        (-2.22, 8.11, 41.5368681166465, 1.3042488280676645),
        (-2.15, 5.74, 41.5368681166465, 1.3042488280676645),
        (-0.17, 5.8, 90.0, 5.0),
        (-0.12, 4.05, 27.718791491250514, 1.713579277432596),
        (-3.09, 3.97, 27.718791491250514, 1.713579277432596),
        (-3.01, 0.96, 27.718791491250514, 1.713579277432596),
        (-0.03, 1.05, 90.0, 5.0),
    ];
    let p = literal(rows);
    let geos = tectora_core::calc::generate_project(&p);
    assert_eq!(geos.len(), 1);
}

// ============================================================ fix round 2
// Findings of review core-leftovers-r2 (math.md) and of the second bug hunt
// (findings-bugs-r2.md). Each test names its finding.

/// MATH-001 (S2): Jakub's T turned by every tenth of a degree of a quarter
/// turn and rounded to centimetres gets the unturned roof, at every one
/// (MODEL-026). The pieces of a wall line were taken for two lines at 135
/// (joined plane) and 56 (lean-to) of 3600 turns.
#[test]
fn a_cm_rounded_t_gets_the_unturned_roof_at_nearly_every_turn() {
    // That the drawing may be meant otherwise is said of the drawing
    // (MODEL-026) and changes nothing of the roof.
    let of_the_roof = |roof: &Roof| -> Vec<WarningKind> {
        let mut kinds = kinds(roof, 0);
        kinds.retain(|k| *k != WarningKind::WallsNearLine);
        kinds
    };
    for (front, notices, faces) in [(2.9, vec![WarningKind::MergedPlanes], 2), (2.0, vec![], 3)] {
        let mut off = Vec::new();
        for k in 0..900 {
            let deg = k as f64 * 0.1;
            let roof = calc(&turned_cm(&jakub_t(front), deg));
            let same = roof.geos[0].error.is_none()
                && of_the_roof(&roof) == notices
                && roof.geos[0].faces.len() == faces
                && roof.line("K").abs() < 1e-6;
            if !same {
                off.push(deg);
            }
        }
        assert!(
            off.is_empty(),
            "front {front}: not the unturned roof at {} of 900 turns: {off:?}",
            off.len()
        );
    }
    // The turns the review named: an error where round 1 gave the roof,
    // and the sweep's roof with 5 m of the eave called a lean-to edge.
    let straight = calc(&jakub_t(2.9));
    for deg in [4.1, 5.3] {
        let roof = calc(&turned_cm(&jakub_t(2.9), deg));
        let n = format!("front 2.9 turned {deg}");
        assert!(
            roof.geos[0].error.is_none(),
            "{n}: {:?}",
            roof.geos[0].error
        );
        assert_eq!(kinds(&roof, 0), vec![WarningKind::MergedPlanes], "{n}");
        near(&format!("{n} T"), roof.line("T"), straight.line("T"), 0.05);
        near(&format!("{n} P"), roof.line("P"), 0.0, 1e-6);
        near(&format!("{n} area"), roof.area, straight.area, 0.15);
    }
    let roof = calc(&turned_cm(&jakub_t(2.0), 1.9));
    assert!(roof.geos[0].error.is_none(), "{:?}", roof.geos[0].error);
    assert_eq!(kinds(&roof, 0), vec![]);
}

/// MATH-002 (S2): whether a stepped roof is merged, and whether the wing's
/// plane is said to run over the house wall, does not depend on where the
/// building stands. The rise between two parallel planes was measured from
/// the project's origin: 500 m away, a wall 0.01 degrees off its direction
/// was centimetres of rise.
#[test]
fn a_stepped_roof_is_merged_wherever_the_building_stands() {
    let at_origin = turned(&jakub_t(2.95), 0.1);
    let far = moved(&at_origin, 500.0, 500.0);
    let (a, b) = (calc(&at_origin), calc(&far));
    assert_eq!(kinds(&a, 0), vec![WarningKind::MergedPlanes]);
    assert_eq!(
        kinds(&b, 0),
        kinds(&a, 0),
        "merged at the origin, not at +500"
    );
    assert_eq!(b.geos[0].faces.len(), a.geos[0].faces.len());
    near("valley at +500", b.line("K"), a.line("K"), 0.01);
    near("verge at +500", verge(&b), verge(&a), 0.01);
    near("area at +500", b.area, a.area, 0.01);
    // The planes themselves: same rise and depth at both places.
    let planes = |p: &Project| tectora_core::check::wing_planes(&p.parts[0]);
    let (pa, pb) = (planes(&at_origin), planes(&far));
    assert_eq!(pa.len(), pb.len());
    for (x, y) in pa.iter().zip(&pb) {
        assert_eq!((x.outer, x.inner), (y.outer, y.inner));
        near("rise", y.rise, x.rise, 1e-6);
        near("depth", y.depth, x.depth, 1e-6);
    }
    // The two house-front pieces in line were reported as a plane over a
    // wall at +500 (turned 4.8 degrees, millimetres).
    let far = calc(&moved(&turned(&jakub_t(2.9), 4.8), 500.0, 500.0));
    assert_eq!(kinds(&far, 0), vec![WarningKind::MergedPlanes]);
}

/// MATH-003 (S2): a stepped roof the core calculates (fronts 2.95 and 2.9)
/// on a centimetre-rounded turned T is merged without a stray valley: the
/// merge of a roof the core calculated did not straighten the outline, and
/// one of the two house-front pieces stayed a face of its own.
#[test]
fn a_merged_stepped_roof_has_no_stray_valley() {
    for (front, deg) in [(2.95, 97.5), (2.9, 12.9), (3.0, 97.5)] {
        let straight = calc(&jakub_t(front));
        assert_eq!(kinds(&straight, 0), vec![WarningKind::MergedPlanes]);
        let roof = calc(&turned_cm(&jakub_t(front), deg));
        let n = format!("front {front} turned {deg}");
        assert!(
            roof.geos[0].error.is_none(),
            "{n}: {:?}",
            roof.geos[0].error
        );
        assert_eq!(kinds(&roof, 0), vec![WarningKind::MergedPlanes], "{n}");
        assert_eq!(roof.geos[0].faces.len(), 2, "{n}");
        near(&format!("{n} K"), roof.line("K"), 0.0, 1e-6);
        near(&format!("{n} verge"), verge(&roof), verge(&straight), 0.05);
    }
}

/// `roof` against `want`, the roof of the same building (`dx`, `dy`) away:
/// the same notices, faces and lines, every corner where it was.
fn assert_same_roof_moved(n: &str, roof: &Roof, want: &Roof, dx: f64, dy: f64) {
    assert_eq!(
        roof.geos[0].error.as_ref().map(|e| e.kind),
        want.geos[0].error.as_ref().map(|e| e.kind),
        "{n}: error"
    );
    assert_eq!(kinds(roof, 0), kinds(want, 0), "{n}: notices");
    assert_eq!(
        roof.geos[0].faces.len(),
        want.geos[0].faces.len(),
        "{n}: faces"
    );
    near(&format!("{n} area"), roof.area, want.area, 1e-6);
    for (code, len) in &want.lines {
        near(&format!("{n} {code}"), roof.line(code), *len, 1e-6);
    }
    for (f, g) in roof.geos[0].faces.iter().zip(&want.geos[0].faces) {
        assert_eq!(f.edge, g.edge, "{n}: face wall");
        assert_eq!(f.polygon.len(), g.polygon.len(), "{n}: corners");
        for (p, q) in f.polygon.iter().zip(&g.polygon) {
            let d = norm(sub([p[0] - dx, p[1] - dy, p[2]], *q));
            assert!(d < 1e-6, "{n}: corner {p:?} is {d} m from {q:?} moved");
        }
    }
}

/// BUG-R2-1 (S2): a roof Tectora calculates where the core stops is the
/// same roof wherever the building stands: every way is tried in the
/// building's own frame. The literal is building 452 of hunt seed 42 (a
/// house with one wing, turned 167.9 degrees, centimetres), which got the
/// sweep's roof at the origin and an error 2.5 km away.
#[test]
fn a_departed_roof_does_not_depend_on_where_the_building_stands() {
    let hunt = has_height(literal(&[
        (-0.0, 0.0, 40.0, 5.0),
        (-7.03, 1.51, 90.0, 5.0),
        (-6.69, 3.08, 29.906062598917956, 5.142476495333693),
        (-19.87, 5.9, 90.0, 5.0),
        (-20.2, 4.33, 40.0, 5.0),
        (-25.95, 5.57, 90.0, 5.0),
        (-28.49, -6.26, 40.0, 5.0),
        (-2.54, -11.83, 90.0, 5.0),
    ]));
    let cases = [
        ("hunt 42/452", hunt),
        ("T 2.9 cm 17.3", turned_cm(&jakub_t(2.9), 17.3)),
        ("T 2.0 cm 33", turned_cm(&jakub_t(2.0), 33.0)),
        (
            "two wings cm 33",
            turned_cm(&two_wings(2.0, Side::Gable), 33.0),
        ),
        ("hip corner moved", departed_hip()),
    ];
    for (name, p) in cases {
        let want = calc(&p);
        assert!(
            want.geos[0].error.is_none(),
            "{name}: no roof at the origin: {:?} {:?}",
            want.geos[0].error,
            kinds(&want, 0)
        );
        let on_grid = [(-1422.91, 2113.9), (503.2, -437.08), (37.0, 12.5)];
        // Off the grid the drawing is rounded to (MODEL-012).
        let off_grid = [(0.0003, 0.0), (3.33333, 7.77777), (-812.4567, 95.0005)];
        let places = (on_grid.iter().map(|&(dx, dy)| (dx, dy, moved(&p, dx, dy)))).chain(
            off_grid
                .iter()
                .map(|&(dx, dy)| (dx, dy, shifted(&p, dx, dy))),
        );
        for (dx, dy, there) in places {
            let far = calc(&there);
            let n = format!("{name} at ({dx}, {dy})");
            assert_same_roof_moved(&n, &far, &want, dx, dy);
        }
    }
}
