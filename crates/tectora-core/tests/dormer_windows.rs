//! A roof window is judged against the face the calculation takes it off
//! (`INP-007`, `MODEL-019`): on a dormer that is the dormer's, not the house's
//! under it.
//!
//! The house is a gable 3 m long and 4 m wide, 40 degrees, eaves at 3 m,
//! without overhangs. Its shed dormer, 2.4 m wide, stands from (0.3, 0.3) to
//! (2.7, 0.3) with its eave at 4.108 m and 15 degrees: its roof meets the
//! house's where 4.108 + (y - 0.3) tan 15 = 3 + y tan 40.

use tectora_core::calc::generate_project;
use tectora_core::commands::check_write;
use tectora_core::edit::check_windows;
use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
use tectora_core::examples::{StandardRoof, standard_roof};
use tectora_core::geom::Point2;
use tectora_core::model::{Project, RoofWindow};

fn house() -> Project {
    let mut p = Project::new("House");
    p.parts
        .push(standard_roof(StandardRoof::Gable, 3.0, 4.0, 40.0, 3.0, 0.0));
    let mut d = default_params(DormerKind::Shed, Point2::new(0.3, 0.3), 0.0, 4.108);
    d.width = 2.4;
    d.front_pitch_deg = 15.0;
    p.dormers.push(build_dormer(&d));
    p
}

/// The dormer's roof, m2: 3.73.
fn dormer_face() -> f64 {
    let tan = |deg: f64| deg.to_radians().tan();
    let top = (1.108 - 0.3 * tan(15.0)) / (tan(40.0) - tan(15.0));
    2.4 * (top - 0.3) / 15f64.to_radians().cos()
}

fn with(sizes: &[(f64, f64, f64)]) -> Project {
    let mut p = house();
    p.windows = (sizes.iter())
        .map(|&(x, width, height)| RoofWindow {
            x,
            y: 0.4,
            width,
            height,
        })
        .collect();
    p
}

fn area(p: &Project) -> f64 {
    let geos = generate_project(p);
    assert_eq!(geos[0].warnings, [], "no warning");
    geos[0].faces.iter().map(|f| f.area).sum()
}

/// 1.0 x 1.6 m at 0.4 m, and another at 1.5 m: both lie on the dormer, which
/// has room for them. The second was refused as larger than what the first
/// left of the house's face under the dormer (1.54 m2).
#[test]
fn a_dormer_takes_as_many_windows_as_its_own_roof_has_room_for() {
    let one = with(&[(0.4, 1.0, 1.6)]);
    let two = with(&[(0.4, 1.0, 1.6), (1.5, 1.0, 1.6)]);
    // The calculation takes both off the dormer's face.
    assert!((area(&house()) - area(&two) - 3.2).abs() < 1e-6);
    check_write(Some(&house()), &one).expect("the first window");
    assert_eq!(check_windows(&two), Ok(()));
    check_write(Some(&one), &two).expect("the second window");
    check_write(None, &two).expect("the job as a new one");
}

/// The dormer's own roof is the bound, for one window and for what others
/// left of it.
#[test]
fn a_window_larger_than_what_is_left_of_the_dormers_roof_is_refused() {
    let whole = dormer_face();
    let geo = generate_project(&house()).remove(0);
    let own = geo.faces.iter().filter(|f| f.edge == usize::MAX);
    let booked: f64 = own.map(|f| f.area).sum();
    assert!((booked - whole).abs() < 1e-3, "{booked}, by hand {whole}");
    let refused = |p: &Project, index: usize, left: f64| {
        let w = check_windows(p).expect_err("larger than the face");
        assert_eq!(w.index, index, "{w:?}");
        assert!((w.face_area - left).abs() < 1e-3, "{w:?}, want {left}");
        let e = check_write(Some(&house()), p).expect_err("the save too");
        assert_eq!(e.code, "out_of_range", "{e:?}");
    };
    refused(&with(&[(0.4, 2.2, 1.8)]), 0, whole);
    let two = with(&[(0.4, 1.0, 1.6), (1.5, 1.1, 2.0)]);
    refused(&two, 1, whole - 1.6);
}
