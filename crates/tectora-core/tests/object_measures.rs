//! `INP-007`: one measure for what is said of an object on the roof. A
//! chimney's height is taken from the highest point of the roof as built,
//! dormers included, under its whole plan, by the notice, the refusal and the
//! facts alike; a dormer's height is judged wherever the building lies; a
//! refusal shows by how much; and a job of many windows is judged in a small
//! part of the work bound.
//!
//! The house is 10 x 8 m with a gable roof of 40 degrees, overhang 0.5 m, the
//! eave line at 3 m: its ridge stands at 3 + 4.5 tan 40 = 6.776 m.

use tectora_core::calc::generate_project;
use tectora_core::commands;
use tectora_core::edit::dormers::{
    DormerKind, DormerParams, build_dormer, default_params, fit_half_hip,
};
use tectora_core::edit::facts::{ObjectFacts, facts};
use tectora_core::edit::position::{placement, placements};
use tectora_core::edit::transform::{ItemKind, ItemRef, PlanMap, transform_part};
use tectora_core::edit::{check_written, plain_edge};
use tectora_core::geom::Point2;
use tectora_core::model::{Chimney, Project, RoofPart, RoofWindow};
use tectora_core::notices::{InputNotice, input_notices};

fn building(w: f64, d: f64) -> RoofPart {
    let e = |x, y, pitch| plain_edge(Point2::new(x, y), pitch, 3.0, 0.5);
    let walls = vec![
        e(0.0, 0.0, 40.0),
        e(w, 0.0, 90.0),
        e(w, d, 40.0),
        e(0.0, d, 90.0),
    ];
    RoofPart::new("House", walls)
}

fn house() -> Project {
    let mut p = Project::new("House");
    p.parts.push(building(10.0, 8.0));
    p
}

fn roof_at(y: f64) -> f64 {
    3.0 + (y + 0.5) * 40f64.to_radians().tan()
}

fn ridge() -> f64 {
    roof_at(4.0)
}

fn chimney(x: f64, y: f64, height: f64) -> Chimney {
    let at = [(0.0, 0.0), (0.6, 0.0), (0.6, 0.6), (0.0, 0.6)];
    Chimney {
        corners: at.map(|(dx, dy)| Point2::new(x + dx, y + dy)).to_vec(),
        height,
    }
}

fn said(p: &Project, kind: &str) -> Option<InputNotice> {
    (input_notices(p, &generate_project(p)).into_iter()).find(|n| n.kind == kind)
}

fn fact(p: &Project) -> ObjectFacts {
    facts(p).chimneys[0].clone().expect("on the roof")
}

fn upper(p: &Project) -> f64 {
    fact(p).above_roof.expect("above the roof").upper
}

fn refusal(before: &Project, after: &Project) -> Option<String> {
    check_written(Some(before), after).err().map(|e| e.detail)
}

/// A gable dormer 4 m wide, its front at y = 1 from x = 3, eave at 5.5: its
/// ridge runs along x = 5 at 7.5.
fn wide_dormer() -> DormerParams {
    let mut d = default_params(DormerKind::Gable, Point2::new(3.0, 1.0), 0.0, 5.5);
    (d.width, d.pitch_deg) = (4.0, 45.0);
    (d.overhang, d.side_overhang) = (0.0, 0.0);
    d
}

/// MATH-001: astride the ridge the ridge is the roof under the chimney, for
/// the notice, the facts and the editor.
#[test]
fn a_chimney_astride_the_ridge_is_measured_from_the_ridge_everywhere() {
    for (top, below) in [(6.6, true), (7.0, false)] {
        let mut p = house();
        p.chimneys.push(chimney(4.7, 3.7, top));
        let want = top - ridge();
        let f = fact(&p);
        let above = f.above_roof.unwrap();
        assert!((above.upper - want).abs() < 1e-6, "{above:?} {want}");
        // The lower side is the corners', 0.3 m down either slope.
        assert!(
            (above.lower - (top - roof_at(3.7))).abs() < 2e-3,
            "{above:?}"
        );
        assert_eq!(f.top_below_roof, below);
        let told = said(&p, "chimney_below_roof");
        assert_eq!(told.is_some(), below);
        if let Some(n) = told {
            assert!((n.value + above.upper).abs() < 1e-9);
        }
        let v = commands::calc(&p).unwrap();
        let shown = v["chimney_tops"][0]["upper"].as_f64().unwrap();
        assert!((shown - above.upper).abs() < 1e-9, "{shown}");
    }
}

