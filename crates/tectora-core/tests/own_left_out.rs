//! What Tectora's own core leaves out of a job instead of refusing all of
//! it (orchestrator decision 2026-12-22): a dormer beside its building
//! with no roof under it (`MODEL-020`), and a building it refuses alone
//! while the others get its roof (`DEP-006`). Each roof is checked by hand.

use tectora_core::calc::{Engine, generate_project, with_engine};
use tectora_core::check::WarningKind;
use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
use tectora_core::geom::Point2;
use tectora_core::result::{CalcErrorKind, LineKind, NotCoveredReason, RoofGeometry};
use tectora_core::{EdgeDef, Project, RoofPart};

/// A gable wall.
const G: f64 = 90.0;

fn edge(x: f64, y: f64, pitch: f64) -> EdgeDef {
    serde_json::from_value(serde_json::json!({
        "start": { "x": x, "y": y }, "pitch_deg": pitch,
        "eave_height": 3.0, "overhang": 0.5,
    }))
    .unwrap()
}

/// A gable house 12 m by 8 m at 40 degrees, its eaves along x: two planes
/// 13 m long (with the gables' overhangs) and 4.5 m deep in plan.
fn house() -> RoofPart {
    RoofPart::new(
        "A",
        vec![
            edge(0.0, 0.0, 40.0),
            edge(12.0, 0.0, G),
            edge(12.0, 8.0, 40.0),
            edge(0.0, 8.0, G),
        ],
    )
}

/// The house's roof area by hand, m².
fn house_area() -> f64 {
    2.0 * 13.0 * 4.5 / 40f64.to_radians().cos()
}

/// A box of four gables 30 m away: no core gives it a roof.
fn box_of_gables() -> RoofPart {
    RoofPart::new(
        "B",
        vec![
            edge(40.0, 0.0, G),
            edge(46.0, 0.0, G),
            edge(46.0, 6.0, G),
            edge(40.0, 6.0, G),
        ],
    )
}

fn area(g: &RoofGeometry) -> f64 {
    g.faces.iter().map(|f| f.area).sum()
}

fn dormer(x: f64, y: f64) -> tectora_core::Dormer {
    dormer_at(x, y, 3.5)
}

fn dormer_at(x: f64, y: f64, eave: f64) -> tectora_core::Dormer {
    build_dormer(&default_params(
        DormerKind::Gable,
        Point2::new(x, y),
        0.0,
        eave,
    ))
}

fn two_buildings() -> Project {
    let mut p = Project::new("two");
    p.parts = vec![house(), box_of_gables()];
    p
}

#[test]
fn a_box_of_four_gables_is_left_out_and_the_other_building_keeps_the_own_roof() {
    let p = two_buildings();
    let geos = with_engine(Engine::Own, || generate_project(&p));
    assert_eq!(geos.len(), 2);
    assert!(geos[0].error.is_none(), "{:?}", geos[0].error);
    assert_eq!(geos[0].calculated_by, Engine::Own);
    assert!(
        (area(&geos[0]) - house_area()).abs() < 1e-6,
        "{} vs {}",
        area(&geos[0]),
        house_area()
    );
    // The house's roof is the own core's roof of the house alone.
    let mut alone = Project::new("alone");
    alone.parts = vec![house()];
    let own_alone = with_engine(Engine::Own, || generate_project(&alone));
    assert_eq!(geos[0].faces, own_alone[0].faces);
    assert_eq!(geos[0].lines, own_alone[0].lines);
    // The box is left out with the own core's reason: no wall of it
    // carries a plane.
    let e = geos[1].error.as_ref().expect("the box is left out");
    assert_eq!(e.parts, [1], "{e:?}");
    assert_eq!(e.kind, CalcErrorKind::NotCovered);
    assert_eq!(e.reason, Some(NotCoveredReason::NoRoofPlane));
    assert!(geos[1].faces.is_empty());
}

#[test]
fn the_port_leaves_out_the_box_of_four_gables_as_before() {
    let p = two_buildings();
    let geos = with_engine(Engine::Port, || generate_project(&p));
    assert!(geos[0].error.is_none(), "{:?}", geos[0].error);
    assert_eq!(geos[0].calculated_by, Engine::Port);
    // The port reads its input in float32.
    assert!(
        (area(&geos[0]) - house_area()).abs() < 1e-3,
        "{} vs {}",
        area(&geos[0]),
        house_area()
    );
    let e = geos[1].error.as_ref().expect("the box fails");
    assert_eq!(e.parts, [1], "{e:?}");
    assert!(geos.iter().all(|g| g.calculated_by == Engine::Port));
}

