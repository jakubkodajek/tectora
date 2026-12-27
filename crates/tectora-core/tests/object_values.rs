//! `INP-007` for dormers and roof objects: no write gives one a value no
//! roof has, whichever way it is written; a wall edit that leaves one buried
//! or facing across the slope is taken and told.
//!
//! The house is 12 x 8 m with a gable roof of 40 degrees over the long
//! walls, overhang 0.5 m, the eave line at 3 m: at `y` from the south wall
//! the roof stands 3 + (y + 0.5) tan 40, its ridge at 6.776 m, so heights are
//! by hand.

use tectora_core::calc::generate_project;
use tectora_core::commands::{self, RestoredObjects};
use tectora_core::edit::dormers::{
    DormerKind, DormerParams, build_dormer, default_params, fit_half_hip, parse_dormer,
};
use tectora_core::edit::transform::{
    ItemKind, ItemRef, PlanMap, delete_part, follow_roof, item_centre, transform_items,
    transform_part,
};
use tectora_core::edit::{check_reverted_objects, check_written, plain_edge, values};
use tectora_core::geom::Point2;
use tectora_core::model::{Chimney, Project, RoofPart, RoofWindow};
use tectora_core::notices::{InputNotice, input_notices};

#[path = "support/fixture_jobs.rs"]
mod fixture_jobs;
#[path = "support/own_jobs.rs"]
mod own_jobs;

fn building(x: f64, y: f64, w: f64, d: f64, pitch: f64, eave: f64) -> RoofPart {
    let e = |x, y, pitch| plain_edge(Point2::new(x, y), pitch, eave, 0.5);
    RoofPart::new(
        "House",
        vec![
            e(x, y, pitch),
            e(x + w, y, 90.0),
            e(x + w, y + d, pitch),
            e(x, y + d, 90.0),
        ],
    )
}

fn house() -> Project {
    let mut p = Project::new("House");
    p.parts.push(building(0.0, 0.0, 12.0, 8.0, 40.0, 3.0));
    p
}

/// Height of the south slope of [`house`] at `y`.
fn roof_at(y: f64) -> f64 {
    3.0 + (y + 0.5) * 40f64.to_radians().tan()
}

/// A gable dormer 2 m wide with its front from (4, 1) and a wall of 1 m.
fn dormer() -> DormerParams {
    default_params(
        DormerKind::Gable,
        Point2::new(4.0, 1.0),
        0.0,
        roof_at(1.0) + 1.0,
    )
}

fn with(d: &DormerParams) -> Project {
    let mut p = house();
    p.dormers.push(build_dormer(d));
    p
}

fn chimney(x: f64, y: f64, w: f64, d: f64, height: f64) -> Chimney {
    Chimney {
        corners: vec![
            Point2::new(x, y),
            Point2::new(x + w, y),
            Point2::new(x + w, y + d),
            Point2::new(x, y + d),
        ],
        height,
    }
}

/// The code a write is refused with, over the app's save and over the check
/// all writes share, which say the same.
fn code(before: Option<&Project>, after: &Project) -> Option<String> {
    let shared = check_written(before, after).err().map(|e| e.detail);
    let save = commands::check_write(before, after).err().map(|e| e.detail);
    assert_eq!(shared, save);
    shared.map(|d| d.split(':').next().unwrap_or_default().to_string())
}

#[track_caller]
fn refused(before: Option<&Project>, after: &Project, want: &str) {
    assert_eq!(code(before, after).as_deref(), Some(want));
}

#[track_caller]
fn taken(before: Option<&Project>, after: &Project) {
    assert_eq!(code(before, after), None);
}

fn notices(p: &Project) -> Vec<InputNotice> {
    input_notices(p, &generate_project(p))
}

fn notice(p: &Project, kind: &str) -> Option<InputNotice> {
    let mut all = notices(p).into_iter().filter(|n| n.kind == kind);
    let first = all.next();
    assert!(all.next().is_none(), "two {kind}");
    first
}

const DORMER: ItemRef = ItemRef {
    kind: ItemKind::Dormer,
    index: 0,
};

/// The dormer moved, or copied along; `follow`: at its height above the roof.
fn moved(p: &Project, dx: f64, dy: f64, copies: u32, follow: bool) -> Project {
    let mut q = p.clone();
    let from = item_centre(p, DORMER).unwrap();
    let new = transform_items(&mut q, &[DORMER], PlanMap::Move { dx, dy }, copies).unwrap();
    if follow {
        let bare = tectora_core::edit::position::bare_roof(p);
        let of = if copies == 0 { vec![DORMER] } else { new };
        let pairs: Vec<_> = (of.into_iter())
            .map(|it| (it, from, item_centre(&q, it).unwrap()))
            .collect();
        follow_roof(&mut q, &pairs, |at| {
            tectora_core::edit::probe::host_height_at(&bare, at)
        });
    }
    q
}

// ---------------------------------------------------- a dormer's own values

/// OBJ-01, OBJ-09, OBJ-11: each value at its bound is taken, just past it
/// refused, also for a new job, of which everything is judged.
#[test]
fn a_dormers_own_values_have_bounds() {
    type Set = fn(&mut DormerParams);
    let cases: [(&str, DormerKind, Set, Set); 6] = [
        (
            "dormer_overhang",
            DormerKind::Gable,
            |p| p.overhang = 3.0,
            |p| p.overhang = 3.01,
        ),
        (
            "dormer_overhang",
            DormerKind::Shed,
            |p| p.side_overhang = 3.0,
            |p| p.side_overhang = 10.0,
        ),
        (
            "dormer_width",
            DormerKind::Gable,
            |p| p.width = 0.1,
            |p| p.width = 0.09,
        ),
        // The ridge of a 2 m dormer at 45 degrees stands 1 m over its eave.
        (
            "dormer_half_hip",
            DormerKind::HalfHip,
            |p| p.half_hip_height = 0.99,
            |p| p.half_hip_height = 1.0,
        ),
        (
            "dormer_half_hip",
            DormerKind::HalfHip,
            |p| p.half_hip_height = 0.05,
            |p| p.half_hip_height = 0.0,
        ),
        (
            "dormer_half_hip",
            DormerKind::HalfHip,
            |p| p.half_hip_height = 0.6,
            |p| p.half_hip_height = 50.0,
        ),
    ];
    let none = house();
    for (want, kind, good, bad) in cases {
        let mut p = dormer();
        p.kind = kind;
        p.front_pitch_deg = 15.0;
        good(&mut p);
        taken(Some(&none), &with(&p));
        taken(None, &with(&p));
        bad(&mut p);
        refused(Some(&none), &with(&p), want);
        refused(None, &with(&p), want);
    }
}

/// A dormer made half-hipped starts with a half-hip below its ridge, also a
/// narrow one whose ridge stands under the usual 0.6 m.
#[test]
fn a_new_half_hip_starts_below_the_ridge_of_a_narrow_dormer() {
    let mut p = dormer();
    p.kind = DormerKind::HalfHip;
    let usual = p.half_hip_height;
    fit_half_hip(&mut p);
    assert_eq!(
        p.half_hip_height, usual,
        "the usual one stays where it fits"
    );
    p.width = 0.8;
    p.half_hip_height = 0.6;
    fit_half_hip(&mut p);
    // 0.4 m of rise.
    assert!((p.half_hip_height - 0.24).abs() < 1e-9);
    taken(Some(&house()), &with(&p));
}