/// MATH-002: under a dormer's roof the dormer's roof counts.
#[test]
fn a_chimney_under_a_dormers_roof_is_measured_from_the_dormer() {
    let mut p = house();
    p.dormers.push(build_dormer(&wide_dormer()));
    p.chimneys.push(chimney(4.7, 1.8, 6.0));
    assert!((upper(&p) + 1.5).abs() < 1e-6, "{}", upper(&p));
    assert!(fact(&p).top_below_roof);
    let n = said(&p, "chimney_below_roof").expect("told");
    assert!((n.value - 1.5).abs() < 1e-6, "{n:?}");
    let v = commands::calc(&p).unwrap();
    let shown = v["chimney_tops"][0]["upper"].as_f64().unwrap();
    assert!((shown + 1.5).abs() < 1e-6, "{shown}");
    let told = v["object_notices"][0].clone();
    assert_eq!(told["kind"], "chimney_below_roof");
    // Half beside the dormer its roof counts too; clear of it the house's.
    p.chimneys[0] = chimney(2.7, 1.8, 6.0);
    let dormer = 5.5 + 0.3;
    assert!((upper(&p) - (6.0 - dormer)).abs() < 1e-3, "{}", upper(&p));
    p.chimneys[0] = chimney(1.0, 1.8, 6.0);
    assert!((upper(&p) - (6.0 - roof_at(2.4))).abs() < 1e-3);
    assert!(said(&p, "chimney_below_roof").is_none());
}

/// MATH-002: the 20 m of `chimney_height` count from the same roof.
#[test]
fn a_chimney_over_a_dormer_may_stand_20_m_above_the_dormer() {
    let mut empty = house();
    empty.dormers.push(build_dormer(&wide_dormer()));
    let put = |top: f64| {
        let mut p = empty.clone();
        p.chimneys.push(chimney(4.7, 1.8, top));
        p
    };
    assert_eq!(refusal(&empty, &put(27.49)), None);
    assert!(said(&put(27.49), "chimney_too_high").is_none());
    let e = refusal(&empty, &put(27.51)).expect("refused");
    assert!(e.starts_with("chimney_height"), "{e}");
    assert!((said(&put(27.51), "chimney_too_high").unwrap().value - 20.01).abs() < 1e-6);
}

/// The house with a dormer, turned and then moved: the job without the dormer
/// and the job with it.
fn posed(d: &DormerParams, deg: f64, (dx, dy): (f64, f64)) -> (Project, Project) {
    let mut p = house();
    p.dormers.push(build_dormer(d));
    let centre = Point2::new(0.0, 0.0);
    transform_part(&mut p, 0, PlanMap::Rotate { centre, deg }, 0);
    transform_part(&mut p, 0, PlanMap::Move { dx, dy }, 0);
    let mut none = p.clone();
    none.dormers.clear();
    (none, p)
}

/// MATH-003: how high a dormer stands is no matter of where its building
/// lies: 0 to 100 km from the origin, turned any way, one of every kind 3 m
/// above the ridge is refused and one 1.5 m above it is not.
#[test]
fn a_dormer_is_too_high_wherever_its_building_lies() {
    let kinds = [
        DormerKind::Gable,
        DormerKind::Hip,
        DormerKind::HalfHip,
        DormerKind::Shed,
        DormerKind::Trapezoid,
        DormerKind::Round,
    ];
    let km = [
        0.0, 1.0, 2.5, 5.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 75.0, 90.0, 99.9,
    ];
    let mut left_out = 0;
    for (k, kind) in kinds.into_iter().enumerate() {
        let of = |by: f64| {
            let mut d = default_params(kind, Point2::new(4.0, 1.0), 0.0, 0.0);
            (d.width, d.front_pitch_deg) = (2.0, 15.0);
            fit_half_hip(&mut d);
            // By the calculation at the origin, to `by` over the ridge.
            d.eave_height = 7.0;
            for _ in 0..3 {
                let (_, p) = posed(&d, 0.0, (0.0, 0.0));
                let above = tectora_core::edit::dormers::above_building(&p)[0].unwrap();
                d.eave_height += (by - above) * if kind == DormerKind::Shed { 0.68 } else { 1.0 };
            }
            d
        };
        let (high, low) = (of(3.0), of(1.5));
        for (i, km) in km.into_iter().enumerate() {
            for (j, deg) in [0.0, 33.0, 71.0, 90.0, 217.3, 301.7]
                .into_iter()
                .enumerate()
            {
                let m = km * 1000.0;
                let to = [(m, m), (m, -m), (-m, m), (-m, 0.0)][(i + j + k) % 4];
                let at = format!("{kind:?} {deg} {to:?}");
                let (none, p) = posed(&high, deg, to);
                let e = refusal(&none, &p).unwrap_or_else(|| panic!("taken: {at}"));
                assert!(e.starts_with("dormer_too_high"), "{at}: {e}");
                let by: f64 = (e.split("stands ").nth(1).unwrap())
                    .split(' ')
                    .next()
                    .unwrap()
                    .parse()
                    .unwrap();
                assert!((by - 3.0).abs() < 0.02, "{at}: {e}");
                left_out +=
                    usize::from(tectora_core::edit::dormers::above_building(&p)[0].is_none());
                let (none, p) = posed(&low, deg, to);
                assert_eq!(refusal(&none, &p), None, "{at}");
            }
        }
    }
    // The calculation builds each where it stands (`own::far`); one it left out
    // would be judged by `edit::dormers::top_above`.
    assert_eq!(left_out, 0);
}

