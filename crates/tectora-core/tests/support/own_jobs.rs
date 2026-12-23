//! A set of jobs the own core calculates, each as drawn and moved far off
//! the origin, for the tests that compare what every consumer of a result
//! shows (`own_consumers.rs` in `tectora-core`, `own_consumers.rs` in the
//! MCP server's tests, which include this file by its path). It uses only
//! `tectora_core`'s public model, so either crate's tests can include it.
//! No figure is expected here: the tests compare the consumers with each
//! other.

use tectora_core::geom::Point2;
use tectora_core::model::{Chimney, Dormer, HalfHip, PitchBreak, RoofWindow};
use tectora_core::tower::Tower;
use tectora_core::{EdgeDef, Project, RoofPart};

/// A gable wall's pitch.
const G: f64 = 90.0;

fn wall(x: f64, y: f64, pitch_deg: f64, eave_height: f64, overhang: f64) -> EdgeDef {
    EdgeDef {
        start: Point2::new(x, y),
        pitch_deg,
        eave_height,
        overhang,
        half_hip: None,
        breaks: Vec::new(),
        priority: 0,
        direction_rad: None,
        clad: false,
        source: None,
        material: tectora_core::model::DEFAULT_MATERIAL,
    }
}

fn part(name: &str, walls: Vec<EdgeDef>) -> RoofPart {
    RoofPart {
        height: None,
        drawn_to: 0.0,
        name: name.into(),
        edges: walls,
    }
}

fn job(name: &str, parts: Vec<RoofPart>) -> Project {
    let mut p = Project::new(name);
    p.parts = parts;
    p
}

/// A polygon with one roof definition on every wall.
fn uniform(name: &str, pts: &[(f64, f64)], pitch: f64, eave: f64, ov: f64) -> RoofPart {
    part(
        name,
        pts.iter()
            .map(|&(x, y)| wall(x, y, pitch, eave, ov))
            .collect(),
    )
}

/// A rectangle `w × d` at `(x0, y0)`, walls south, east, north, west, each
/// `(pitch, eave height, overhang)`.
fn block(name: &str, x0: f64, y0: f64, w: f64, d: f64, defs: [(f64, f64, f64); 4]) -> RoofPart {
    let corners = [(x0, y0), (x0 + w, y0), (x0 + w, y0 + d), (x0, y0 + d)];
    part(
        name,
        corners
            .iter()
            .zip(defs)
            .map(|(&(x, y), (p, h, o))| wall(x, y, p, h, o))
            .collect(),
    )
}

fn square(x: f64, y: f64, w: f64, d: f64, height: f64) -> Chimney {
    Chimney {
        corners: vec![
            Point2::new(x, y),
            Point2::new(x + w, y),
            Point2::new(x + w, y + d),
            Point2::new(x, y + d),
        ],
        height,
    }
}

/// The hip roof of 10 × 6 at 45° from 0 without overhang that the
/// object jobs stand on.
fn hip_45() -> RoofPart {
    uniform(
        "A",
        &[(0.0, 0.0), (10.0, 0.0), (10.0, 6.0), (0.0, 6.0)],
        45.0,
        0.0,
        0.0,
    )
}

