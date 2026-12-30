//! `INP-007`: a shape gets one answer however it is turned and wherever it
//! stands, a stored fault may be healed and excuses itself only, and a wall
//! is shifted parallel to itself in every pose.
//!
//! The house is 10 x 8 m, all walls eaves of 35 degrees at 3 m with 0.5 m of
//! overhang.

use tectora_core::calc::generate_project;
use tectora_core::commands;
use tectora_core::edit::arcs::{
    arc_run, bend_wall, change_corner_radius, round_corner, straighten,
};
use tectora_core::edit::buildable::first_unbuildable;
use tectora_core::edit::plain_edge;
use tectora_core::edit::transform::{PlanMap, transform_part};
use tectora_core::geom::Point2;
use tectora_core::model::{Project, RoofPart};

type Outline = Vec<(f64, f64)>;

const HOUSE: [(f64, f64); 4] = [(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0)];

fn part(points: &[(f64, f64)]) -> RoofPart {
    let wall = |&(x, y): &(f64, f64)| plain_edge(Point2::new(x, y), 35.0, 3.0, 0.5);
    RoofPart::new("House", points.iter().map(wall).collect())
}

fn job(outlines: &[&[(f64, f64)]]) -> Project {
    let mut p = Project::new("Job");
    p.parts = outlines.iter().map(|o| part(o)).collect();
    p
}

fn code(before: Option<&Project>, after: &Project) -> Option<&'static str> {
    let states: Vec<&Project> = before.into_iter().collect();
    first_unbuildable(&states, None, after).map(|r| r.code)
}

/// The outline turned by `deg` and moved, its corners as the arithmetic
/// leaves them.
fn posed(o: &[(f64, f64)], deg: f64, (dx, dy): (f64, f64)) -> Outline {
    let (s, c) = deg.to_radians().sin_cos();
    (o.iter())
        .map(|&(x, y)| (x * c - y * s + dx, x * s + y * c + dy))
        .collect()
}

/// The same, rounded to millimetres as a drawing is stored.
fn stored(o: &[(f64, f64)], deg: f64, at: (f64, f64)) -> Outline {
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    (posed(o, deg, at).into_iter())
        .map(|(x, y)| (mm(x), mm(y)))
        .collect()
}

fn area(p: &Project) -> f64 {
    (generate_project(p).iter().flat_map(|g| &g.faces))
        .map(|f| f.area)
        .sum()
}

fn corners(p: &Project) -> Vec<Point2> {
    p.parts[0].outline()
}

/// MATH-004: 4.9 cm is refused and 5.0 cm is not, for the building, a slit
/// and the depth of a slit, turned and far from the origin.
#[test]
fn five_centimetres_are_enough_in_every_pose() {
    let building = |w: f64| vec![(0.0, 0.0), (10.0, 0.0), (10.0, w), (0.0, w)];
    let slit = |w: f64, deep: f64| {
        let mut o = HOUSE.to_vec();
        o.splice(
            3..3,
            [
                (5.0 + w, 8.0),
                (5.0 + w, 8.0 - deep),
                (5.0, 8.0 - deep),
                (5.0, 8.0),
            ],
        );
        o
    };
    for deg in [0.0, 10.0, 33.0, 45.0, 77.7, 217.3] {
        for at in [(0.0, 0.0), (99_000.0, -99_000.0), (-999_000.0, 999_000.0)] {
            for (w, thin) in [(0.049, true), (0.05, false), (0.051, false)] {
                let want = thin.then_some("outline_too_thin");
                for o in [building(w), slit(w, 3.0)] {
                    let p = job(&[&posed(&o, deg, at)]);
                    assert_eq!(code(None, &p), want, "{w} m, {deg} deg, {at:?}");
                }
                // A slit of 3 cm counts from more than 5 cm of depth on.
                let p = job(&[&posed(&slit(0.03, w), deg, at)]);
                let want = (w > 0.0505).then_some("outline_too_thin");
                assert_eq!(code(None, &p), want, "{w} m deep, {deg} deg, {at:?}");
            }
        }
    }
}

