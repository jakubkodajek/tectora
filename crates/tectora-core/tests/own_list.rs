//! The price-sheet list of stored jobs by Tectora's own core against the
//! port's (`GEO-009`: the owner keeps the list unchanged).

use tectora_core::Project;
use tectora_core::calc::{Engine, generate_project_with, with_engine};
use tectora_core::check::WarningKind;
use tectora_core::edit::check_object_write;
use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
use tectora_core::examples::{StandardRoof, standard_roof};
use tectora_core::export::{ListOptions, dacad_list};
use tectora_core::geom::Point2;
use tectora_core::model::{Chimney, Dormer, RoofWindow};
use tectora_core::roof::RoofGeometry;
use tectora_core::tower::Tower;

mod support;
use support::edge;

fn square(x: f64, y: f64, side: f64) -> Chimney {
    let corners = [(x, y), (x + side, y), (x + side, y + side), (x, y + side)];
    Chimney {
        corners: corners.map(|(x, y)| Point2::new(x, y)).to_vec(),
        height: 9.0,
    }
}

fn window(x: f64, y: f64, width: f64, height: f64) -> RoofWindow {
    RoofWindow {
        x,
        y,
        width,
        height,
    }
}

/// The 10 x 8 m hip roof at 35 degrees of DACAD's run P3a.
fn p3a(windows: Vec<RoofWindow>) -> Project {
    let mut p = Project::new("w");
    let hip = standard_roof(StandardRoof::Hip, 10.0, 8.0, 35.0, 3.0, 0.0);
    p.parts.push(hip);
    p.windows = windows;
    p
}

/// The list the port gave for the job `what`, frozen before its removal in
/// `tests/fixtures/port_frozen/lists.json` (GEO-009). A record of another
/// program: never written from the own core.
fn ports_list(what: &str, decimals: usize, p: &Project) -> String {
    let options = options(decimals);
    let port = with_engine(Engine::Port, || dacad_list(p, &options));
    let key = format!("{what}, {decimals} decimals");
    if let Some(dir) = std::env::var_os("TECTORA_WRITE_PORT_LISTS") {
        let name = format!("{key}.json").replace(['/', ' '], "_");
        let record = serde_json::json!({ "job": key, "list": port });
        std::fs::write(std::path::Path::new(&dir).join(name), record.to_string()).unwrap();
        return port;
    }
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/port_frozen/lists.json"
    );
    let file: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let record = (file["lists"].as_array().unwrap().iter()).find(|r| r["job"] == key.as_str());
    let list = record.unwrap_or_else(|| panic!("{key}: no frozen list"))["list"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(port, list, "{key}: the port against its frozen list");
    list
}

fn options(decimals: usize) -> ListOptions {
    ListOptions {
        decimals,
        ..ListOptions::new("w", "10.11.2026 09:47")
    }
}

/// The list of `p` is byte for byte the port's, at one to three decimals.
fn listed_as_by_the_port(what: &str, p: &Project) {
    for decimals in 1..=3 {
        let own = dacad_list(p, &options(decimals));
        assert!(own.contains("Fenster1.01/1"), "{what}: {own}");
        assert_eq!(own, ports_list(what, decimals, p), "{what}");
    }
}

fn roof_area(p: &Project) -> f64 {
    (generate_project_with(p, Engine::Own).iter())
        .flat_map(|g| &g.faces)
        .map(|f| f.area)
        .sum()
}

/// DACAD's run P3a (a window of 0.78 x 1.18 m) with the chimney or the
/// opening moved round the window: over each of its corners, across it and
/// clear of it. The list of such a job stays the one it had by the port.
#[test]
fn a_window_partly_in_a_chimney_is_listed_as_by_the_port() {
    let p = p3a(vec![window(4.5, 0.8, 0.78, 1.18)]);
    let places = [
        ("upper right corner", 5.0, 1.5, 0.8),
        ("upper left corner", 4.0, 1.5, 0.8),
        ("start of the lower edge", 4.0, 0.3, 0.8),
        ("end of the lower edge", 5.0, 0.3, 0.8),
        ("within the window", 4.7, 1.0, 0.3),
        ("clear of the window", 6.0, 1.0, 0.8),
    ];
    for (what, x, y, side) in places {
        let mut with_chimney = p.clone();
        with_chimney.chimneys.push(square(x, y, side));
        listed_as_by_the_port(&format!("{what}, chimney"), &with_chimney);
        let mut with_opening = p.clone();
        with_opening.roof_openings.push(square(x, y, side));
        listed_as_by_the_port(&format!("{what}, opening"), &with_opening);
    }
}

