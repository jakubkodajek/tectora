//! `INP-007`, `MODEL-020` over MCP: a dormer added with its defaults suits its
//! roof, one put on another slope stands there as one made there, no rule is
//! skipped because the last calculation is just ending, and a dormer's own roof
//! is the roof of what lies on it.

use serde_json::{Value, json};
use tectora_core::calc::generate_project;
use tectora_core::geom::Point2;
use tectora_core::model::Project;

use super::session::server;
use crate::Server;

fn house(s: &mut Server, more: Value) -> String {
    let mut a = json!({ "name": "House", "type": "gable", "length": 12, "width": 8, "pitch_deg": 40, "eave_height": 3, "overhang": 0.5, "summary": "start" });
    (a.as_object_mut().unwrap()).extend(more.as_object().unwrap().clone());
    let r = s.call_tool("create_standard_roof", &a).unwrap();
    r["id"].as_str().unwrap().to_string()
}

fn call(s: &mut Server, id: &str, tool: &str, mut args: Value) -> Result<Value, String> {
    args["id"] = json!(id);
    args["summary"] = json!("x");
    s.call_tool(tool, &args)
}

fn area(p: &Project) -> f64 {
    let geos = generate_project(p);
    geos.iter().flat_map(|g| &g.faces).map(|f| f.area).sum()
}

fn keep(s: &Server, id: &str, p: &Project) {
    s.store.save(Some(id.to_string()), p).unwrap();
}

fn put(s: &Server, id: &str, p: &Project) {
    let at = s.store.load(id).unwrap();
    assert_ne!(&at, p);
    keep(s, id, p);
}

/// R2-OBJ-01: with nothing but a place and a width no dormer is refused for
/// its direction: hip, unequal gable, L, all turned too (densely in
/// `tectora_core::edit::dormers`).
#[test]
fn a_dormer_with_the_default_direction_is_never_refused_for_it() {
    let mut s = server();
    let pitches = |id: &str, s: &mut Server, a: f64, b: f64| {
        let mut p = s.store.load(id).unwrap();
        (p.parts[0].edges[0].pitch_deg, p.parts[0].edges[2].pitch_deg) = (a, b);
        put(s, id, &p);
    };
    let gable = house(&mut s, json!({}));
    pitches(&gable, &mut s, 30.0, 45.0);
    let hip = house(&mut s, json!({ "type": "hip" }));
    let steep_hip = house(&mut s, json!({ "type": "hip" }));
    pitches(&steep_hip, &mut s, 20.0, 60.0);
    let l = house(&mut s, json!({ "type": "hip" }));
    let mut job = s.store.load(&l).unwrap();
    let e = job.parts[0].edges[0].clone();
    job.parts[0].edges = [
        (0., 0.),
        (12., 0.),
        (12., 6.),
        (6., 6.),
        (6., 12.),
        (0., 12.),
    ]
    .iter()
    .map(|&(x, y)| {
        let mut e = e.clone();
        e.start = Point2::new(x, y);
        e
    })
    .collect();
    put(&s, &l, &job);
    for (id, turn) in [&gable, &hip, &steep_hip, &l]
        .into_iter()
        .flat_map(|id| [(id, 0.0_f64), (id, 33.0)])
    {
        let mut base = s.store.load(id).unwrap();
        let (sin, cos) = turn.to_radians().sin_cos();
        let round = |v: f64| (v * 1e3).round() / 1e3;
        for e in &mut base.parts[0].edges {
            let q = e.start;
            e.start = Point2::new(round(q.x * cos - q.y * sin), round(q.x * sin + q.y * cos));
        }
        if turn != 0.0 {
            put(&s, id, &base);
        }
        let (mut tried, mut taken) = (0, 0);
        for kind in ["gable", "shed"] {
            for i in [1, 4, 8] {
                for j in [0, 3, 4, 7] {
                    let (x, y) = (f64::from(i), 0.5 + f64::from(j));
                    let start = [x * cos - y * sin, x * sin + y * cos];
                    tried += 1;
                    match call(
                        &mut s,
                        id,
                        "add_dormer",
                        json!({ "kind": kind, "start": start, "width": 1.2 }),
                    ) {
                        Ok(_) => {
                            taken += 1;
                            keep(&s, id, &base);
                        }
                        Err(e) => assert!(
                            !e.contains("dormer_direction"),
                            "{kind} at ({x}, {y}) turned {turn}: {e}"
                        ),
                    }
                }
            }
        }
        assert!(taken * 3 > tried, "{taken} of {tried} taken");
    }
}