/// MATH-004: turning a building rounds its corners to millimetres; one that
/// was let in is not refused for that, however often it is turned, nor is
/// its copy. A wall moved in by as much is no turn of it.
#[test]
fn a_building_that_was_taken_may_be_turned_and_copied() {
    let centre = Point2::new(5.0, 0.0);
    let slit = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 8.0),
        (5.03, 8.0),
        (5.03, 7.95),
        (5.0, 7.95),
        (5.0, 8.0),
        (0.0, 8.0),
    ];
    let thin = [(0.0, 0.0), (10.0, 0.0), (10.0, 0.05), (0.0, 0.05)];
    for o in [&thin[..], &slit[..]] {
        let was = job(&[o]);
        assert_eq!(code(None, &was), None);
        for deg in 1..90 {
            let turn = PlanMap::Rotate {
                centre,
                deg: f64::from(deg),
            };
            let mut p = was.clone();
            for _ in 0..4 {
                let before = p.clone();
                transform_part(&mut p, 0, turn, 0);
                assert_eq!(code(Some(&before), &p), None, "{deg}");
            }
            let mut p = was.clone();
            transform_part(&mut p, 0, turn, 2);
            assert_eq!(p.parts.len(), 3);
            assert_eq!(code(Some(&was), &p), None, "{deg}, copied");
        }
    }
    let was = job(&[&thin]);
    let e = commands::offset_wall(&was, 0, 0, -0.003).unwrap_err();
    assert!(e.detail.starts_with("outline_too_thin"), "{}", e.detail);
}

/// CODE-002: which way round an outline runs that crosses itself says
/// nothing, so a corner that uncrosses it is no wall pushed through.
#[test]
fn a_crossing_outline_may_be_uncrossed() {
    let was = job(&[&[(0.0, 0.0), (4.0, 0.0), (0.0, 3.5), (3.5, 4.0)]]);
    assert_eq!(code(None, &was), Some("walls_cross"));
    let mut p = was.clone();
    p.parts[0].edges[1].start = Point2::new(-2.0, 1.0);
    assert_eq!(code(Some(&was), &p), None);
    commands::check_write(Some(&was), &p).unwrap();
}

/// CODE-003: every building goes along with its own stored values when the
/// walls of several are split in one write.
#[test]
fn walls_split_in_several_buildings_keep_their_stored_values() {
    let ring = |cx: f64| -> Outline {
        (0..250)
            .map(|k| f64::from(k) * std::f64::consts::TAU / 250.0)
            .map(|a| (cx + 50.0 * a.cos(), 50.0 * a.sin()))
            .collect()
    };
    let rings: Vec<Outline> = (0..4).map(|k| ring(f64::from(k) * 200.0)).collect();
    let mut was = job(&rings.iter().map(Vec::as_slice).collect::<Vec<_>>());
    for e in was.parts.iter_mut().flat_map(|p| &mut p.edges) {
        e.material = 99;
    }
    let split = |p: &RoofPart| {
        let mut out = p.clone();
        let o = p.outline();
        out.edges = (p.edges.iter().enumerate())
            .flat_map(|(i, e)| {
                let (a, b) = (o[i], o[(i + 1) % o.len()]);
                let mut half = e.clone();
                half.start = Point2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
                [e.clone(), half]
            })
            .collect();
        out
    };
    let mut p = was.clone();
    p.parts = was.parts.iter().map(split).collect();
    assert_eq!(code(Some(&was), &p), None);
    // Also with the first building deleted in the same write.
    p.parts.remove(0);
    assert_eq!(code(Some(&was), &p), None);
    // A value on a wall of a building that had none has no excuse in it.
    was.parts[3].edges[7].material = 1;
    let mut p = was.clone();
    p.parts[3].edges[7].material = 99;
    p.parts[0].edges[0].overhang = 0.6;
    assert_eq!(code(Some(&was), &p), Some("material_unknown"));
}

