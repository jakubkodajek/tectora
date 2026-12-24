//! `INP-005`: two roof objects never claim the same place on the roof.
//!
//! The house is 12 x 8 m with a gable roof of 40 degrees over the long
//! walls, eaves at 3 m, no overhang. All objects stand on the south slope,
//! where one metre up the slope is cos 40 in plan, so every plan here is a
//! rectangle written down by hand.

use tectora_core::calc::{Engine, generate_project_with};
use tectora_core::commands::{self, RestoredObjects};
use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
use tectora_core::edit::onroof::misplaced;
use tectora_core::edit::transform::{ItemKind, ItemRef, PlanMap, transform_part};
use tectora_core::edit::{check_object_write, plain_edge};
use tectora_core::geom::Point2;
use tectora_core::model::{Chimney, Project, RoofPart, RoofWindow};
use tectora_core::result::CalcErrorKind;
use tectora_core::tower::Tower;

const KINDS: [ItemKind; 4] = [
    ItemKind::Chimney,
    ItemKind::Window,
    ItemKind::RoofOpening,
    ItemKind::Tower,
];

fn house() -> Project {
    let mut p = Project::new("House");
    let e = |x, y, pitch| plain_edge(Point2::new(x, y), pitch, 3.0, 0.0);
    p.parts.push(RoofPart::new(
        "House",
        vec![
            e(0.0, 0.0, 40.0),
            e(12.0, 0.0, 90.0),
            e(12.0, 8.0, 40.0),
            e(0.0, 8.0, 90.0),
        ],
    ));
    p
}

fn block(x: f64, y: f64, w: f64, d: f64) -> Chimney {
    Chimney {
        corners: vec![
            Point2::new(x, y),
            Point2::new(x + w, y),
            Point2::new(x + w, y + d),
            Point2::new(x, y + d),
        ],
        height: 9.0,
    }
}

/// A window whose plan is `w` x `d` from `(x, y)`.
fn window(x: f64, y: f64, w: f64, d: f64) -> RoofWindow {
    RoofWindow {
        x,
        y,
        width: w,
        height: d / 40f64.to_radians().cos(),
    }
}

/// An object of `kind` whose plan is the square metre from `(x, y)`.
fn put(p: &mut Project, kind: ItemKind, x: f64, y: f64) -> ItemRef {
    let index = match kind {
        ItemKind::Chimney => {
            p.chimneys.push(block(x, y, 1.0, 1.0));
            p.chimneys.len()
        }
        ItemKind::Window => {
            p.windows.push(window(x, y, 1.0, 1.0));
            p.windows.len()
        }
        ItemKind::RoofOpening => {
            p.roof_openings.push(block(x, y, 1.0, 1.0));
            p.roof_openings.len()
        }
        _ => {
            let at = Point2::new(x + 0.5, y + 0.5);
            p.towers.push(Tower::pyramid(at, 1.0, 12.0, 2.0));
            p.towers.len()
        }
    } - 1;
    ItemRef { kind, index }
}

fn name(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Chimney => "chimney",
        ItemKind::Window => "roof window",
        ItemKind::RoofOpening => "roof opening",
        ItemKind::Dormer => "dormer",
        _ => "tower",
    }
}

fn refusal(before: Option<&Project>, after: &Project) -> Option<String> {
    check_object_write(before, after).err()
}

fn on_each_other(before: Option<&Project>, after: &Project) -> bool {
    refusal(before, after).is_some_and(|e| e.starts_with("objects_overlap:"))
}

/// The two objects both engines refuse `p` for; `None` when they do not.
fn calculation_refuses(p: &Project) -> Option<Vec<ItemRef>> {
    let of = |engine| {
        let geos = generate_project_with(p, engine);
        assert_eq!(geos.len(), p.parts.len());
        let e = geos[0].error.clone()?;
        if e.kind != CalcErrorKind::ObjectsOverlap {
            return None;
        }
        assert!(geos.iter().all(|g| g.error.as_ref() == Some(&e)));
        assert!(
            geos.iter()
                .all(|g| g.faces.is_empty() && g.lines.is_empty())
        );
        Some(e.objects)
    };
    let port = of(Engine::Port);
    assert_eq!(port, of(Engine::Own));
    port
}

