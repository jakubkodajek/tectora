//! `MODEL-012`, `MODEL-010`: a house turned as the tools turn it, its corners
//! rounded to millimetres, has the roof it has as drawn. The rounding moves a
//! line by its millimetres and never names it anew, drops a piece of an
//! overhang or leaves the house without roof (review round 3, R3-WALL-03 and
//! R3-WALL-04).

use std::collections::BTreeMap;

use tectora_core::Project;
use tectora_core::calc::generate_project;
use tectora_core::edit::arcs::round_corner;
use tectora_core::edit::plain_edge;
use tectora_core::examples::EXAMPLES;
use tectora_core::geom::Point2;
use tectora_core::model::{HalfHip, RoofPart};
use tectora_core::quantities::dacad_line_totals_of;

type Outline = [(f64, f64)];

fn building(points: &Outline, pitch: f64, overhang: f64) -> RoofPart {
    let wall = |&(x, y): &(f64, f64)| plain_edge(Point2::new(x, y), pitch, 3.0, overhang);
    RoofPart::new("House", points.iter().map(wall).collect())
}

fn job(parts: Vec<RoofPart>) -> Project {
    let mut p = Project::new("Job");
    p.parts = parts;
    p
}

/// `p` mirrored or not and turned by `deg` round the origin, its corners to
/// millimetres where `rounded`.
fn posed(p: &Project, deg: f64, mirrored: bool, rounded: bool) -> Project {
    let (s, c) = deg.to_radians().sin_cos();
    let to = |v: f64| {
        if rounded {
            (v * 1000.0).round() / 1000.0
        } else {
            v
        }
    };
    let mut p = p.clone();
    for part in &mut p.parts {
        if mirrored {
            // Wall `i` runs from corner `i`: backwards, from the one after.
            let starts: Vec<Point2> = part.edges.iter().map(|e| e.start).collect();
            let n = starts.len();
            for (i, e) in part.edges.iter_mut().enumerate() {
                let q = starts[(i + 1) % n];
                e.start = Point2::new(-q.x, q.y);
            }
            part.edges.reverse();
        }
        for e in &mut part.edges {
            let Point2 { x, y } = e.start;
            e.start = Point2::new(to(x * c - y * s), to(x * s + y * c));
        }
    }
    p
}

struct Figures {
    area: f64,
    lines: BTreeMap<String, f64>,
}

fn figures(p: &Project) -> Result<Figures, String> {
    let geos = generate_project(p);
    if let Some(e) = geos.iter().find_map(|g| g.error.as_ref()) {
        return Err(format!("{e:?}"));
    }
    Ok(Figures {
        area: geos.iter().flat_map(|g| &g.faces).map(|f| f.area).sum(),
        lines: (dacad_line_totals_of(&geos, p).into_iter())
            .map(|(code, length)| (code.to_string(), length))
            .collect(),
    })
}

/// `p` has in every fifth degree and in either hand the lines it has as
/// drawn: to 1e-6 turned exactly, to `off` with corners to millimetres, and
/// an area as near.
fn alike(name: &str, p: &Project, off: f64) {
    let want = figures(p).unwrap_or_else(|e| panic!("{name}: {e}"));
    for step in 0..72 {
        // Not on whole degrees, where rounding may hit a corner exactly.
        let deg = 5.0 * f64::from(step) + if step % 9 == 0 { 0.0 } else { 0.37 };
        for (mirrored, rounded) in [(false, false), (true, false), (false, true), (true, true)] {
            let what = format!("{name}, {deg} deg, mirrored {mirrored}, rounded {rounded}");
            let got = figures(&posed(p, deg, mirrored, rounded))
                .unwrap_or_else(|e| panic!("{what}: {e}"));
            let within = if rounded { off } else { 1e-6 };
            let code = |c: &str| match (mirrored, c) {
                (true, "OL") => "OR".to_string(),
                (true, "OR") => "OL".to_string(),
                _ => c.to_string(),
            };
            let lines: BTreeMap<String, f64> =
                (got.lines.iter()).map(|(c, l)| (code(c), *l)).collect();
            let codes = |l: &BTreeMap<String, f64>| l.keys().cloned().collect::<Vec<_>>();
            assert_eq!(codes(&lines), codes(&want.lines), "{what}");
            for (c, l) in &want.lines {
                assert!(
                    (lines[c] - l).abs() <= within,
                    "{what}: {c} {} {l}",
                    lines[c]
                );
            }
            let by = (got.area - want.area).abs();
            assert!(
                by <= 10.0 * within,
                "{what}: {} for {}",
                got.area,
                want.area
            );
        }
    }
}

