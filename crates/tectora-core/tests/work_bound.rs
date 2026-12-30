//! The work bound of a whole-job calculation (audit HUNTIO-004): buildings
//! saved on top of each other, inside every count limit, kept a core busy
//! for minutes (25 copies 50 s, 200 never ended) in the app, the CLI and
//! the browser preview. Counted, not timed: these tests measure steps.

use tectora_core::geom::Point2;
use tectora_core::model::{DEFAULT_MATERIAL, EdgeDef, Project, RoofPart};
use tectora_core::work::{LIMIT, TooComplex, bounded_by};

mod support;

fn edge(x: f64, y: f64) -> EdgeDef {
    EdgeDef {
        start: Point2::new(x, y),
        pitch_deg: 35.0,
        eave_height: 3.0,
        overhang: 0.5,
        half_hip: None,
        breaks: Vec::new(),
        priority: 0,
        direction_rad: None,
        clad: false,
        roof_continues: false,
        source: None,
        material: DEFAULT_MATERIAL,
    }
}

/// `n` copies of a 10-wall round building, each turned 0.01 rad: a job
/// saved onto itself, or one MCP rotate with many copies.
fn stacked(n: usize) -> Project {
    let mut p = Project::new("stacked");
    for k in 0..n {
        let edges = (0..10)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / 10.0 + k as f64 * 0.01;
                edge(5.0 * a.cos(), 5.0 * a.sin())
            })
            .collect();
        p.parts.push(RoofPart::new(format!("P{k}"), edges));
    }
    p
}

/// `n` separate 10 x 8 m buildings in rows of 20 (a terraced estate).
fn separate(n: usize) -> Project {
    let mut p = Project::new("estate");
    for i in 0..n {
        let (x, y) = ((i % 20) as f64 * 15.0, (i / 20) as f64 * 12.0);
        let edges = [(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0)]
            .iter()
            .map(|&(dx, dy)| edge(x + dx, y + dy))
            .collect();
        p.parts.push(RoofPart::new(format!("P{i}"), edges));
    }
    p
}

#[test]
fn buildings_stacked_on_each_other_stop_at_the_bound_instead_of_running_for_minutes() {
    let p = stacked(50);
    p.check_limits().expect("inside every count limit");
    // With a small bound the calculation stops there: the joins count
    // their work, wherever it goes.
    let (r, used) = bounded_by(5_000_000, || tectora_core::calc::generate_project(&p).len());
    assert_eq!(r, Err(TooComplex));
    assert_eq!(used, 5_000_000);
}

/// A house 482 m long with `n` bays of 2 m before its front, 1 m deep, at
/// the house's eave height and flatter than it: the front of every bay meets
/// the house in a level valley (MODEL-013).
fn bays(n: usize) -> Project {
    let long = 4.0 * n as f64 + 2.0;
    let mut edges = Vec::new();
    for k in 0..n {
        let x = 4.0 * k as f64 + 2.0;
        edges.push(edge(x - 2.0, 1.0));
        for (x, y) in [(x, 1.0), (x, 0.0), (x + 2.0, 0.0)] {
            edges.push(EdgeDef {
                pitch_deg: 15.0,
                ..edge(x, y)
            });
        }
    }
    edges.push(edge(long - 2.0, 1.0));
    edges.extend([(long, 1.0), (long, 9.0), (0.0, 9.0)].map(|(x, y)| edge(x, y)));
    let mut p = Project::new("bays");
    p.parts.push(RoofPart::new("house", edges));
    p
}

/// INP-004: the planes under an overhang are looked for among the level
/// valleys of its eave height, and a house with nearly as many of them as
/// a part may have walls stops at the bound of Tectora's own core.
#[test]
fn a_house_of_level_valleys_stops_at_the_bound() {
    let p = bays(120);
    p.check_limits().expect("inside every count limit");
    let (r, used) = bounded_by(2_000_000, || tectora_core::calc::generate_project(&p).len());
    assert_eq!(r, Err(TooComplex));
    assert_eq!(used, 2_000_000);
}

#[test]
fn ordinary_jobs_stay_far_below_the_bound() {
    // A few stacked copies and a large estate calculate with a small part
    // of the bound, so no real job meets it.
    for p in [stacked(3), separate(200)] {
        p.check_limits().unwrap();
        let (r, used) = bounded_by(LIMIT, || tectora_core::calc::generate_project(&p).len());
        assert_eq!(r, Ok(p.parts.len()), "{}", p.name);
        assert!(used < LIMIT / 50, "{}: {used} steps", p.name);
    }
    for name in [
        "gable", "hip", "half-hip", "pyramid", "shed", "l-shape", "t-shape", "u-shape",
    ] {
        let p = tectora_core::examples::find(name).expect(name).project();
        let (r, used) = bounded_by(LIMIT, || tectora_core::calc::generate_project(&p).len());
        assert!(r.is_ok() && used < LIMIT / 250, "{name}: {used}");
    }
}

