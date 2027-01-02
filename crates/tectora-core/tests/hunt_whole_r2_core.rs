//! Hunt 2026-12-31-whole-mcp, round 2, package core: the least side of a
//! rectangle, a side distance of 0 in a valley, heights to the millimetre and
//! their bound, and the ranges the round roof names.

use tectora_core::edit::height::{set_part_eave_height, set_part_height};
use tectora_core::edit::helper::{HelperRequest, apply, preview, run};
use tectora_core::edit::plain_edge;
use tectora_core::edit::position::{place, placement};
use tectora_core::edit::probe::{check_rect, chimney_from_rect};
use tectora_core::edit::round::ArcMode;
use tectora_core::edit::transform::{ItemKind, ItemRef};
use tectora_core::geom::Point2;
use tectora_core::model::{HalfHip, PitchBreak, Project, RoofPart, RoofWindow};

/// Walls through `corners` with their pitches, eave 3 m, overhang 0.5 m,
/// turned by `deg` about the origin.
fn house(corners: &[(f64, f64, f64)], deg: f64) -> Project {
    let (sin, cos) = deg.to_radians().sin_cos();
    let edges = (corners.iter())
        .map(|&(x, y, pitch)| {
            let at = Point2::new(x * cos - y * sin, x * sin + y * cos);
            plain_edge(at, pitch, 3.0, 0.5)
        })
        .collect();
    let mut p = Project::new("r2");
    p.parts.push(RoofPart::new("House", edges));
    p
}

/// What every write is asked, as its text.
fn check_written(before: Option<&Project>, after: &Project) -> Result<(), String> {
    tectora_core::edit::check_written(before, after).map_err(|e| e.detail)
}

/// 12 x 10 m.
fn gable() -> Project {
    let walls = [
        (0.0, 0.0, 40.0),
        (12.0, 0.0, 90.0),
        (12.0, 10.0, 40.0),
        (0.0, 10.0, 90.0),
    ];
    house(&walls, 0.0)
}

fn hip() -> Project {
    let mut p = gable();
    p.parts[0].edges.iter_mut().for_each(|e| e.pitch_deg = 40.0);
    p
}

// ------------------------------------------------------------------ CUT-06

#[test]
fn a_rectangle_of_5_cm_is_taken_wherever_it_stands() {
    let none = gable();
    for k in 0..100 {
        let at = f64::from(k).mul_add(0.011, 2.0005);
        for (x, y) in [(at, 1.0), (3.0, at - 1.0), (at, at - 1.0)] {
            for (w, d) in [(0.05, 0.6), (0.6, 0.05), (0.05, 0.05)] {
                for deg in [0.0, 90.0, 180.0, 270.0, 360.0, 0.3, 30.0, 45.0, 77.7] {
                    let case = format!("{w} x {d} at {x}, {y}, turned {deg}");
                    assert_eq!(check_rect(w, d, deg, &[]), Ok(()), "{case}");
                    let mut p = gable();
                    p.chimneys.push(chimney_from_rect(x, y, w, d, deg, 7.0));
                    assert_eq!(check_written(Some(&none), &p), Ok(()), "{case}");
                }
            }
        }
    }
}

#[test]
fn a_typed_side_under_5_cm_is_refused_at_every_turn() {
    for deg in 0..360 {
        for (w, d) in [(0.0499, 0.6), (0.6, 0.0499), (0.049, 0.6)] {
            let e = check_rect(w, d, f64::from(deg), &[]).unwrap_err();
            assert!(e.contains("object_too_small"), "{e}");
        }
    }
}

// ------------------------------------------------------------------ OBJ-05

#[test]
fn a_side_distance_of_0_is_taken_beside_a_valley() {
    // An L with a valley from (7, 6), hips at the other corners.
    let walls = [
        (0.0, 0.0, 40.0),
        (14.0, 0.0, 40.0),
        (14.0, 6.0, 40.0),
        (7.0, 6.0, 40.0),
        (7.0, 13.0, 40.0),
        (0.0, 13.0, 40.0),
    ];
    // In the wing's east face and the house's north one, beside the valley;
    // in the south face beside a hip.
    let places = [(5.9, 10.5, 0.0), (9.5, 5.2, 90.0), (6.0, 1.0, 0.0)];
    let mut taken = 0;
    for deg in [0.0, 90.0, 180.0, 270.0, 33.0] {
        let (sin, cos) = f64::to_radians(deg).sin_cos();
        for (x, y, _) in places {
            for (w, h) in [(0.6, 0.7), (0.78, 1.18), (1.2, 0.4)] {
                let mut start = house(&walls, deg);
                start.windows.push(RoofWindow {
                    x: x * cos - y * sin,
                    y: x * sin + y * cos,
                    width: w,
                    height: h,
                });
                let it = ItemRef {
                    kind: ItemKind::Window,
                    index: 0,
                };
                for left in [true, false] {
                    let to = |p: &mut Project, v: f64| {
                        let side = |on: bool| on.then_some(v);
                        place(p, it, None, side(left), side(!left))
                    };
                    let case = format!("{deg} {x} {y} {w}x{h} left {left}");
                    if to(&mut start.clone(), 0.01).is_err() {
                        continue;
                    }
                    let mut p = start.clone();
                    assert_eq!(to(&mut p, 0.0), Ok(true), "{case}");
                    let at = placement(&p, it).expect("on the roof");
                    let got = if left { at.from_left } else { at.from_right };
                    assert!(got.abs() <= 1e-3, "{case}: {got}");
                    // The same once more moves nothing.
                    assert_eq!(to(&mut p, 0.0), Ok(false), "{case}");
                    taken += 1;
                }
            }
        }
    }
    assert!(taken >= 60, "{taken}");
}