// ----------------------------------------------------- where a dormer looks

/// OBJ-06: up to 45 degrees off the fall line is a corner dormer; past it
/// the front looks across or up the slope.
#[test]
fn a_dormer_looks_down_the_slope() {
    let at = |deg: f64| {
        let mut p = dormer();
        p.angle = f64::to_radians(deg);
        p.eave_height = 6.0;
        // Turned about the middle of its front, which stays on the slope.
        let (sin, cos) = p.angle.sin_cos();
        p.start = Point2::new(6.0 - cos, 1.8 - sin);
        with(&p)
    };
    let none = house();
    for deg in [0.0, 20.0, 45.0, -45.0] {
        taken(Some(&none), &at(deg));
    }
    for deg in [47.0, 90.0, 180.0, 270.0, -90.0] {
        refused(Some(&none), &at(deg), "dormer_direction");
    }
    // A level roof has no slope to look down: the dormer a roof made flat
    // has may be turned any way.
    let mut before = at(0.0);
    before.flat_roof = true;
    let mut flat = at(180.0);
    flat.flat_roof = true;
    taken(Some(&before), &flat);
}

/// SEQ-10: moved or copied over the ridge a dormer faces uphill.
#[test]
fn a_dormer_moved_or_copied_over_the_ridge_is_refused() {
    let p = with(&dormer());
    refused(Some(&p), &moved(&p, 0.0, 6.0, 0, true), "dormer_direction");
    let three = moved(&p, 0.0, 1.6, 3, true);
    assert_eq!(three.dormers.len(), 4);
    refused(Some(&p), &three, "dormer_direction");
    // Turned where it stands, its front inside the slope.
    let half = PlanMap::Rotate {
        centre: Point2::new(5.0, 1.5),
        deg: 180.0,
    };
    let mut turned = p.clone();
    transform_items(&mut turned, &[DORMER], half, 0).unwrap();
    refused(Some(&p), &turned, "dormer_direction");
    // Along the slope it is a row of dormers.
    taken(Some(&p), &moved(&p, 3.0, 0.0, 1, true));
}

/// SEQ-06: eaves made gables leave the dormer looking along the ridge. The
/// roofer turns the roof first, then the dormers: taken, and told.
#[test]
fn a_wall_edit_that_turns_the_slope_from_under_a_dormer_is_told() {
    let mut d = dormer();
    d.start = Point2::new(0.5, 2.0);
    d.eave_height = roof_at(2.0) + 1.0;
    let before = with(&d);
    let mut after = before.clone();
    for (i, e) in after.parts[0].edges.iter_mut().enumerate() {
        e.pitch_deg = if i % 2 == 0 { 90.0 } else { 40.0 };
    }
    assert!(notice(&before, "dormer_direction").is_none());
    taken(Some(&before), &after);
    let n = notice(&after, "dormer_direction").expect("told");
    assert_eq!(n.object, Some(DORMER));
    assert!((n.value - 90.0).abs() < 1e-6, "{}", n.value);
    // It stays editable as it stands, and may be put right.
    let mut painted = after.clone();
    painted.dormers[0].edges[0].material = 2;
    taken(Some(&after), &painted);
    commands::check_dormer_edit(Some(&after), &painted, 0).unwrap();
}

// -------------------------------------------------------- a buried dormer

/// OBJ-04: the state `add_dormer` refuses is refused for a move and for
/// copies too.
#[test]
fn a_move_or_a_copy_does_not_bury_a_dormer() {
    let p = with(&dormer());
    refused(
        Some(&p),
        &moved(&p, 0.0, 2.0, 0, false),
        "dormer_below_roof",
    );
    refused(
        Some(&p),
        &moved(&p, 0.0, 1.5, 3, false),
        "dormer_below_roof",
    );
    // One that comes with a job written whole is taken, and told.
    let low = with(&DormerParams {
        eave_height: roof_at(1.0) - 0.2,
        ..dormer()
    });
    taken(None, &low);
    taken(Some(&house()), &low);
    assert!(notice(&low, "dormer_below_roof").is_some());
    // 0.5 m further its wall is still 0.58 m high.
    taken(Some(&p), &moved(&p, 0.0, 0.5, 0, false));
}

/// OBJ-04, OBJ-05: a wall edit that buries it is taken and told, and the
/// buried dormer stays editable as long as it does not go deeper.
#[test]
fn a_dormer_a_wall_edit_buried_is_told_and_stays_editable() {
    let before = with(&dormer());
    let mut after = before.clone();
    for i in [0, 2] {
        after.parts[0].edges[i].eave_height = 5.0;
    }
    taken(Some(&before), &after);
    let n = notice(&after, "dormer_below_roof").expect("told");
    // The roof rose by 2 m, the front wall was 1 m.
    assert!((n.value - 1.0).abs() < 2e-3, "{}", n.value);
    let edit = |f: fn(&mut DormerParams)| {
        let mut q = after.clone();
        let mut d = parse_dormer(&q.dormers[0]);
        f(&mut d);
        q.dormers[0] = build_dormer(&d);
        q
    };
    for f in [
        (|d| d.width = 2.4) as fn(&mut DormerParams),
        |d| d.eave_height += 0.3,
        |d| d.eave_height += 1.0,
    ] {
        let q = edit(f);
        taken(Some(&after), &q);
        commands::check_dormer_edit(Some(&after), &q, 0).unwrap();
    }
    let deeper = edit(|d| d.eave_height -= 0.3);
    refused(Some(&after), &deeper, "dormer_below_roof");
    let e = commands::check_dormer_edit(Some(&after), &deeper, 0).unwrap_err();
    assert_eq!(e.code, "dormer_below_roof");
    // The building with its dormer is copied as it is.
    let map = PlanMap::Move { dx: 30.0, dy: 0.0 };
    let mut two = after.clone();
    transform_part(&mut two, 0, map, 1);
    assert_eq!(two.dormers.len(), 2);
    taken(Some(&after), &two);
}

// ------------------------------------------------- a dormer above the roof

/// OBJ-03: the top up to 2 m above the ridge at 6.776 m; the dormer's own
/// ridge is 1 m above its eave (2 m wide, 45 degrees).
#[test]
fn a_dormer_stands_at_most_two_metres_above_its_building() {
    let ridge = roof_at(4.0);
    let high = |by: f64| {
        with(&DormerParams {
            eave_height: ridge + by - 1.0,
            ..dormer()
        })
    };
    let low = with(&dormer());
    for before in [None, Some(&house()), Some(&low)] {
        taken(before, &high(1.99));
        refused(before, &high(2.01), "dormer_too_high");
    }
    let e = commands::check_dormer_edit(Some(&low), &high(2.01), 0).unwrap_err();
    assert_eq!(e.code, "dormer_too_high");
    // A shed roof of 15 degrees from a front wall 4 m high meets the roof
    // plane, produced over the ridge, 4 / (tan 40 - tan 15) behind the front.
    let (host, tan) = (roof_at(1.0), |d: f64| d.to_radians().tan());
    let shed = |wall: f64| {
        let mut d = dormer();
        d.kind = DormerKind::Shed;
        d.front_pitch_deg = 15.0;
        d.eave_height = host + wall;
        with(&d)
    };
    let wall = (ridge + 2.0 - host) / tan(40.0) * (tan(40.0) - tan(15.0));
    taken(Some(&low), &shed(wall - 0.01));
    refused(Some(&low), &shed(wall + 0.01), "dormer_too_high");
    // One that is too high already comes down and moves along, not up.
    let stored = high(5.0);
    taken(Some(&stored), &high(4.0));
    taken(Some(&stored), &moved(&stored, 2.0, 0.0, 0, false));
    refused(Some(&stored), &high(5.1), "dormer_too_high");
}