/// CODE-005: a stored tower that reaches too far excuses itself only.
#[test]
fn a_stored_tower_too_wide_excuses_no_new_one() {
    let tower = |x: f64, top: f64| {
        serde_json::json!({
            "center": { "x": x, "y": 0.0 }, "width": 2.0, "base_height": 5.0,
            "tiers": [{ "rise": 1.0, "top_width": top }, { "rise": 5.0, "top_width": 0.0 }] })
    };
    let with = |towers: &[serde_json::Value]| {
        let mut p = job(&[&HOUSE]);
        p.towers = serde_json::from_value(towers.into()).unwrap();
        p
    };
    let write = |was: &Project, p: &Project| {
        commands::check_write(Some(was), p)
            .map_err(|e| e.detail.split(':').next().unwrap_or_default().to_string())
    };
    // 2 m wide, a tier 80 m wide: it reaches 39 m; one of 70 m: 34 m.
    let was = with(&[tower(300.0, 80.0)]);
    let too_wide = Err("tower_tier_size".to_string());
    let both = |second| with(&[tower(300.0, 80.0), second]);
    assert_eq!(write(&was, &both(tower(600.0, 70.0))), too_wide);
    assert_eq!(write(&was, &both(tower(600.0, 30.0))), Ok(()));
    // Itself moved, made smaller, and its copy; not larger.
    assert_eq!(write(&was, &with(&[tower(310.0, 80.0)])), Ok(()));
    assert_eq!(write(&was, &with(&[tower(300.0, 70.0)])), Ok(()));
    assert_eq!(write(&was, &with(&[tower(300.0, 81.0)])), too_wide);
    assert_eq!(write(&was, &both(tower(600.0, 80.0))), Ok(()));
    // Moved, it is its own excuse and no other's.
    let moved = with(&[tower(310.0, 80.0), tower(600.0, 70.0)]);
    assert_eq!(write(&was, &moved), too_wide);
    // Healed, it hands its excuse to no other in the same write but one.
    let swapped = with(&[tower(300.0, 30.0), tower(600.0, 70.0), tower(900.0, 70.0)]);
    assert_eq!(write(&was, &swapped), too_wide);
}

/// R2-WALL-02: half of a wall drawn in two pieces has no corner to its other
/// half to move with, whichever way the house is turned; the refusal says so.
#[test]
fn half_of_a_straight_wall_is_not_shifted_in_any_pose() {
    for tenth in (0..3600).step_by(7) {
        let deg = f64::from(tenth) / 10.0;
        for s in [0.3, 0.5, 0.62] {
            let mut o = HOUSE.to_vec();
            o.insert(1, (10.0 * s, 0.0));
            let was = job(&[&stored(&o, deg, (13.0, -4.0))]);
            for d in [0.05, 0.1, 2.0, -0.5, -2.0] {
                for (wall, beside) in [(0, 1), (1, 0)] {
                    let e = commands::offset_wall(&was, 0, wall, d).unwrap_err();
                    assert_eq!(e.code, "refused", "{deg} {s} {d}: {}", e.detail);
                    assert!(
                        e.detail.contains(&format!("wall {beside} ")),
                        "{}",
                        e.detail
                    );
                    assert!(e.detail.ends_with("(shift_in_line)"), "{}", e.detail);
                }
            }
            // The other walls move: 8 m of depth and 1 m more.
            let p = commands::offset_wall(&was, 0, 3, 1.0).unwrap();
            let plan = tectora_core::geom::signed_area(&corners(&p));
            assert!((plan - 90.0).abs() < 0.03, "{deg}: {plan}");
        }
    }
}

/// R2-WALL-05: a wall that ends in a rounded corner takes the arc along: the
/// house is the one made as much deeper and rounded then, by hand.
#[test]
fn a_shifted_wall_takes_its_rounded_corner_along() {
    for deg in [0.0, 30.0, 137.0] {
        for radius in [0.5, 1.0, 2.0] {
            let was = {
                let mut p = job(&[&stored(&HOUSE, deg, (3.0, 5.0))]);
                round_corner(&mut p.parts[0], 0, radius, None).unwrap();
                p
            };
            let arc = was.parts[0].edges.len() - 4;
            // The arc's walls first, then the wall from its end; the last
            // wall ends where the arc begins.
            for (wall, deeper) in [(arc, true), (arc + 3, false)] {
                for d in [0.5, 3.0, -0.05, -0.5, -2.0] {
                    let p = commands::offset_wall(&was, 0, wall, d).unwrap();
                    let mut want = HOUSE.to_vec();
                    for (x, y) in &mut want {
                        if deeper && *y == 0.0 {
                            *y = -d;
                        }
                        if !deeper && *x == 0.0 {
                            *x = -d;
                        }
                    }
                    let mut want = job(&[&posed(&want, deg, (3.0, 5.0))]);
                    round_corner(&mut want.parts[0], 0, radius, Some(arc)).unwrap();
                    for (a, b) in corners(&p).into_iter().zip(corners(&want)) {
                        assert!(a.distance(b) < 3e-3, "{deg} {radius} {d}: {a:?} {b:?}");
                    }
                    let (a, b) = (area(&p), area(&want));
                    assert!((a - b).abs() < 0.05, "{deg} {radius} {d}: {a} {b}");
                }
            }
        }
    }
    // By hand: 10 x 8.5 m, the corner's square of 1 m given for the fan of
    // `k` triangles of the arc; the eave line 0.5 m outside adds to it
    // 0.5 times the length of the walls and 0.5² tan(turn / 2) at each corner.
    let mut p = job(&[&HOUSE]);
    round_corner(&mut p.parts[0], 0, 1.0, None).unwrap();
    let arc = p.parts[0].edges.len() - 4;
    let p = commands::offset_wall(&p, 0, arc, 0.5).unwrap();
    let k = arc as f64;
    let step = std::f64::consts::FRAC_PI_2 / k;
    let walls = 85.0 - 1.0 + k * step.sin() / 2.0;
    let round = 37.0 - 2.0 + 2.0 * k * (step / 2.0).sin();
    let turns = 3.0 + (k - 1.0) * (step / 2.0).tan() + 2.0 * (step / 4.0).tan();
    let want = (walls + 0.5 * round + 0.25 * turns) / 35f64.to_radians().cos();
    assert!((want - 126.97).abs() < 0.01, "{want}");
    assert!((area(&p) - want).abs() < 2e-3, "{} {want}", area(&p));
}