/// Windows that lie as a whole in a chimney or an opening are deducted as if
/// it were not there (MODEL-019). The hip roof has `80 / cos 35` m²; a
/// chimney of 1.6 m takes `2.56 / cos 35` and the window in it 0.78 x 1.18:
/// 93.616 m². An opening of 1.4 m takes `1.96 / cos 35` and the two windows
/// in it 0.5 x 0.6 each: 94.669 m².
#[test]
fn windows_within_a_chimney_or_an_opening_are_listed_as_by_the_port() {
    let cos = 35f64.to_radians().cos();
    let mut one = p3a(vec![window(4.5, 0.8, 0.78, 1.18)]);
    one.chimneys.push(square(4.0, 0.5, 1.6));
    let mut two = p3a(vec![window(4.4, 1.0, 0.5, 0.6), window(5.1, 1.0, 0.5, 0.6)]);
    two.roof_openings.push(square(4.3, 0.8, 1.4));
    for (what, p, area) in [
        ("in a chimney", one, (80.0 - 2.56) / cos - 0.78 * 1.18),
        ("two in an opening", two, (80.0 - 1.96) / cos - 0.6),
    ] {
        let got = roof_area(&p);
        assert!((got - area).abs() <= 1e-6, "{what}: {got}, want {area}");
        listed_as_by_the_port(what, &p);
    }
}

/// Chimneys and openings that overlap are cut out once (MODEL-019), as they
/// are built: two of 1 m² half in each other take 1.5 m² of the plan of 80 m²,
/// the same one twice takes 1 m². The port cuts each out, 2 m². So the
/// price-sheet list of such a stored job is not the port's (GEO-009).
#[test]
fn chimneys_and_openings_that_overlap_are_cut_out_once() {
    let cos = 35f64.to_radians().cos();
    let mut chimneys = p3a(vec![]);
    chimneys.chimneys = vec![square(4.0, 1.0, 1.0), square(4.5, 1.0, 1.0)];
    let mut both_kinds = p3a(vec![]);
    both_kinds.chimneys = vec![square(4.0, 1.0, 1.0)];
    both_kinds.roof_openings = vec![square(4.5, 1.0, 1.0)];
    let mut twice = p3a(vec![]);
    twice.chimneys = vec![square(4.0, 1.0, 1.0); 2];
    for (what, p, cut) in [
        ("two chimneys", chimneys, 1.5),
        ("a chimney and an opening", both_kinds, 1.5),
        ("one chimney twice", twice, 1.0),
    ] {
        let by_the_port: f64 = (generate_project_with(&p, Engine::Port).iter())
            .flat_map(|g| &g.faces)
            .map(|f| f.area)
            .sum();
        assert!((by_the_port - 78.0 / cos).abs() < 1e-3, "{what}");
        let got = roof_area(&p);
        assert!((got - (80.0 - cut) / cos).abs() < 1e-6, "{what}: {got}");
        let options = ListOptions::new("w", "10.11.2026 09:47");
        let list = |engine| with_engine(engine, || dacad_list(&p, &options));
        assert_ne!(list(Engine::Own), list(Engine::Port), "{what}");
    }
    // A tower's shaft is cut out as a chimney is.
    let mut shaft = p3a(vec![]);
    shaft.chimneys = vec![square(4.0, 1.0, 1.0)];
    let at = Point2::new(5.0, 1.5);
    shaft.towers = vec![Tower::pyramid(at, 1.0, 12.0, 2.0)];
    let got = roof_area(&shaft);
    assert!((got - 78.5 / cos).abs() < 1e-6, "a shaft: {got}");
}

