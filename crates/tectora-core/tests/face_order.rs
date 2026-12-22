//! `GEO-011`: the order in which a roof lists its faces, which is the
//! order of the rows of the price-sheet list, by both roof cores.

#[path = "support/fixture_jobs.rs"]
mod fixture_jobs;

use fixture_jobs::known_jobs;
use tectora_core::calc::{Engine, generate_project_with, with_engine};
use tectora_core::examples::{StandardRoof, standard_roof};
use tectora_core::export::{ListOptions, dacad_list};
use tectora_core::geom::Point2;
use tectora_core::model::{EdgeDef, PitchBreak, RoofPart};
use tectora_core::roof::{RoofFace, RoofGeometry};
use tectora_core::{Dormer, Project};

const BOTH: [Engine; 2] = [Engine::Port, Engine::Own];

/// The middle of the corners of a face.
fn middle(f: &RoofFace) -> [f64; 3] {
    let n = f.polygon.len() as f64;
    [0, 1, 2].map(|k| f.polygon.iter().map(|p| p[k]).sum::<f64>() / n)
}

fn edges(g: &RoofGeometry) -> Vec<usize> {
    g.faces.iter().map(|f| f.edge).collect()
}

/// `part` drawn the other way round: wall `i` is wall `n-1-i`, from its
/// other end.
fn turned(part: &RoofPart) -> RoofPart {
    let n = part.edges.len();
    let edges = (0..n)
        .map(|i| {
            let k = n - 1 - i;
            EdgeDef {
                start: part.edges[(k + 1) % n].start,
                ..part.edges[k].clone()
            }
        })
        .collect();
    RoofPart {
        edges,
        ..part.clone()
    }
}

/// GEO-011: every known job by both cores: the faces of the walls in the
/// order of the walls, those of one wall from the eave up, the dormers'
/// after them; the names in the list follow.
#[test]
fn every_known_job_lists_its_faces_wall_by_wall() {
    let mut jobs = known_jobs();
    for e in tectora_core::examples::EXAMPLES {
        jobs.push((e.id.to_string(), e.project()));
    }
    assert!(jobs.len() > 110, "{} jobs", jobs.len());
    let mut bad = Vec::new();
    for (name, p) in &jobs {
        for engine in BOTH {
            for (k, g) in generate_project_with(p, engine).iter().enumerate() {
                let e = edges(g);
                if !e.is_sorted() {
                    bad.push(format!("{name} {engine:?} building {k}: {e:?}"));
                }
                for w in g.faces.windows(2) {
                    let [a, b] = w else { unreachable!() };
                    if a.edge == b.edge
                        && a.edge < p.parts[k].edges.len()
                        && (a.pitch_deg - b.pitch_deg).abs() > 0.1
                        && middle(a)[2] > middle(b)[2]
                    {
                        bad.push(format!("{name} {engine:?} building {k}: wall {}", a.edge));
                    }
                }
                let clad: Vec<usize> = g.clad_faces.iter().map(|c| c.edge).collect();
                if !clad.is_sorted() {
                    bad.push(format!("{name} {engine:?} building {k}: clad {clad:?}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// GEO-011: a hip roof with a pitch break on every wall: two faces a wall,
/// the 60 degree one at the eave first, and the rows of the list `Z1.01`,
/// `Z1.01`, `Z1.02`, ...; drawn clockwise from the last wall to the first.
#[test]
fn the_order_follows_the_walls_counter_clockwise() {
    let mut part = standard_roof(StandardRoof::Hip, 12.0, 8.0, 60.0, 3.0, 0.0);
    for e in &mut part.edges {
        e.breaks.push(PitchBreak {
            height: 5.0,
            pitch_deg: 30.0,
        });
    }
    for (part, walls) in [(part.clone(), [1, 2, 3, 4]), (turned(&part), [4, 3, 2, 1])] {
        let mut p = Project::new("m");
        p.parts.push(part);
        for engine in BOTH {
            let list = with_engine(engine, || dacad_list(&p, &ListOptions::new("m", "")));
            let rows: Vec<&str> = (list.lines())
                .filter(|r| r.starts_with("Z1."))
                .map(|r| r.split('°').next().unwrap())
                .collect();
            let want: Vec<String> = (walls.iter())
                .flat_map(|w| [60, 30].map(|d| format!("Z1.{w:02} {d},00")))
                .collect();
            assert_eq!(rows, want, "{engine:?}\n{list}");
        }
    }
}

/// GEO-011: a gable house 20 x 6 m with a higher one of 4 x 20 m across its
/// middle (x from 8 to 12): the planes of its two eave walls are left in
/// two pieces each, the front's (y below 3) left before right, the rear's
/// right before left; drawn clockwise the front wall is the last and still
/// comes first. The port leaves them one face each.
#[test]
fn pieces_of_one_plane_stand_along_their_wall() {
    let low = standard_roof(StandardRoof::Gable, 20.0, 6.0, 45.0, 3.0, 0.0);
    let mut high = standard_roof(StandardRoof::Hip, 4.0, 20.0, 45.0, 9.0, 0.0);
    for e in &mut high.edges {
        e.start = Point2::new(e.start.x + 8.0, e.start.y - 7.0);
    }
    for part in [low.clone(), turned(&low)] {
        let mut p = Project::new("x");
        p.parts = vec![part, high.clone()];
        let g = generate_project_with(&p, Engine::Own);
        let at: Vec<(bool, bool)> = (g[0].faces.iter())
            .map(|f| (middle(f)[1] < 3.0, middle(f)[0] < 10.0))
            .collect();
        let (front, rear) = (
            [(true, true), (true, false)],
            [(false, false), (false, true)],
        );
        assert_eq!(at, [front, rear].concat(), "{:?}", edges(&g[0]));
    }
}

/// GEO-011: a house 12 x 8 m with two hipped dormers 2 m wide on its front
/// face, the right one first in the job: the right dormer's faces come
/// first, each dormer's left cheek, front, right cheek.
#[test]
fn a_dormers_faces_stand_in_the_order_of_its_walls() {
    let mut p = Project::new("d");
    p.parts.push(standard_roof(
        StandardRoof::Gable,
        12.0,
        8.0,
        40.0,
        3.0,
        0.0,
    ));
    let eave = |x: f64, y: f64| EdgeDef {
        start: Point2::new(x, y),
        overhang: 0.0,
        eave_height: 4.5,
        ..p.parts[0].edges[0].clone()
    };
    let dormer = |x: f64| Dormer {
        edges: vec![eave(x, 2.0), eave(x, 1.0), eave(x + 2.0, 1.0)],
        end: Point2::new(x + 2.0, 2.0),
        host_wall: None,
    };
    let dormers = vec![dormer(8.0), dormer(2.0)];
    p.dormers = dormers;
    for engine in BOTH {
        let g = generate_project_with(&p, engine);
        let x: Vec<f64> = (g[0].faces.iter())
            .filter(|f| f.edge == usize::MAX)
            .map(|f| middle(f)[0])
            .collect();
        assert_eq!(x.len(), 6, "{engine:?}: {x:?} {:?}", g[0].error);
        for (d, left) in [(0, 8.0), (3, 2.0)] {
            let x = &x[d..d + 3];
            assert!(
                left < x[0] && x[0] < x[1] && x[1] < x[2] && x[2] < left + 2.0,
                "{engine:?}: {x:?}"
            );
        }
        assert_eq!(g[0].faces.last().unwrap().edge, usize::MAX);
    }
}