/// OBJ-03: judged on the building the dormer comes to stand on, here one with
/// its ridge at 3 + 2.5 tan 40 = 5.098 m.
#[test]
fn a_dormer_moved_or_copied_to_a_lower_building_is_too_high() {
    let mut p = with(&DormerParams {
        eave_height: 7.5,
        ..dormer()
    });
    p.parts.push(building(30.0, 0.0, 12.0, 4.0, 40.0, 3.0));
    taken(None, &p);
    for copies in [0, 1] {
        refused(
            Some(&p),
            &moved(&p, 30.0, 0.0, copies, false),
            "dormer_too_high",
        );
    }
    taken(Some(&p), &moved(&p, 4.0, 0.0, 1, false));
    // A lower roof under a dormer that stays is a wall edit: taken.
    let mut lowered = p.clone();
    for i in [0, 2] {
        lowered.parts[0].edges[i].pitch_deg = 20.0;
    }
    taken(Some(&p), &lowered);
}

/// The two known dormers above the roof stay within the bound and are warned
/// about.
#[test]
fn the_known_dormers_above_the_roof_are_taken_and_warned() {
    let jobs = (fixture_jobs::known_jobs().into_iter())
        .chain(own_jobs::jobs().into_iter().map(|(n, _, p)| (n, p)));
    let (mut harness, mut captured) = (0, 0);
    for (name, p) in jobs {
        match name.as_str() {
            "dormer above the roof" => harness += 1,
            n if n.ends_with("C42_dormer_over_ridge") => captured += 1,
            _ => continue,
        }
        assert_eq!(values::check_values_from(&[], &p), Ok(()), "{name}");
        let warned = (generate_project(&p).iter().flat_map(|g| &g.warnings))
            .any(|w| w.kind == tectora_core::check::WarningKind::DormerAboveRoof);
        assert!(warned, "{name}");
    }
    assert!(harness > 0 && captured > 0, "{harness} {captured}");
}

// ------------------------------------------------------ chimneys, openings

/// OBJ-07: a top not under the ground and up to 20 m over the roof under it;
/// other edits of a stored one pass.
#[test]
fn a_chimney_top_has_a_highest_place() {
    let none = house();
    let put = |h: f64| {
        let mut p = house();
        p.chimneys.push(chimney(3.0, 1.0, 0.6, 0.6, h));
        p
    };
    // The roof is highest at the upper side of the plan, y = 1.6.
    let top = roof_at(1.6);
    taken(Some(&none), &put(top + 19.99));
    refused(Some(&none), &put(top + 20.01), "chimney_height");
    taken(Some(&none), &put(top + 0.01));
    // Under the roof it is stored and told (`a_chimney_under_the_roof_is_told`).
    for h in [3.0, 0.0] {
        taken(Some(&none), &put(h));
    }
    for h in [-0.01, -50.0] {
        refused(Some(&none), &put(h), "chimney_height");
    }
    // One in the ground already may be moved along and raised, not lowered,
    // and is no reason for one too high.
    let buried = put(-1.0);
    let mut along = buried.clone();
    along.chimneys[0] = chimney(5.0, 1.0, 0.6, 0.6, -1.0);
    taken(Some(&buried), &along);
    taken(Some(&buried), &put(-0.5));
    refused(Some(&buried), &put(-1.5), "chimney_height");
    refused(Some(&buried), &put(top + 20.5), "chimney_height");
    let stored = put(1000.0);
    let mut moved = stored.clone();
    moved.chimneys[0] = chimney(5.0, 1.0, 0.6, 0.6, 1000.0);
    taken(Some(&stored), &moved);
    let mut lower = stored.clone();
    lower.chimneys[0].height = 900.0;
    taken(Some(&stored), &lower);
    let mut higher = stored.clone();
    higher.chimneys[0].height = 1001.0;
    refused(Some(&stored), &higher, "chimney_height");
}

/// OBJ-07: raising the roof buries a chimney: taken, and told with how far.
#[test]
fn a_chimney_under_the_roof_is_told() {
    let mut p = house();
    p.chimneys.push(chimney(3.0, 1.0, 0.6, 0.6, 5.0));
    assert!(notice(&p, "chimney_below_roof").is_none());
    let mut raised = p.clone();
    for i in [0, 2] {
        raised.parts[0].edges[i].eave_height = 4.0;
    }
    taken(Some(&p), &raised);
    let n = notice(&raised, "chimney_below_roof").expect("told");
    assert!((n.value - (roof_at(1.6) + 1.0 - 5.0)).abs() < 1e-3);
    // Across the ridge the ridge counts, not the lower corners.
    let mut ridge = house();
    ridge
        .chimneys
        .push(chimney(3.0, 3.7, 0.6, 0.6, roof_at(4.0) - 0.1));
    let n = notice(&ridge, "chimney_below_roof").expect("told");
    assert!((n.value - 0.1).abs() < 1e-3, "{}", n.value);
}

/// OBJ-09: a side under 5 cm is no chimney and no opening; a stored one may
/// be moved.
#[test]
fn an_object_has_a_least_side() {
    let none = house();
    for (side, ok) in [(0.05, true), (0.04, false), (0.001, false)] {
        for kind in 0..2 {
            let mut p = house();
            let c = chimney(3.0, 1.0, side, 1.0, 6.0);
            if kind == 0 {
                p.chimneys.push(c);
            } else {
                p.roof_openings.push(c);
            }
            if ok {
                taken(Some(&none), &p);
            } else {
                refused(Some(&none), &p, "object_too_small");
                let mut moved = p.clone();
                let c = chimney(5.0, 1.0, side, 1.0, 6.0);
                if kind == 0 {
                    moved.chimneys[0] = c;
                } else {
                    moved.roof_openings[0] = c;
                }
                taken(Some(&p), &moved);
            }
        }
    }
}

/// OBJ-08: an object with a side over 3 m, or over half its face, is told
/// and never refused.
#[test]
fn an_unusually_large_object_is_told() {
    let size = |p: &Project| notice(p, "unusual_object_size").map(|n| n.value);
    let cos = 40f64.to_radians().cos();
    let mut p = house();
    p.chimneys.push(chimney(3.0, 1.0, 3.0, 0.3, 7.0));
    assert_eq!(size(&p), None, "3 m is the bound");
    p.chimneys[0] = chimney(3.0, 1.0, 6.0, 0.3, 7.0);
    let took = size(&p).expect("6 m typed for 0.6");
    assert!((took - 6.0 * 0.3 / cos).abs() < 1e-3, "{took}");
    let window = |w, h| {
        let mut p = house();
        p.windows.push(RoofWindow {
            x: 1.0,
            y: 0.5,
            width: w,
            height: h,
        });
        p
    };
    assert_eq!(size(&window(0.78, 1.18)), None);
    let large = window(6.0, 1.0);
    taken(Some(&house()), &large);
    assert!((size(&large).expect("told") - 6.0).abs() < 1e-6);
    // The south slope is 13 x 4.5 m in plan: half of it is 29.25 m2. A large
    // opening alone is an atrium.
    let opening = |w: f64| {
        let mut p = house();
        p.roof_openings.push(chimney(0.0, 0.0, w, 3.0, 0.0));
        p
    };
    assert_eq!(size(&opening(9.7)), None);
    assert!(size(&opening(9.8)).is_some());
}