#[test]
fn a_dormer_beside_its_house_is_left_out_and_the_house_is_the_own_cores() {
    let mut p = Project::new("dormer beside");
    p.parts = vec![house()];
    // Dormer 0 on the roof, dormer 1 beside the gable wall at x = 12
    // (its eave outline ends at 12.5): no face lies behind its front.
    p.dormers = vec![dormer(5.0, 1.0), dormer(14.0, 1.0)];
    let geos = with_engine(Engine::Own, || generate_project(&p));
    assert_eq!(geos[0].calculated_by, Engine::Own);
    assert!(geos[0].error.is_none(), "{:?}", geos[0].error);
    let off: Vec<_> = geos[0]
        .warnings
        .iter()
        .filter(|w| w.kind == WarningKind::DormerOffRoof)
        .map(|w| (w.dormer, w.value))
        .collect();
    assert_eq!(off, [(Some(1), 0.0)], "{:?}", geos[0].warnings);
    // The roof is the own core's roof with dormer 0 alone.
    let mut kept = p.clone();
    kept.dormers.truncate(1);
    let own_kept = with_engine(Engine::Own, || generate_project(&kept));
    assert_eq!(geos[0].faces, own_kept[0].faces);
    assert_eq!(geos[0].lines, own_kept[0].lines);
    assert_eq!(geos[0].openings, own_kept[0].openings);
}

#[test]
fn a_dormer_beside_its_house_alone_leaves_the_house_as_without_it() {
    let mut p = Project::new("dormer beside");
    p.parts = vec![house()];
    p.dormers = vec![dormer(14.0, 1.0)];
    let geos = with_engine(Engine::Own, || generate_project(&p));
    assert_eq!(geos[0].calculated_by, Engine::Own);
    assert!((area(&geos[0]) - house_area()).abs() < 1e-6);
    assert_eq!(
        geos[0]
            .warnings
            .iter()
            .map(|w| (w.kind, w.dormer))
            .collect::<Vec<_>>(),
        [(WarningKind::DormerOffRoof, Some(0))]
    );
    // The port leaves it out the same way.
    let port = with_engine(Engine::Port, || generate_project(&p));
    assert_eq!(port[0].calculated_by, Engine::Port);
    assert_eq!(
        port[0]
            .warnings
            .iter()
            .map(|w| (w.kind, w.dormer))
            .collect::<Vec<_>>(),
        [(WarningKind::DormerOffRoof, Some(0))]
    );
}

/// The roof by `engine` of the house with the dormer `d` placed on the wall
/// `host`.
fn with_dormer_on(
    host: Option<[(f64, f64); 2]>,
    d: tectora_core::Dormer,
    engine: Engine,
) -> RoofGeometry {
    let mut p = Project::new("dormer on a wall");
    p.parts = vec![house()];
    let mut d = d;
    d.host_wall = host.map(|w| w.map(|(x, y)| Point2::new(x, y)));
    p.dormers = vec![d];
    let mut geos = with_engine(engine, || generate_project(&p));
    assert!(geos[0].error.is_none(), "{host:?}: {:?}", geos[0].error);
    assert_eq!(geos[0].calculated_by, engine, "{host:?}");
    geos.swap_remove(0)
}