/// A window that runs under a dormer is deducted as if the dormer were not
/// there (MODEL-019): on a 12 x 8 m gable house at 35 degrees with a dormer
/// from x = 4, a window of 0.8 x 0.8 m from x = 3.7 takes its 0.64 m² off the
/// roof, though 0.5 m of its width lie under the dormer. No edit puts it there
/// (INP-005), and a stored job that has it says so.
#[test]
fn a_window_partly_under_a_dormer_is_listed_as_by_the_port() {
    let mut p = Project::new("w");
    let house = standard_roof(StandardRoof::Gable, 12.0, 8.0, 35.0, 3.0, 0.5);
    p.parts.push(house);
    let eave = 4.0 + 1.5 * 35f64.to_radians().tan();
    p.dormers.push(Dormer {
        edges: vec![
            edge(4.0, 2.4, 30.0, eave, 0.0),
            edge(4.0, 1.0, 90.0, eave, 0.0),
            edge(6.4, 1.0, 30.0, eave, 0.0),
        ],
        end: Point2::new(6.4, 2.4),
        host_wall: None,
    });
    let bare = roof_area(&p);
    p.windows.push(window(3.7, 1.5, 0.8, 0.8));
    let taken = bare - roof_area(&p);
    assert!((taken - 0.64).abs() <= 1e-6, "{taken}");
    for engine in [Engine::Own, Engine::Port] {
        let warned = with_engine(engine, || generate_project_with(&p, engine))
            .iter()
            .flat_map(|g| &g.warnings)
            .any(|w| w.kind == WarningKind::ObjectsOverlap);
        assert!(warned, "{engine:?}");
    }
    let e = check_object_write(None, &p).unwrap_err();
    assert!(e.starts_with("objects_overlap"), "{e}");
    listed_as_by_the_port("under a dormer", &p);
}

/// The 12 x 8 m gable house at 40 degrees, eaves at 3 m, with a dormer of
/// `kind` 2 m wide from (4, 1), its eave at 4 m, without overhangs. The slopes
/// of a gable or hip dormer are 45 degrees, a shed dormer's is 15.
fn dormer_house(kind: DormerKind, w: RoofWindow) -> Project {
    let mut p = Project::new("w");
    let house = standard_roof(StandardRoof::Gable, 12.0, 8.0, 40.0, 3.0, 0.0);
    p.parts.push(house);
    let mut d = default_params(kind, Point2::new(4.0, 1.0), 0.0, 4.0);
    d.width = 2.0;
    d.pitch_deg = 45.0;
    d.front_pitch_deg = if kind == DormerKind::Shed { 15.0 } else { 45.0 };
    d.overhang = 0.0;
    d.side_overhang = 0.0;
    p.dormers.push(build_dormer(&d));
    p.windows.push(w);
    p
}

/// The list with the window under a neutral name and its row of the face it is
/// booked on, which are told apart from the rest.
fn window_apart(list: &str) -> (Vec<String>, Vec<String>) {
    let booked = |l: &&str| l.starts_with('Z') && l.split(' ').next().unwrap().contains('/');
    let rest = (list.lines().filter(|l| !booked(l)))
        .map(|l| match l.split_once("Fenster") {
            Some((_, l)) => format!("Fenster {}", l.split_once(' ').unwrap().1),
            None => l.to_string(),
        })
        .collect();
    // The area of the row.
    let taken = (list.lines().filter(booked))
        .map(|l| l.split(' ').nth(2).unwrap().to_string())
        .collect();
    (rest, taken)
}

/// MODEL-019: a window has one place, the rectangle laid along the eave of the
/// house's face under it, and takes its width x height off the faces of the
/// dormer that lie there, whichever way those rise. On the house at 40 degrees
/// a window of 0.3 x 0.4 m from (4.3, 1.05) covers x to 4.6 and y to
/// `1.05 + 0.4·cos 40` = 1.356. The gable dormer's west slope lies there from
/// `x = 4 + (1.356·tan 40 - 1)` = 4.138 to its ridge at 5: all 0.12 m² are off
/// it, 0.0919 m² of plan. The shed dormer rises from 4 m by tan 15 and ends
/// where the house is as high, at `y = 1 + (1 - tan 40)/(tan 40 - tan 15)` =
/// 1.282; a window 0.25 m high ends at 1.242. The hip dormer's west slope lies
/// between its hip `x = y + 3` and the house, at `y = 1.9` to 2.053 from
/// `x = 4.723` to 4.9; the window goes from 4.74 to 4.89.
///
/// The list books the window on the dormer's face where the port has the
/// house's; for the rest the two lists are the same.
#[test]
fn a_window_on_a_dormer_is_deducted_where_it_is_drawn() {
    let cos = 40f64.to_radians().cos();
    for (kind, w) in [
        (DormerKind::Gable, window(4.3, 1.05, 0.3, 0.4)),
        (DormerKind::Shed, window(4.3, 1.05, 0.3, 0.25)),
        (DormerKind::Hip, window(4.74, 1.9, 0.15, 0.2)),
    ] {
        let area = w.width * w.height;
        let p = dormer_house(kind, w);
        assert_eq!(check_object_write(None, &p), Ok(()), "{kind:?}");
        let geo = &generate_project_with(&p, Engine::Own)[0];
        let cut = &geo.window_cuts[0];
        let face = &geo.faces[cut.face];
        assert_eq!(face.edge, usize::MAX, "{kind:?}: a dormer's face");
        assert!((face.deducted - area).abs() < 1e-9, "{kind:?}: {face:?}");
        assert!((cut.taken - area).abs() < 1e-9, "{kind:?}: {cut:?}");
        let hole = geo.openings.last().unwrap();
        assert!((hole.area - area).abs() < 1e-9, "{kind:?}: {hole:?}");
        assert!((hole.plan_area - area * cos).abs() < 1e-9, "{hole:?}");
        for decimals in 1..=2 {
            let own = dacad_list(&p, &options(decimals));
            let port = ports_list(&format!("{kind:?} dormer"), decimals, &p);
            assert!(own.contains("Fenster2.01/1"), "{kind:?}: {own}");
            assert!(port.contains("Fenster1.01/1"), "{kind:?}: {port}");
            assert_eq!(window_apart(&own), window_apart(&port), "{kind:?}");
        }
    }
}