// --------------------------------------------- another building's roof

/// SEQ-05: a taller building put over the house: its chimney is buried and
/// its window is cut out of the new roof. Both are named.
#[test]
fn a_taller_building_over_a_house_names_the_objects_under_it() {
    let mut p = house();
    p.windows.push(RoofWindow {
        x: 3.0,
        y: 1.0,
        width: 0.78,
        height: 1.18,
    });
    p.roof_openings.push(chimney(8.0, 1.0, 0.6, 0.6, 0.0));
    p.chimneys.push(chimney(6.0, 2.0, 0.6, 0.6, 6.35));
    assert_eq!(notices(&p), vec![]);
    let mut tall = p.clone();
    tall.parts.push(building(1.0, -1.0, 14.0, 10.0, 40.0, 9.0));
    taken(Some(&p), &tall);
    let all = notices(&tall);
    let of = |kind: &str| all.iter().filter(|n| n.kind == kind).collect::<Vec<_>>();
    assert_eq!(of("chimney_below_roof").len(), 1, "{all:?}");
    let on = of("object_on_taller_building");
    assert_eq!(on.len(), 2, "{all:?}");
    for n in on {
        assert_eq!(n.part, Some(0));
        assert!((n.value - (9.0 - roof_at(4.0))).abs() < 1e-3, "{n:?}");
    }
    // A wing whose ridge meets the house's roof says nothing.
    let mut wing = p.clone();
    wing.parts.push(building(2.0, -4.0, 5.0, 8.0, 40.0, 3.0));
    assert!(
        notices(&wing)
            .iter()
            .all(|n| n.kind != "object_on_taller_building")
    );
}

// ------------------------------------------------------------- the reverts

/// A revert that mixes two states is judged as an edit; one that brings a
/// stored state back is not, whatever it holds.
#[test]
fn a_revert_is_refused_only_for_what_neither_state_had() {
    // Before: half-hip 0.8 of 1 m of ridge. The AI lowered it, the user then
    // made the dormer 1 m wide, 0.5 m of ridge.
    let half = |width: f64, height: f64| {
        let mut p = dormer();
        p.kind = DormerKind::HalfHip;
        (p.width, p.half_hip_height) = (width, height);
        with(&p)
    };
    let (earlier, now, mixed) = (half(2.0, 0.8), half(1.0, 0.3), half(1.0, 0.8));
    let e = check_reverted_objects(&now, Some(&earlier), &mixed).unwrap_err();
    assert!(e.starts_with("dormer_half_hip: dormer 0"), "{e}");
    // A state with a fault comes back as it was, and with a later edit beside
    // it.
    assert_eq!(check_reverted_objects(&now, Some(&mixed), &mixed), Ok(()));
    let mut other = mixed.clone();
    other.chimneys.push(chimney(8.0, 1.0, 0.6, 0.6, 6.0));
    assert_eq!(check_reverted_objects(&now, Some(&mixed), &other), Ok(()));
}

/// Undo in the editor puts back a state the job had: the save takes it.
#[test]
fn undo_brings_back_a_dormer_that_breaks_a_rule() {
    let mut d = dormer();
    d.overhang = 10.0;
    let old = with(&d);
    let now = house();
    refused(Some(&now), &old, "dormer_overhang");
    let restored = RestoredObjects {
        dormers: old.dormers.clone(),
        parts: old.parts.clone(),
        ..Default::default()
    };
    commands::check_write_restoring(Some(&now), &old, &restored).unwrap();
}

/// Objects of a deleted building are not new on the one left.
#[test]
fn deleting_a_building_introduces_nothing() {
    let mut p = with(&dormer());
    p.parts.push(building(30.0, 0.0, 12.0, 8.0, 40.0, 3.0));
    p.chimneys.push(chimney(3.0, 5.0, 0.6, 0.6, 8.0));
    let mut after = p.clone();
    delete_part(&mut after, 1).unwrap();
    taken(Some(&p), &after);
}

/// The bounds refuse no dormer, chimney or opening of a job the repository
/// knows (the DACAD cases, the job files, the harness): each judged as new.
#[test]
fn no_known_job_breaks_a_bound() {
    let jobs = (fixture_jobs::known_jobs().into_iter())
        .chain(own_jobs::jobs().into_iter().map(|(n, _, p)| (n, p)));
    let (mut dormers, mut chimneys, mut left_out) = (0, 0, 0);
    for (name, p) in jobs {
        if p.dormers.is_empty() && p.chimneys.is_empty() && p.roof_openings.is_empty() {
            continue;
        }
        dormers += p.dormers.len();
        chimneys += p.chimneys.len();
        if let Err(e) = values::check_values_from(&[], &p) {
            // A shape the calculation leaves out, refused before this rule
            // too (MATH-003): a front of 100 degrees.
            assert_eq!(name, "dacad_cases/C71_dormer_front_100", "{e}");
            assert!(e.starts_with("dormer_pitch"), "{name}: {e}");
            left_out += 1;
        }
    }
    // At the time of writing 19 dormers, one of them left out, and 16 chimneys.
    assert!(dormers >= 19 && chimneys >= 16, "{dormers} {chimneys}");
    assert_eq!(left_out, 1);
}

// ------------------------------------------- an input the roof leaves out

/// No write brings a dormer or object the calculation leaves out as invalid
/// (`Project::problems`) into the job; one the job has stays editable.
#[test]
fn no_object_gets_a_new_input_problem() {
    let none = house();
    let low = with(&dormer());
    let mut sunk = low.clone();
    for e in &mut sunk.dormers[0].edges[1..] {
        e.eave_height = -1.0;
    }
    assert!(sunk.problems().iter().any(|p| p.code == "eave_negative"));
    refused(Some(&low), &sunk, "eave_negative");
    refused(None, &sunk, "eave_negative");
    // Undo back to it, and an edit beside it.
    let mut beside = sunk.clone();
    beside.chimneys.push(chimney(9.0, 1.0, 0.6, 0.6, 6.0));
    taken(Some(&sunk), &beside);

    let mut flat = house();
    flat.roof_openings.push(chimney(3.0, 1.0, 0.0, 1.0, 0.0));
    refused(Some(&none), &flat, "bad_size");
    taken(Some(&flat), &flat);
    let mut window = house();
    window.windows.push(RoofWindow {
        x: 3.0,
        y: 1.0,
        width: -1.0,
        height: 1.0,
    });
    // The save says it in the words of a window's size.
    assert!(check_written(Some(&none), &window).is_err());
    let asked = values::bad_value(&[&none], &window).unwrap();
    assert_eq!((asked.code, asked.item.index), ("bad_size", 0));
}

// ------------------------------------------- what the calculation builds

/// How far the calculation says dormer `i` of `p` stands above its building.
fn calculated_above(p: &Project, i: usize) -> f64 {
    let mut alone = p.clone();
    alone.dormers = vec![p.dormers[i].clone()];
    (generate_project(&alone).iter().flat_map(|g| &g.warnings))
        .filter(|w| w.kind == tectora_core::check::WarningKind::DormerAboveRoof)
        .map(|w| w.value)
        .fold(0.0, f64::max)
}