/// A dormer in the middle of the south plane whose named host wall is no
/// wall of the house (the south wall is `(0, 0)-(12, 0)`; the names end 1 m
/// short of its end and half a millimetre past it) is not left out: the
/// first stands on the face under its front, the second on the wall it
/// means (`MODEL-020`; Fable decision 2026-12-22, own-core-64 decision 5).
/// The roof is the one of the dormer placed on the south wall, and the
/// port's: with the front `[5, 7]` on `y = 1`, 45 degrees and no overhang.
///
/// By hand with the dormer's eave 4.5: its planes `z = 4.5 + u`, `u` 0 to 1
/// in from each side, come down to the south plane `3 + (y + 0.5)·tan 40`
/// at `y = (1.5 + u) / tan 40 - 0.5`, so each half has the plan
/// `2 / tan 40 - 1.5` and the area is the house's with twice that taken off
/// at 40 degrees and put on at 45. With the eave 3.5 (the decision's input)
/// the dormer stands above the south plane only from `u = 4.258649 - 3.5 =
/// 0.758649`, at most 0.24 m high: each half a triangle of the plan `(1 -
/// 0.758649)² / (2·tan 40)`; the port books no face for so small a dormer
/// and has the bare house's area there.
#[test]
fn a_dormer_whose_named_host_wall_is_no_wall_stands_on_the_face_under_its_front() {
    let (t, c) = (40f64.to_radians().tan(), 40f64.to_radians().cos());
    let above = 1.0 - (3.0 + 1.5 * t - 3.5);
    let with = |plan: f64| house_area() + 2.0 * plan * (2f64.sqrt() - 1.0 / c);
    for (eave, want, ports) in [
        (4.5, with(2.0 / t - 1.5), with(2.0 / t - 1.5)),
        (3.5, with(above * above / (2.0 * t)), house_area()),
    ] {
        let d = || dormer_at(5.0, 1.0, eave);
        let south = with_dormer_on(Some([(0.0, 0.0), (12.0, 0.0)]), d(), Engine::Own);
        assert_eq!(south.openings.len(), 1, "{:?}", south.openings);
        for host in [[(0.0, 0.0), (11.0, 0.0)], [(0.0, 0.0), (12.0005, 0.0)]] {
            let own = with_dormer_on(Some(host), d(), Engine::Own);
            assert!(
                own.warnings
                    .iter()
                    .all(|w| w.kind != WarningKind::DormerOffRoof),
                "{eave} {host:?}: {:?}",
                own.warnings
            );
            assert!(
                (area(&own) - want).abs() < 1e-6,
                "{eave} {host:?}: {}, by hand {want}",
                area(&own)
            );
            assert_eq!(own.faces, south.faces, "{eave} {host:?}");
            assert_eq!(own.lines, south.lines, "{eave} {host:?}");
            assert_eq!(own.openings, south.openings, "{eave} {host:?}");
            let port = with_dormer_on(Some(host), d(), Engine::Port);
            assert!(
                (area(&port) - ports).abs() < 1e-3,
                "{eave} {host:?}: port {}, by hand {ports}",
                area(&port)
            );
        }
    }
}

/// A wall is the one a dormer names where both its ends lie within
/// `DRAWN_EPS` (5 mm) of the name's (`MODEL-020`): 4.9 mm off it is still
/// the south wall, 5.1 mm off no wall is named and the face under the front
/// is taken. The dormer stands just behind the ridge (`y = 4`), so the
/// south wall's plane and the face there (the north one) are two hosts and
/// give two roofs.
#[test]
fn a_host_wall_is_the_named_one_within_five_millimetres_at_both_ends() {
    let roof = |host| {
        let r = with_dormer_on(host, dormer(5.0, 4.5), Engine::Own);
        (r.faces, r.lines)
    };
    let (named, unnamed) = (roof(Some([(0.0, 0.0), (12.0, 0.0)])), roof(None));
    assert_ne!(named, unnamed, "the two hosts give two roofs");
    for (host, want) in [
        ([(0.0, 0.0), (12.0049, 0.0)], &named),
        ([(12.0, 0.0), (0.0, 0.0049)], &named),
        ([(0.0, 0.0), (12.0051, 0.0)], &unnamed),
        ([(0.0, 0.0051), (12.0, 0.0)], &unnamed),
    ] {
        assert_eq!(&roof(Some(host)), want, "{host:?}");
    }
}