/// The refusal names the direction that is right, and that is no advice the
/// caller followed already.
#[test]
fn a_wrong_direction_is_told_the_right_one() {
    let mut s = server();
    let id = house(&mut s, json!({}));
    let at = json!({ "kind": "gable", "start": [6, 7], "width": 1.2, "angle_deg": 0 });
    let e = call(&mut s, &id, "add_dormer", at).unwrap_err();
    assert!(e.starts_with("dormer_direction"), "{e}");
    assert!(!e.contains("leave out"), "{e}");
    assert!(e.contains("angle_deg 180"), "{e}");
}

/// R2-OBJ-02: `host_wall` goes with the dormer's front, so the other slope
/// gives the figures of a dormer made there.
#[test]
fn a_dormer_with_a_host_wall_put_on_another_slope_is_one_made_there() {
    for (kind, width, y) in [
        ("shed", 4.0, 0.5),
        ("trapezoid", 4.0, 0.4),
        ("gable", 2.0, 1.0),
    ] {
        let mut s = server();
        let id = house(&mut s, json!({}));
        let at = json!({ "kind": kind, "start": [4, y], "width": width });
        call(&mut s, &id, "add_dormer", at).unwrap();
        let mut p = s.store.load(&id).unwrap();
        p.dormers[0].host_wall = Some([Point2::new(0.0, 0.0), Point2::new(12.0, 0.0)]);
        put(&s, &id, &p);
        let there = area(&p);

        // The same place keeps the record, whatever else is edited.
        call(
            &mut s,
            &id,
            "update_dormer",
            json!({ "index": 0, "front_overhang": 0.1 }),
        )
        .unwrap();
        assert_eq!(
            s.store.load(&id).unwrap().dormers[0].host_wall,
            p.dormers[0].host_wall
        );
        keep(&s, &id, &p);

        let over = json!({ "index": 0, "start": [4.0 + width, 8.0 - y], "angle_deg": 180 });
        call(&mut s, &id, "update_dormer", over).unwrap();
        let moved = s.store.load(&id).unwrap();
        // The house is symmetrical.
        assert!(
            (area(&moved) - there).abs() < 1e-6,
            "{kind}: {} for {there}",
            area(&moved)
        );
        let mut fresh = moved.clone();
        fresh.dormers[0].host_wall = None;
        assert!((area(&moved) - area(&fresh)).abs() < 1e-6, "{kind}");
    }
}

/// R2-OBJ-03: the calculation that just answered is over for the next one.
#[test]
fn a_calculation_that_answered_is_over() {
    let s = server();
    for k in 0..20_000 {
        assert_eq!(s.within(move || k), Some(k), "call {k}");
    }
}

/// From 30 buildings on the rules are judged on another thread; none is
/// skipped because the one before is just ending.
#[test]
fn a_job_of_thirty_buildings_takes_no_chimney_off_the_roof() {
    let mut s = server();
    let id = house(&mut s, json!({}));
    let mut p = s.store.load(&id).unwrap();
    let part = p.parts[0].clone();
    for k in 1..Server::HEAVY_PARTS {
        let mut q = part.clone();
        for e in &mut q.edges {
            e.start.x += 20.0 * k as f64;
        }
        p.parts.push(q);
    }
    put(&s, &id, &p);
    for k in 0..200 {
        let off = json!({ "kind": "chimney", "x": 15, "y": -5, "width": 0.5, "depth": 0.5 });
        let e = call(&mut s, &id, "add_object", off).expect_err("saved off the roof");
        assert!(e.contains("object_off_roof"), "{k}: {e}");
    }
    assert_eq!(s.store.load(&id).unwrap(), p);
}

/// A short calculation still running when the rules are to be judged is
/// waited for, not taken for a job too complex.
#[test]
fn the_rules_wait_for_a_calculation_that_runs() {
    let mut s = server();
    let id = house(&mut s, json!({}));
    let before = s.store.load(&id).unwrap();
    let mut after = before.clone();
    let part = after.parts[0].clone();
    for k in 1..Server::HEAVY_PARTS {
        let mut q = part.clone();
        for e in &mut q.edges {
            e.start.x += 20.0 * k as f64;
        }
        after.parts.push(q);
    }
    let before = after.clone();
    let at = [(15.0, -5.0), (15.5, -5.0), (15.5, -4.5), (15.0, -4.5)];
    after.chimneys.push(tectora_core::model::Chimney {
        corners: at.map(|(x, y)| Point2::new(x, y)).to_vec(),
        height: 5.0,
    });
    let calc = std::sync::Arc::clone(&s.calc_busy);
    calc.store(true, std::sync::atomic::Ordering::SeqCst);
    let ends = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        calc.store(false, std::sync::atomic::Ordering::SeqCst);
    });
    let judged = s.check_objects(Some(&before), &after);
    ends.join().unwrap();
    assert!(judged.is_err_and(|e| e.contains("object_off_roof")));
}