/// OBJ-03: a shed roof as steep as the roof or steeper never meets it and
/// runs to the back eave of the house: 89 degrees gave 992.63 m2.
#[test]
fn a_shed_dormer_as_steep_as_its_roof_is_too_high() {
    let low = with(&dormer());
    for front in [39.0, 40.0, 41.0, 45.0, 60.0, 80.0, 89.0] {
        let mut d = dormer();
        d.kind = DormerKind::Shed;
        d.front_pitch_deg = front;
        let p = with(&d);
        for before in [None, Some(&house()), Some(&low)] {
            refused(before, &p, "dormer_too_high");
        }
        let e = commands::check_dormer_edit(Some(&low), &p, 0).unwrap_err();
        assert_eq!(e.code, "dormer_too_high", "{front}");
        let e = check_reverted_objects(&low, Some(&house()), &p).unwrap_err();
        assert!(e.starts_with("dormer_too_high"), "{front}: {e}");
    }
}

/// Every kind at every pitch, on three roofs: refused exactly where the
/// calculated dormer stands more than 2 m over its building, and the height
/// told is the calculated one.
#[test]
fn the_height_of_a_dormer_is_the_calculated_one() {
    let hip = {
        let mut p = house();
        for e in &mut p.parts[0].edges {
            e.pitch_deg = 40.0;
        }
        p
    };
    let flatter = {
        let mut p = house();
        for i in [0, 2] {
            p.parts[0].edges[i].pitch_deg = 20.0;
        }
        p
    };
    let (mut over, mut under) = (0, 0);
    for roof in [house(), hip, flatter] {
        let bare = tectora_core::edit::position::bare_roof(&roof);
        let base = tectora_core::edit::probe::host_height_at(&bare, Point2::new(5.0, 1.0)).unwrap();
        for kind in tectora_core::edit::dormers::DORMER_KINDS {
            for pitch in [10f64, 39.0, 41.0, 60.0, 85.0] {
                for wall in [0.1, 1.0, 3.0] {
                    for overhang in [0.0, 0.5] {
                        let mut d = default_params(kind, Point2::new(4.0, 1.0), 0.0, base + wall);
                        (d.pitch_deg, d.front_pitch_deg) = (pitch.max(45.0), pitch);
                        if !matches!(kind, DormerKind::Shed | DormerKind::Trapezoid) {
                            d.pitch_deg = pitch;
                        }
                        (d.overhang, d.side_overhang) = (overhang, overhang);
                        fit_half_hip(&mut d);
                        let mut p = roof.clone();
                        p.dormers.push(build_dormer(&d));
                        let above = calculated_above(&p, 0);
                        let told = tectora_core::edit::dormers::above_building(&p)[0];
                        assert!((told.unwrap_or(0.0) - above).abs() < 1e-9);
                        let said = values::check_values_from(&[&roof], &p);
                        let high =
                            (said.as_ref().err()).is_some_and(|e| e.starts_with("dormer_too_high"));
                        if said.is_ok() || high {
                            assert_eq!(high, above > 2.001, "{kind:?} {pitch} {wall}: {above}");
                            over += usize::from(high);
                            under += usize::from(!high);
                        }
                    }
                }
            }
        }
    }
    assert!(over > 60 && under > 200, "{over} {under}");
}

// ----------------------------------- a stored fault moves with its building

/// The building turned or mirrored with all on it: 23 angles and lines.
fn poses() -> Vec<PlanMap> {
    let centre = Point2::new(6.0, 4.0);
    (0..23)
        .flat_map(|k| {
            let deg = 1.0 + 4.0 * f64::from(k);
            [
                PlanMap::Rotate { centre, deg },
                PlanMap::Mirror { centre, deg },
            ]
        })
        .collect()
}

#[track_caller]
fn moves_with_its_building(p: &Project, name: &str) {
    let maps = poses().into_iter().chain([
        PlanMap::Move { dx: 0.0, dy: 25.0 },
        PlanMap::Move { dx: 31.3, dy: 0.7 },
    ]);
    for m in maps {
        for copies in [0, 1] {
            let mut q = p.clone();
            transform_part(&mut q, 0, m, copies);
            // A copy laid on its building claims its place (`INP-005`).
            let laid = copies == 1 && !matches!(m, PlanMap::Move { .. });
            let said = if laid {
                values::check_values_from(&[p], &q)
            } else {
                check_written(Some(p), &q).map_err(|e| e.detail)
            };
            assert_eq!(said, Ok(()), "{name} {m:?} {copies}");
            if !laid {
                taken(Some(p), &q);
                assert_eq!(check_reverted_objects(p, None, &q), Ok(()), "{name} {m:?}");
            }
        }
    }
}

/// SEQ-06, NEW-OBJ-03 and every other rule: what a job holds goes along
/// when its building is moved, turned, mirrored or copied.
#[test]
fn a_stored_fault_moves_turns_and_mirrors_with_its_building() {
    let mut sideways = with(&{
        let mut d = dormer();
        d.start = Point2::new(0.5, 2.0);
        d.eave_height = roof_at(2.0) + 1.0;
        d
    });
    for (i, e) in sideways.parts[0].edges.iter_mut().enumerate() {
        e.pitch_deg = if i % 2 == 0 { 90.0 } else { 40.0 };
    }
    moves_with_its_building(&sideways, "sideways");
    type Set = fn(&mut DormerParams);
    let cases: [(&str, Set); 7] = [
        ("buried", |d| d.eave_height = roof_at(1.0) - 0.6),
        ("too high", |d| d.eave_height = 12.0),
        ("too high shed", |d| {
            d.kind = DormerKind::Shed;
            d.front_pitch_deg = 60.0;
        }),
        ("overhang", |d| d.overhang = 10.0),
        ("narrow", |d| d.width = 0.05),
        ("half-hip", |d| {
            d.kind = DormerKind::HalfHip;
            d.half_hip_height = 1.2;
        }),
        ("uphill", |d| {
            d.angle = std::f64::consts::PI;
            d.start = Point2::new(6.0, 3.0);
        }),
    ];
    for (name, set) in cases {
        let mut d = dormer();
        set(&mut d);
        moves_with_its_building(&with(&d), name);
    }
    for (name, c) in [
        ("low chimney", chimney(3.0, 1.0, 0.6, 0.6, 0.0)),
        ("sunk chimney", chimney(3.0, 1.0, 0.6, 0.6, -1.0)),
        ("high chimney", chimney(3.0, 1.0, 0.6, 0.6, 900.0)),
        ("thin chimney", chimney(3.0, 1.0, 0.02, 0.6, 7.0)),
    ] {
        let mut p = house();
        p.chimneys.push(c);
        moves_with_its_building(&p, name);
    }
}