/// A host-wall record without length names no wall (`MODEL-020`, review
/// own-core-65 CODE-001): here both its ends lie on a point of the south wall
/// where an imported wall of 8 mm between two others in line is within `DRAWN_EPS` (5
/// mm) of it at both ends. The dormer stands just behind the ridge (`y = 4`),
/// so that wall's plane and the face there, the north one, give two roofs,
/// and it has the one of a dormer that names none.
#[test]
fn a_host_wall_record_without_length_names_no_wall() {
    let roof = |host: Option<[(f64, f64); 2]>| {
        let mut p = Project::new("a wall of 8 mm");
        p.parts = vec![house()];
        for x in [6.004, 5.996] {
            p.parts[0].edges.insert(1, edge(x, 0.0, 40.0));
        }
        // A wall shorter than 10 mm is one only as an imported record.
        let start = p.parts[0].edges[1].start;
        p.parts[0].edges[1].source = Some(tectora_core::model::WallSource {
            id: 2,
            roof: 1,
            start,
            length: 0.008,
            angle_deg: 0.0,
        });
        let mut d = dormer(5.0, 4.5);
        d.host_wall = host.map(|w| w.map(|(x, y)| Point2::new(x, y)));
        p.dormers = vec![d];
        let g = with_engine(Engine::Own, || generate_project(&p)).swap_remove(0);
        assert!(g.error.is_none(), "{host:?}: {:?}", g.error);
        assert_eq!(g.calculated_by, Engine::Own, "{host:?}");
        (g.faces, g.lines)
    };
    let (short, unnamed) = (roof(Some([(5.996, 0.0), (6.004, 0.0)])), roof(None));
    assert_ne!(short, unnamed, "the two hosts give two roofs");
    for host in [[(6.0, 0.0); 2], [(6.0, 0.0), (6.0 + 5e-8, 0.0)]] {
        assert_eq!(roof(Some(host)), unnamed, "{host:?}");
    }
}

/// A dormer whose named host wall is no wall and behind whose front no face
/// lies either is left out, as one that names none (`MODEL-020`).
#[test]
fn a_dormer_beside_its_house_whose_named_host_wall_is_no_wall_is_left_out() {
    let g = with_dormer_on(
        Some([(0.0, 0.0), (11.0, 0.0)]),
        dormer(14.0, 1.0),
        Engine::Own,
    );
    assert!((area(&g) - house_area()).abs() < 1e-6);
    assert_eq!(
        g.warnings
            .iter()
            .map(|w| (w.kind, w.dormer))
            .collect::<Vec<_>>(),
        [(WarningKind::DormerOffRoof, Some(0))]
    );
}