/// So does one of a house that was turned after its corner was rounded, its
/// arc's corners now rounded to millimetres.
#[test]
fn a_turned_house_takes_its_rounded_corner_along_too() {
    let shifted = |deg: f64, radius: f64, d: f64| {
        let mut p = job(&[&HOUSE]);
        round_corner(&mut p.parts[0], 0, radius, None).unwrap();
        let wall = p.parts[0].edges.len() - 4;
        let centre = Point2::new(2.0, 3.0);
        transform_part(&mut p, 0, PlanMap::Rotate { centre, deg }, 0);
        area(&commands::offset_wall(&p, 0, wall, d).unwrap())
    };
    for radius in [0.5, 1.0, 2.0] {
        for d in [0.5, -0.5] {
            let want = shifted(0.0, radius, d);
            for deg in 1..360 {
                let got = shifted(f64::from(deg), radius, d);
                assert!(
                    (got - want).abs() < 0.05,
                    "{radius} {d} {deg}: {got} {want}"
                );
            }
        }
    }
}

/// A wall that runs on into any other arc has no corner that could move: it
/// is refused with the way out.
#[test]
fn a_wall_that_runs_into_a_bent_end_is_not_shifted() {
    let mut p = job(&[&HOUSE]);
    bend_wall(&mut p.parts[0], 1, 4.0, None).unwrap();
    for deg in 0..90 {
        let centre = Point2::new(2.0, 3.0);
        let turn = PlanMap::Rotate {
            centre,
            deg: f64::from(deg),
        };
        let mut p = p.clone();
        transform_part(&mut p, 0, turn, 0);
        for d in [0.5, -0.5] {
            let e = commands::offset_wall(&p, 0, 0, d).unwrap_err();
            assert!(e.detail.ends_with("(shift_arc)"), "{deg}: {}", e.detail);
        }
    }
}

/// GAP-MATH-001: a corner on another wall, a hair in front of it or behind,
/// as rounding to millimetres leaves it: what the write takes has a roof, and
/// what it refuses as touching has none (one over a millimetre behind the wall
/// as drawn crosses it). A job stored with it is edited and healed.
///
/// A corner on the wall or 0.4 mm off it is stored where that of the notch on
/// whole centimetres is, which is on the wall (MODEL-026): none of the 360
/// turns has a roof. One 1 cm off has its roof in all of them.
#[test]
fn a_corner_on_another_wall_is_saved_just_where_it_has_a_roof() {
    let notch = |y: f64| {
        [
            (0.0, 0.0),
            (12.0, 0.0),
            (12.0, 8.0),
            (8.0, 8.0),
            (6.0, y),
            (4.0, 8.0),
            (0.0, 8.0),
        ]
    };
    for y in [0.0, 0.0004, -0.0004, 0.01] {
        for deg in 0..360 {
            let p = job(&[&stored(&notch(y), f64::from(deg), (20.0, -7.0))]);
            let roofed = generate_project(&p)[0].error.is_none();
            let got = code(None, &p);
            if got != Some("walls_cross") {
                let want = (!roofed).then_some("walls_touch");
                assert_eq!(got, want, "{y} m, {deg} deg");
            }
            assert_eq!(roofed, y == 0.01, "{y} m off the wall, {deg} deg");
            assert_eq!(got.is_none(), y == 0.01, "{y} m, {deg} deg: {got:?}");
        }
    }
    let was = job(&[&notch(0.0)]);
    let edit = |f: &dyn Fn(&mut Project)| {
        let mut p = was.clone();
        f(&mut p);
        code(Some(&was), &p)
    };
    let corner = |p: &mut Project, y: f64| p.parts[0].edges[4].start.y = y;
    assert_eq!(edit(&|p| p.name = "New".into()), None);
    assert_eq!(edit(&|p| p.parts[0].edges[0].overhang = 0.7), None);
    assert_eq!(edit(&|p| corner(p, 1.0)), None, "healed");
    let touch = Some("walls_touch");
    // It excuses no second one, and a sound house does not become one.
    assert_eq!(edit(&|p| p.parts.push(part(&notch(0.0)))), touch);
    let mut sound = was.clone();
    corner(&mut sound, 1.0);
    assert_eq!(code(None, &sound), None);
    assert_eq!(code(Some(&sound), &was), touch);
    commands::check_write(Some(&sound), &was).unwrap_err();
    // One that crossed itself may come to touch on its way.
    let mut crossing = was.clone();
    corner(&mut crossing, -1.0);
    assert_eq!(code(None, &crossing), Some("walls_cross"));
    assert_eq!(code(Some(&crossing), &was), None);
}

