//! `INP-007` over MCP, round 3 of the object hunt: a default dormer fits its
//! roof, a new kind or pitch keeps the dormer's front wall as in the editor, a
//! mirrored building keeps what hangs over its eave, and a refusal names no
//! field its tool does not have.

use serde_json::{Value, json};
use tectora_core::commands;
use tectora_core::edit::dormers::{DormerKind, parse_dormer};
use tectora_core::model::{Project, RoofWindow};

use super::session::server;
use crate::Server;

const KINDS: [&str; 7] = [
    "gable",
    "pointed",
    "hip",
    "half_hip",
    "shed",
    "trapezoid",
    "round",
];

fn house(s: &mut Server, length: f64, width: f64, pitch: f64) -> String {
    let a = json!({ "name": "House", "type": "gable", "length": length, "width": width, "pitch_deg": pitch, "eave_height": 3, "overhang": 0.5, "summary": "start" });
    let r = s.call_tool("create_standard_roof", &a).unwrap();
    r["id"].as_str().unwrap().to_string()
}

fn call(s: &mut Server, id: &str, tool: &str, mut args: Value) -> Result<Value, String> {
    args["id"] = json!(id);
    args["summary"] = json!("x");
    s.call_tool(tool, &args)
}

fn keep(s: &Server, id: &str, p: &Project) {
    s.store.save(Some(id.to_string()), p).unwrap();
}

/// R3-OBJ-02: nobody gave a height, so none is refused for it: every kind
/// with its front on the ridge, 1 cm before it and 1 cm behind.
#[test]
fn a_default_dormer_is_never_too_high() {
    let mut s = server();
    let mut refused = Vec::new();
    let mut tried = 0;
    for pitch in (10..=60).step_by(2) {
        for width in [7.0, 8.0, 9.5] {
            let id = house(&mut s, 14.0, width, f64::from(pitch));
            let base = s.store.load(&id).unwrap();
            for kind in KINDS {
                for off in [0.0, -0.01, 0.01] {
                    let start = [5.0, width / 2.0 + off];
                    tried += 1;
                    match call(
                        &mut s,
                        &id,
                        "add_dormer",
                        json!({ "kind": kind, "start": start }),
                    ) {
                        Ok(_) => keep(&s, &id, &base),
                        Err(e) => refused.push(format!("{kind} {pitch} {width} {off}: {e}")),
                    }
                }
            }
        }
    }
    // One wider or steeper than the usual one is let down too.
    let id = house(&mut s, 14.0, 8.0, 40.0);
    for more in [json!({ "width": 3 }), json!({ "pitch_deg": 60 })] {
        let mut a = json!({ "kind": "gable", "start": [5, 4] });
        (a.as_object_mut().unwrap()).extend(more.as_object().unwrap().clone());
        let base = s.store.load(&id).unwrap();
        match call(&mut s, &id, "add_dormer", a) {
            Ok(_) => keep(&s, &id, &base),
            Err(e) => refused.push(format!("{more}: {e}")),
        }
    }
    assert!(
        refused.is_empty(),
        "{} of {tried}: {:#?}",
        refused.len(),
        &refused[..refused.len().min(5)]
    );
}

/// R3-OBJ-03, R3-OBJ-04: a new kind keeps the front wall, and MCP gives the
/// eave and the front pitch the editor's bar and window ask the core for.
#[test]
fn a_new_kind_or_pitch_keeps_the_front_wall() {
    let mut s = server();
    let mut changes = 0;
    for pitch in [10.0, 18.0, 45.0] {
        let id = house(&mut s, 14.0, 10.0, pitch);
        let base = s.store.load(&id).unwrap();
        for more in [
            json!({}),
            json!({ "side_overhang": 0.3 }),
            json!({ "front_overhang": 0.4 }),
            json!({ "side_overhang": 0.3, "front_overhang": 0.4 }),
        ] {
            for from in KINDS {
                let mut a = json!({ "kind": from, "start": [4, 1.5], "width": 2.4 });
                (a.as_object_mut().unwrap()).extend(more.as_object().unwrap().clone());
                let made = call(&mut s, &id, "add_dormer", a).unwrap();
                let wall = made["dormer"]["section"]["wall_height"].as_f64().unwrap();
                let with = s.store.load(&id).unwrap();
                for to in KINDS {
                    if from == to {
                        continue;
                    }
                    let at = format!("{from} to {to} on {pitch} {more}");
                    let r = call(
                        &mut s,
                        &id,
                        "update_dormer",
                        json!({ "index": 0, "kind": to }),
                    )
                    .unwrap_or_else(|e| panic!("{at}: {e}"));
                    let d = &r["dormer"];
                    let now = d["section"]["wall_height"].as_f64().unwrap();
                    let want = if to == "pointed" { 0.0 } else { wall };
                    assert!((now - want).abs() < 2e-3, "{at}: wall {now} for {want}");
                    // The editor's question gives the same dormer.
                    let was = parse_dormer(&with.dormers[0]);
                    let mut next = was.clone();
                    next.kind = serde_json::from_value::<DormerKind>(json!(to)).unwrap();
                    tectora_core::edit::dormers::fit_half_hip(&mut next);
                    let ask = json!({ "op": "dormer_shape", "project": base, "was": was, "params": next });
                    let ask = serde_json::from_value(ask).unwrap();
                    let ui = commands::item_geometry(&ask).unwrap();
                    assert_eq!(ui["eave_height"], d["eave_height"], "{at}");
                    if to == "shed" || to == "trapezoid" {
                        assert_eq!(ui["front_pitch_deg"], d["front_pitch_deg"], "{at}");
                    }
                    changes += 1;
                    keep(&s, &id, &with);
                }
                // A flatter or steeper roof on the same front.
                let field = if from == "shed" {
                    "front_pitch_deg"
                } else {
                    "pitch_deg"
                };
                for deg in [5.0, 35.0] {
                    if from == "round" || (from == "shed" && deg > pitch) {
                        continue;
                    }
                    let mut a = json!({ "index": 0 });
                    a[field] = json!(deg);
                    let at = format!("{from} {field} {deg} on {pitch} {more}");
                    let r = call(&mut s, &id, "update_dormer", a);
                    // A half-hip may stand over the new ridge.
                    match r {
                        Err(e) if e.starts_with("dormer_half_hip") => continue,
                        r => {
                            let r = r.unwrap_or_else(|e| panic!("{at}: {e}"));
                            let now = r["dormer"]["section"]["wall_height"].as_f64().unwrap();
                            assert!((now - wall).abs() < 2e-3, "{at}: wall {now} for {wall}");
                        }
                    }
                    keep(&s, &id, &with);
                }
                keep(&s, &id, &base);
            }
        }
    }
    assert_eq!(changes, 3 * 4 * 42);
}