/// A box of four gables on the rectangle, 3 m high: no core gives it a roof.
fn box_at(x0: f64, y0: f64, x1: f64, y1: f64) -> RoofPart {
    let mut b = box_of_gables();
    for (e, (x, y)) in b
        .edges
        .iter_mut()
        .zip([(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
    {
        e.start = Point2::new(x, y);
    }
    b
}

/// The total length of the lines of `kind` over the buildings.
fn length(geos: &[&RoofGeometry], kind: LineKind) -> f64 {
    geos.iter()
        .flat_map(|g| &g.lines)
        .filter(|l| l.kind == kind)
        .map(|l| l.length())
        .sum()
}

/// A left-out building that touches a kept one, or stands in it, leaves
/// the kept one's roof as if it were not there (`DEP-006`). The house `[0,
/// 12] x [0, 8]` at 40 degrees, overhangs 0.5, with a box of four gables on
/// its gable wall (`[12, 18] x [1, 7]`, under the gable's overhang) and one
/// through it (`[10, 16] x [1, 7]`). By hand the house alone: eaves `2 x
/// 13`, ridge 13, four verges of `4.5 / cos 40`, area `2 x 13 x 4.5 / cos
/// 40`, no abutment where the box stands. The port path gives the house the
/// same area and lines.
#[test]
fn a_left_out_building_that_touches_or_overlaps_a_kept_one_leaves_it_as_if_absent() {
    for (name, b) in [
        ("touching", box_at(12.0, 1.0, 18.0, 7.0)),
        ("overlapping", box_at(10.0, 1.0, 16.0, 7.0)),
    ] {
        let mut p = Project::new(name);
        p.parts = vec![house(), b];
        let geos = with_engine(Engine::Own, || generate_project(&p));
        assert!(geos[0].error.is_none(), "{name}: {:?}", geos[0].error);
        assert_eq!(geos[0].calculated_by, Engine::Own, "{name}");
        assert_eq!(
            geos[1].error.as_ref().map(|e| e.parts.clone()),
            Some(vec![1]),
            "{name}"
        );
        assert!(geos[1].faces.is_empty(), "{name}");
        assert!(geos[0].joined_with.is_empty(), "{name}");
        let c = 40f64.to_radians().cos();
        assert!((area(&geos[0]) - house_area()).abs() < 1e-6, "{name}");
        for (kind, want) in [
            (LineKind::Eave, 26.0),
            (LineKind::Ridge, 13.0),
            (LineKind::Verge, 4.0 * 4.5 / c),
        ] {
            let got = length(&[&geos[0]], kind);
            assert!(
                (got - want).abs() < 1e-6,
                "{name}: {kind:?} {got}, by hand {want}"
            );
        }
        let all: f64 = geos[0].lines.iter().map(|l| l.length()).sum();
        assert!((all - 39.0 - 18.0 / c).abs() < 1e-6, "{name}: other lines");
        // The port path gives the house the same figures (it reads its
        // input in float32) and leaves the box out too.
        let port = with_engine(Engine::Port, || generate_project(&p));
        assert!(port[0].error.is_none(), "{name}: {:?}", port[0].error);
        assert!(port[1].error.is_some(), "{name}");
        assert!(port[0].joined_with.is_empty(), "{name}");
        assert!(
            (area(&port[0]) - area(&geos[0])).abs() < 1e-3,
            "{name}: port"
        );
        let codes = |g: &RoofGeometry| {
            let mut v: Vec<_> = (g.lines.iter())
                .map(|l| (l.dacad_code(), l.length()))
                .collect();
            v.sort_by_key(|l| l.0);
            v
        };
        let (own, by_port) = (codes(&geos[0]), codes(&port[0]));
        assert_eq!(own.len(), by_port.len(), "{name}: {own:?} {by_port:?}");
        for (o, p) in own.iter().zip(&by_port) {
            assert!(
                o.0 == p.0 && (o.1 - p.1).abs() < 1e-3,
                "{name}: {o:?}, port {p:?}"
            );
        }
    }
}

/// A dormer of a left-out building goes with it and is never built on a kept
/// one (`DEP-006`, math review own-core-65 GAP-2). The box `[10, 16] x [1,
/// 7]` stands in the house; the dormer's front `[10.5, 12.5]` on `y = 2` has
/// its middle at `x = 11.5`, in both outlines. It is the box's where it names
/// a wall of the box, and where it names none or one that is no wall: its
/// front starts 0.5 m from the box's outline and 1.5 m from the house's. The
/// house then has its bare roof by hand, `2 x 13 x 4.5 / cos 40`, and no
/// finding (the box's error stands for its dormer). Named on the house's
/// south wall it is the house's and is built on it as on the house alone,
/// under its number in the job, 1, after a dormer of the box, 0. The box's
/// dormer (eave 5.5) would stand above the house's plane, `3 + 2.5·tan 40 =
/// 5.098` at its front; the house's own (eave 3.5, top 4.5) lies under it, so
/// the house carries that finding (`MODEL-020`).
#[test]
fn a_dormer_of_a_left_out_building_is_left_out_with_it() {
    let on = |host: Option<[(f64, f64); 2]>| {
        let mut d = dormer_at(10.5, 2.0, 5.5);
        d.host_wall = host.map(|w| w.map(|(x, y)| Point2::new(x, y)));
        d
    };
    let boxed = Some([(10.0, 1.0), (16.0, 1.0)]);
    let mut p = Project::new("box in the house");
    p.parts = vec![house(), box_at(10.0, 1.0, 16.0, 7.0)];
    for host in [boxed, None, Some([(10.0, 1.0), (15.0, 1.0)])] {
        p.dormers = vec![on(host)];
        let geos = with_engine(Engine::Own, || generate_project(&p));
        assert!(geos[0].error.is_none(), "{host:?}: {:?}", geos[0].error);
        assert_eq!(geos[0].calculated_by, Engine::Own, "{host:?}");
        assert!(
            (area(&geos[0]) - house_area()).abs() < 1e-6,
            "{host:?}: {}, by hand {}",
            area(&geos[0]),
            house_area()
        );
        assert_eq!(geos[0].faces.len(), 2, "{host:?}");
        assert!(geos[0].openings.is_empty(), "{host:?}");
        assert!(geos[0].warnings.is_empty(), "{:?}", geos[0].warnings);
        assert!(geos[1].error.is_some() && geos[1].faces.is_empty());
    }
    let south = Some([(0.0, 0.0), (12.0, 0.0)]);
    let mut under = dormer(10.5, 2.0);
    under.host_wall = south.map(|w| w.map(|(x, y)| Point2::new(x, y)));
    p.dormers = vec![on(boxed), under];
    let geos = with_engine(Engine::Own, || generate_project(&p));
    let alone = with_dormer_on(south, dormer(10.5, 2.0), Engine::Own);
    assert_eq!(geos[0].calculated_by, Engine::Own);
    assert_eq!(geos[0].faces, alone.faces);
    assert_eq!(geos[0].lines, alone.lines);
    let of = |g: &RoofGeometry| -> Vec<_> {
        (g.warnings.iter())
            .map(|w| (w.kind, w.dormer, w.value))
            .collect()
    };
    let want: Vec<_> = (of(&alone).into_iter())
        .map(|(k, d, v)| (k, d.map(|_| 1), v))
        .collect();
    assert_eq!(want, [(WarningKind::DormerWithoutRoof, Some(1), 2.0)]);
    assert_eq!(of(&geos[0]), want);
}

/// The house, a box of four gables 30 m away and a second house `[12, 20] x
/// [0, 8]` that goes on in the first one's planes (`DEP-006`): the box is
/// left out and the two houses stay joined with each other under their own
/// numbers, 0 and 2. By hand the two are one gable house 20 m long: area `2
/// x 21 x 4.5 / cos 40`, eaves 42, ridge 21, four verges of `4.5 / cos 40`.
fn three_buildings() -> Project {
    let mut second = house();
    for e in &mut second.edges {
        e.start.x = if e.start.x > 6.0 { 20.0 } else { 12.0 };
    }
    let mut p = Project::new("three");
    p.parts = vec![house(), box_of_gables(), second];
    p
}

#[test]
fn of_three_buildings_with_one_left_out_the_other_two_stay_joined_with_each_other() {
    let geos = with_engine(Engine::Own, || generate_project(&three_buildings()));
    assert_eq!(geos.len(), 3);
    assert_eq!(geos[0].joined_with, [2]);
    assert_eq!(geos[2].joined_with, [0]);
    for k in [0, 2] {
        assert!(geos[k].error.is_none(), "{k}: {:?}", geos[k].error);
        assert_eq!(geos[k].calculated_by, Engine::Own, "{k}");
    }
    assert_eq!(
        geos[1].error.as_ref().map(|e| e.parts.clone()),
        Some(vec![1])
    );
    assert!(geos[1].faces.is_empty());
    let c = 40f64.to_radians().cos();
    let two = [&geos[0], &geos[2]];
    let total = area(two[0]) + area(two[1]);
    assert!((total - 2.0 * 21.0 * 4.5 / c).abs() < 1e-6, "{total}");
    for (kind, want) in [
        (LineKind::Eave, 42.0),
        (LineKind::Ridge, 21.0),
        (LineKind::Verge, 4.0 * 4.5 / c),
    ] {
        let got = length(&two, kind);
        assert!((got - want).abs() < 1e-6, "{kind:?} {got}, by hand {want}");
    }
}

/// Every run that leaving a building out adds counts its steps against the
/// one bound of the calculation (`DEP-005`, `INP-004`): one step fewer than
/// all of them take together stops the job, and the result is no roof of a
/// run that would still have fitted. Each part of the work alone needs less
/// than the whole.
#[test]
fn leaving_a_building_out_counts_every_run_against_one_bound() {
    use tectora_core::work::bounded_by;
    let p = three_buildings();
    let own = || with_engine(Engine::Own, || generate_project(&p));
    let (whole, used) = bounded_by(u64::MAX, own);
    assert!(whole.is_ok());
    // The two houses alone are only a part of it.
    let mut kept = p.clone();
    kept.parts.remove(1);
    let (_, part) = bounded_by(u64::MAX, || {
        with_engine(Engine::Own, || generate_project(&kept))
    });
    assert!(part > 0 && part < used, "the kept two {part} of {used}");
    assert!(bounded_by(used - 1, own).0.is_err());
    let (again, same) = bounded_by(used, own);
    assert!(again.is_ok());
    assert_eq!(same, used);
}