fn gables(part: &mut RoofPart, walls: &[usize]) {
    for &w in walls {
        part.edges[w].pitch_deg = 90.0;
    }
}

const RECT: [(f64, f64); 4] = [(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)];

/// R3-WALL-03: a plain gable or shed house has left and right verges, not
/// oblique ones, however it is turned, and so has every example.
#[test]
fn a_turned_house_has_the_lines_it_has_as_drawn() {
    for ex in EXAMPLES {
        alike(ex.id, &ex.project(), 0.02);
    }
    for (w, d) in [(12.0, 8.0), (3.0, 2.5), (1.5, 1.0), (40.0, 20.0)] {
        let rect = [(0.0, 0.0), (w, 0.0), (w, d), (0.0, d)];
        for (name, pitch, walls) in [
            ("gable", 35.0, &[1, 3][..]),
            ("shed", 15.0, &[1, 2, 3][..]),
            ("hip", 35.0, &[][..]),
        ] {
            let mut part = building(&rect, pitch, 0.5);
            gables(&mut part, walls);
            alike(&format!("{name} {w} x {d}"), &job(vec![part]), 0.02);
        }
    }
}

/// MODEL-010: a verge 5 mm per metre off square is a left or right one, one
/// farther off is oblique, in every pose.
#[test]
fn a_verge_is_oblique_from_five_millimetres_a_metre_on() {
    for (skew, oblique) in [(0.03, false), (0.039, false), (0.041, true), (0.5, true)] {
        let mut part = building(
            &[(0.0, 0.0), (12.0, 0.0), (12.0 + skew, 8.0), (0.0, 8.0)],
            35.0,
            0.5,
        );
        gables(&mut part, &[1, 3]);
        for deg in [0.0, 21.0, 45.0, 117.3, 200.0] {
            let f = figures(&posed(&job(vec![part.clone()]), deg, false, false)).unwrap();
            assert_eq!(
                f.lines.contains_key("OS"),
                oblique,
                "{skew} m, {deg}: {:?}",
                f.lines
            );
        }
    }
}