/// The jobs as drawn, by name.
pub fn drawn() -> Vec<(&'static str, Project)> {
    let mut out = Vec::new();
    // A hip roof 10 × 6 at 30° from 3, overhang 0.5.
    out.push((
        "hip",
        job(
            "hip",
            vec![uniform(
                "A",
                &[(0.0, 0.0), (10.0, 0.0), (10.0, 6.0), (0.0, 6.0)],
                30.0,
                3.0,
                0.5,
            )],
        ),
    ));
    // A gable roof 10 × 6 at 35° from 3, eaves overhanging 0.6, gables 0.3.
    out.push((
        "gable with overhangs",
        job(
            "gable",
            vec![block(
                "A",
                0.0,
                0.0,
                10.0,
                6.0,
                [
                    (35.0, 3.0, 0.6),
                    (G, 3.0, 0.3),
                    (35.0, 3.0, 0.6),
                    (G, 3.0, 0.3),
                ],
            )],
        ),
    ));
    // An L house at 30° from 3, overhang 0.5: one valley.
    out.push((
        "L with a valley",
        job(
            "L",
            vec![uniform(
                "A",
                &[
                    (0.0, 0.0),
                    (10.0, 0.0),
                    (10.0, 4.0),
                    (4.0, 4.0),
                    (4.0, 10.0),
                    (0.0, 10.0),
                ],
                30.0,
                3.0,
                0.5,
            )],
        ),
    ));
    // A hip roof 12 × 8 at 50° from 3 whose long walls break to 25° at 5.
    let mut brk = uniform(
        "A",
        &[(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)],
        50.0,
        3.0,
        0.4,
    );
    for i in [0, 2] {
        brk.edges[i].breaks.push(PitchBreak {
            height: 5.0,
            pitch_deg: 25.0,
        });
    }
    out.push(("pitch break", job("break", vec![brk])));
    // A gable roof 10 × 6 at 40° from 3 with half-hips at 5 on both gables.
    let mut hh = block(
        "A",
        0.0,
        0.0,
        10.0,
        6.0,
        [
            (40.0, 3.0, 0.5),
            (G, 3.0, 0.3),
            (40.0, 3.0, 0.5),
            (G, 3.0, 0.3),
        ],
    );
    for i in [1, 3] {
        hh.edges[i].half_hip = Some(HalfHip {
            height: 5.0,
            pitch_deg: 55.0,
        });
    }
    out.push(("half-hip", job("half-hip", vec![hh])));
    // A hip house 12 × 8 at 40° from 3 with a notch 0.6 wide and 1 deep in
    // its south wall; the overhangs of 0.5 of the notch's sides reach
    // each other.
    out.push((
        "notch under an overhang",
        job(
            "notch",
            vec![uniform(
                "A",
                &[
                    (0.0, 0.0),
                    (5.7, 0.0),
                    (5.7, 1.0),
                    (6.3, 1.0),
                    (6.3, 0.0),
                    (12.0, 0.0),
                    (12.0, 8.0),
                    (0.0, 8.0),
                ],
                40.0,
                3.0,
                0.5,
            )],
        ),
    ));
    // A courtyard the overhangs close (own_cases.rs, MODEL-002).
    out.push((
        "courtyard",
        job(
            "courtyard",
            vec![uniform(
                "A",
                &[
                    (0.0, 0.0),
                    (12.0, 0.0),
                    (12.0, 5.7),
                    (8.0, 5.7),
                    (8.0, 4.0),
                    (4.0, 4.0),
                    (4.0, 8.0),
                    (8.0, 8.0),
                    (8.0, 6.3),
                    (12.0, 6.3),
                    (12.0, 12.0),
                    (0.0, 12.0),
                ],
                45.0,
                0.0,
                0.5,
            )],
        ),
    ));
    // Two buildings joined: a gable house 12 × 6 at 45° from 0 and a hip
    // wing [4, 8] × [4, 12] at 45° from 0 running into its north plane.
    out.push((
        "two joined buildings",
        job(
            "joined",
            vec![
                block(
                    "A",
                    0.0,
                    0.0,
                    12.0,
                    6.0,
                    [
                        (45.0, 0.0, 0.3),
                        (G, 0.0, 0.2),
                        (45.0, 0.0, 0.3),
                        (G, 0.0, 0.2),
                    ],
                ),
                uniform(
                    "B",
                    &[(4.0, 4.0), (8.0, 4.0), (8.0, 12.0), (4.0, 12.0)],
                    45.0,
                    0.0,
                    0.3,
                ),
            ],
        ),
    ));
    // A gable house 12 × 10 at 45° from 3 with a gable dormer on its south
    // plane (engine_choice.rs, an_own_roof_with_objects_carries_no_warning).
    let mut d = job(
        "dormer",
        vec![block(
            "A",
            0.0,
            0.0,
            12.0,
            10.0,
            [
                (45.0, 3.0, 0.5),
                (G, 3.0, 0.0),
                (45.0, 3.0, 0.5),
                (G, 3.0, 0.0),
            ],
        )],
    );
    d.dormers.push(Dormer {
        edges: vec![
            wall(5.0, 4.0, 45.0, 6.0, 0.0),
            wall(5.0, 1.0, G, 6.0, 0.0),
            wall(7.0, 1.0, 45.0, 6.0, 0.0),
        ],
        end: Point2::new(7.0, 4.0),
        host_wall: None,
    });
    out.push(("dormer on a roof", d));
    // A gable house 10 × 8 at 45° from 3 with a gable dormer 2 m wide from
    // 7.5 m whose front stands 1 mm north of the ridge facing north; its
    // end stands 3 m above the south plane (own_joined.rs,
    // a_dormer_above_the_roof_is_told_once_through_the_calculation).
    let mut above = job(
        "dormer above",
        vec![block(
            "A",
            0.0,
            0.0,
            10.0,
            8.0,
            [
                (45.0, 3.0, 0.0),
                (G, 3.0, 0.0),
                (45.0, 3.0, 0.0),
                (G, 3.0, 0.0),
            ],
        )],
    );
    {
        let (a, b) = ((6.0, 4.001), (4.0, 4.001));
        let back = f64::atan2(b.1 - a.1, b.0 - a.0) + std::f64::consts::FRAC_PI_2;
        let to_front = back + std::f64::consts::PI;
        let dw = |x, y, q, dir| EdgeDef {
            direction_rad: dir,
            ..wall(x, y, q, 7.5, 0.0)
        };
        above.dormers.push(Dormer {
            edges: vec![
                dw(a.0, a.1, 45.0, Some(to_front)),
                dw(a.0, a.1, G, None),
                dw(b.0, b.1, 45.0, Some(back)),
            ],
            end: Point2::new(4.0, 4.001),
            host_wall: None,
        });
    }
    out.push(("dormer above the roof", above));
    // A gable house 10 × 6 at 45° from 3, overhang 0.5, with a chimney
    // 1 × 1 standing across its ridge (y = 3).
    let mut ridge = job(
        "chimney",
        vec![block(
            "A",
            0.0,
            0.0,
            10.0,
            6.0,
            [
                (45.0, 3.0, 0.5),
                (G, 3.0, 0.5),
                (45.0, 3.0, 0.5),
                (G, 3.0, 0.5),
            ],
        )],
    );
    ridge.chimneys.push(square(4.5, 2.5, 1.0, 1.0, 9.0));
    out.push(("chimney on a ridge", ridge));
    // The hip of 10 × 6 at 45° with a roof window 0.8 × 1.2 on its north
    // plane (own_cases.rs, objects_of_the_own_core).
    let mut win = job("window", vec![hip_45()]);
    win.windows.push(RoofWindow {
        x: 6.0,
        y: 5.0,
        width: 0.8,
        height: 1.2,
    });
    out.push(("roof window", win));
    // The same hip with a roof opening 1 × 1 in its south plane.
    let mut hole = job("opening", vec![hip_45()]);
    hole.roof_openings.push(square(4.0, 1.0, 1.0, 1.0, 0.0));
    out.push(("opening", hole));
    // The same hip with a tower 1 × 1 standing in its south plane
    // (own_cases.rs, a_tower_shaft_is_cut_out_of_the_own_core_like_a_chimney).
    let mut tower = job("tower", vec![hip_45()]);
    tower
        .towers
        .push(Tower::pyramid(Point2::new(4.5, 1.5), 1.0, 8.0, 2.0));
    out.push(("tower", tower));
    out
}