#[test]
fn every_two_kinds_are_refused_in_either_order() {
    for first in KINDS {
        for second in KINDS {
            let mut before = house();
            put(&mut before, first, 4.0, 1.0);
            let mut after = before.clone();
            let new = put(&mut after, second, 4.5, 1.5);
            let why = refusal(Some(&before), &after).expect("refused");
            // Two names, that of the object there and that of the new one; a
            // shaft and another object have had their own refusals before.
            for n in [
                format!("{} 0", name(first)),
                format!("{} {}", name(second), new.index),
            ] {
                assert!(why.contains(&n), "{first:?} {second:?}: {why}");
            }
            if (first == ItemKind::Tower) == (second == ItemKind::Tower) {
                let start = format!(
                    "objects_overlap: {} {} would lie on",
                    name(second),
                    new.index
                );
                assert!(why.starts_with(&start), "{why}");
                // Half a metre each way.
                assert!(why.contains("(0.250 m²)"), "{why}");
            }
            let two = calculation_refuses(&after).expect("not calculated");
            assert_eq!(two.len(), 2);
            for it in [
                ItemRef {
                    kind: first,
                    index: 0,
                },
                new,
            ] {
                assert!(two.contains(&it), "{two:?}");
            }
        }
    }
}

/// A strip up to 5 mm wide is the rounding of a drawing.
#[test]
fn objects_that_touch_or_overlap_by_4_mm_pass_and_by_6_mm_do_not() {
    for first in KINDS {
        for second in KINDS {
            for (into, refused) in [(-0.1, false), (0.0, false), (0.004, false), (0.006, true)] {
                // Beside each other, and one above the other on the slope.
                for (x, y) in [(5.0 - into, 1.0), (4.0, 2.0 - into)] {
                    let mut before = house();
                    put(&mut before, first, 4.0, 1.0);
                    let mut after = before.clone();
                    put(&mut after, second, x, y);
                    let why = refusal(Some(&before), &after);
                    assert_eq!(
                        why.is_some(),
                        refused,
                        "{first:?} {second:?} {into}: {why:?}"
                    );
                    let calc = calculation_refuses(&after);
                    assert_eq!(calc.is_some(), refused, "{first:?} {second:?} {into}");
                }
            }
        }
    }
}

/// The overlap may be narrow one way only: a corner 6 mm into a corner holds
/// a circle of 6 mm, an L of 4 mm round a corner holds none of 5 (its inside
/// corner lets one of `4·(2 + √2)/(1 + √2) = 5.66` through, so 3 mm here:
/// 4.24).
#[test]
fn a_strip_round_a_corner_is_as_wide_as_it_is_not_as_long() {
    let with = |x: f64, y: f64| {
        let mut p = house();
        put(&mut p, ItemKind::Chimney, 4.0, 1.0);
        put(&mut p, ItemKind::Chimney, x, y);
        p
    };
    assert!(on_each_other(None, &with(4.994, 1.994)));
    assert!(!on_each_other(None, &with(4.996, 1.996)));
    // An opening with an inward corner, the chimney 3 mm over both sides.
    let mut p = house();
    p.roof_openings.push(Chimney {
        corners: [
            (4.0, 1.0),
            (6.0, 1.0),
            (6.0, 2.0),
            (5.0, 2.0),
            (5.0, 3.0),
            (4.0, 3.0),
        ]
        .map(|(x, y)| Point2::new(x, y))
        .to_vec(),
        height: 0.0,
    });
    p.chimneys.push(block(4.997, 1.997, 0.8, 0.8));
    assert_eq!(refusal(None, &p), None);
}