#[test]
fn the_app_commands_answer_too_complex_with_its_code() {
    // The bound of `commands`, lowered for this debug build; the other tests
    // here give their bound explicitly.
    // SAFETY: no other test of this binary reads or writes the environment.
    unsafe { std::env::set_var(tectora_core::work::LIMIT_ENV, "5000000") };
    let e = tectora_core::commands::calc(&stacked(50)).unwrap_err();
    assert_eq!(e.code, "too_complex", "{e}");
    assert!(e.detail.contains("too complex to calculate"), "{e}");
    // A nested guard does not swallow the stop into an empty roof.
    let e = tectora_core::commands::export_preview(
        &stacked(50),
        "x".into(),
        "01.01.2026 00:00".into(),
        &Default::default(),
    )
    .unwrap_err();
    assert_eq!(e.code, "too_complex", "{e}");
    // A small job still calculates under the same bound.
    assert!(tectora_core::commands::calc(&stacked(2)).is_ok());
}

/// The corners of `ring` turned by `deg` and stored to the millimetre.
fn stored(ring: &[(f64, f64)], deg: f64) -> Vec<tectora_roof::V2> {
    let (s, c) = deg.to_radians().sin_cos();
    let mm = |v: f64| (v * 1e3).round() / 1e3;
    (ring.iter())
        .map(|&(x, y)| tectora_roof::V2::new(mm(x * c - y * s), mm(x * s + y * c)))
        .collect()
}

/// INP-004, MODEL-026: as many walls as a job may have (2,000) are asked for
/// their whole centimetres in a small part of the bound. One outline of 499
/// teeth, each of its own length, comes back whole, so every corner is sought;
/// 200 buildings of ten walls on each other, no two turned alike, are asked one
/// by one.
#[test]
fn two_thousand_walls_go_to_their_whole_centimetres_far_below_the_bound() {
    thread_local! {
        static STEPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }
    let taken = |outlines: &[Vec<tectora_roof::V2>]| {
        assert_eq!(outlines.iter().map(Vec::len).sum::<usize>(), 2000);
        STEPS.with(|s| s.set(0));
        let count = |n: u64| STEPS.with(|s| s.set(s.get() + n));
        let out = tectora_roof::work::metered(count, || tectora_roof::straightened(outlines));
        (out, STEPS.with(std::cell::Cell::get))
    };
    let long = |k: u32| 5.0 + f64::from(k * 7 % 499) / 100.0;
    let mut teeth: Vec<(f64, f64)> = (0..499)
        .flat_map(|k| {
            let (x, y) = (f64::from(k), 5.0 + long(k));
            [(x, 5.0), (x, y), (x + 0.5, y), (x + 0.5, 5.0)]
        })
        .collect();
    teeth.extend([(498.5, 2.0), (499.0, 2.0), (499.0, 0.0), (0.0, 0.0)]);
    for deg in [7.0, 33.3] {
        let (out, used) = taken(&[stored(&teeth, deg)]);
        let out = out.expect("rounded").remove(0);
        for k in 1..499 {
            let tooth = (out[4 * k + 1] - out[4 * k]).len();
            let off = tooth - long(k as u32);
            assert!(off.abs() < 1e-9, "{deg}: tooth {k} is {off} m off");
        }
        assert!((2000..LIMIT / 50).contains(&used), "teeth {deg}: {used}");
    }
    let house = [
        (0.0, 0.0),
        (9.0, 0.0),
        (9.0, 2.0),
        (8.0, 2.0),
        (8.0, 3.0),
        (7.0, 3.0),
        (7.0, 5.0),
        (6.0, 5.0),
        (6.0, 7.0),
        (0.0, 7.0),
    ];
    let houses: Vec<_> = (0..200)
        .map(|k| stored(&house, 0.45 * (f64::from(k) + 0.5)))
        .collect();
    let (_, used) = taken(&houses);
    assert!((2000..LIMIT / 10).contains(&used), "houses: {used}");
}

