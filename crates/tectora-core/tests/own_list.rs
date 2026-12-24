//! The price-sheet list of stored jobs by Tectora's own core against the
//! port's (`GEO-009`: the owner keeps the list unchanged).

use tectora_core::Project;
use tectora_core::calc::{Engine, with_engine};
use tectora_core::examples::{StandardRoof, standard_roof};
use tectora_core::export::{ListOptions, dacad_list};
use tectora_core::geom::Point2;
use tectora_core::model::{Chimney, RoofWindow};

fn square(x: f64, y: f64, side: f64) -> Chimney {
    let corners = [(x, y), (x + side, y), (x + side, y + side), (x, y + side)];
    Chimney {
        corners: corners.map(|(x, y)| Point2::new(x, y)).to_vec(),
        height: 9.0,
    }
}

/// DACAD's run P3a (a 10 x 8 m hip roof at 35 degrees with a window of 0.78 x
/// 1.18 m) with the chimney or the opening moved round the window: over each of
/// its corners and across it. Such a job can be stored from before; its list
/// is byte for byte the one it had by the port, at one to three decimals.
#[test]
fn a_window_partly_in_a_chimney_is_listed_as_by_the_port() {
    let mut p = Project::new("w");
    let hip = standard_roof(StandardRoof::Hip, 10.0, 8.0, 35.0, 3.0, 0.0);
    p.parts.push(hip);
    p.windows.push(RoofWindow {
        x: 4.5,
        y: 0.8,
        width: 0.78,
        height: 1.18,
    });
    let places = [
        ("upper right corner", 5.0, 1.5, 0.8),
        ("upper left corner", 4.0, 1.5, 0.8),
        ("start of the lower edge", 4.0, 0.3, 0.8),
        ("end of the lower edge", 5.0, 0.3, 0.8),
        ("within the window", 4.7, 1.0, 0.3),
        ("clear of the window", 6.0, 1.0, 0.8),
    ];
    for (what, x, y, side) in places {
        for chimney in [true, false] {
            let mut p = p.clone();
            if chimney {
                p.chimneys.push(square(x, y, side));
            } else {
                p.roof_openings.push(square(x, y, side));
            }
            for decimals in 1..=3 {
                let options = ListOptions {
                    decimals,
                    ..ListOptions::new("w", "10.11.2026 09:47")
                };
                let by = |engine| with_engine(engine, || dacad_list(&p, &options));
                let own = by(Engine::Own);
                assert!(own.contains("Fenster1.01/1"), "{what}: {own}");
                assert_eq!(own, by(Engine::Port), "{what}, chimney {chimney}");
            }
        }
    }
}