/// Two chimneys, the second 10 cm into the first: it may come out, not go in.
#[test]
fn an_overlap_the_job_has_may_shrink_and_not_grow() {
    let at = |x: f64| {
        let mut p = house();
        put(&mut p, ItemKind::Chimney, 4.0, 1.0);
        put(&mut p, ItemKind::Chimney, x, 1.0);
        p
    };
    let job = at(4.9);
    assert!(on_each_other(None, &job), "a new job is judged whole");
    for x in [4.9, 4.95, 5.0, 7.0] {
        assert_eq!(refusal(Some(&job), &at(x)), None, "{x}");
    }
    assert!(on_each_other(Some(&job), &at(4.88)));
    let mut fewer = job.clone();
    fewer.chimneys.remove(0);
    assert_eq!(refusal(Some(&job), &fewer), None);
    // Around it everything stays editable, but for another object on them.
    let mut other = job.clone();
    other.chimneys[0].height = 10.0;
    other.parts[0].name = "Barn".into();
    put(&mut other, ItemKind::Window, 8.0, 1.0);
    assert_eq!(refusal(Some(&job), &other), None);
    put(&mut other, ItemKind::Window, 4.2, 1.2);
    assert!(on_each_other(Some(&job), &other));
    // A third chimney, deleted in one edit with another moved onto a fourth.
    let mut many = job.clone();
    put(&mut many, ItemKind::Chimney, 8.0, 1.0);
    let mut shifted = many.clone();
    shifted.chimneys.remove(0);
    shifted.chimneys[1] = block(5.2, 1.0, 1.0, 1.0);
    assert!(on_each_other(Some(&many), &shifted));
}

/// A building keeps its overlap when it is moved or turned (its corners
/// rounded to millimetres); a copy of it would make a second one.
#[test]
fn a_building_moves_with_its_overlap_and_is_not_copied_with_it() {
    let mut job = house();
    put(&mut job, ItemKind::Chimney, 4.0, 1.0);
    put(&mut job, ItemKind::Window, 4.9, 1.0);
    let moved = |map, copies| {
        let mut p = job.clone();
        assert!(!transform_part(&mut p, 0, map, copies).is_empty());
        p
    };
    let shift = PlanMap::Move { dx: 20.0, dy: 0.0 };
    assert_eq!(refusal(Some(&job), &moved(shift, 0)), None);
    for deg in [90.0, 37.0, 11.3] {
        let centre = Point2::new(6.0, 4.0);
        let turned = moved(PlanMap::Rotate { centre, deg }, 0);
        assert_eq!(refusal(Some(&job), &turned), None, "{deg}");
    }
    assert!(on_each_other(Some(&job), &moved(shift, 1)));
}

/// Two windows one above the other, 5 cm apart at 40 degrees: at 20 the
/// lower one is `cos 20 / cos 40 = 1.2267` m long in plan and reaches the
/// upper one.
#[test]
fn a_flatter_wall_that_pushes_one_window_into_another_is_refused() {
    let mut job = house();
    put(&mut job, ItemKind::Window, 4.0, 1.0);
    put(&mut job, ItemKind::Window, 4.0, 2.05);
    assert_eq!(refusal(None, &job), None);
    let mut flat = job.clone();
    for k in [0, 2] {
        flat.parts[0].edges[k].pitch_deg = 20.0;
    }
    assert!(on_each_other(Some(&job), &flat));
    // Nor is the job refused when it was so before.
    let mut lower = flat.clone();
    lower.parts[0].edges[0].eave_height = 2.9;
    lower.parts[0].edges[2].eave_height = 2.9;
    assert_eq!(refusal(Some(&flat), &lower), None);
}

/// Undo brings back a state of the job itself, however its objects lie.
#[test]
fn undo_back_to_an_overlap_is_not_refused() {
    let mut old = house();
    put(&mut old, ItemKind::Chimney, 4.0, 1.0);
    put(&mut old, ItemKind::Window, 4.5, 1.0);
    let mut now = old.clone();
    now.windows[0].x = 7.0;
    let restored = RestoredObjects {
        windows: old.windows.clone(),
        chimneys: old.chimneys.clone(),
        ..RestoredObjects::default()
    };
    commands::check_write_restoring(Some(&now), &old, &restored).expect("undo");
    let e = commands::check_write(Some(&now), &old).unwrap_err();
    assert!(e.detail.starts_with("objects_overlap:"), "{e:?}");
}