// --------------------------------------------------------------- HEIGHT-01

fn is_mm(v: f64) -> bool {
    v == (v * 1000.0).round() / 1000.0
}

/// Every stored height of the job.
fn heights(p: &Project) -> Vec<f64> {
    let part = &p.parts[0];
    (part.edges.iter())
        .flat_map(|e| {
            let breaks = e.breaks.iter().map(|b| b.height);
            (breaks.chain(e.half_hip.iter().map(|h| h.height))).chain([e.eave_height])
        })
        .chain(part.height)
        .chain(p.chimneys.iter().map(|c| c.height))
        .collect()
}

/// The eaves at `eave`, a break 2 m and a half-hip 3 m above them.
fn stacked(eave: f64, height: Option<f64>) -> Project {
    let mut p = gable();
    p.parts[0].height = height;
    for e in &mut p.parts[0].edges {
        e.eave_height = eave;
    }
    p.parts[0].edges[0].breaks = vec![PitchBreak {
        height: eave + 2.0,
        pitch_deg: 20.0,
    }];
    p.parts[0].edges[1].half_hip = Some(HalfHip {
        height: eave + 3.0,
        pitch_deg: 60.0,
    });
    (p.chimneys).push(chimney_from_rect(5.0, 2.0, 0.6, 0.6, 0.0, eave + 5.0));
    p
}

#[test]
fn eaves_with_four_decimals_end_at_the_building_height() {
    for eave in [3.1235, 3.1234, 2.9996, 3.0004, 3.0] {
        for own in [None, Some(eave)] {
            for height in [3.5, 3.1239, 3.1235, 3.1234, 4.0, 3.0] {
                let case = format!("{eave} {own:?} to {height}");
                let mut p = stacked(eave, own);
                set_part_height(&mut p, 0, height).unwrap();
                let want = (height * 1000.0).round() / 1000.0;
                assert_eq!(p.parts[0].height, Some(want), "{case}");
                for e in &p.parts[0].edges {
                    assert_eq!(e.eave_height, want, "{case}");
                }
                if eave != want {
                    assert!(heights(&p).into_iter().all(is_mm), "{case}: {p:?}");
                }
                let top = p.parts[0].edges[0].breaks[0].height;
                assert!((top - want - 2.0).abs() < 1e-9, "{case}: {top}");
                let hip = p.parts[0].edges[1].half_hip.as_ref().unwrap().height;
                assert!((hip - want - 3.0).abs() < 1e-9, "{case}: {hip}");
                let was = p.clone();
                assert_eq!(set_part_height(&mut p, 0, height), Ok(false), "{case}");
                assert_eq!(p, was);
            }
        }
    }
}

#[test]
fn an_eave_height_is_stored_to_the_millimetre_with_what_it_moves() {
    for from in [3.0, 3.1235, 2.9996] {
        for (typed, want) in [(3.1235, 3.124), (3.1234, 3.123), (5.0, 5.0)] {
            let case = format!("{from} to {typed}");
            let mut p = stacked(from, None);
            assert_eq!(set_part_eave_height(&mut p, 0, typed), Ok(true), "{case}");
            assert!(p.parts[0].edges.iter().all(|e| e.eave_height == want));
            assert!(heights(&p).into_iter().all(is_mm), "{case}: {p:?}");
            let top = p.parts[0].edges[0].breaks[0].height;
            assert!((top - want - 2.0).abs() < 1e-9, "{case}: {top}");
            let was = p.clone();
            assert_eq!(set_part_eave_height(&mut p, 0, typed), Ok(false), "{case}");
            assert_eq!(p, was);
        }
    }
    for bad in [-0.001, 1000.001, f64::NAN] {
        let mut p = gable();
        assert!(set_part_eave_height(&mut p, 0, bad).is_err(), "{bad}");
        assert_eq!(p, gable());
    }
}

// -------------------------------------------------------------- HALFHIP-01