/// R3-WALL-04 (1), MODEL-017: in front of a gable the plane of a slanted eave
/// wall beside it is the roof to the end of the gable's overhang. Its wall
/// line, gone on with over the overhang, had cut a triangle off (5.08 by
/// 0.5 m here), in all but a few poses, where the house has a half-hip
/// anywhere.
#[test]
fn a_slanted_wall_beside_a_gable_roofs_its_whole_overhang() {
    let half_hip = Some(HalfHip {
        height: 5.5,
        pitch_deg: 50.0,
    });
    let house = |halves: &[usize]| {
        let mut part = building(&RECT, 40.0, 0.5);
        gables(&mut part, &[1, 3]);
        for &w in halves {
            part.edges[w].half_hip = half_hip.clone();
        }
        round_corner(&mut part, 1, 1.0, None).unwrap();
        job(vec![part])
    };
    // The arc's last wall closes the roof at 3.56 m, below the half-hip of
    // the gable beside it, which is then a gable: only the other counts.
    let plain = figures(&house(&[])).unwrap();
    let beside = figures(&house(&[1])).unwrap();
    assert!((plain.area - beside.area).abs() < 1e-6, "{}", beside.area);
    let other = figures(&house(&[3])).unwrap();
    let both = figures(&house(&[1, 3])).unwrap();
    assert!((other.area - both.area).abs() < 1e-6, "{}", both.area);
    // At one pitch the area is the plan of the eave outline over its cosine:
    // the 13 x 9 m without the corner the arc's eave lines cut off.
    let part = &house(&[]).parts[0];
    let corners = part.outline();
    let n = corners.len();
    let line = |i: usize| {
        let (a, b) = (corners[i % n], corners[(i + 1) % n]);
        let l = a.distance(b);
        let (nx, ny) = ((b.y - a.y) / l, (a.x - b.x) / l);
        (nx, ny, nx * a.x + ny * a.y + 0.5)
    };
    let eaves: Vec<(f64, f64)> = (0..n)
        .map(|i| {
            let ((a, b, c), (d, e, f)) = (line(i + n - 1), line(i));
            let det = a * e - b * d;
            ((c * e - b * f) / det, (a * f - c * d) / det)
        })
        .collect();
    let twice: f64 = (0..n)
        .map(|i| {
            let (p, q) = (eaves[i], eaves[(i + 1) % n]);
            p.0 * q.1 - q.0 * p.1
        })
        .sum();
    let want = twice / 2.0 / 40f64.to_radians().cos();
    assert!((plain.area - want).abs() < 1e-6, "{} {want}", plain.area);
    // The half-hip leaves the plan and is steeper: more, by hand its
    // triangle of 50 degrees for that of 40.
    let t = |deg: f64| deg.to_radians().tan();
    let half_width = 4.5 - 2.5 / t(40.0);
    let depth = half_width * t(40.0) / t(50.0);
    let triangle = half_width * depth;
    let cos = |deg: f64| deg.to_radians().cos();
    let want = want + triangle * (1.0 / cos(50.0) - 1.0 / cos(40.0));
    assert!((both.area - want).abs() < 1e-6, "{} {want}", both.area);
    alike("half-hip with an arc", &house(&[1, 3]), 0.06);
}

/// R3-WALL-04 (2), MODEL-002: a bay with sides of 45 degrees pushed in by a
/// metre. The overhangs of its two spurs just meet over the recess, so one
/// pose leaves a gap and the next closes a courtyard, which had no roof. The
/// eave outline is 13 x 9 m without the triangle behind the point.
#[test]
fn a_recess_whose_overhangs_close_its_mouth_is_roofed_round() {
    let w = 0.5f64.sqrt();
    let recess = |apart: f64| {
        let mut points = vec![
            (0.0, 0.0),
            (4.0, 0.0),
            (3.0 + w, 1.0 - w),
            (6.0 + w, 1.0 - w),
            (5.0 + 2.0 * w, 0.0),
            (12.0, 0.0),
            (12.0, 8.0),
            (0.0, 8.0),
        ];
        for p in &mut points[3..7] {
            p.0 += apart;
        }
        job(vec![building(&points, 35.0, 0.5)])
    };
    let deep = 1.0 - w;
    let area = |wide: f64, hole: f64| (wide * 9.0 - hole) / 35f64.to_radians().cos();
    let p = recess(0.0);
    let got = figures(&p).unwrap().area;
    assert!((got - area(13.0, deep * deep)).abs() < 1e-6, "{got}");
    for closer in [1e-4, 1e-3, 0.01, 0.1] {
        // The sides meet `closer / 2` further in.
        let left = deep - closer / 2.0;
        let got = figures(&recess(-closer)).unwrap().area;
        let want = area(13.0 - closer, left * left);
        assert!((got - want).abs() < 1e-6, "{closer}: {got} {want}");
    }
    // Overhangs that go well past each other over the mouth.
    for overhang in [0.55, 0.6, 0.8, 1.0, 1.5] {
        let mut p = recess(0.0);
        p.parts[0]
            .edges
            .iter_mut()
            .for_each(|e| e.overhang = overhang);
        let got = figures(&p).unwrap().area;
        // Half the mouth, the point behind it moved in by the overhang.
        let half = 0.5 + w + deep - overhang - overhang * 2f64.sqrt();
        let plan = (12.0 + 2.0 * overhang) * (8.0 + 2.0 * overhang) - half.max(0.0).powi(2);
        let want = plan / 35f64.to_radians().cos();
        assert!((got - want).abs() < 1e-6, "{overhang}: {got} {want}");
    }
    alike("bay pushed in", &p, 0.02);
}

