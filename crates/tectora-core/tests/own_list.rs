//! The price-sheet list of stored jobs by Tectora's own core against the
//! port's (`GEO-009`: the owner keeps the list unchanged).

use tectora_core::Project;
use tectora_core::calc::{Engine, generate_project_with, with_engine};
use tectora_core::check::WarningKind;
use tectora_core::edit::check_object_write;
use tectora_core::examples::{StandardRoof, standard_roof};
use tectora_core::export::{ListOptions, dacad_list};
use tectora_core::geom::Point2;
use tectora_core::model::{Chimney, Dormer, RoofWindow};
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

/// The list of `p` is byte for byte the port's, at one to three decimals.
fn listed_as_by_the_port(what: &str, p: &Project) {
    for decimals in 1..=3 {
        let options = ListOptions {
            decimals,
            ..ListOptions::new("w", "10.11.2026 09:47")
        };
        let by = |engine| with_engine(engine, || dacad_list(p, &options));
        let own = by(Engine::Own);
        assert!(own.contains("Fenster1.01/1"), "{what}: {own}");
        assert_eq!(own, by(Engine::Port), "{what}");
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