/// `INP-007`, MODEL-026: a notch whose tip lies 0.6 to 1.5 mm before the wall
/// behind it, or beyond that wall, is on it in some turns and off it in others.
/// Whichever it is, the write says so: what it takes has a roof in every turn.
#[test]
fn a_notch_a_hair_off_the_wall_behind_it_is_not_saved_without_a_roof() {
    let mut silent = Vec::new();
    let mut taken = 0;
    for hair in [0.0006, 0.0008, 0.001, 0.0015] {
        for y in [hair, -hair] {
            let notch = [
                (0.0, 0.0),
                (12.0, 0.0),
                (12.0, 8.0),
                (8.0, 8.0),
                (6.0, y),
                (4.0, 8.0),
                (0.0, 8.0),
            ];
            for deg in 0..360 {
                let p = job(&[&stored(&notch, f64::from(deg), (20.0, -7.0))]);
                if code(None, &p).is_some() {
                    continue;
                }
                taken += 1;
                if let Some(e) = &generate_project(&p)[0].error {
                    silent.push(format!("{y} m, {deg} deg: {e:?}"));
                }
            }
        }
    }
    assert!(silent.is_empty(), "{} saved: {silent:#?}", silent.len());
    assert!(taken > 0, "every turn was refused");
}

/// Deleting the outer corner of an L with equal wings leaves a closing wall
/// through the corner of its notch. There is no roof for it, but it is a step
/// on the way and ordinary: it is taken, over any number of deletions, and
/// the calculation tells it. Nothing else gets in with it.
#[test]
fn a_deleted_corner_is_taken_though_the_closing_wall_touches_another() {
    let l = [
        (0.0, 0.0),
        (14.0, 0.0),
        (14.0, 7.0),
        (7.0, 7.0),
        (7.0, 14.0),
        (0.0, 14.0),
    ];
    let was = job(&[&l]);
    for i in 0..l.len() {
        let mut p = was.clone();
        p.parts[0].edges.remove(i);
        assert_eq!(code(Some(&was), &p), None, "corner {i}");
        assert!(commands::check_write(Some(&was), &p).is_ok(), "corner {i}");
    }
    let touch = Some("walls_touch");
    let mut cut = was.clone();
    cut.parts[0].edges.remove(0);
    assert!(generate_project(&cut)[0].error.is_some());
    assert_eq!(code(None, &cut), touch, "given as an outline");
    // The building with its corners on either side of an extra one.
    let mut more = l.to_vec();
    more.insert(1, (3.0, -2.0));
    more.insert(0, (-2.0, 3.0));
    assert_eq!(code(Some(&job(&[&more])), &cut), None, "three at once");
    // A copy beside the L, a second one, a wall moved in the same write.
    let mut copy = was.clone();
    copy.parts.push(cut.parts[0].clone());
    assert_eq!(code(Some(&was), &copy), touch, "beside it");
    let mut two = cut.clone();
    two.parts.push(cut.parts[0].clone());
    assert_eq!(code(Some(&was), &two), touch, "two of one");
    let mut moved = cut.clone();
    moved.parts[0].edges[4].start = Point2::new(0.0, 15.0);
    moved.parts[0].edges[0].start = Point2::new(13.125, 0.0);
    assert!(generate_project(&moved)[0].error.is_some());
    assert_eq!(code(Some(&was), &moved), touch, "moved as well");
    // The deletion is gone on from, and undone.
    let mut healed = cut.clone();
    healed.parts[0].edges[2].start = Point2::new(8.0, 8.0);
    assert_eq!(code(Some(&cut), &healed), None);
    assert_eq!(code(Some(&cut), &was), None);
}

