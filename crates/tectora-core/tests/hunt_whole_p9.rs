//! Hunt 2026-12-31-whole-mcp, package P9: refusals and answers of the edit
//! helpers, `place`, the least side, the check session and the roof check.

use tectora_core::checksession::{
    AnswerResult, CHECKLIST, CheckFile, ChecklistAnswer, ChecklistItem, Counted, FindingTarget,
    FinishInput, MAX_DETAIL_CHARS, MAX_NOTE_CHARS, NewFinding, OpenCheck, Severity,
};
use tectora_core::edit::calc::{ParallelField, Target};
use tectora_core::edit::height::set_part_height;
use tectora_core::edit::helper::{HelperRequest, ParallelStep, apply, context, preview};
use tectora_core::edit::position::{place, placement};
use tectora_core::edit::probe::chimney_from_rect;
use tectora_core::edit::round::ArcMode;
use tectora_core::edit::transform::{ItemKind, ItemRef};
use tectora_core::edit::{check_written, plain_edge};
use tectora_core::geom::Point2;
use tectora_core::model::{Evidence, PitchBreak, Project, RoofPart, RoofWindow};

/// 12 x 10 m, eave 3 m, overhang 0.5 m, with the pitch of each wall, turned
/// by `deg` about the origin.
fn house(pitches: [f64; 4], deg: f64) -> Project {
    let (sin, cos) = deg.to_radians().sin_cos();
    let corners = [(0.0, 0.0), (12.0, 0.0), (12.0, 10.0), (0.0, 10.0)];
    let edges = (corners.iter().zip(pitches))
        .map(|(&(x, y), pitch)| {
            let at = Point2::new(x * cos - y * sin, x * sin + y * cos);
            plain_edge(at, pitch, 3.0, 0.5)
        })
        .collect();
    let mut p = Project::new("p9");
    p.parts.push(RoofPart::new("House", edges));
    p
}

fn hip() -> Project {
    house([40.0; 4], 0.0)
}

fn gable() -> Project {
    house([40.0, 90.0, 40.0, 90.0], 0.0)
}

fn merge(target: Target, walls: &[usize]) -> HelperRequest {
    HelperRequest::Merge {
        target,
        walls: Some(walls.to_vec()),
    }
}

#[test]
fn a_merge_names_only_walls_the_context_offers() {
    for target in [Target::Eave, Target::Overhang, Target::Position] {
        for (walls, named) in [
            (vec![2], "wall 2"),
            (vec![1], "wall 1"),
            (vec![0, 3], "wall 3"),
        ] {
            let mut p = hip();
            assert!(context(&p, 0, 0, false).unwrap().mates.is_empty());
            let e = apply(&mut p, 0, 0, &merge(target, &walls)).unwrap_err();
            assert!(e.contains(named) && e.contains("no other wall"), "{e}");
            assert_eq!(p, hip(), "nothing changes");
        }
    }
    // A step in the south side: wall 2 joins, the facing wall 4 does not.
    let mut p = hip();
    p.parts[0].edges = [
        (0.0, 0.0, 40.0),
        (5.0, 0.0, 90.0),
        (5.0, 1.0, 30.0),
        (12.0, 1.0, 90.0),
        (12.0, 10.0, 40.0),
        (0.0, 10.0, 90.0),
    ]
    .map(|(x, y, a)| plain_edge(Point2::new(x, y), a, 3.0, 0.5))
    .to_vec();
    assert_eq!(context(&p, 0, 0, false).unwrap().mates, [2]);
    let e = preview(&p, 0, 0, &merge(Target::Eave, &[2, 4])).unwrap_err();
    assert!(
        e.contains("wall 4") && e.contains("faces the other way") && e.contains("only: 2"),
        "{e}"
    );
    let out = preview(&p, 0, 0, &merge(Target::Eave, &[0, 2])).unwrap();
    assert_eq!(out.patches.keys().copied().collect::<Vec<_>>(), [2]);
    assert_eq!(out.patches[&2].pitch_deg, Some(40.0));
}