/// R2-OBJ-06: a window on a dormer's roof is compared with that roof, and a
/// chimney the dormer was raised over is under it.
#[test]
fn what_lies_on_a_dormer_is_measured_on_the_dormer() {
    let mut s = server();
    let id = house(&mut s, json!({}));
    let shed = json!({ "kind": "shed", "start": [4, 1], "width": 2.5, "wall_height": 1.2, "front_pitch_deg": 20 });
    call(&mut s, &id, "add_dormer", shed).unwrap();
    let base = s.store.load(&id).unwrap();
    let kinds = |r: &Value| -> Vec<String> {
        let all = r["input_notices"].as_array().cloned().unwrap_or_default();
        all.iter()
            .map(|n| n["kind"].as_str().unwrap().to_string())
            .collect()
    };
    let large = |r: &Value| kinds(r).iter().any(|k| k == "unusual_object_size");
    for (kind, size, told) in [
        (
            "window",
            json!({ "x": 4.02, "y": 1.02, "width": 2.45, "height": 2.6 }),
            true,
        ),
        (
            "window",
            json!({ "x": 4.5, "y": 1.2, "width": 0.8, "height": 1.2 }),
            false,
        ),
        (
            "chimney",
            json!({ "x": 4.05, "y": 1.05, "width": 2.3, "depth": 1.8 }),
            true,
        ),
        (
            "roof_opening",
            json!({ "x": 4.05, "y": 1.05, "width": 2.3, "depth": 1.8 }),
            true,
        ),
        // Beside the dormer the house's face counts.
        (
            "window",
            json!({ "x": 8.0, "y": 1.0, "width": 2.45, "height": 2.6 }),
            false,
        ),
    ] {
        let mut a = size.clone();
        a["kind"] = json!(kind);
        let r = call(&mut s, &id, "add_object", a).unwrap();
        assert_eq!(large(&r), told, "{kind} {size}: {}", r["input_notices"]);
        keep(&s, &id, &base);
    }
    let on = json!({ "kind": "chimney", "x": 5.0, "y": 1.3, "width": 0.5, "depth": 0.5, "height": 6.19 });
    call(&mut s, &id, "add_object", on).unwrap();
    let r = call(
        &mut s,
        &id,
        "update_dormer",
        json!({ "index": 0, "wall_height": 2.4 }),
    )
    .unwrap();
    assert!(kinds(&r).iter().any(|k| k == "chimney_below_roof"), "{r}");
}

/// R2-UI-10: a dormer made a shed one from any kind is never refused for the
/// pitch it had: a trapezoid's is kept where the shed dormer is accepted with
/// it, else the roof's default is taken; one typed is taken as typed.
#[test]
fn a_dormer_made_a_shed_dormer_gets_a_front_its_roof_carries() {
    let mut s = server();
    let mut made_of_trapezoids = 0;
    for pitch in [10, 18] {
        let more = json!({ "length": 14, "width": 10, "pitch_deg": pitch });
        let id = house(&mut s, more);
        let base = s.store.load(&id).unwrap();
        for width in [1.0, 2.4, 4.0] {
            for kind in ["trapezoid", "gable", "hip", "half_hip", "round"] {
                let at = json!({ "kind": kind, "start": [5, 2], "width": width });
                if call(&mut s, &id, "add_dormer", at).is_err() {
                    continue;
                }
                let made = json!({ "index": 0, "kind": "shed" });
                let r = call(&mut s, &id, "update_dormer", made);
                let r = r.unwrap_or_else(|e| panic!("{kind} {width} on {pitch}: {e}"));
                let front = r["dormer"]["front_pitch_deg"].as_f64().unwrap();
                assert!(front <= 15.0, "{kind} {width} on {pitch}: {front}");
                made_of_trapezoids += usize::from(kind == "trapezoid");
                keep(&s, &id, &base);
            }
        }
        // One the shed dormer is accepted with is kept, one typed is judged.
        let at =
            json!({ "kind": "trapezoid", "start": [5, 2], "width": 2.4, "front_pitch_deg": 4 });
        call(&mut s, &id, "add_dormer", at).unwrap();
        let typed = json!({ "index": 0, "kind": "shed", "front_pitch_deg": 40 });
        let e = call(&mut s, &id, "update_dormer", typed).unwrap_err();
        assert!(e.starts_with("dormer_too_high"), "{e}");
        let r = call(
            &mut s,
            &id,
            "update_dormer",
            json!({ "index": 0, "kind": "shed" }),
        );
        assert_eq!(r.unwrap()["dormer"]["front_pitch_deg"], json!(4.0));
    }
    assert!(made_of_trapezoids >= 4, "{made_of_trapezoids}");
}