/// R3-WALL-02: a corner so small that it is rounded into two walls goes along
/// with a shifted wall like any other: the house is the sharp one shifted and
/// rounded then, in every turn, and the corner is made sharp again. A pointed
/// end of two equal walls is still no arc.
#[test]
fn a_corner_rounded_into_two_walls_goes_along_with_a_shifted_wall() {
    let turned = |p: &Project, deg: f64| {
        let mut p = p.clone();
        let centre = Point2::new(2.0, 3.0);
        transform_part(&mut p, 0, PlanMap::Rotate { centre, deg }, 0);
        p
    };
    for r in [0.2, 0.25, 0.28] {
        for deg in 0..90 {
            let mut p = job(&[&HOUSE]);
            assert_eq!(round_corner(&mut p.parts[0], 1, r, None), Ok(2));
            let p = turned(&p, f64::from(deg));
            for d in [0.5, -0.3] {
                let got = commands::offset_wall(&p, 0, 0, d).unwrap();
                let mut want = job(&[&[(0.0, -d), (10.0, -d), (10.0, 8.0), (0.0, 8.0)]]);
                round_corner(&mut want.parts[0], 1, r, None).unwrap();
                let (got, want) = (area(&got), area(&want));
                assert!(
                    (got - want).abs() < 0.03,
                    "r {r}, {deg}: {d}: {got} for {want}"
                );
            }
            let part = &p.parts[0];
            assert_eq!(arc_run(part, 1), arc_run(part, 2), "r {r}, {deg}");
            assert_eq!(arc_run(part, 0), None);
            let mut sharp = part.clone();
            assert_eq!(straighten(&mut sharp, 2), Ok(1), "r {r}, {deg}");
            let house = turned(&job(&[&HOUSE]), f64::from(deg));
            for (a, b) in sharp.outline().iter().zip(house.parts[0].outline()) {
                assert!(a.distance(b) < 0.01, "r {r}, {deg}: {a:?} for {b:?}");
            }
            let mut larger = part.clone();
            change_corner_radius(&mut larger, 1, 1.0, None).unwrap();
        }
    }
    let pointed = part(&[
        (0.0, 0.0),
        (10.0, 0.0),
        (12.0, 4.0),
        (10.0, 8.0),
        (0.0, 8.0),
    ]);
    assert!((0..5).all(|k| arc_run(&pointed, k).is_none()));
    let octagon = |k: f64| {
        (
            4.0 * (k * 45f64).to_radians().cos(),
            4.0 * (k * 45f64).to_radians().sin(),
        )
    };
    let octagon = part(&[0., 1., 2., 3., 4., 5., 6., 7.].map(octagon));
    assert!((0..8).all(|k| arc_run(&octagon, k).is_none()));
}

/// R3-WALL-05: half the wall is the most it is bent by, also where rounding
/// the corners of a turned house left the wall a part of a millimetre short;
/// the refusal never names the bend it refuses.
#[test]
fn a_wall_is_bent_by_half_its_length_in_every_pose() {
    let w = 0.5f64.sqrt();
    let bay = [
        (0.0, 0.0),
        (4.0, 0.0),
        (4.0 + w, -w),
        (5.0 + w, -w),
        (5.0 + 2.0 * w, 0.0),
        (12.0, 0.0),
        (12.0, 8.0),
        (0.0, 8.0),
    ];
    for deg in 0..360 {
        for wall in [1, 2, 3] {
            let mut p = part(&stored(&bay, f64::from(deg), (3.0, -5.0)));
            let half = |b: f64| bend_wall(&mut p.clone(), wall, b, None);
            assert!(half(0.5).is_ok(), "{deg}, wall {wall}: {:?}", half(0.5));
            for b in [0.502, 0.6] {
                let e = half(b).unwrap_err();
                assert!(e.ends_with("(arc_bulge)"), "{e}");
                assert!(!e.contains(&format!("({b:.3} m)")), "{e}");
            }
            bend_wall(&mut p, wall, 0.5, None).unwrap();
        }
    }
}