/// R3-WALL-04 (4), MODEL-002: a courtyard drawn with a slit the overhangs
/// close and one slanted wall. Its corner reaches the roof's front where that
/// has a side: the two are one front from there on. The eave outline is 21 m
/// square without the triangle left of the courtyard.
#[test]
fn a_courtyard_with_a_slanted_wall_is_roofed_round() {
    for (x, y) in [
        (8.0f64, 8.0f64),
        (8.0, 8.01),
        (8.0, 7.0),
        (8.0, 6.0),
        (7.0, 8.0),
        (5.5, 6.5),
    ] {
        let points = [
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 20.0),
            (0.0, 20.0),
            (0.0, 10.2),
            (6.0, 10.2),
            (6.0, 6.0 + y),
            (6.0 + x, 6.0),
            (6.0, 6.0),
            (6.0, 10.0),
            (0.0, 10.0),
        ];
        for overhang in [0.5, 0.3] {
            let p = job(vec![building(&points, 35.0, overhang)]);
            let got = figures(&p).unwrap().area;
            // Moved in all round by the overhang, a triangle is one of its
            // shape: smaller as its inradius is.
            let r = x * y / (x + y + x.hypot(y));
            let hole = x * y / 2.0 * ((r - overhang) / r).powi(2);
            let want = ((20.0 + 2.0 * overhang).powi(2) - hole) / 35f64.to_radians().cos();
            assert!(
                (got - want).abs() < 1e-6,
                "{x} {y} {overhang}: {got} {want}"
            );
            alike(&format!("courtyard {x} {y}"), &p, 0.02);
        }
    }
}

/// R3-WALL-04 (3), MODEL-026: two buildings drawn with one corner have one
/// corner, also where the one's walls there lie on lines of the drawing and
/// one of the other's is askew.
#[test]
fn two_buildings_that_share_a_corner_share_it_in_every_pose() {
    let mut house = building(
        &[(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 7.0)],
        35.0,
        0.5,
    );
    gables(&mut house, &[1, 3]);
    let wing = building(
        &[(12.0, 8.0), (18.0, 8.0), (18.0, 13.0), (12.0, 13.0)],
        35.0,
        0.5,
    );
    alike("one corner", &job(vec![house.clone(), wing.clone()]), 0.02);
    alike("the other way round", &job(vec![wing, house]), 0.02);
}

fn rect(x: f64, y: f64, w: f64, d: f64) -> [(f64, f64); 4] {
    [(x, y), (x + w, y), (x + w, y + d), (x, y + d)]
}

/// MODEL-018, MODEL-026: a garage beside a house, their fronts in one line, all
/// eaves level. The garage's hipped side touches the house's front plane along
/// its hip only, so its eave runs on under the house's verge, and the
/// corner the two fronts share is one plane. Rounded corners made the
/// two overhangs cross by a millimetre, and 2.3 m2 and 4.8 m of eave went.
#[test]
fn a_garage_beside_a_house_keeps_its_eave_in_every_pose() {
    for (gap, overhang) in [(1.2, 0.8), (1.5, 1.0), (1.0, 0.6)] {
        let mut house = building(&RECT, 40.0, overhang);
        gables(&mut house, &[1, 3]);
        let garage = building(&rect(12.0 + gap, 0.0, 5.8, 4.0), 40.0, overhang);
        let p = job(vec![house, garage]);
        let o = 2.0 * overhang;
        // The overhangs lie over each other by `o - gap`; what of it is one
        // plane is half its square.
        let twice = (o - gap).powi(2) / 2.0;
        let plan = (12.0 + o) * (8.0 + o) + (5.8 + o) * (4.0 + o) - twice;
        let want = plan / 40f64.to_radians().cos();
        let got = figures(&p).unwrap().area;
        assert!((got - want).abs() < 1e-6, "{gap}: {got} {want}");
        alike(&format!("garage {gap} m beside"), &p, 0.03);
    }
}

