//! The object rules of `INP-007` against the calculation: over the example
//! roofs and joined buildings, with dormers of every kind and chimneys put
//! anywhere on them, good and bad ones, what the rules say of a height, a
//! buried front and a direction is what the calculation builds, and a job
//! that holds such an object keeps it when its building is moved, turned,
//! mirrored or copied.

use std::collections::BTreeMap;

use tectora_core::calc::generate_project;
use tectora_core::check::WarningKind;
use tectora_core::edit::dormers::{
    DORMER_KINDS, DormerKind, DormerParams, above_building, build_dormer, check_edit, default_eave,
    default_front_pitch, default_params, fit_half_hip, nearest_wall_angle,
};
use tectora_core::edit::position::bare_roof;
use tectora_core::edit::probe::host_height_at;
use tectora_core::edit::transform::{PlanMap, transform_part};
use tectora_core::edit::{plain_edge, values};
use tectora_core::geom::Point2;
use tectora_core::model::{Chimney, Project, RoofPart};

/// Numbers from 0 to 1, the same in every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn between(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.roll()
    }

    fn of<T: Copy>(&mut self, list: &[T]) -> T {
        list[(self.roll() * list.len() as f64) as usize]
    }
}

fn mm(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn building(x: f64, y: f64, w: f64, d: f64, pitches: [f64; 4], eave: f64) -> RoofPart {
    let at = [(x, y), (x + w, y), (x + w, y + d), (x, y + d)];
    let walls = at.iter().zip(pitches);
    RoofPart::new(
        "House",
        walls
            .map(|(&(x, y), pitch)| plain_edge(Point2::new(x, y), pitch, eave, 0.5))
            .collect(),
    )
}

/// The example roofs of one building, steep and low houses, a house with a
/// wing and one beside a taller one.
fn roofs() -> Vec<(String, Project)> {
    let mut all: Vec<(String, Project)> = [
        "gable", "hip", "half-hip", "pyramid", "shed", "l-shape", "t-shape",
    ]
    .iter()
    .map(|id| {
        let example = tectora_core::examples::find(id).unwrap();
        let mut p = example.project();
        p.dormers.clear();
        p.chimneys.clear();
        p.windows.clear();
        p.roof_openings.clear();
        (id.to_string(), p)
    })
    .collect();
    let mut add = |name: &str, parts: Vec<RoofPart>| {
        let mut p = Project::new(name);
        p.parts = parts;
        all.push((name.to_string(), p));
    };
    let gable = |pitch: f64| [pitch, 90.0, pitch, 90.0];
    add(
        "steep",
        vec![building(0.0, 0.0, 12.0, 8.0, gable(80.0), 3.0)],
    );
    add("low", vec![building(0.0, 0.0, 12.0, 8.0, gable(12.0), 3.0)]);
    add("broken", {
        let mut b = building(0.0, 0.0, 12.0, 8.0, gable(65.0), 3.0);
        for i in [0, 2] {
            b.edges[i].breaks = vec![tectora_core::model::PitchBreak {
                height: 5.5,
                pitch_deg: 25.0,
            }];
        }
        vec![b]
    });
    add(
        "wing",
        vec![
            building(0.0, 0.0, 14.0, 9.0, gable(40.0), 3.0),
            building(4.0, -5.0, 6.0, 9.0, [90.0, 45.0, 90.0, 45.0], 3.0),
        ],
    );
    add(
        "tall beside",
        vec![
            building(0.0, 0.0, 12.0, 8.0, gable(40.0), 3.0),
            building(9.0, -1.0, 12.0, 10.0, gable(35.0), 8.0),
        ],
    );
    all
}

/// A dormer of any kind anywhere on `p`, mostly facing down, good or not.
fn any_dormer(
    dice: &mut Dice,
    p: &Project,
    bare: &[tectora_core::roof::RoofGeometry],
) -> DormerParams {
    let points: Vec<Point2> = p.parts.iter().flat_map(|p| p.outline()).collect();
    let bound =
        |f: fn(&Point2) -> f64, or: fn(f64, f64) -> f64| points.iter().map(f).reduce(or).unwrap();
    let (x0, x1) = (bound(|q| q.x, f64::min), bound(|q| q.x, f64::max));
    let (y0, y1) = (bound(|q| q.y, f64::min), bound(|q| q.y, f64::max));
    loop {
        let mid = Point2::new(mm(dice.between(x0, x1)), mm(dice.between(y0, y1)));
        let Some(roof) = host_height_at(bare, mid) else {
            continue;
        };
        let turn = dice.of(&[0.0, 0.0, 0.0, 0.0, 30.0, -44.0, 90.0, 180.0, 137.0]);
        let angle = nearest_wall_angle(&p.parts, mid) + f64::to_radians(turn);
        let width = dice.of(&[0.1, 0.8, 1.5, 2.4]);
        let (sin, cos) = angle.sin_cos();
        let start = Point2::new(mid.x - cos * width / 2.0, mid.y - sin * width / 2.0);
        let wall = dice.of(&[-0.8, -0.05, 0.0, 0.3, 1.0, 1.6, 4.0]);
        let kind = dice.of(&DORMER_KINDS);
        let mut d = default_params(kind, start, angle, mm(roof + wall));
        d.width = width;
        if kind != DormerKind::Round {
            d.pitch_deg = dice.of(&[20.0, 45.0, 60.0, 84.0]);
        }
        d.front_pitch_deg = dice.of(&[5.0, 15.0, 38.0, 41.0, 60.0, 85.0]);
        d.overhang = dice.of(&[0.0, 0.3, 4.0]);
        d.side_overhang = dice.of(&[0.0, 0.2]);
        fit_half_hip(&mut d);
        return d;
    }
}

fn code(e: &str) -> String {
    e.split(':').next().unwrap_or_default().to_string()
}

/// What the rules say of a dormer is what the calculation of the job builds.
#[test]
fn a_rule_says_of_a_dormer_what_the_calculation_builds() {
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    let mut said: BTreeMap<String, usize> = BTreeMap::new();
    for (name, roof) in roofs() {
        let bare = bare_roof(&roof);
        for n in 0..60 {
            let mut p = roof.clone();
            for _ in 0..1 + n % 2 {
                let d = any_dormer(&mut dice, &p, &bare);
                p.dormers.push(build_dormer(&d));
            }
            let geos = generate_project(&p);
            let told = above_building(&p);
            let warned = |i: usize, kind| {
                (geos.iter().flat_map(|g| &g.warnings))
                    .find(|w| w.kind == kind && w.dormer == Some(i))
                    .map(|w| w.value)
            };
            for (i, told) in told.into_iter().enumerate() {
                let at = format!("{name} {n} {i}: {:?}", p.dormers[i]);
                *said.entry("dormers".into()).or_default() += 1;
                let built = warned(i, WarningKind::DormerAboveRoof);
                assert_eq!(told.is_some(), built.is_some(), "{at} {told:?} {built:?}");
                if let Some((a, b)) = told.zip(built) {
                    assert!((a - b).abs() < 1e-6, "{at} {a} {b}");
                }
                let mut one = roof.clone();
                one.dormers.push(p.dormers[i].clone());
                let refused = values::check_values_from(&[&roof], &one)
                    .err()
                    .map(|e| code(&e));
                if let Some(a) = told.filter(|a| *a > 2.01) {
                    assert!(refused.is_some(), "{at} stands {a} m above and is taken");
                }
                if refused.as_deref() == Some("dormer_too_high") {
                    assert!(told.is_some_and(|a| a > 2.0), "{at} {told:?}");
                }
                *said.entry(refused.unwrap_or("taken".into())).or_default() += 1;
            }
        }
    }
    // Each rule was met, and good ones were taken.
    for (what, least) in [
        ("taken", 200),
        ("dormer_too_high", 100),
        ("dormer_direction", 100),
        ("dormer_overhang", 100),
    ] {
        assert!(said.get(what).is_some_and(|n| *n > least), "{said:?}");
    }
}

/// Any job, good or bad, goes along with its building.
#[test]
fn a_job_with_any_object_moves_with_its_building() {
    let mut dice = Dice(0xD1B5_4A32_D192_ED03);
    let mut n = 0;
    for (name, roof) in roofs() {
        let bare = bare_roof(&roof);
        for k in 0..40 {
            let mut p = roof.clone();
            let d = any_dormer(&mut dice, &p, &bare);
            p.dormers.push(build_dormer(&d));
            let at = d.start;
            let side = dice.of(&[0.02, 0.6]);
            let roof_at = host_height_at(&bare, at).unwrap_or(3.0);
            p.chimneys.push(Chimney {
                corners: [(0.0, 0.0), (side, 0.0), (side, 0.6), (0.0, 0.6)]
                    .map(|(dx, dy)| Point2::new(mm(at.x + 3.0 + dx), mm(at.y + dy)))
                    .to_vec(),
                height: dice.of(&[0.0, -2.0, mm(roof_at), mm(roof_at + 1.0), 500.0]),
            });
            let centre = Point2::new(mm(dice.between(-5.0, 15.0)), mm(dice.between(-5.0, 15.0)));
            let deg = mm(dice.between(0.0, 360.0));
            let far = PlanMap::Move {
                dx: mm(dice.between(-40.0, 40.0)),
                dy: 60.0,
            };
            for m in [
                PlanMap::Rotate { centre, deg },
                PlanMap::Mirror { centre, deg },
                far,
            ] {
                let copies = u32::from(k % 4 == 0 && matches!(m, PlanMap::Move { .. }));
                for part in 0..p.parts.len() {
                    let mut q = p.clone();
                    transform_part(&mut q, part, m, copies);
                    n += 1;
                    let said = values::check_values_from(&[&p], &q);
                    assert_eq!(said, Ok(()), "{name} {k} {m:?} part {part} {copies}");
                }
            }
        }
    }
    assert!(n > 1500, "{n}");
}

/// OBJ-14: a shed dormer given no pitch and no eave is accepted on every roof of
/// 5 to 60 degrees, wherever its front stands from the eave to the ridge; its
/// pitch is 15 degrees wherever that does and is flatter than the roof.
#[test]
fn a_shed_dormer_has_a_front_pitch_its_roof_carries() {
    let mut usual = 0;
    let mut n = 0;
    for host in 5..=60 {
        let pitch = f64::from(host);
        for (depth, hosts) in [
            (6.0, [pitch, 90.0, pitch, 90.0]),
            (8.0, [pitch, 90.0, pitch, 90.0]),
            (14.0, [pitch, 90.0, pitch, 90.0]),
            (8.0, [pitch; 4]),
            (8.0, [pitch, 90.0, 90.0, 90.0]),
        ] {
            let mut p = Project::new("House");
            p.parts = vec![building(0.0, 0.0, 16.0, depth, hosts, 3.0)];
            let bare = bare_roof(&p);
            for share in [0.0, 0.25, 0.6, 1.0] {
                let start = Point2::new(7.0, mm(share * depth / 2.0));
                let mut d = default_params(DormerKind::Shed, start, 0.0, 0.0);
                d.eave_height = default_eave(&bare, &d);
                let at = format!("{host} {depth} {hosts:?} {start:?}");
                let good = |deg: f64| {
                    let mut d = d.clone();
                    d.front_pitch_deg = deg;
                    check_edit((&p, &bare), None, (&build_dormer(&d), &d))
                };
                let deg = default_front_pitch((&p, &bare), &d, |d| Some(d.clone()));
                assert!((2.0..=15.0).contains(&deg), "{at} {deg}");
                // On the ridge itself the roof falls away behind the front.
                assert!(deg < pitch || share == 1.0, "{at} {deg}");
                assert!(good(deg).is_ok(), "{at} {deg}: {:?}", good(deg));
                if host >= 16 && good(15.0).is_ok() {
                    assert_eq!(deg, 15.0, "{at}");
                    usual += 1;
                }
                n += 1;
            }
        }
    }
    assert!(n == 1120 && usual > 500, "{n} {usual}");
}