/// A window over the dormer's ridge at `x = 5` takes from either slope what
/// lies on it: of 0.3 x 0.4 m from x = 4.8 two thirds are off the west slope,
/// one third is off the east slope.
#[test]
fn a_window_over_a_dormers_ridge_is_taken_off_both_slopes() {
    let p = dormer_house(DormerKind::Gable, window(4.8, 1.3, 0.3, 0.4));
    let geo = &generate_project_with(&p, Engine::Own)[0];
    let first = geo.window_cuts[0].face;
    assert!((geo.window_cuts[0].taken - 0.12).abs() < 1e-9);
    let taken: Vec<(usize, f64)> = (geo.faces.iter().enumerate())
        .filter(|(_, f)| f.edge == usize::MAX)
        .map(|(k, f)| (k, f.deducted))
        .collect();
    assert_eq!(taken.len(), 2);
    for (k, off) in taken {
        let want = if k == first { 0.08 } else { 0.04 };
        assert!((off - want).abs() < 1e-9, "face {k}: {off}, want {want}");
    }
    assert!((geo.openings.last().unwrap().area - 0.12).abs() < 1e-9);
    // The list books it whole on the first and has the other's share as a cut
    // of that slope (GEO-009, Open).
    let list = dacad_list(&p, &ListOptions::new("w", "10.11.2026 09:47"));
    let of_dormer: Vec<&str> = (list.lines())
        .filter(|l| l.starts_with("Z2.") && l.contains('-'))
        .collect();
    assert_eq!(of_dormer.len(), 2, "{of_dormer:?}");
    assert!(of_dormer[0].contains("-0,120"), "{of_dormer:?}");
    assert!(of_dormer[1].contains("-0,040"), "{of_dormer:?}");
}

/// A window of the house beside the dormer is the house's, as without it.
#[test]
fn a_window_beside_a_dormer_is_deducted_from_the_house() {
    let p = dormer_house(DormerKind::Gable, window(7.0, 1.05, 0.3, 0.4));
    let geo = &generate_project_with(&p, Engine::Own)[0];
    let cut = &geo.window_cuts[0];
    assert_eq!(geo.faces[cut.face].edge, 0);
    assert!((cut.taken - 0.12).abs() < 1e-9, "{cut:?}");
    for f in geo.faces.iter().filter(|f| f.edge == usize::MAX) {
        assert_eq!(f.deducted, 0.0);
    }
    // To the centimetre: the port's roof of 125.3705 m² is a float32.
    let own = dacad_list(&p, &options(2));
    assert_eq!(own, ports_list("beside a dormer", 2, &p));
}

/// A 12 x 8 m gable house of `house` degrees, eaves at 3 m, and on it a dormer
/// from (4, 1) `width` wide, its slopes at `pitch`, its eave at `eave`, all
/// its overhangs `over`; and the windows `(x, y, width, height)`.
fn dormer_job(
    house: f64,
    (kind, width, pitch, eave, over): (DormerKind, f64, f64, f64, f64),
    windows: &[(f64, f64, f64, f64)],
) -> Project {
    let mut p = Project::new("w");
    let walls = standard_roof(StandardRoof::Gable, 12.0, 8.0, house, 3.0, 0.0);
    p.parts.push(walls);
    let mut d = default_params(kind, Point2::new(4.0, 1.0), 0.0, eave);
    d.width = width;
    d.pitch_deg = pitch;
    d.front_pitch_deg = pitch;
    d.overhang = over;
    d.side_overhang = over;
    p.dormers.push(build_dormer(&d));
    p.windows = (windows.iter())
        .map(|&(x, y, w, h)| window(x, y, w, h))
        .collect();
    p
}