/// MATH-003: a stored one far out may be lowered, not raised.
#[test]
fn a_dormer_far_out_is_put_right_by_its_height() {
    let at = |eave: f64| {
        let d = default_params(DormerKind::Gable, Point2::new(4.0, 1.0), 0.0, eave);
        posed(&d, 33.0, (40_000.0, 40_000.0)).1
    };
    let stored = at(11.0);
    assert_eq!(refusal(&stored, &at(10.0)), None);
    let e = refusal(&stored, &at(12.0)).expect("refused");
    assert!(e.starts_with("dormer_too_high"), "{e}");
    let e = commands::check_dormer_edit(Some(&stored), &at(12.0), 0).unwrap_err();
    assert_eq!(e.code, "dormer_too_high");
}

/// MATH-005: 45 degrees, and as much more as the rounding of the front's ends
/// to millimetres turns it.
#[test]
fn a_dormer_may_be_turned_45_degrees_and_no_more_than_its_corners_round() {
    let turned = |deg: f64, width: f64, centre: f64| {
        let mut d = default_params(DormerKind::Gable, Point2::new(0.0, 0.0), 0.0, 6.0);
        d.width = width;
        d.angle = f64::to_radians(deg);
        let (sin, cos) = d.angle.sin_cos();
        let mm = |v: f64| (v * 1000.0).round() / 1000.0;
        d.start = Point2::new(mm(centre - cos * width / 2.0), mm(1.8 - sin * width / 2.0));
        let mut p = house();
        p.dormers.push(build_dormer(&d));
        for e in &mut p.dormers[0].edges {
            e.start = Point2::new(mm(e.start.x), mm(e.start.y));
        }
        let end = p.dormers[0].end;
        p.dormers[0].end = Point2::new(mm(end.x), mm(end.y));
        p
    };
    for width in [0.5, 1.5, 3.0] {
        for i in 0..40 {
            let centre = 5.0 + 0.0137 * f64::from(i);
            for sign in [1.0, -1.0] {
                let at = format!("{width} {centre} {sign}");
                assert_eq!(
                    refusal(&house(), &turned(sign * 45.0, width, centre)),
                    None,
                    "{at}"
                );
                let past = 45.0 + 0.4 / width;
                let e = refusal(&house(), &turned(sign * past, width, centre));
                let e = e.unwrap_or_else(|| panic!("taken: {at}"));
                assert!(e.starts_with("dormer_direction"), "{at}: {e}");
            }
        }
    }
}

/// The first number after `word` in `text`.
fn number(text: &str, word: &str) -> f64 {
    let rest = &text[text.find(word).unwrap_or_else(|| panic!("{word}: {text}")) + word.len()..];
    let n: String = rest
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    n.trim_end_matches('.').parse().unwrap()
}

/// MATH-005: a refusal never shows a value that is its bound.
#[test]
fn a_refusal_shows_a_value_past_its_bound() {
    for past in [0.0015, 0.004, 0.0049, 0.04, 0.3] {
        let mut d = default_params(DormerKind::Gable, Point2::new(4.0, 1.0), 0.0, 0.0);
        (d.width, d.pitch_deg, d.side_overhang) = (2.0, 45.0, 0.0);
        d.eave_height = ridge() + 1.0 + past;
        let mut p = house();
        p.dormers.push(build_dormer(&d));
        let e = refusal(&house(), &p).expect("refused");
        let (v, most) = (number(&e, "top stands"), number(&e, "at most"));
        assert!(v > most && (v - 2.0 - past).abs() < 6e-3, "{past}: {e}");
        let mut p = house();
        p.chimneys.push(chimney(4.7, 3.7, ridge() + 20.0 + past));
        let e = refusal(&house(), &p).expect("refused");
        let (v, most) = (number(&e, "m stands"), number(&e, "at most"));
        assert!(v > most && (v - 20.0 - past).abs() < 6e-3, "{past}: {e}");
    }
    let mut d = default_params(DormerKind::Gable, Point2::new(3.0, 0.5), 0.0, 6.5);
    d.width = 4.0;
    for deg in [45.04, 45.06, 45.4, 46.0] {
        d.angle = f64::to_radians(deg);
        let mut p = house();
        p.dormers.push(build_dormer(&d));
        let e = refusal(&house(), &p).expect("refused");
        assert!(e.starts_with("dormer_direction"), "{e}");
        let (v, most) = (number(&e, "is turned"), number(&e, "at most"));
        assert!(v > most && (v - deg).abs() < 0.06, "{deg}: {e}");
    }
}