/// The outlines of `m` houses of 9.51 by 7.52 m, one behind the other every 9 m
/// and 5 cm aside, turned by 33.3 degrees and stored to the millimetre: the
/// first third drawn 4 mm aside in both directions, the last 1.2 mm in one. So
/// they lie on two lattices, and no house of one joins the other.
fn two_lattices(m: usize) -> Vec<Vec<tectora_roof::V2>> {
    (0..m)
        .map(|k| {
            let (x, y) = match k {
                _ if k < m / 3 => (0.004, 0.004),
                _ if k + 1 == m => (0.0012, 0.0),
                _ => (0.0, 0.0),
            };
            let (x, y) = (x + 0.05 * k as f64, y + 9.0 * k as f64);
            let house = [(0.0, 0.0), (9.51, 0.0), (9.51, 7.52), (0.0, 7.52)];
            stored(&house.map(|(a, b)| (a + x, b + y)), 33.3)
        })
        .collect()
}

/// MODEL-026, its cost: a turned house of up to 8 walls takes 7,000 steps at the
/// most, and beyond that a drawing takes no more than eight for each pair of its
/// walls. As many houses as a job may have, turned one after the other and on two
/// lattices, keep to that: 200 times 7,000 and 8 for each of the 319,600 pairs of
/// 800 walls, 3.96 million.
#[test]
fn two_hundred_houses_on_two_lattices_are_straightened_in_eight_steps_a_pair_of_walls() {
    thread_local! {
        static STEPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }
    let count = |n: u64| STEPS.with(|s| s.set(s.get() + n));
    for m in [60, 100, 200] {
        STEPS.with(|s| s.set(0));
        let outlines = two_lattices(m);
        tectora_roof::work::metered(count, || tectora_roof::straighten(&outlines));
        let used = STEPS.with(std::cell::Cell::get);
        let (houses, walls) = (m as u64, 4 * m as u64);
        let most = 7_000 * houses + 8 * (walls * (walls - 1) / 2);
        assert!(used <= most, "{m} houses: {used} steps, {most} at the most");
    }
}

/// INP-004: the same 200 houses are a job inside every limit and have a roof.
#[test]
fn two_hundred_houses_on_two_lattices_have_a_roof() {
    let mut p = Project::new("two lattices");
    for (k, ring) in two_lattices(200).iter().enumerate() {
        let edges = ring.iter().map(|c| edge(c.x, c.y)).collect();
        p.parts.push(RoofPart::new(format!("P{k}"), edges));
    }
    p.check_limits().expect("inside every count limit");
    let (r, used) = bounded_by(LIMIT, || {
        let geos = tectora_core::calc::generate_project(&p);
        let roofs = geos
            .iter()
            .filter(|g| g.error.is_none() && !g.faces.is_empty());
        roofs.count()
    });
    assert_eq!(r, Ok(200), "{used} of {LIMIT} steps");
}

/// `n` combs of `teeth` teeth beside each other, `4 teeth + 4` walls each, turned
/// by the angle whose sine and cosine are given: every wall a multiple of 1.1 m,
/// 1.1 m between two combs, which the overhangs of 0.6 m close. The notches between
/// the teeth are 2.2 and 3.3 m deep by turns.
fn combs(n: usize, teeth: usize, (sin, cos): (f64, f64)) -> Project {
    let wide = 2.0 * teeth as f64 + 1.0;
    let mut comb = vec![(0.0, 0.0), (wide, 0.0)];
    for k in (0..=teeth).rev() {
        let x = 2.0 * k as f64;
        comb.extend([(x + 1.0, 5.0), (x, 5.0)]);
        if k > 0 {
            let y = 2.0 + (k % 2) as f64;
            comb.extend([(x, y), (x - 1.0, y)]);
        }
    }
    let mut p = Project::new("combs");
    for i in 0..n {
        let edges = comb.iter().map(|&(x, y)| {
            let (x, y) = (1.1 * (x + (wide + 1.0) * i as f64), 1.1 * y);
            EdgeDef {
                overhang: 0.6,
                ..edge(x * cos - y * sin, x * sin + y * cos)
            }
        });
        p.parts
            .push(RoofPart::new(format!("C{i}"), edges.collect()));
    }
    p
}

/// INP-004, MODEL-012: ten combs of 196 walls and fifteen of 128, each job inside
/// every limit, have their roofs along the axes and turned by exactly the angle of
/// 3-4-5, and the turn adds no more than a fiftieth of the bound, 5 million. The
/// roof is the same, so what it adds is the straightening of an exact drawing
/// alone, and that does not grow with what the roof takes. Before a drawing was
/// asked whether it had been turned by a hair it was 2.2 and 1.3 million on top of
/// 162.3 and 148.9 (c8f9ee0); to put all lines together a second time added about
/// as much as the whole roof and went past the bound.
#[test]
fn combs_turned_by_an_exact_angle_take_no_more_work_than_along_the_axes() {
    let mut wrong = Vec::new();
    for (n, teeth) in [(10, 48), (15, 31)] {
        let [along, turned] = [(0.0, 1.0), (0.6, 0.8)].map(|turn| {
            let p = combs(n, teeth, turn);
            p.check_limits().expect("inside every count limit");
            let (r, used) = bounded_by(LIMIT, || {
                let geos = tectora_core::calc::generate_project(&p);
                let roofs = geos
                    .iter()
                    .filter(|g| g.error.is_none() && !g.faces.is_empty());
                roofs.count()
            });
            (r, used)
        });
        assert_eq!(
            along.0,
            Ok(n),
            "{n} combs along the axes: {} steps",
            along.1
        );
        if turned.0 != Ok(n) || turned.1 > along.1 + LIMIT / 50 {
            wrong.push(format!("{n} combs: {turned:?} for {along:?}"));
        }
    }
    assert!(wrong.is_empty(), "roofs and steps, {}", wrong.join("; "));
}