/// MODEL-018: an eave that comes to the wall of a building standing above it is
/// a rear abutment, also where it ends up to 5 mm short of that wall.
#[test]
fn an_eave_on_the_wall_of_a_higher_building_is_an_abutment_in_every_pose() {
    let pair = |gap: f64| {
        let house = building(&RECT, 35.0, 0.5);
        let mut tower = building(&rect(12.0 + gap, 2.0, 4.0, 3.0), 35.0, 0.5);
        tower.edges.iter_mut().for_each(|e| e.eave_height = 3.5);
        job(vec![house, tower])
    };
    for (gap, on) in [(0.5, 3.0), (0.504, 3.0), (0.506, 0.0)] {
        let lines = figures(&pair(gap)).unwrap().lines;
        let length = lines.get("WH").copied().unwrap_or(0.0);
        assert!((length - on).abs() < 1e-6, "{gap}: {lines:?}");
    }
    alike("eave on a wall", &pair(0.5), 0.03);
}

/// MODEL-018: where the roof that starts from a wall meets the one that ends on
/// it no wall shows: a gutter, also a millimetre either way.
#[test]
fn a_gutter_on_a_wall_is_a_gutter_in_every_pose() {
    let pair = |gap: f64| {
        let house = building(&RECT, 40.0, 0.8);
        let wing = building(&rect(12.0 + gap, 1.0, 8.0, 3.2), 40.0, 0.2);
        job(vec![house, wing])
    };
    for gap in [0.596, 0.599, 0.6, 0.601, 0.604] {
        let f = figures(&pair(gap)).unwrap();
        assert!((f.lines["S"] - 3.2).abs() < 0.011, "{gap}: {:?}", f.lines);
        assert!((f.area - 208.92).abs() < 0.02, "{gap}: {}", f.area);
    }
    alike("gutter on a wall", &pair(0.6), 0.03);
    // The house's own eave on the garage's wall, whose roof comes over it
    // 3.5 mm higher, level with it or 6.5 mm lower.
    for (eave, gutter) in [(2.5, true), (2.4965, true), (2.49, false)] {
        let house = building(&RECT, 40.0, 0.6);
        let mut garage = building(&rect(12.6, 0.0, 5.0, 4.5), 40.0, 0.6);
        garage.edges.iter_mut().for_each(|e| e.eave_height = eave);
        let p = job(vec![house, garage]);
        let lines = figures(&p).unwrap().lines;
        let want = if gutter { 4.5 } else { 0.0 };
        let got = lines.get("S").copied().unwrap_or(0.0);
        assert!((got - want).abs() < 1e-6, "{eave}: {lines:?}");
        alike(&format!("garage from {eave} m"), &p, 0.03);
    }
}

/// MODEL-018: two buildings that share a corner have one roof however the last
/// millimetres of the corner are drawn.
#[test]
fn a_shared_corner_drawn_a_millimetre_off_has_the_same_roof() {
    let area = |dx: f64, dy: f64| {
        let mut house = building(&RECT, 35.0, 0.5);
        gables(&mut house, &[1, 3]);
        let wing = building(&rect(12.0 + dx, 8.0 + dy, 6.0, 5.0), 35.0, 0.5);
        figures(&job(vec![house, wing])).unwrap().area
    };
    let drawn = area(0.0, 0.0);
    for by in [0.0003, 0.001, 0.004] {
        for (dx, dy) in [(by, 0.0), (0.0, by), (by, by), (-by, 0.0), (0.0, -by)] {
            let got = area(dx, dy);
            assert!((got - drawn).abs() < 0.02, "{dx} {dy}: {got} {drawn}");
        }
    }
}