#[test]
fn a_gable_has_no_plane_to_meet_or_to_merge_into() {
    let p = gable();
    let c = context(&p, 0, 1, false).unwrap();
    assert_eq!(c.opposite, Some(3));
    assert_eq!(c.current, None);
    assert!(context(&p, 0, 0, false).unwrap().current.is_some());
    for target in [
        Target::Pitch,
        Target::Eave,
        Target::Overhang,
        Target::Position,
    ] {
        for steps in [
            vec![],
            vec![ParallelStep {
                field: ParallelField::Ridge,
                value: 7.0,
            }],
        ] {
            let req = HelperRequest::Parallel {
                target,
                steps,
                width_includes_overhang: true,
            };
            let e = preview(&p, 0, 1, &req).unwrap_err();
            assert!(
                e.contains("wall 1 is a gable") && e.contains("no roof plane"),
                "{e}"
            );
        }
    }
    let all = HelperRequest::Merge {
        target: Target::Eave,
        walls: None,
    };
    let e = preview(&p, 0, 1, &all).unwrap_err();
    assert!(e.contains("wall 1 is a gable"), "{e}");
    // One gable among the two is enough, with and without an overhang.
    for overhang in [0.0, 0.5] {
        let mut one = house([40.0, 90.0, 90.0, 90.0], 0.0);
        one.parts[0]
            .edges
            .iter_mut()
            .for_each(|e| e.overhang = overhang);
        assert_eq!(context(&one, 0, 0, false).unwrap().current, None);
        assert_eq!(context(&one, 0, 2, false).unwrap().current, None);
    }
}

#[test]
fn no_meeting_is_given_for_level_planes_and_a_steep_one_stays_finite() {
    let current = |pitch| {
        let p = house([pitch; 4], 0.0);
        context(&p, 0, 0, false).unwrap().current
    };
    assert_eq!(current(0.0), None);
    let m = current(89.9).unwrap();
    assert!((m.w - 5.0).abs() < 1e-6 && m.h < 1e4, "{m:?}");
    // A wall whose pitch break stands upright has no height at a point.
    let mut p = hip();
    p.parts[0].edges[0].breaks = vec![PitchBreak {
        height: 4.0,
        pitch_deg: 90.0,
    }];
    let c = context(&p, 0, 0, false).unwrap().current;
    assert!(c.is_none_or(|m| m.h < 100.0), "{c:?}");
    let mut level = hip();
    level.parts[0].edges[0].pitch_deg = 0.0;
    let e = preview(&level, 0, 0, &merge(Target::Overhang, &[0])).unwrap_err();
    assert!(e.contains("no slope"), "{e}");
}

#[test]
fn a_round_roof_that_is_refused_says_which_value_and_its_range() {
    // Span 10 m, overhang 0.5 m: half chord 5.5 m.
    let p = hip();
    let ask = |mode, value, segments| {
        let req = HelperRequest::RoundRoof {
            eave_height: None,
            overhang: None,
            segments,
            mode,
            value,
        };
        preview(&p, 0, 0, &req)
    };
    for (mode, value, segments, says) in [
        (
            ArcMode::Default,
            0.0,
            31,
            vec!["`segments`", "0 to 30", "31"],
        ),
        (
            ArcMode::Radius,
            5.0,
            0,
            vec!["`value`", "radius", "5.5 m", "not 5"],
        ),
        (
            ArcMode::Radius,
            0.0,
            0,
            vec!["`value`", "missing or 0", "5.5 m"],
        ),
        (
            ArcMode::Ridge,
            9.0,
            0,
            vec!["`value`", "ridge", "above 3 m", "8.5 m", "not 9"],
        ),
        (
            ArcMode::Length,
            0.0,
            0,
            vec!["`value`", "length", "missing or 0", "11 m", "17.278 m"],
        ),
        (ArcMode::Length, f64::NAN, 0, vec!["`value`", "11 m"]),
    ] {
        let e = ask(mode, value, segments).unwrap_err();
        for s in says {
            assert!(e.contains(s), "{mode:?} {value} {segments}: {e} lacks {s}");
        }
    }
    // The limits it names are taken.
    for (mode, value) in [
        (ArcMode::Radius, 5.5),
        (ArcMode::Ridge, 8.5),
        (ArcMode::Length, 17.278),
        (ArcMode::Length, 11.001),
    ] {
        assert!(ask(mode, value, 30).is_ok(), "{mode:?} {value}");
    }
}

/// A house with one object of `kind` in the middle of the south face.
fn with_object(pitches: [f64; 4], deg: f64, kind: ItemKind, w: f64, d: f64) -> (Project, ItemRef) {
    let mut p = house(pitches, deg);
    let (sin, cos) = deg.to_radians().sin_cos();
    let (x, y) = (5.5 * cos - 1.0 * sin, 5.5 * sin + 1.0 * cos);
    match kind {
        ItemKind::Window => p.windows.push(RoofWindow {
            x,
            y,
            width: w,
            height: d,
        }),
        ItemKind::Chimney => p.chimneys.push(chimney_from_rect(x, y, w, d, deg, 8.0)),
        _ => p
            .roof_openings
            .push(chimney_from_rect(x, y, w, d, deg, 0.0)),
    }
    (p, ItemRef { kind, index: 0 })
}