/// CODE-004: 500 windows half over the eave go with their building, or are
/// refused one by one, for a small part of the work a write may take.
#[test]
fn five_hundred_windows_are_judged_within_the_work_bound() {
    let mut p = Project::new("Row");
    p.parts.push(building(200.0, 20.0));
    for i in 0..500 {
        p.windows.push(RoofWindow {
            x: 0.1 + f64::from(i) * 0.39,
            y: -0.8,
            width: 0.3,
            height: 0.8,
        });
    }
    let mut taken = p.clone();
    transform_part(&mut taken, 0, PlanMap::Move { dx: 1.0, dy: 0.0 }, 0);
    let mut one = p.clone();
    one.windows[499].y -= 0.1;
    // The last one stays behind: every other is compared before it.
    let mut left = taken.clone();
    left.windows[499].x += 0.05;
    for (name, after, code) in [
        ("all", &taken, None),
        ("one", &one, Some("object_off_roof")),
        ("left", &left, Some("object_off_roof")),
    ] {
        let judged = || tectora_core::edit::check_object_write(Some(&p), after);
        let (r, used) = tectora_core::work::bounded_by(tectora_core::work::LIMIT, judged);
        let said = r.unwrap_or_else(|_| panic!("{name}: too complex"));
        let e = said.err();
        assert_eq!(
            e.as_deref().and_then(|e| e.split(':').next()),
            code,
            "{name}"
        );
        assert!(used < tectora_core::work::LIMIT / 25, "{name}: {used}");
    }
}

/// OBJ-MATH-02: a chimney or an opening on a dormer's own roof has the pitch
/// and the slope area of that roof, 45 degrees, not of the house's 40 under
/// it, as the calculation deducts it: for a chimney of 0.3 x 0.3 m
/// 0.09 / cos 45. One beside the dormer keeps the house's.
#[test]
fn an_object_on_a_dormer_has_the_dormers_pitch_and_slope_area() {
    let small = |x: f64, y: f64| {
        let at = [(0.0, 0.0), (0.3, 0.0), (0.3, 0.3), (0.0, 0.3)];
        Chimney {
            corners: at.map(|(dx, dy)| Point2::new(x + dx, y + dy)).to_vec(),
            height: 9.0,
        }
    };
    let slope = |deg: f64| 0.09 / deg.to_radians().cos();
    let mut p = house();
    // Two of one size, so that neither is taken for the other.
    p.chimneys = vec![small(1.0, 1.8), small(3.5, 1.8)];
    p.roof_openings = vec![small(6.0, 1.8), small(8.0, 1.8)];
    let bare = facts(&p);
    p.dormers.push(build_dormer(&wide_dormer()));
    let built = facts(&p);
    let kinds = [
        (ItemKind::Chimney, &built.chimneys, &bare.chimneys, 1),
        (
            ItemKind::RoofOpening,
            &built.roof_openings,
            &bare.roof_openings,
            0,
        ),
    ];
    for (kind, now, before, on_dormer) in kinds {
        for index in 0..2 {
            let on = index == on_dormer;
            let pitch = if on { 45.0 } else { 40.0 };
            let f = now[index].clone().expect("on the roof");
            assert!((f.slope_area.unwrap() - slope(pitch)).abs() < 1e-6, "{f:?}");
            assert_eq!(f.on_dormer, on, "{f:?}");
            // Where it lies is still measured on the building's own roof.
            let b = before[index].clone().unwrap();
            assert_eq!((f.part, f.face, f.plan_area), (b.part, b.face, b.plan_area));
            // The editor's answer for one object and those of `calc`.
            let one = placement(&p, ItemRef { kind, index }).unwrap();
            // As entered, without the noise of the calculation, and marked
            // where it is not the pitch of the wall named beside it.
            assert_eq!(one.pitch_deg, pitch, "{one:?}");
            assert_eq!(one.on_dormer, on, "{one:?}");
            let all = placements(&p);
            let list = match kind {
                ItemKind::Chimney => all.chimneys,
                _ => all.roof_openings,
            };
            assert_eq!(list[index].as_ref().unwrap(), &one);
        }
    }
}