/// `p` moved by `(dx, dy)` with everything on it.
pub fn moved(p: &Project, dx: f64, dy: f64) -> Project {
    let mut q = p.clone();
    let m = |v: &mut Point2| *v = Point2::new(v.x + dx, v.y + dy);
    for part in &mut q.parts {
        part.edges.iter_mut().for_each(|e| m(&mut e.start));
    }
    for d in &mut q.dormers {
        d.edges.iter_mut().for_each(|e| m(&mut e.start));
        m(&mut d.end);
    }
    for c in q.chimneys.iter_mut().chain(q.roof_openings.iter_mut()) {
        c.corners.iter_mut().for_each(m);
    }
    for w in &mut q.windows {
        w.x += dx;
        w.y += dy;
    }
    for t in &mut q.towers {
        m(&mut t.center);
    }
    q
}

/// How far the moved pose lies from the drawn one.
pub const MOVED_BY: (f64, f64) = (-350.25, 720.5);

/// Every job as drawn and moved: `(name, pose, project)`.
pub fn jobs() -> Vec<(String, &'static str, Project)> {
    let mut out = Vec::new();
    for (name, p) in drawn() {
        let far = moved(&p, MOVED_BY.0, MOVED_BY.1);
        out.push((name.to_string(), "drawn", p));
        out.push((name.to_string(), "moved", far));
    }
    out
}