/// NEW-OBJ-03: a pointed dormer's eave lies on the roof; on one of 80 or 85
/// degrees the millimetre its corners are rounded to is a centimetre of
/// height.
#[test]
fn a_pointed_dormer_on_a_very_steep_roof_takes_every_pose() {
    for pitch in [40.0, 70.0, 80.0, 85.0] {
        let mut p = house();
        for i in [0, 2] {
            p.parts[0].edges[i].pitch_deg = pitch;
        }
        let bare = tectora_core::edit::position::bare_roof(&p);
        let mut d = default_params(DormerKind::Pointed, Point2::new(4.0, 0.2), 0.0, 0.0);
        d.width = 1.0;
        let host = tectora_core::edit::dormers::host_slope_in(&bare, &d).unwrap();
        d.eave_height = (host.height * 1000.0).round() / 1000.0;
        let empty = p.clone();
        p.dormers.push(build_dormer(&d));
        taken(Some(&empty), &p);
        for k in 0..60 {
            let deg = 1.37 + 3.0 * f64::from(k);
            let centre = Point2::new(6.0, 4.0);
            for m in [
                PlanMap::Rotate { centre, deg },
                PlanMap::Mirror { centre, deg },
            ] {
                let mut q = p.clone();
                transform_part(&mut q, 0, m, 0);
                taken(Some(&p), &q);
                assert_eq!(notice(&q, "dormer_below_roof"), None, "{pitch} {deg}");
            }
            // The dormer alone along the slope, at its height above the roof.
            let (dx, dy) = (0.0123 * f64::from(k), 0.00137 * f64::from(k));
            taken(Some(&p), &moved(&p, dx, dy, 0, true));
        }
    }
}

/// A motion of the dormer alone is no motion of its building, and one with
/// it does not excuse what the edit changed besides.
#[test]
fn only_a_dormer_that_goes_with_its_building_is_taken_as_it_is() {
    let p = with(&dormer());
    // Mirrored across the house by itself it looks up the other slope no
    // more than before: it looks down it. Turned by itself it looks up.
    let centre = Point2::new(6.0, 4.0);
    let mut q = with(&DormerParams {
        eave_height: 7.0,
        ..dormer()
    });
    let half = PlanMap::Rotate {
        centre: Point2::new(5.0, 1.8),
        deg: 180.0,
    };
    transform_items(&mut q, &[DORMER], half, 0).unwrap();
    refused(Some(&p), &q, "dormer_direction");
    // The building turned by 30 degrees and the dormer left behind by 90.
    let mut q = p.clone();
    transform_part(&mut q, 0, PlanMap::Rotate { centre, deg: 30.0 }, 0);
    let c = item_centre(&q, DORMER).unwrap();
    transform_items(
        &mut q,
        &[DORMER],
        PlanMap::Rotate {
            centre: c,
            deg: 90.0,
        },
        0,
    )
    .unwrap();
    refused(Some(&p), &q, "dormer_direction");
    // Moved with it, but lifted 5 m.
    let mut q = p.clone();
    transform_part(&mut q, 0, PlanMap::Move { dx: 3.0, dy: 0.0 }, 0);
    for e in &mut q.dormers[0].edges {
        e.eave_height += 5.0;
    }
    refused(Some(&p), &q, "dormer_too_high");
}

/// NEW-OBJ-01: a building moved or copied under, or into, a higher roof is
/// told of the dormer it covers, as when the tall one is moved over it.
#[test]
fn a_building_goes_under_a_higher_roof_with_its_dormer() {
    let mut p = with(&{
        let mut d = dormer();
        d.start = Point2::new(8.0, 1.0);
        d
    });
    p.parts.push(building(30.0, -1.0, 14.0, 10.0, 40.0, 9.0));
    for (part, dx, copies) in [(0, 31.0, 0), (0, 31.0, 1), (1, -29.0, 0)] {
        let mut q = p.clone();
        transform_part(&mut q, part, PlanMap::Move { dx, dy: 0.0 }, copies);
        taken(Some(&p), &q);
        assert!(notice(&q, "dormer_below_roof").is_some(), "{part} {copies}");
    }
    // The dormer itself is still not moved under a roof.
    refused(
        Some(&p),
        &moved(&p, 26.0, 0.0, 0, false),
        "dormer_below_roof",
    );
    // A wing with a dormer pushed to its main house.
    let mut wing = Project::new("Wing");
    wing.parts.push(building(0.0, 0.0, 8.0, 6.0, 40.0, 3.0));
    wing.parts.push(building(20.0, -3.0, 12.0, 9.0, 40.0, 3.0));
    let mut d = dormer();
    d.start = Point2::new(5.5, 1.0);
    wing.dormers.push(build_dormer(&d));
    for dx in [13.0, 14.0, 15.0, 16.0, 17.0] {
        let mut q = wing.clone();
        transform_part(&mut q, 0, PlanMap::Move { dx, dy: 0.0 }, 0);
        taken(Some(&wing), &q);
    }
}

// --------------------------------------------- a chimney without its height

/// OBJ-07: a chimney stored low goes down and up the slope, is copied and
/// comes over the ridge with the roof; only one put deeper is refused.
#[test]
fn a_chimney_without_a_height_follows_its_roof_down() {
    const CHIMNEY: ItemRef = ItemRef {
        kind: ItemKind::Chimney,
        index: 0,
    };
    for height in [0.0, 1.0, -1.0, 900.0] {
        let mut p = house();
        p.chimneys.push(chimney(3.0, 2.0, 0.6, 0.6, height));
        let bare = tectora_core::edit::position::bare_roof(&p);
        for (dy, copies) in [
            (-0.5, 0),
            (-1.9, 0),
            (-1.0, 1),
            (1.7, 0),
            (5.0, 0),
            (2.3, 1),
        ] {
            let mut q = p.clone();
            let from = item_centre(&p, CHIMNEY).unwrap();
            let m = PlanMap::Move { dx: 0.0, dy };
            let new = transform_items(&mut q, &[CHIMNEY], m, copies).unwrap();
            let it = new.first().copied().unwrap_or(CHIMNEY);
            let to = item_centre(&q, it).unwrap();
            follow_roof(&mut q, &[(it, from, to)], |at| {
                tectora_core::edit::probe::host_height_at(&bare, at)
            });
            taken(Some(&p), &q);
            assert_eq!(check_reverted_objects(&p, None, &q), Ok(()));
            assert_eq!(values::bad_value(&[&p], &q), None);
            // Not a step deeper or higher than the one it was.
            let c = &mut q.chimneys[it.index];
            c.height += if height > 100.0 { 0.1 } else { -0.1 };
            if (c.height < 0.0 && c.height < height) || height > 100.0 {
                assert_eq!(
                    code(Some(&p), &q).as_deref(),
                    Some("chimney_height"),
                    "{height} {dy} {copies}"
                );
            }
        }
    }
}

/// NEW-OBJ-02: one far too high, saved while the roof was not calculated, is
/// told once it is; one at the bound is not.
#[test]
fn a_chimney_far_too_high_is_told() {
    let mut p = house();
    for e in &mut p.parts[0].edges {
        e.pitch_deg = 90.0;
    }
    let empty = p.clone();
    p.chimneys.push(chimney(3.0, 1.0, 0.6, 0.6, 99_999.0));
    taken(Some(&empty), &p);
    let mut roofed = p.clone();
    for i in [0, 2] {
        roofed.parts[0].edges[i].pitch_deg = 40.0;
    }
    taken(Some(&p), &roofed);
    let n = notice(&roofed, "chimney_too_high").expect("told");
    assert!((n.value - (99_999.0 - roof_at(1.6))).abs() < 1e-2, "{n:?}");
    roofed.chimneys[0].height = roof_at(1.6) + 19.99;
    assert_eq!(notice(&roofed, "chimney_too_high"), None);
    roofed.flat_roof = true;
    roofed.chimneys[0].height = 23.1;
    assert!(notice(&roofed, "chimney_too_high").is_some());
}