/// A saved job with an overlap opens unchanged; its calculation answers with
/// the error for each building and no figure is stored for it.
#[test]
fn a_saved_job_with_an_overlap_opens_and_is_not_calculated() {
    let mut job = house();
    let mut second = house().parts.remove(0);
    for e in &mut second.edges {
        e.start.x += 40.0;
    }
    job.parts.push(second);
    put(&mut job, ItemKind::Chimney, 4.0, 1.0);
    put(&mut job, ItemKind::Window, 4.5, 1.0);
    let text = serde_json::to_string(&job).unwrap();
    let opened: Project = serde_json::from_str(&text).unwrap();
    assert_eq!(opened, job);
    commands::check_input(&opened).expect("opens");
    let v = commands::calc(&opened).expect("answers");
    for part in v["parts"].as_array().unwrap() {
        let e = &part["geometry"]["error"];
        assert_eq!(e["kind"], "objects_overlap", "{v}");
        assert_eq!(
            e["objects"],
            serde_json::json!([{ "kind": "chimney", "index": 0 }, { "kind": "window", "index": 0 }])
        );
    }
    assert_eq!(
        commands::take_snapshot(&opened).unwrap_err().code,
        "not_calculated"
    );
    // A flat roof is no exception.
    let mut flat = job.clone();
    flat.flat_roof = true;
    assert!(calculation_refuses(&flat).is_some());
}

/// The editor's question names both objects as data, the changed one first.
#[test]
fn the_editor_is_told_both_objects() {
    let mut before = house();
    put(&mut before, ItemKind::Chimney, 4.0, 1.0);
    let mut after = before.clone();
    put(&mut after, ItemKind::RoofOpening, 4.5, 1.0);
    let v = commands::object_off_roof(&before, &after).unwrap();
    assert_eq!(v["kind"], "roof_opening");
    assert_eq!(v["index"], 0);
    assert_eq!(
        v["over"],
        serde_json::json!({ "kind": "chimney", "index": 0 })
    );
    assert!((v["area"].as_f64().unwrap() - 0.5).abs() < 1e-6, "{v}");
    assert!(
        commands::object_off_roof(&before, &before)
            .unwrap()
            .is_null()
    );
}

/// The tower dialog's OK: a tower into another one.
#[test]
fn a_tower_set_into_another_is_refused_before_it_is_stored() {
    let mut p = house();
    put(&mut p, ItemKind::Tower, 4.0, 1.0);
    let t = |x| Tower::pyramid(Point2::new(x, 1.5), 1.0, 12.0, 2.0);
    let e = commands::set_tower(&p, None, t(5.0)).unwrap_err();
    assert_eq!(e.code, "objects_overlap");
    assert!(e.detail.contains("tower 1") && e.detail.contains("tower 0"));
    commands::set_tower(&p, None, t(5.5)).expect("wall to wall");
}

/// The gable dormer on the south slope with its front wall from (4, 1) to
/// (6, 1), eaves at 4 m, 45 degrees. The slope is at `3 + y·tan 40`, so the
/// cheeks run back to `y = 1/tan 40 = 1.192` and the ridge (5 m, `x = 5`) to
/// `y = 2.384`: that is its place, a rectangle and a triangle.
fn with_dormer(overhang: f64) -> Project {
    let mut d = default_params(DormerKind::Gable, Point2::new(4.0, 1.0), 0.0, 4.0);
    d.width = 2.0;
    d.pitch_deg = 45.0;
    d.overhang = overhang;
    d.side_overhang = overhang;
    let mut p = house();
    p.dormers.push(build_dormer(&d));
    p
}

fn chimney_by_dormer(overhang: f64, c: Chimney) -> (bool, bool) {
    let before = with_dormer(overhang);
    let mut after = before.clone();
    after.chimneys.push(c);
    let why = refusal(Some(&before), &after);
    if let Some(why) = &why {
        assert!(
            why.starts_with("objects_overlap: chimney 0 would lie on dormer 0"),
            "{why}"
        );
    }
    (why.is_some(), calculation_refuses(&after).is_some())
}