#[test]
fn a_pitch_break_or_half_hip_over_1000_m_is_refused_by_every_write() {
    type Set = fn(&mut Project, f64);
    let cases: [(Set, &str); 2] = [
        (
            |p, h| {
                p.parts[0].edges[0].breaks = vec![PitchBreak {
                    height: h,
                    pitch_deg: 20.0,
                }]
            },
            "break_range: part 0, edge 0:",
        ),
        (
            |p, h| {
                p.parts[0].edges[1].half_hip = Some(HalfHip {
                    height: h,
                    pitch_deg: 60.0,
                })
            },
            "half_hip_range: part 0, edge 1:",
        ),
    ];
    for (set, code) in cases {
        let with = |h: f64| {
            let mut p = gable();
            set(&mut p, h);
            p
        };
        let none = gable();
        assert_eq!(check_written(Some(&none), &with(1000.0)), Ok(()));
        let e = check_written(Some(&none), &with(1000.001)).unwrap_err();
        assert!(e.contains(code) && e.contains("1000 m"), "{e}");
        assert!(check_written(None, &with(1500.0)).is_err());
        // Lifted with its building.
        let low = with(995.0);
        let mut high = low.clone();
        set_part_height(&mut high, 0, 503.0).unwrap();
        let e = check_written(Some(&low), &high).unwrap_err();
        assert!(e.contains(code), "{e}");
        // One an older job holds stays, may come down and goes no higher.
        let old = with(1500.0);
        let mut p = old.clone();
        p.parts[0].edges[2].overhang = 0.8;
        assert_eq!(check_written(Some(&old), &p), Ok(()));
        assert_eq!(check_written(Some(&old), &with(1400.0)), Ok(()));
        assert!(check_written(Some(&old), &with(1600.0)).is_err());
    }
}

// ------------------------------------------------------------------- R2-K1

fn arc(mode: ArcMode, value: f64, segments: u32) -> HelperRequest {
    HelperRequest::RoundRoof {
        eave_height: None,
        overhang: None,
        segments,
        mode,
        value,
    }
}

/// The number between `from` and `to` in `text`.
fn between(text: &str, from: &str, to: &str) -> f64 {
    let rest = text
        .split_once(from)
        .unwrap_or_else(|| panic!("{text}: no {from}"))
        .1;
    rest.split_once(to).unwrap().0.parse().unwrap()
}

#[test]
fn the_ranges_the_round_roof_names_are_the_ones_it_takes() {
    let takes = |r: &HelperRequest| {
        let mut p = gable();
        let was = p.clone();
        let done = apply(&mut p, 0, 0, r).and_then(|_| check_written(Some(&was), &p));
        assert_eq!(run(&was, 0, 0, r).is_ok(), done.is_ok(), "{r:?} {done:?}");
        done.is_ok()
    };
    for mode in [ArcMode::Radius, ArcMode::Ridge, ArcMode::Length] {
        for segments in [0, 1, 2, 5, 11, 22] {
            let case = format!("{mode:?} {segments}");
            let e = run(&gable(), 0, 0, &arc(mode, 0.0, segments)).unwrap_err();
            let (least, most) = (
                between(&e, "at least ", " m"),
                between(&e, "at most ", " m"),
            );
            for v in [least, most, (least + most) / 2.0] {
                assert!(takes(&arc(mode, v, segments)), "{case} {v}: {e}");
            }
            // Past them by more than the rounding of a pitch to 4 decimals.
            for v in [least - 0.002, most + 0.01] {
                assert!(!takes(&arc(mode, v, segments)), "{case} {v}: {e}");
            }
        }
    }
    // What was named and refused.
    for (mode, value) in [(ArcMode::Ridge, 3.001), (ArcMode::Length, 11.001)] {
        let e = run(&gable(), 0, 0, &arc(mode, value, 0)).unwrap_err();
        assert!(
            e.contains("`value`") && e.contains("under 2 degrees"),
            "{e}"
        );
    }
    // The dialog still draws it.
    assert!(preview(&gable(), 0, 0, &arc(ArcMode::Ridge, 3.001, 0)).is_ok());
}

#[test]
fn the_most_segments_the_round_roof_names_are_taken() {
    for (mode, value, most) in [
        (ArcMode::Default, 0.0, 11),
        (ArcMode::Radius, 5.5, 22),
        (ArcMode::Ridge, 4.0, 5),
    ] {
        let ask = |n| run(&gable(), 0, 0, &arc(mode, value, n));
        for n in [most + 1, 30, 31] {
            let e = ask(n).unwrap_err();
            assert!(
                e.contains("`segments`") && e.contains(&format!("at most {most}")),
                "{mode:?} {n}: {e}"
            );
        }
        let mut p = gable();
        apply(&mut p, 0, 0, &arc(mode, value, most)).unwrap();
        assert_eq!(check_written(Some(&gable()), &p), Ok(()), "{mode:?}");
    }
    assert!(run(&hip(), 0, 0, &arc(ArcMode::Default, 0.0, 0)).is_ok());
}