/// The values of the warning that a window is larger than its face.
fn too_large(geos: &[RoofGeometry]) -> Vec<f64> {
    (geos.iter().flat_map(|g| &g.warnings))
        .filter(|w| w.kind == WarningKind::CutExceedsFace)
        .map(|w| w.value)
        .collect()
}

/// GEO-005: a window takes no more off a face than the face has; what it
/// would take beyond that is told by `cut_exceeds_face`. The windows lie
/// wholly on a shed dormer, but on a house so steep that they are larger than
/// the plan they cover on the flat dormer. At 55 degrees a dormer of 10 with
/// its eave at 6 m ends where `6 + (y - 1)·tan 10 = 3 + y·tan 55`, at `y =
/// 2.2556`: its roof is `1.2·1.2556/cos 10 = 1.5300` m² and the window 1.6. At
/// 50 degrees one of 5 with its eave at 5.5 m ends at 2.1847, `2.4·1.1847/cos 5
/// = 2.8542` m² under two windows of 1.68.
#[test]
fn a_window_takes_no_more_than_its_face_has() {
    let shed = DormerKind::Shed;
    for (house, dormer, windows, roof) in [
        (
            55.0,
            (shed, 1.2, 10.0, 6.0, 0.0),
            vec![(4.1, 1.1, 1.0, 1.6)],
            1.53003,
        ),
        (
            50.0,
            (shed, 2.4, 5.0, 5.5, 0.0),
            vec![(4.1, 1.1, 1.05, 1.6), (5.25, 1.1, 1.05, 1.6)],
            2.85419,
        ),
    ] {
        let mut p = dormer_job(house, dormer, &windows);
        assert_eq!(check_object_write(None, &p), Ok(()), "{house}");
        let geos = generate_project_with(&p, Engine::Own);
        let face = (geos[0].faces.iter())
            .find(|f| f.edge == usize::MAX)
            .unwrap();
        assert!(face.area.abs() < 1e-9, "{house}: {face:?}");
        assert!((face.deducted - roof).abs() < 1e-4, "{house}: {face:?}");
        let size: f64 = windows.iter().map(|w| w.2 * w.3).sum();
        let told = too_large(&geos);
        assert_eq!(told.len(), 1, "{house}: {told:?}");
        assert!((told[0] - (size - roof)).abs() < 1e-4, "{house}: {told:?}");
        // The roof is without what the dormer has, not without the windows.
        let with = roof_area(&p);
        p.windows.clear();
        assert!((roof_area(&p) - with - roof).abs() < 1e-4, "{house}");
    }
}

/// GEO-005: a window over a dormer's ridge is taken off both slopes and is no
/// larger than they are: of 1.4 x 1.0 m about the ridge at `x = 5` each has
/// 0.7 m² less, and more than that left.
#[test]
fn a_window_that_two_slopes_hold_is_not_too_large() {
    let dormer = (DormerKind::Gable, 2.0, 30.0, 4.5, 0.0);
    let p = dormer_job(40.0, dormer, &[(4.3, 1.05, 1.4, 1.0)]);
    assert_eq!(check_object_write(None, &p), Ok(()));
    let geos = generate_project_with(&p, Engine::Own);
    let slopes: Vec<_> = (geos[0].faces.iter())
        .filter(|f| f.edge == usize::MAX)
        .collect();
    assert_eq!(slopes.len(), 2);
    for f in slopes {
        assert!((f.deducted - 0.7).abs() < 1e-9 && f.area > 0.6, "{f:?}");
    }
    assert!((geos[0].window_cuts[0].taken - 1.4).abs() < 1e-9);
    assert_eq!(too_large(&geos), Vec::<f64>::new());
}