/// An object of the house's roof may not reach into a dormer, but stands
/// beside it, above it and under the eaves it throws over its cheeks.
#[test]
fn an_object_of_the_host_roof_may_not_reach_into_a_dormer() {
    for (c, refused) in [
        // Across the cheek.
        (block(5.5, 1.0, 1.0, 0.5), true),
        (block(5.994, 1.0, 0.5, 0.18), true),
        (block(5.996, 1.0, 0.5, 0.18), false),
        // On the ridge's end, above it, and in front.
        (block(4.8, 2.2, 0.4, 0.4), true),
        (block(4.8, 2.4, 0.4, 0.4), false),
        (block(4.8, 0.5, 0.4, 0.5), false),
        // Beside the valley: the box of the dormer, not the dormer.
        (block(5.6, 2.0, 0.4, 0.4), false),
    ] {
        for overhang in [0.0, 0.3] {
            let got = chimney_by_dormer(overhang, c.clone());
            assert_eq!(got, (refused, refused), "{:?} {overhang}", c.corners[0]);
        }
    }
    // And the other way round: the dormer put on the chimney.
    let mut before = house();
    before.chimneys.push(block(5.5, 1.0, 1.0, 0.5));
    let mut after = before.clone();
    after.dormers = with_dormer(0.0).dormers;
    let why = refusal(Some(&before), &after).expect("refused");
    assert!(
        why.starts_with("objects_overlap: dormer 0 would lie on chimney 0"),
        "{why}"
    );
    let e = commands::check_dormer_edit(Some(&before), &after, 0).unwrap_err();
    assert_eq!(e.code, "objects_overlap");
}

/// A chimney wholly on the dormer's own roof is the dormer's, and a window
/// with its middle there; with its middle beside the dormer it is not.
#[test]
fn an_object_on_the_dormers_own_roof_is_no_overlap() {
    let before = with_dormer(0.0);
    let mut after = before.clone();
    after.windows.push(window(4.2, 1.05, 0.6, 0.45));
    assert_eq!(refusal(Some(&before), &after), None);
    assert_eq!(calculation_refuses(&after), None);
    after.windows[0].x = 3.6;
    assert!(on_each_other(Some(&before), &after));
    assert!(calculation_refuses(&after).is_some());
    let inside = chimney_by_dormer(0.0, block(4.7, 1.1, 0.4, 0.4));
    assert_eq!(inside, (false, false));
}

/// A shaft takes the dormer's place whole or in part: no dormer carries it.
#[test]
fn a_job_with_a_tower_in_a_dormer_is_not_calculated() {
    let mut p = with_dormer(0.0);
    p.towers
        .push(Tower::pyramid(Point2::new(5.0, 1.6), 0.5, 12.0, 2.0));
    assert!(misplaced(None, &p).is_some());
    let two = calculation_refuses(&p).expect("refused");
    assert_eq!(two[0].kind, ItemKind::Tower);
    assert_eq!(two[1].kind, ItemKind::Dormer);
}

/// OPEN-009: two dormers are not judged.
#[test]
fn two_dormers_in_one_place_are_left_as_they_were() {
    let before = with_dormer(0.0);
    let mut after = before.clone();
    after.dormers.push(before.dormers[0].clone());
    assert_eq!(refusal(Some(&before), &after), None);
    assert_eq!(calculation_refuses(&after), None);
}

/// What is no input for the calculation claims no place.
#[test]
fn objects_without_a_plan_claim_no_place() {
    let mut p = house();
    put(&mut p, ItemKind::Chimney, 4.0, 1.0);
    p.chimneys.push(block(4.2, 1.2, 0.0, 0.5));
    let c = [(4.0, 1.0), (5.0, 2.0), (5.0, 1.0), (4.0, 2.0)];
    p.chimneys.push(Chimney {
        corners: c.map(|(x, y)| Point2::new(x, y)).to_vec(),
        height: 9.0,
    });
    p.windows.push(window(40.0, 40.0, 1.0, 1.0));
    p.windows.push(window(40.0, 40.0, 1.0, 1.0));
    assert_eq!(calculation_refuses(&p), None);
}