#[test]
fn a_side_distance_of_0_is_taken_where_1_cm_is() {
    let mut taken = 0;
    for pitches in [
        [40.0; 4],
        [40.0, 55.0, 40.0, 25.0],
        [40.0, 90.0, 40.0, 90.0],
    ] {
        for deg in [0.0, 90.0, 180.0, 270.0, 33.0, 211.7] {
            for kind in [ItemKind::Window, ItemKind::Chimney, ItemKind::RoofOpening] {
                for (w, d) in [(0.6, 0.6), (0.78, 1.18), (1.2, 0.4)] {
                    for eave in [None, Some(0.0), Some(1.3)] {
                        let sides = |v: f64| [(Some(v), None), (None, Some(v))];
                        for (near, at) in sides(0.01).into_iter().zip(sides(0.0)) {
                            let case =
                                format!("{pitches:?} {deg} {kind:?} {w}x{d} {eave:?} {at:?}");
                            let (start, it) = with_object(pitches, deg, kind, w, d);
                            let mut p = start.clone();
                            if place(&mut p, it, eave, near.0, near.1).is_err() {
                                continue;
                            }
                            let mut q = start.clone();
                            assert_eq!(place(&mut q, it, eave, at.0, at.1), Ok(true), "{case}");
                            let pl = placement(&q, it).expect("on its face");
                            let was = placement(&start, it).unwrap();
                            assert_eq!((pl.part, pl.edge), (was.part, was.edge), "{case}");
                            let got = if at.0.is_some() {
                                pl.from_left
                            } else {
                                pl.from_right
                            };
                            assert!((-1e-9..=1e-3).contains(&got), "{case}: {got}");
                            // The same distance again moves nothing.
                            let mut again = q.clone();
                            assert_eq!(
                                place(&mut again, it, eave, at.0, at.1),
                                Ok(false),
                                "{case}"
                            );
                            assert_eq!(again, q, "{case}");
                            taken += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(taken > 300, "{taken}");
}

#[test]
fn a_distance_off_the_face_is_refused_and_0_is_never_told_to_be_smaller() {
    for kind in [ItemKind::Window, ItemKind::Chimney] {
        let (start, it) = with_object([40.0; 4], 0.0, kind, 0.4, 1.6);
        for (eave, left, right) in [
            (None, Some(-0.01), None),
            (None, None, Some(-0.01)),
            (Some(-0.01), None, None),
            (None, Some(12.0), None),
            (None, None, Some(12.0)),
            (Some(8.0), None, None),
            (Some(8.0), Some(0.0), None),
        ] {
            let mut p = start.clone();
            let e = place(&mut p, it, eave, left, right).unwrap_err();
            assert_eq!(p, start, "{eave:?} {left:?} {right:?}: {e}");
        }
        let mut p = start.clone();
        let e = place(&mut p, it, None, Some(12.0), None).unwrap_err();
        assert!(e.contains("give a smaller distance"), "{e}");
    }
    // Taller than wide, its middle lies past the hip at 0 and at 1 cm.
    let (start, it) = with_object([40.0; 4], 0.0, ItemKind::Chimney, 0.4, 1.6);
    for v in [0.0, 0.01] {
        for (l, r) in [(Some(v), None), (None, Some(v))] {
            let mut p = start.clone();
            let e = place(&mut p, it, None, l, r).unwrap_err();
            assert!(e.contains("would leave its roof face"), "{e}");
            assert!(e.contains("give a larger distance"), "{e}");
            assert!(!e.contains("smaller distance"), "{e}");
        }
    }
}

/// OBJ-01 is another finding: 0 at the side lets nothing over the eave that
/// 1 cm does not.
#[test]
fn a_side_distance_of_0_does_not_change_what_an_eave_allows() {
    for over in [0.0005, 0.001, 0.005, 0.02, 0.2] {
        let (mut start, it) = with_object([40.0; 4], 0.0, ItemKind::Window, 0.78, 1.18);
        start.windows[0].y = -0.5 - over;
        let run = |v: f64| place(&mut start.clone(), it, None, Some(v), None).is_ok();
        assert_eq!(run(0.0), run(0.01), "{over}");
    }
}

#[test]
fn a_new_chimney_under_5_cm_is_refused_as_an_edited_one() {
    let none = gable();
    for (w, d, deg, ok) in [
        (0.049, 1.0, 0.0, false),
        (0.048, 1.0, 0.0, false),
        (1.0, 0.049, 0.0, false),
        (0.049, 1.0, 90.0, false),
        (0.05, 1.0, 0.0, true),
        (0.05, 0.05, 90.0, true),
        (0.047, 0.1, 30.0, false),
    ] {
        for opening in [false, true] {
            let mut p = gable();
            let c = chimney_from_rect(3.0, 1.0, w, d, deg, 6.0);
            if opening {
                p.roof_openings.push(c);
            } else {
                p.chimneys.push(c);
            }
            let r = check_written(Some(&none), &p);
            assert_eq!(r.is_ok(), ok, "{w} x {d} at {deg}: {r:?}");
        }
    }
    // Beside a stored one of 5 cm too, which may itself be moved and copied,
    // as may a smaller one from an older job.
    for (side, new, ok) in [(0.05, 0.049, false), (0.05, 0.05, true), (0.03, 0.03, true)] {
        let mut stored = gable();
        (stored.chimneys).push(chimney_from_rect(3.0, 1.0, side, 0.6, 0.0, 6.0));
        let mut more = stored.clone();
        (more.chimneys).push(chimney_from_rect(8.0, 1.0, new, 0.6, 0.0, 6.0));
        let r = check_written(Some(&stored), &more);
        assert_eq!(r.is_ok(), ok, "{side} {new}: {r:?}");
        let mut moved = stored.clone();
        moved.chimneys[0] = chimney_from_rect(5.0, 1.0, side, 0.6, 40.0, 6.0);
        let r = check_written(Some(&stored), &moved);
        assert!(r.is_ok(), "{side}: {r:?}");
    }
    // The corners of a turned one are rounded to millimetres: no fault.
    for deg in 0..360 {
        let mut p = gable();
        p.chimneys.push(chimney_from_rect(
            3.217,
            1.433,
            0.05,
            0.05,
            f64::from(deg),
            6.0,
        ));
        let r = check_written(Some(&none), &p);
        assert!(r.is_ok(), "{deg}: {r:?}");
    }
}

fn open_check(f: &mut CheckFile) -> OpenCheck {
    f.start(
        "job",
        1_000,
        "Claude (check)",
        "check",
        String::new(),
        String::new(),
    )
    .unwrap()
}

/// Every item answered; the job has no evidence and no objects.
fn answers() -> FinishInput {
    let checklist = CHECKLIST
        .into_iter()
        .map(|item| ChecklistAnswer {
            item,
            result: AnswerResult::Ok,
            note: "sheet 1".into(),
            sheet: None,
            dimensions: Vec::new(),
            counted: (item == ChecklistItem::Counts).then_some(Counted {
                dormers: 0,
                windows: 0,
                chimneys: 0,
            }),
        })
        .collect();
    FinishInput {
        summary: "done".into(),
        checklist,
        readings: Vec::new(),
        rechecked: Vec::new(),
    }
}

#[test]
fn an_item_answered_twice_is_refused_and_the_check_stays_open() {
    let p = hip();
    for (item, second) in [
        (ChecklistItem::Counts, AnswerResult::CannotCheck),
        (ChecklistItem::RoofForm, AnswerResult::Finding),
        (ChecklistItem::Outline, AnswerResult::Ok),
    ] {
        let mut f = CheckFile::default();
        let id = open_check(&mut f).check_id;
        let before = f.clone();
        let mut input = answers();
        let mut twice = input
            .checklist
            .iter()
            .find(|a| a.item == item)
            .unwrap()
            .clone();
        twice.result = second;
        input.checklist.push(twice);
        let e = f.finish(2_000, &id, input, &p, false).unwrap_err();
        assert_eq!(e.code, "checklist_mismatch");
        assert!(e.detail.contains(&format!("`{}`", item.code())), "{e}");
        assert!(e.detail.contains("once"), "{e}");
        assert_eq!(f, before, "nothing finished");
        assert!(f.finish(3_000, &id, answers(), &p, false).is_ok());
    }
}

#[test]
fn a_cut_text_of_a_check_is_named() {
    let p = hip();
    let mut f = CheckFile::default();
    let id = open_check(&mut f).check_id;
    let nf = |detail: String| NewFinding {
        severity: Severity::Note,
        checklist: ChecklistItem::Outline,
        summary: "off".into(),
        detail,
        about: None,
        target: FindingTarget::default(),
        drawing: None,
        expected: None,
        actual: None,
        unit: None,
    };
    assert!(nf("d".repeat(MAX_DETAIL_CHARS)).cuts().is_empty());
    let long = nf("d".repeat(5000));
    let cuts = long.cuts();
    assert_eq!(cuts.len(), 1);
    assert_eq!(cuts[0].field, "detail");
    assert_eq!((cuts[0].kept, cuts[0].given), (MAX_DETAIL_CHARS, 5000));
    let kept = f.report(1_500, &id, long, &p).unwrap();
    assert_eq!(kept.detail.chars().count(), cuts[0].kept);
    // Two bytes a character: the bytes of the file cut it sooner.
    assert_eq!(nf("ž".repeat(1000)).cuts()[0].kept, 640);

    let mut input = answers();
    input.checklist[1].note = "n".repeat(30_000);
    let out = f.finish(2_000, &id, input, &p, false).unwrap();
    assert_eq!(out.cut.len(), 1);
    assert_eq!(out.cut[0].field, "checklist.outline.note");
    assert_eq!(
        (out.cut[0].kept, out.cut[0].given),
        (MAX_NOTE_CHARS, 30_000)
    );
    let v = serde_json::to_value(&out).unwrap();
    assert_eq!(v["cut"][0]["kept"], MAX_NOTE_CHARS);

    // Nothing cut: the answer is as it was.
    let id = open_check(&mut f).check_id;
    let out = f.finish(3_000, &id, answers(), &p, false).unwrap();
    assert!(serde_json::to_value(&out).unwrap().get("cut").is_none());
}

#[test]
fn missing_job_data_names_the_blank_fields() {
    let detail = |number: &str, customer: &str, address: &str| {
        let mut p = hip();
        let mut e = Evidence::default();
        e.sheets.push(
            serde_json::from_value(serde_json::json!({ "file": "a.pdf", "role": "roof_plan" }))
                .unwrap(),
        );
        p.evidence = Some(e);
        p.job.number = number.into();
        p.job.customer = customer.into();
        p.job.address = address.into();
        let roofs = Ok(tectora_core::calc::generate_project(&p));
        let c = tectora_core::roofcheck::run(&p, &roofs, &[], &[]);
        c.items
            .into_iter()
            .find(|i| i.code == "job_data_missing")
            .map(|i| i.detail)
    };
    assert_eq!(detail("7", "Novak", "Brno 1"), None);
    assert_eq!(
        detail("", "Novak", " "),
        Some(Some("number, address".into()))
    );
    assert_eq!(detail("7", "", "Brno 1"), Some(Some("customer".into())));
    assert_eq!(
        detail("", "", ""),
        Some(Some("number, customer, address".into()))
    );
}

#[test]
fn a_building_height_is_stored_to_the_millimetre_as_the_eaves_it_moves() {
    let start = || {
        let mut p = hip();
        p.parts[0].height = Some(3.4);
        p.parts[0].edges[1].eave_height = 2.75;
        p
    };
    let below = |p: &Project| -> Vec<f64> {
        let h = p.parts[0].height.unwrap();
        (p.parts[0].edges.iter().map(|e| h - e.eave_height)).collect()
    };
    for height in [3.1235, 3.1234, 3.12349, 2.9995, 7.0005, 3.1] {
        let mut p = start();
        assert_eq!(set_part_height(&mut p, 0, height), Ok(true), "{height}");
        for (now, was) in below(&p).iter().zip(below(&start())) {
            assert!((now - was).abs() < 1e-9, "{height}: {now} {was}");
        }
        assert!((p.parts[0].height.unwrap() - height).abs() < 5.1e-4);
        // The same height again, however it is typed, changes nothing.
        let mut again = p.clone();
        assert_eq!(set_part_height(&mut again, 0, height), Ok(false));
        assert_eq!(again, p);
    }
    let mut p = start();
    set_part_height(&mut p, 0, 3.123).unwrap();
    assert_eq!(set_part_height(&mut p, 0, 3.1234), Ok(false));
    for bad in [-0.001, 1000.001, f64::NAN, f64::INFINITY] {
        let mut q = p.clone();
        assert!(set_part_height(&mut q, 0, bad).is_err(), "{bad}");
        assert_eq!(q, p);
    }
}