/// MODEL-019: the overhang of a dormer is its roof. A window of 0.4 x 0.5 m
/// from (4.3, 0.55), on the overhang of 0.5 m before the front wall at `y = 1`
/// (its plan ends at `0.55 + 0.5·cos 40 = 0.933`), is taken off the dormer's
/// west slope, and the house below it loses nothing to it.
#[test]
fn a_window_on_a_dormers_overhang_is_the_dormers() {
    let dormer = (DormerKind::Gable, 2.0, 45.0, 4.0, 0.5);
    let p = dormer_job(40.0, dormer, &[(4.3, 0.55, 0.4, 0.5)]);
    assert_eq!(check_object_write(None, &p), Ok(()));
    let geo = &generate_project_with(&p, Engine::Own)[0];
    let cut = &geo.window_cuts[0];
    let face = &geo.faces[cut.face];
    assert_eq!(face.edge, usize::MAX);
    assert!((face.deducted - 0.2).abs() < 1e-9, "{face:?}");
    assert!((cut.taken - 0.2).abs() < 1e-9, "{cut:?}");
}

/// MODEL-019: every point under a window is one roof's, the one seen from
/// above. Two shed dormers of 10 degrees, 2 m wide, eave 4.6 m, overhangs 0.3 m, stand
/// from (2, 1) and (4.9, 1) on a house of 20 degrees. The window of 0.78 x 1.0
/// m from (4.1, 3.9) reaches over the house's ridge at `y = 4` and under both
/// overhangs, which end at `x = 4.3` and begin at 4.6: 0.2 m² are off the
/// first, 0.28 off the second and 0.3 off the house between them, 0.78 in
/// all. The one of 0.78 x 0.6 m from (3.9, 1.3) lies partly on the first dormer,
/// so no edit puts it there; a stored one is the house's, on whose south slope
/// it lies whole, `0.78·0.6` = 0.468 m² there and one row of the list.
#[test]
fn a_window_between_two_dormers_is_deducted_once() {
    let job = |w| {
        let dormer = (DormerKind::Shed, 2.0, 10.0, 4.6, 0.3);
        let mut p = dormer_job(20.0, dormer, &[w]);
        let mut second = p.dormers[0].clone();
        for (d, dx) in [(&mut p.dormers[0], -2.0), (&mut second, 0.9)] {
            d.edges.iter_mut().for_each(|e| e.start.x += dx);
            d.end.x += dx;
        }
        p.dormers.push(second);
        p
    };
    let p = job((4.1, 3.9, 0.78, 1.0));
    assert_eq!(check_object_write(None, &p), Ok(()));
    let geo = &generate_project_with(&p, Engine::Own)[0];
    let mut bare = p.clone();
    bare.windows.clear();
    assert!((roof_area(&bare) - roof_area(&p) - 0.78).abs() < 1e-9);
    let bare = &generate_project_with(&bare, Engine::Own)[0];
    let mut off: Vec<(bool, f64)> = (geo.faces.iter().zip(&bare.faces))
        .map(|(f, b)| (f.edge == usize::MAX, b.area - f.area))
        .filter(|(_, a)| *a > 1e-9)
        .collect();
    off.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let south = 0.3 * 0.1 / 20f64.to_radians().cos();
    let want = [
        (false, south),
        (false, 0.3 - south),
        (true, 0.2),
        (true, 0.28),
    ];
    assert_eq!(off.len(), want.len(), "{off:?}");
    for (got, want) in off.iter().zip(want) {
        assert!(got.0 == want.0 && (got.1 - want.1).abs() < 1e-9, "{off:?}");
    }

    let p = job((3.9, 1.3, 0.78, 0.6));
    assert!(check_object_write(None, &p).is_err());
    let geo = &generate_project_with(&p, Engine::Own)[0];
    let cut = &geo.window_cuts[0];
    assert_eq!(geo.faces[cut.face].edge, 0);
    assert!((cut.taken - 0.468).abs() < 1e-9, "{cut:?}");
    // The deductions of the list, with and without the window.
    let options = ListOptions::new("w", "10.11.2026 09:47");
    let cuts = |p: &Project| -> Vec<String> {
        (dacad_list(p, &options).lines())
            .filter(|l| l.starts_with('Z') && l.contains('-'))
            .map(|l| l.split(" Dĺžka").next().unwrap().to_string())
            .collect()
    };
    let mut bare = p.clone();
    bare.windows.clear();
    let (with, without) = (cuts(&p), cuts(&bare));
    let rows: Vec<&String> = with.iter().filter(|l| !without.contains(l)).collect();
    assert_eq!(rows, ["Z1.01/2 20,00° -0,468m\u{2db}"], "{with:?}");
    assert_eq!(with.len(), without.len() + 1);
}