/// As many objects as a job takes, side by side in a field of 0.5 m steps:
/// the pairs are looked for along x, not all of the 1.1 million compared,
/// and a stack of 500 on one spot is refused at its first pair.
#[test]
fn hundreds_of_objects_are_judged_in_few_steps() {
    let mut p = house();
    for e in &mut p.parts[0].edges {
        e.start.x *= 10.0;
        e.start.y *= 10.0;
    }
    for i in 0..500 {
        let (x, y) = (1.0 + 0.5 * f64::from(i % 200), 1.0 + f64::from(i / 200));
        p.chimneys.push(block(x, y, 0.4, 0.2));
        p.roof_openings.push(block(x, y + 4.0, 0.4, 0.2));
        p.windows.push(window(x, y + 8.0, 0.4, 0.2));
    }
    let (r, steps) = tectora_core::work::bounded_by(tectora_core::work::LIMIT, || {
        tectora_core::edit::overlap::new_overlap(None, &p)
    });
    assert_eq!(r, Ok(None));
    assert!(steps < 3_000_000, "{steps}");
    let mut stack = house();
    stack.chimneys = vec![block(4.0, 1.0, 1.0, 1.0); 500];
    let (r, steps) = tectora_core::work::bounded_by(tectora_core::work::LIMIT, || {
        generate_project_with(&stack, Engine::Port)
    });
    assert!(r.unwrap()[0].error.is_some());
    assert!(steps < 200_000, "{steps}");
    // The same stack stored: an edit beside it does not ask each pair.
    let mut edit = stack.clone();
    put(&mut edit, ItemKind::Window, 8.0, 1.0);
    let (r, steps) = tectora_core::work::bounded_by(tectora_core::work::LIMIT, || {
        tectora_core::edit::overlap::new_overlap(Some(&stack), &edit)
    });
    assert_eq!(r, Ok(None));
    assert!(steps < 3_000_000, "{steps}");
}

/// The roof the objects are measured on is there for a job that holds an
/// overlap: two towers in one place leave the rules for a window, the walls'
/// figures and a dormer's host as they were.
#[test]
fn a_stored_overlap_keeps_the_roof_edits_are_measured_on() {
    let mut p = house();
    for x in [2.0, 2.4] {
        p.towers
            .push(Tower::pyramid(Point2::new(x, 6.0), 1.0, 12.0, 2.0));
    }
    assert!(calculation_refuses(&p).is_some());
    assert!(
        !tectora_core::edit::position::bare_roof(&p)[0]
            .faces
            .is_empty()
    );
    assert!(
        !tectora_core::edit::dormers::host_roof(&p)[0]
            .faces
            .is_empty()
    );
    p.windows.push(window(8.0, 1.0, 50.0, 50.0));
    assert!(tectora_core::edit::check_windows(&p).is_err());
}

/// The rule that a dormer may be set into a job with an overlap of others.
#[test]
fn a_new_dormer_is_judged_alone_in_a_job_with_another_overlap() {
    let mut before = house();
    put(&mut before, ItemKind::Chimney, 9.0, 1.0);
    put(&mut before, ItemKind::Window, 9.2, 1.2);
    let mut after = before.clone();
    after.dormers = with_dormer(0.0).dormers;
    assert_eq!(refusal(Some(&before), &after), None);
}

/// Two shafts of eight sides, 1 m across, side to side: the core cuts each
/// as a polygon of fewer corners that reaches past the drawn side, which is
/// no overlap. 6 mm nearer is one.
#[test]
fn towers_are_judged_as_they_are_drawn() {
    let two = |apart: f64| {
        let mut p = house();
        for x in [2.0, 2.0 + apart] {
            let mut t = Tower::pyramid(Point2::new(x, 6.0), 1.0, 12.0, 2.0);
            t.shape = tectora_core::tower::TowerShape::Polygon;
            t.sides = 8;
            p.towers.push(t);
        }
        p
    };
    assert_eq!(calculation_refuses(&two(1.0)), None);
    assert!(calculation_refuses(&two(0.994)).is_some());
}