/// `m` combs of `teeth` teeth of a metre in a row along the axes, 4 `teeth` walls
/// each, 1 m from the end of one to the next, which the overhangs of 0.6 m close.
/// Corner `at` of the first `askew` combs is `aside`.
fn row_of_combs(m: usize, teeth: usize, askew: usize, (at, aside): (usize, (f64, f64))) -> Project {
    let mut p = Project::new("row of combs");
    for k in 0..m {
        let from = 2.0 * (teeth * k) as f64;
        let mut comb = Vec::new();
        for j in 0..teeth {
            let x = from + 2.0 * j as f64;
            comb.extend([(x, 0.0), (x + 1.0, 0.0)]);
            if j + 1 < teeth {
                comb.extend([(x + 1.0, 0.57), (x + 2.0, 0.57)]);
            }
        }
        comb.extend([(from + 2.0 * teeth as f64 - 1.0, 3.0), (from, 3.0)]);
        if k < askew {
            comb[at].0 += aside.0;
            comb[at].1 += aside.1;
        }
        let edges = comb.iter().map(|&(x, y)| EdgeDef {
            overhang: 0.6,
            ..edge(x, y)
        });
        p.parts
            .push(RoofPart::new(format!("C{k}"), edges.collect()));
    }
    p
}

/// The buildings of `p`, a job inside every limit, that have a roof, and the steps
/// of the whole calculation.
fn roofs_and_steps(p: &Project) -> (Result<usize, TooComplex>, u64) {
    p.check_limits().expect("inside every count limit");
    bounded_by(LIMIT, || {
        let geos = tectora_core::calc::generate_project(p);
        let roofs = geos
            .iter()
            .filter(|g| g.error.is_none() && !g.faces.is_empty());
        roofs.count()
    })
}

/// INP-004, MODEL-026: combs in a row, one corner of the first a millimetre aside in
/// x or in y, are a job of 1,800 walls inside every limit and have their roofs. The
/// work is no more than it was before an exact drawing with a wall askew was asked
/// for its whole centimetres (c8f9ee0, `before`), and no more than twice what was
/// measured once the search for the nearest lines kept what it had asked (011f114c,
/// `measured`): 6 to 9 % of the bound, so the old cost, 72 to 77 % of it, fails.
#[test]
fn a_row_of_combs_with_a_corner_a_millimetre_aside_has_a_roof() {
    let (in_x, in_y) = ((2, (0.001, 0.0)), (0, (0.0, 0.001)));
    let mut wrong = Vec::new();
    for (m, teeth, corner, before, measured) in [
        (18, 25, in_x, 179_699_698, 16_304_831),
        (18, 25, in_y, 182_492_106, 14_869_105),
        (9, 50, in_x, 191_126_072, 23_181_381),
        (9, 50, in_y, 192_206_123, 21_538_426),
    ] {
        let (r, used) = roofs_and_steps(&row_of_combs(m, teeth, 1, corner));
        let most = before.min(2 * measured);
        if r != Ok(m) || used > most {
            let at = corner.0;
            wrong.push(format!(
                "{m} combs of {teeth} teeth, corner {at}: {r:?}, {used} steps for {most}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("; "));
}

/// INP-004, MODEL-026: the dearest row of such combs found for the whole calculation
/// (review finding MATH-N02), 8 of 248 walls with the first corner of every one two
/// micrometres aside in y, has its roofs too. It took 95,048,402 steps, 38 % of the
/// bound; 130 million leaves it about a third more and stays well under the 250.
#[test]
fn a_row_of_combs_with_every_first_corner_two_micrometres_aside_has_a_roof() {
    let (r, used) = roofs_and_steps(&row_of_combs(8, 62, 8, (0, (0.0, 2e-6))));
    assert_eq!(r, Ok(8), "{used} of {LIMIT} steps");
    assert!(used <= 130_000_000, "{used} steps");
}