/// OBJ-08 on a flat roof of 13 x 9 = 117 m2.
#[test]
fn an_unusually_large_object_on_a_flat_roof_is_told() {
    let mut flat = house();
    flat.flat_roof = true;
    let size = |p: &Project| notice(p, "unusual_object_size").map(|n| n.value);
    let window = |x, y, width, height| RoofWindow {
        x,
        y,
        width,
        height,
    };
    let mut p = flat.clone();
    p.chimneys.push(chimney(-0.45, -0.45, 12.9, 8.9, 4.0));
    taken(Some(&flat), &p);
    assert!((size(&p).expect("told") - 12.9 * 8.9).abs() < 1e-3);
    for (w, d, told) in [(6.0, 0.6, true), (3.0, 0.6, false), (0.6, 0.6, false)] {
        let mut p = flat.clone();
        p.chimneys.push(chimney(1.0, 1.0, w, d, 4.0));
        assert_eq!(size(&p).is_some(), told, "{w}");
        let mut p = flat.clone();
        p.windows.push(window(1.0, 1.0, w, d));
        assert_eq!(size(&p).is_some(), told, "{w}");
    }
    for (w, told) in [(12.0, true), (7.4, true), (7.2, false)] {
        let mut p = flat.clone();
        p.roof_openings.push(chimney(0.0, 0.0, w, 8.0, 0.0));
        assert_eq!(size(&p).is_some(), told, "{w}");
    }
}

/// OBJ-09: a stored window of 2 cm is widened step by step, not narrowed,
/// and is no reason for another one.
#[test]
fn a_window_too_small_may_get_larger() {
    let put = |sides: &[(f64, f64)]| {
        let mut p = house();
        for (i, (width, height)) in sides.iter().enumerate() {
            p.windows.push(RoofWindow {
                x: 1.0 + 2.0 * i as f64,
                y: 1.0,
                width: *width,
                height: *height,
            });
        }
        p
    };
    let said = |before: &Project, after: &Project| code(Some(before), after);
    let old = put(&[(0.02, 1.0)]);
    for ok in [(0.03, 1.0), (0.02, 0.5), (0.8, 1.0)] {
        assert_eq!(said(&old, &put(&[ok])), None, "{ok:?}");
    }
    for bad in [(0.01, 1.0), (0.02, 0.01), (0.02, 101.0)] {
        assert!(said(&old, &put(&[bad])).is_some(), "{bad:?}");
    }
    assert!(said(&old, &put(&[(0.02, 1.0), (0.01, 1.0)])).is_some());
    assert!(said(&old, &put(&[(0.02, 1.0), (1.0, 0.03)])).is_some());
}

/// OBJ-02: a dormer's plane of 75 degrees is quiet, 75.1 is told, with the
/// steepest one.
#[test]
fn a_steep_dormer_is_told() {
    let pitch = |f: fn(&mut DormerParams)| {
        let mut d = dormer();
        d.width = 1.0;
        d.eave_height = roof_at(1.0) + 0.2;
        f(&mut d);
        let p = with(&d);
        taken(Some(&house()), &p);
        notice(&p, "unusual_pitch").map(|n| (n.object, (n.value * 10.0).round() / 10.0))
    };
    assert_eq!(pitch(|d| d.pitch_deg = 75.0), None);
    assert_eq!(pitch(|d| d.pitch_deg = 75.1), Some((Some(DORMER), 75.1)));
    let hip: fn(&mut DormerParams) = |d| {
        d.kind = DormerKind::Hip;
        d.pitch_deg = 80.0;
    };
    assert_eq!(pitch(hip), Some((Some(DORMER), 80.0)));
    let half: fn(&mut DormerParams) = |d| {
        d.kind = DormerKind::HalfHip;
        (d.half_hip_height, d.half_hip_pitch_deg) = (0.2, 89.0);
    };
    assert_eq!(pitch(half), Some((Some(DORMER), 89.0)));
}

/// OBJ-03: a front of several walls is of no standard kind; its height is
/// calculated like any other's.
#[test]
fn a_dormer_of_no_standard_kind_is_too_high_too() {
    let bent = |eave: f64| {
        let mut p = with(&DormerParams {
            eave_height: eave,
            ..dormer()
        });
        let d = &mut p.dormers[0];
        d.edges[1].start = Point2::new(4.0, 1.0);
        let mut second = d.edges[1].clone();
        second.start = Point2::new(5.0, 0.8);
        d.edges.insert(2, second);
        p
    };
    let kind = parse_dormer(&bent(6.0).dormers[0]).kind;
    assert_eq!(kind, DormerKind::General);
    taken(Some(&house()), &bent(6.0));
    let high = bent(12.0);
    let above = calculated_above(&high, 0);
    assert!(above > 5.0, "{above}");
    refused(Some(&house()), &high, "dormer_too_high");
    taken(Some(&high), &bent(11.0));
    moves_with_its_building(&high, "bent");
}

/// HUNTC-003: a stored window larger than its face (76.37 m2) stays, moves and
/// shrinks, and is no reason for another such window; one that fits beside it
/// is taken.
#[test]
fn a_window_larger_than_its_face_excuses_no_other() {
    let window = |x: f64, y: f64, width: f64, height: f64| RoofWindow {
        x,
        y,
        width,
        height,
    };
    let put = |all: &[RoofWindow]| {
        let mut p = house();
        p.windows = all.to_vec();
        p
    };
    let said = |before: &Project, after: &Project| {
        tectora_core::edit::check_windows_write(Some(before), after)
    };
    let big = window(0.0, 0.0, 40.0, 20.0);
    let good = window(8.0, 1.0, 0.78, 1.18);
    let old = put(std::slice::from_ref(&big));
    assert!(said(&house(), &old).is_err());
    let smaller = window(0.0, 0.0, 39.0, 20.0);
    let moved = window(1.0, 0.0, 40.0, 20.0);
    for ok in [
        vec![smaller.clone()],
        vec![moved],
        vec![big.clone(), good.clone()],
        vec![good.clone(), big.clone()],
    ] {
        assert_eq!(said(&old, &put(&ok)), Ok(()), "{ok:?}");
    }
    // On the other slope, on the same one, and one made larger.
    for bad in [
        vec![big.clone(), window(8.0, 6.0, 50.0, 30.0)],
        vec![big.clone(), window(2.0, 1.0, 30.0, 20.0)],
        vec![big.clone(), window(2.0, 1.0, 40.0, 20.0)],
        vec![window(0.0, 0.0, 41.0, 20.0)],
    ] {
        let e = said(&old, &put(&bad)).unwrap_err();
        let at = format!("roof window {} ", bad.len() - 1);
        assert!(e.starts_with(&at), "{e}");
    }
    // Its building is copied with it, and the window before it deleted.
    let mut two = old.clone();
    transform_part(&mut two, 0, PlanMap::Move { dx: 60.0, dy: 0.0 }, 1);
    assert_eq!(two.windows.len(), 2);
    assert_eq!(said(&old, &two), Ok(()));
    let second = put(&[good.clone(), big.clone()]);
    assert_eq!(said(&second, &old), Ok(()));
    // The one that lies on the full face too stays when the large one shrinks,
    // and a wall edit under them is no edit of theirs.
    let two = put(&[big.clone(), good.clone()]);
    let mut half = two.clone();
    half.windows[0] = window(0.0, 0.0, 10.0, 7.6);
    assert_eq!(said(&two, &half), Ok(()));
    let mut lower = two.clone();
    for e in &mut lower.parts[0].edges {
        e.overhang = 0.1;
    }
    assert_eq!(said(&two, &lower), Ok(()));
}