/// The figures of the hunt: made a shed dormer the eave goes from 4.35 to
/// 4.615, as the dormer window gives it; an eave given is taken as given.
#[test]
fn the_eave_follows_the_new_kind_and_one_given_stays() {
    let mut s = server();
    let id = house(&mut s, 14.0, 10.0, 10.0);
    let a = json!({ "kind": "gable", "start": [4, 1.5], "width": 2.4, "side_overhang": 0.3, "front_overhang": 0.4 });
    call(&mut s, &id, "add_dormer", a).unwrap();
    let with = s.store.load(&id).unwrap();
    let eave = with.dormers[0].edges[1].eave_height;
    let shed = json!({ "index": 0, "kind": "shed" });
    let r = call(&mut s, &id, "update_dormer", shed.clone()).unwrap();
    let rise = 0.3 - 0.4 * 5f64.to_radians().tan();
    let now = r["dormer"]["eave_height"].as_f64().unwrap();
    assert!((now - (eave + rise)).abs() < 1e-3, "{now} for {eave}");
    keep(&s, &id, &with);
    // Measured in the editor's dormer window before it asked the core.
    let round = json!({ "index": 0, "kind": "round" });
    let r = call(&mut s, &id, "update_dormer", round).unwrap();
    let now = r["dormer"]["eave_height"].as_f64().unwrap();
    assert!((now - (eave + 0.054)).abs() < 1e-3, "{now} for {eave}");
    keep(&s, &id, &with);
    let mut given = shed;
    given["eave_height"] = json!(4.35);
    let r = call(&mut s, &id, "update_dormer", given).unwrap();
    assert_eq!(r["dormer"]["eave_height"], json!(4.35));
}

/// R3-OBJ-05: a window whose foot hangs over the eave hangs over the mirrored
/// eave as far, for the same figures, and comes back with a second mirror.
#[test]
fn a_mirrored_building_keeps_the_window_that_hangs_over_its_eave() {
    let mut s = server();
    // What the window takes off the roof: the corners of a turned building are
    // rounded to millimetres, which its whole area shows.
    let taken = |s: &Server, id: &str| -> f64 {
        let area = |p: &Project| -> f64 {
            let geos = tectora_core::calc::generate_project(p);
            geos.iter().flat_map(|g| &g.faces).map(|f| f.area).sum()
        };
        let with = s.store.load(id).unwrap();
        let mut bare = with.clone();
        bare.windows.clear();
        area(&bare) - area(&with)
    };
    for y in [-0.65, -0.55, -0.45, 0.3] {
        for deg in [0.0, 10.0, 44.9, 45.0, 45.1, 47.1, 90.0, 135.1, 170.0] {
            let id = house(&mut s, 12.0, 8.0, 40.0);
            let mut p = s.store.load(&id).unwrap();
            let window = RoofWindow {
                x: 2.2,
                y,
                width: 0.78,
                height: 1.18,
            };
            p.windows.push(window.clone());
            keep(&s, &id, &p);
            let before = taken(&s, &id);
            let mirror = json!({ "part": 0, "op": "mirror", "deg": deg, "centre": [6, 4] });
            let at = format!("y {y} mirrored at {deg}");
            call(&mut s, &id, "transform_part", mirror.clone())
                .unwrap_or_else(|e| panic!("{at}: {e}"));
            let once = taken(&s, &id);
            assert!((once - before).abs() < 1e-6, "{at}: {once} for {before}");
            call(&mut s, &id, "transform_part", mirror).unwrap();
            let back = s.store.load(&id).unwrap().windows[0].clone();
            let off = (back.x - window.x).hypot(back.y - window.y);
            assert!(off < 2.5e-3, "{at} twice: {back:?}");
        }
    }
}

/// `transform_items` has no `angle_deg` to put right.
#[test]
fn a_turned_dormer_is_told_no_field_the_tool_does_not_have() {
    let mut s = server();
    let id = house(&mut s, 12.0, 8.0, 40.0);
    let a = json!({ "kind": "gable", "start": [4, 1], "width": 2 });
    call(&mut s, &id, "add_dormer", a).unwrap();
    let item = json!([{ "kind": "dormer", "index": 0 }]);
    for deg in [180, 90, -90] {
        let turn = json!({ "items": item, "op": "rotate", "deg": deg });
        let e = call(&mut s, &id, "transform_items", turn).unwrap_err();
        assert!(e.contains("dormer_direction"), "{e}");
        assert!(!e.contains("angle_deg") && !e.contains("-0"), "{e}");
    }
    let over = json!({ "index": 0, "angle_deg": 180 });
    let e = call(&mut s, &id, "update_dormer", over).unwrap_err();
    assert!(e.contains("angle_deg 0"), "{e}");
}
