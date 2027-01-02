//! INP-006: a roof window is taken up to 2 cm past the edge of the roof and
//! refused farther out, the same past every eave and verge and however the
//! house is turned. The houses are 12 x 8 m with a 0.5 m overhang, so 13 x 9 m
//! in plan from (-0.5, -0.5), their slopes at 45 degrees.

use tectora_core::calc::generate_project;
use tectora_core::check::WarningKind;
use tectora_core::edit::onroof::misplaced;
use tectora_core::edit::plain_edge;
use tectora_core::geom::Point2;
use tectora_core::model::{Project, RoofPart, RoofWindow};

const WIDTH: f64 = 0.78;
const TURNS: [f64; 5] = [0.0, 90.0, 180.0, 270.0, 33.0];

fn turn(x: f64, y: f64, deg: f64) -> Point2 {
    let (s, c) = deg.to_radians().sin_cos();
    Point2::new(x * c - y * s, x * s + y * c)
}

/// The house turned by `deg` round the origin, with a window at `foot`.
fn house(pitches: [f64; 4], deg: f64, foot: Option<(f64, f64)>) -> Project {
    let corners = [(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)];
    let edges = (corners.iter().zip(pitches))
        .map(|(&(x, y), pitch)| plain_edge(turn(x, y, deg), pitch, 3.0, 0.5))
        .collect();
    let mut p = Project::new("House");
    p.parts.push(RoofPart::new("House", edges));
    p.windows.extend(foot.map(|(x, y)| {
        let at = turn(x, y, deg);
        RoofWindow {
            x: at.x,
            y: at.y,
            width: WIDTH,
            height: 1.18,
        }
    }));
    p
}

type Side = (&'static str, [f64; 4], fn(f64) -> (f64, f64));
const GABLE: [f64; 4] = [45.0, 90.0, 45.0, 90.0];
const HIP: [f64; 4] = [45.0; 4];

/// Every edge with the place of a window so far past it. A window's foot is the
/// left one of its lower corners, seen from before the eave: past a verge lies
/// the foot on the one slope and the other side of the window on the other.
const SIDES: [Side; 10] = [
    ("gable, south eave", GABLE, |by| (3.0, -0.5 - by)),
    ("gable, north eave", GABLE, |by| (6.0, 8.5 + by)),
    ("gable, west verge, foot", GABLE, |by| (-0.5 - by, 2.0)),
    ("gable, east verge, foot", GABLE, |by| (12.5 + by, 6.0)),
    ("gable, west verge, side", GABLE, |by| {
        (-0.5 - by + WIDTH, 6.0)
    }),
    ("gable, east verge, side", GABLE, |by| {
        (12.5 + by - WIDTH, 2.0)
    }),
    ("hip, south eave", HIP, |by| (5.0, -0.5 - by)),
    ("hip, north eave", HIP, |by| (6.0, 8.5 + by)),
    ("hip, west eave", HIP, |by| (-0.5 - by, 4.4)),
    ("hip, east eave", HIP, |by| (12.5 + by, 3.6)),
];

/// Every edge in every turn: `wrong` names what is wrong there, if anything.
fn past_every_edge(wrong: impl Fn(&dyn Fn(f64) -> Project, &Project) -> Option<String>) {
    let mut all = Vec::new();
    for (name, pitches, at) in SIDES {
        for deg in TURNS {
            let with = |by: f64| house(pitches, deg, Some(at(by)));
            let said = wrong(&with, &house(pitches, deg, None));
            all.extend(said.map(|what| format!("{name}, turned {deg}: {what}")));
        }
    }
    assert!(all.is_empty(), "{} wrong: {}", all.len(), all.join("; "));
}

fn refused(before: &Project, after: &Project) -> bool {
    misplaced(Some(before), after).is_some()
}

/// CUT-01C: 2.01 and 2.05 cm past the south and west edges it was saved with
/// nothing deducted, past the others refused.
#[test]
fn a_window_over_2_cm_past_an_edge_is_refused_on_every_side_in_every_pose() {
    past_every_edge(|with, bare| {
        let differs = |by: &f64| refused(bare, &with(*by)) != (*by > 0.02);
        let wrong: Vec<f64> = [0.0195, 0.02, 0.0201, 0.0205, 0.025, 0.05]
            .into_iter()
            .filter(differs)
            .collect();
        (!wrong.is_empty()).then(|| format!("{wrong:?} m"))
    });
}

/// What is taken is deducted, what is refused is told where a job holds it.
#[test]
fn a_window_past_an_edge_is_deducted_or_told_to_be_off_the_roof() {
    use WarningKind::{ObjectPartlyOffRoof, WindowOffRoof};
    past_every_edge(|with, _| {
        let wrong = |by: &f64| {
            let geos = generate_project(&with(*by));
            let cut = geos.iter().any(|g| !g.window_cuts.is_empty());
            let told = (geos.iter().flat_map(|g| &g.warnings))
                .any(|w| matches!(w.kind, WindowOffRoof | ObjectPartlyOffRoof));
            told != (*by > 0.02) || !(cut || told)
        };
        let wrong: Vec<f64> = [0.0195, 0.02, 0.0201, 0.0205, 0.025, 0.05]
            .into_iter()
            .filter(wrong)
            .collect();
        (!wrong.is_empty()).then(|| format!("{wrong:?} m"))
    });
}

/// A stored window past the edge comes nearer and goes no farther, by the same
/// steps on every side.
#[test]
fn a_stored_window_past_an_edge_comes_nearer_and_goes_no_farther_on_every_side() {
    past_every_edge(|with, _| {
        let steps = [
            (0.0201, 0.0201, false),
            (0.0201, 0.0203, true),
            (0.0205, 0.0201, false),
            (0.05, 0.03, false),
            (0.05, 0.0201, false),
            (0.05, 0.01, false),
            (0.03, 0.05, true),
            (0.3, 0.2, false),
            (0.02, 0.0201, true),
        ];
        let wrong: Vec<_> = (steps.into_iter())
            .filter(|&(from, to, no)| refused(&with(from), &with(to)) != no)
            .collect();
        (!wrong.is_empty()).then(|| format!("{wrong:?}"))
    });
}