/// MODEL-002, MODEL-026: a courtyard whose corner lies on the corner of its slit
/// touches itself in more than one point: no roof, in every pose.
#[test]
fn a_courtyard_that_touches_its_slit_has_no_roof_in_any_pose() {
    let points = [
        (0.0, 0.0),
        (20.0, 0.0),
        (20.0, 20.0),
        (0.0, 20.0),
        (0.0, 10.1),
        (6.0, 10.1),
        (6.0, 10.0),
        (14.5, 6.0),
        (6.0, 6.0),
        (6.0, 10.0),
        (0.0, 10.0),
    ];
    let p = job(vec![building(&points, 50.0, 0.5)]);
    for step in 0..72 {
        let deg = 5.0 * f64::from(step) + if step % 9 == 0 { 0.0 } else { 0.37 };
        for (mirrored, rounded) in [(false, false), (false, true), (true, true)] {
            let got = figures(&posed(&p, deg, mirrored, rounded)).map(|f| f.area);
            assert!(got.is_err(), "{deg}, {mirrored}, {rounded}: {got:?}");
        }
    }
}

/// MODEL-018: a hipped wing a few millimetres off a house's wall meets it in one
/// gutter halfway between the walls, whatever the gap and also where the wing
/// is flush with the house's gable, whose verge only touches it (review
/// nonsense-102c, MATH-001).
#[test]
fn walls_millimetres_apart_have_one_gutter_between_them_in_every_pose() {
    let hipped = |gap: f64| {
        let house = building(&rect(0.0, 0.0, 14.0, 8.0), 25.0, 0.8);
        let wing = building(&rect(14.0 + gap, 1.0, 6.0, 3.0), 25.0, 0.8);
        job(vec![house, wing])
    };
    let flush = |gap: f64| {
        let mut house = building(&rect(0.0, 0.0, 14.0, 8.0), 25.0, 0.8);
        gables(&mut house, &[1, 3]);
        let wing = building(&rect(0.0, 8.0 + gap, 6.0, 3.0), 25.0, 0.8);
        job(vec![house, wing])
    };
    for gap in [0.0055, 0.008, 0.011, 0.013, 0.02] {
        for (p, wall, along) in [(hipped(gap), 3.0, 4.6), (flush(gap), 6.0, 7.6)] {
            let f = figures(&p).unwrap();
            // The two outlines with their overhangs, the plan they share once.
            let plan = 15.6 * 9.6 + 7.6 * 4.6 - (1.6 - gap) * along;
            let want = plan / 25f64.to_radians().cos();
            assert!((f.area - want).abs() < 0.01, "{gap}: {} {want}", f.area);
            let gutter = f.lines.get("S").copied().unwrap_or(0.0);
            assert!((gutter - wall - gap).abs() < 0.005, "{gap}: {:?}", f.lines);
            for code in ["WH", "WS"] {
                assert!(!f.lines.contains_key(code), "{gap}: {:?}", f.lines);
            }
        }
    }
    for gap in [0.008, 0.011] {
        alike(&format!("wing {gap} m beside"), &hipped(gap), 0.03);
        alike(&format!("flush wing {gap} m behind"), &flush(gap), 0.03);
    }
}