/// OBJ-07: a building goes down with a chimney that never got a height, also
/// where no roof is calculated; up again it is where it was.
#[test]
fn a_building_goes_down_with_a_chimney_without_a_height() {
    use tectora_core::edit::height::{set_part_eave_height, set_part_height};
    let mut gables = house();
    for e in &mut gables.parts[0].edges {
        e.pitch_deg = 90.0;
    }
    for roof in [house(), gables] {
        for height in [0.0, -1.0] {
            let mut p = roof.clone();
            p.chimneys.push(chimney(3.0, 1.0, 0.6, 0.6, height));
            for set in [set_part_height, set_part_eave_height] {
                let mut low = p.clone();
                assert!(set(&mut low, 0, 1.0).unwrap());
                assert_eq!(low.chimneys[0].height, height - 2.0);
                taken(Some(&p), &low);
                let mut back = low.clone();
                set(&mut back, 0, 3.0).unwrap();
                assert_eq!(back.chimneys, p.chimneys);
                taken(Some(&low), &back);
                // Put deeper by itself it is refused.
                let mut deeper = low.clone();
                deeper.chimneys[0].height -= 0.5;
                refused(Some(&low), &deeper, "chimney_height");
            }
        }
        // One with a height is not put under the ground.
        let mut p = roof.clone();
        p.chimneys.push(chimney(3.0, 1.0, 0.6, 0.6, 2.0));
        let e = set_part_height(&mut p, 0, 0.5).unwrap_err();
        assert!(e.starts_with("below_ground"), "{e}");
    }
}

fn narrow_eaves(p: &Project) -> Project {
    let mut q = p.clone();
    for e in &mut q.parts[0].edges {
        e.overhang = 0.1;
    }
    q
}

/// SEQ-06, NEW2-OBJ-03: an object a wall edit left partly off the roof goes
/// with its building; put further off by itself it is refused.
#[test]
fn an_object_partly_off_the_roof_goes_with_its_building() {
    let mut wide = house();
    wide.chimneys.push(chimney(3.0, -0.4, 0.6, 0.6, 6.0));
    wide.roof_openings.push(chimney(6.0, -0.4, 0.6, 0.6, 0.0));
    wide.windows.push(RoofWindow {
        x: 9.0,
        y: -0.4,
        width: 0.78,
        height: 1.18,
    });
    let p = narrow_eaves(&wide);
    taken(Some(&wide), &p);
    moves_with_its_building(&p, "partly off");
    // Each by itself further off, also while the building moves.
    let off = |q: &mut Project, k: usize, d: f64| match k {
        0 => q.chimneys[0].corners.iter_mut().for_each(|c| c.y -= d),
        1 => (q.roof_openings[0].corners.iter_mut()).for_each(|c| c.y -= d),
        _ => q.windows[0].y -= d,
    };
    for k in 0..3 {
        let mut alone = p.clone();
        off(&mut alone, k, 0.1);
        refused(Some(&p), &alone, "object_off_roof");
        let mut both = p.clone();
        transform_part(&mut both, 0, PlanMap::Move { dx: 30.0, dy: 0.0 }, 0);
        off(&mut both, k, 0.1);
        refused(Some(&p), &both, "object_off_roof");
    }
    // One that stood on the roof and one of another size are not excused.
    let mut good = house();
    good.chimneys.push(chimney(3.0, 1.0, 0.6, 0.6, 6.0));
    let mut q = good.clone();
    transform_part(&mut q, 0, PlanMap::Move { dx: 30.0, dy: 0.0 }, 0);
    q.chimneys[0] = chimney(33.0, -0.8, 0.6, 0.6, 6.0);
    refused(Some(&good), &q, "object_off_roof");
    let mut wider = p.clone();
    transform_part(&mut wider, 0, PlanMap::Move { dx: 30.0, dy: 0.0 }, 0);
    wider.windows[0].width = 1.2;
    refused(Some(&p), &wider, "object_off_roof");
}

/// A building that moves takes only what stands on it.
#[test]
fn an_object_of_another_building_does_not_go_with_the_one_moved() {
    let mut p = house();
    p.parts.push(building(20.0, 0.0, 12.0, 8.0, 40.0, 3.0));
    p.chimneys.push(chimney(3.0, 1.0, 0.6, 0.6, 6.0));
    let mut q = p.clone();
    transform_part(&mut q, 1, PlanMap::Move { dx: 0.0, dy: -2.0 }, 0);
    q.chimneys[0] = chimney(3.0, -1.0, 0.6, 0.6, 6.0);
    refused(Some(&p), &q, "object_off_roof");
}

/// NEW2-OBJ-03: a window at the edge of a flat roof, whose sides always run
/// along the axes there, does not keep its building from being turned.
#[test]
fn a_flat_roof_turns_with_a_window_at_its_edge() {
    for (x, y, width, height) in [
        (0.0, 0.0, 0.78, 1.18),
        (0.3, 0.3, 0.78, 1.18),
        (11.2, 6.8, 0.78, 1.18),
        (-0.48, -0.45, 0.785, 1.183),
    ] {
        let mut p = house();
        p.flat_roof = true;
        p.windows.push(RoofWindow {
            x,
            y,
            width,
            height,
        });
        taken(None, &p);
        for k in 0..36 {
            for mirrored in [false, true] {
                let (centre, deg) = (Point2::new(6.0, 4.0), f64::from(k) * 10.0 + 1.0);
                let m = if mirrored {
                    PlanMap::Mirror { centre, deg }
                } else {
                    PlanMap::Rotate { centre, deg }
                };
                let mut q = p.clone();
                transform_part(&mut q, 0, m, 0);
                assert_eq!(code(Some(&p), &q), None, "{x} {y} {m:?}");
            }
        }
        let mut alone = p.clone();
        alone.windows[0].x = -1.0;
        refused(Some(&p), &alone, "object_off_roof");
    }
}

/// A dormer a wall edit left partly beside the roof goes with its building,
/// and nothing new is told of it.
#[test]
fn a_dormer_partly_beside_the_roof_goes_with_its_building() {
    let mut d = dormer();
    d.start = Point2::new(-0.4, 1.0);
    let wide = with(&d);
    let p = narrow_eaves(&wide);
    taken(Some(&wide), &p);
    let told = |q: &Project| {
        let geos = generate_project(q);
        let mut k: Vec<String> = (geos.iter().flat_map(|g| &g.warnings))
            .map(|w| format!("{:?} {:.2}", w.kind, w.value))
            .chain(
                input_notices(q, &geos)
                    .into_iter()
                    .map(|n| n.kind.to_string()),
            )
            .collect();
        k.sort();
        k
    };
    let had = told(&p);
    assert!(!had.is_empty());
    moves_with_its_building(&p, "beside");
    for m in poses() {
        let mut q = p.clone();
        transform_part(&mut q, 0, m, 0);
        assert_eq!(told(&q), had, "{m:?}");
    }
}