/// MODEL-018: two gable houses in one line, the second a little askew, have the
/// roof and the lines they have in line: where their planes are nowhere more
/// than 5 mm apart they are one surface and counted once, crossing or not
/// (review nonsense-102c, MATH-002).
#[test]
fn a_front_drawn_a_little_askew_is_counted_once_in_every_pose() {
    // Both from the front wall's line on, or from the back wall's.
    struct Pair {
        pitch: f64,
        overhang: f64,
        gap: f64,
        first: (f64, f64),
        second: (f64, f64),
        back: f64,
        /// The plan as in line: both outlines, less what they share once and
        /// what of the lower roof lies inside the other's walls.
        plan: f64,
    }
    let pairs = [
        Pair {
            pitch: 40.0,
            overhang: 0.8,
            gap: 0.6,
            first: (12.0, 8.0),
            second: (6.0, 5.0),
            back: 0.0,
            // One plane over 1.0 x 3.3 m; the back plane 0.2 m into the walls.
            plan: 13.6 * 9.6 + 7.6 * 6.6 - 1.0 * 3.3 - 0.2 * 3.3,
        },
        // The wing's walls on the house's, and drawn a metre into it.
        Pair {
            pitch: 40.0,
            overhang: 0.8,
            gap: 0.0,
            first: (12.0, 8.0),
            second: (6.0, 5.0),
            back: 0.0,
            plan: 13.6 * 9.6 + 7.6 * 6.6 - 1.6 * 3.3 - 0.8 * 3.3,
        },
        Pair {
            pitch: 40.0,
            overhang: 0.8,
            gap: -1.0,
            first: (12.0, 8.0),
            second: (6.0, 5.0),
            back: 0.0,
            plan: 13.6 * 9.6 + 7.6 * 6.6 - 2.6 * 3.3 - 1.8 * 3.3,
        },
        Pair {
            pitch: 40.0,
            overhang: 0.8,
            gap: 1.0,
            first: (12.0, 8.0),
            second: (10.0, 8.0),
            back: 0.0,
            // One roof over 0.6 x 9.6 m.
            plan: 13.6 * 9.6 + 11.6 * 9.6 - 0.6 * 9.6,
        },
        Pair {
            pitch: 40.0,
            overhang: 1.0,
            gap: 0.2,
            first: (12.0, 8.0),
            second: (10.0, 8.0),
            back: 0.0,
            plan: 14.0 * 10.0 + 12.0 * 10.0 - 1.8 * 10.0,
        },
        Pair {
            pitch: 30.0,
            overhang: 1.0,
            gap: 0.3,
            first: (14.0, 7.0),
            second: (5.8, 6.2),
            back: 0.8,
            // One plane over 1.7 x 4.1 m; the front plane 0.7 m into the walls.
            plan: 16.0 * 9.0 + 7.8 * 8.2 - 1.7 * 4.1 - 0.7 * 3.9,
        },
    ];
    for q in &pairs {
        let pair = |deg: f64| {
            let (s, c) = deg.to_radians().sin_cos();
            let (x, y) = (q.first.0 + q.gap, q.back);
            let mut first = building(&rect(0.0, 0.0, q.first.0, q.first.1), q.pitch, q.overhang);
            let turned = rect(0.0, 0.0, q.second.0, q.second.1)
                .map(|(u, v)| (x + u * c - v * s, y + u * s + v * c));
            let mut second = building(&turned, q.pitch, q.overhang);
            gables(&mut first, &[1, 3]);
            gables(&mut second, &[1, 3]);
            job(vec![first, second])
        };
        let straight = figures(&pair(0.0)).unwrap();
        let want = q.plan / q.pitch.to_radians().cos();
        let name = format!("{} m, {} m apart", q.overhang, q.gap);
        assert!(
            (straight.area - want).abs() < 1e-6,
            "{name}: {} {want}",
            straight.area
        );
        for deg in [0.03, -0.03, 0.1, -0.1] {
            let f = figures(&pair(deg)).unwrap();
            assert!(
                (f.area - want).abs() < 0.12,
                "{name}, {deg}: {} {want}",
                f.area
            );
            assert!(
                f.lines.keys().eq(straight.lines.keys()),
                "{name}, {deg}: {:?}",
                f.lines
            );
            for (code, l) in &straight.lines {
                assert!(
                    (f.lines[code] - l).abs() < 0.05,
                    "{name}, {deg}: {code} {} {l}",
                    f.lines[code]
                );
            }
        }
        alike(&format!("{name}, askew"), &pair(0.1), 0.03);
    }
}

/// MODEL-013: two walls are in line up to 1 cm apart, and a step of exactly
/// 1 cm lies on that limit. It is on the one side of it in every pose: turned
/// by any tenth of a degree, moved to the edge of the plan, or stored to the
/// millimetre and put back on its whole centimetres (MODEL-026), whatever last
/// digits the arithmetic leaves. A step of 11 mm is on the other.
///
/// Asked of a front in two pieces, which are no parallel planes, and of the T
/// house, whose wing (5 m) is shorter than the two pieces of front beside it
/// (5 m each) only where they are one line.
#[test]
fn a_step_of_one_centimetre_is_on_one_side_of_the_limit_in_every_pose() {
    use tectora_core::check::{parallel_planes, wing_planes};
    use tectora_roof::{V2, straightened};
    let front = |step: f64| {
        let mut part = building(
            &[
                (0.0, 0.0),
                (6.0, 0.0),
                (6.0, step),
                (12.0, step),
                (12.0, 8.0),
                (0.0, 8.0),
            ],
            40.0,
            0.5,
        );
        gables(&mut part, &[1, 3, 5]);
        part
    };
    let wing = |step: f64| {
        let mut part = building(
            &[
                (5.0, 0.0),
                (10.0, 0.0),
                (10.0, 2.5 + step),
                (15.0, 2.5 + step),
                (15.0, 7.5),
                (0.0, 7.5),
                (0.0, 2.5),
                (5.0, 2.5),
            ],
            40.0,
            0.5,
        );
        gables(&mut part, &[1, 3, 5, 7]);
        part
    };
    let put_back = |p: &Project| {
        let mut p = p.clone();
        let drawn: Vec<V2> = (p.parts[0].edges.iter())
            .map(|e| V2::new(e.start.x, e.start.y))
            .collect();
        if let Some(out) = straightened(&[drawn]) {
            for (e, c) in p.parts[0].edges.iter_mut().zip(&out[0]) {
                e.start = Point2::new(c.x, c.y);
            }
        }
        p
    };
    let mut asked = 0;
    for (step, in_line) in [(0.01, true), (-0.01, true), (0.011, false), (-0.011, false)] {
        for tenth in 0..3600 {
            let deg = f64::from(tenth) / 10.0;
            for (dx, dy) in [(0.0, 0.0), (0.3, 1e3 / 7.0), (-9.9e5, 9.9e5)] {
                for stored in [false, true] {
                    // Only whole centimetres are given back.
                    if stored && (!in_line || dx < -1.0) {
                        continue;
                    }
                    let what = format!("{step} at {deg}, {dx} {dy}, stored {stored}");
                    let pose = |part: RoofPart| {
                        let mut p = posed(&job(vec![part]), deg, false, stored);
                        if stored {
                            p = put_back(&p);
                        }
                        for e in &mut p.parts[0].edges {
                            e.start = Point2::new(e.start.x + dx, e.start.y + dy);
                        }
                        p.parts.remove(0)
                    };
                    let pairs = parallel_planes(&pose(front(step))).len();
                    assert_eq!(pairs, usize::from(!in_line), "{what}: parallel planes");
                    // The wing before each piece of the front, or before none.
                    let pairs = wing_planes(&pose(wing(step))).len();
                    assert_eq!(pairs, if in_line { 2 } else { 0 }, "{what}: wing");
                    asked += 1;
                }
            }
        }
    }
    assert_eq!(asked, 3600 * (2 * 5 + 2 * 3));
}
