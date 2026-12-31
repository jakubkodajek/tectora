//! Hunt 2026-12-31, package args-server: what the server and the argument
//! readers do for every tool.

use serde_json::{Value, json};
use tectora_core::Project;
use tectora_core::settings::Settings;
use tectora_core::snapshot::take_checked;
use tectora_core::store::Store;

use super::SETTINGS_FILE;
use super::session::server;
use crate::Server;

/// A 10 x 8 m gable house of 35 degrees.
fn house(s: &mut Server) -> String {
    let r = s.call_tool("create_standard_roof", &house_args()).unwrap();
    r["id"].as_str().unwrap().to_string()
}

fn house_args() -> Value {
    json!({ "name": "House", "type": "gable", "length": 10, "width": 8, "pitch_deg": 35,
        "eave_height": 3, "overhang": 0.5, "summary": "start" })
}

/// `update_edges` of the house with one change.
fn edges(s: &mut Server, id: &str, change: &Value) -> Result<Value, String> {
    s.call_tool(
        "update_edges",
        &json!({ "id": id, "changes": [change], "summary": "x" }),
    )
}

/// The refusal of `args`, with nothing saved to `id`.
fn refused(s: &mut Server, id: &str, tool: &str, args: &Value) -> String {
    let before = s.store.load(id).unwrap();
    let e = match s.call_tool(tool, args) {
        Ok(r) => panic!("{tool} took {args}: {r}"),
        Err(e) => e,
    };
    assert_eq!(s.store.load(id).unwrap(), before, "{tool} saved {args}");
    for word in [
        "usize",
        "u32",
        "u64",
        "f64",
        "struct",
        "invalid type",
        "invalid value",
    ] {
        assert!(!e.contains(word), "a reader's own words: {e}");
    }
    assert!(e.len() < 400, "too long: {e}");
    e
}

fn temp(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "tectora-mcp-p1-{tag}-{}-{}",
        tectora_core::store::now_ms(),
        std::process::id()
    ))
}

fn set_jobs_dir(d: &std::path::Path) {
    Settings::update_over_damaged(d, |s| {
        s.patched(&json!({ "projects_dir": d.to_string_lossy() }))
    })
    .unwrap();
}

/// A one-page PDF with one line.
fn line_pdf() -> Vec<u8> {
    let draw = "10 10 m 500 10 l S";
    let mut p = "%PDF-1.4\n".to_string();
    let mut xref = "xref\n0 5\n0000000000 65535 f \n".to_string();
    for (i, o) in [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R >>".to_string(),
        format!("<< /Length {} >>\nstream\n{draw}\nendstream", draw.len()),
    ]
    .iter()
    .enumerate()
    {
        xref += &format!("{:010} 00000 n \n", p.len());
        p += &format!("{} 0 obj\n{o}\nendobj\n", i + 1);
    }
    let at = p.len();
    p += &format!("{xref}trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n");
    p.into_bytes()
}

/// ERR-03 / SES-02: a folder that is gone is told as such, by every kind of
/// tool that needs it, and never made again; it works once it is back.
#[test]
fn a_jobs_folder_that_is_gone_is_told_and_never_made_again() {
    let _settings = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let base = temp("gone");
    unsafe { std::env::set_var("TECTORA_CONFIG_DIR", base.join("cfg")) };
    let (lib, away) = (base.join("lib"), base.join("away"));
    set_jobs_dir(&lib);
    let fixed = Server::new(Store::new(base.join("fixed")).unwrap());
    for mut s in [Server::from_settings(), fixed] {
        let dir = s.store.dir.clone();
        let id = house(&mut s);
        std::fs::rename(&dir, &away).unwrap();
        for (tool, args) in [
            ("list_projects", json!({})),
            ("list_deleted", json!({})),
            ("get_project", json!({ "id": id })),
            ("calc", json!({ "id": id })),
            (
                "update_job",
                json!({ "id": id, "name": "B", "summary": "x" }),
            ),
            ("create_standard_roof", house_args()),
        ] {
            let e = s.call_tool(tool, &args).unwrap_err();
            assert!(e.starts_with("jobs_folder_missing: "), "{tool}: {e}");
            assert!(e.contains(&dir.display().to_string()), "{tool}: {e}");
            assert!(!e.contains("os error"), "{tool}: {e}");
            assert!(!dir.exists(), "{tool} made the folder again");
        }
        for tool in ["get_settings", "tectora_guide", "list_bug_reports"] {
            assert!(s.call_tool(tool, &json!({})).is_ok(), "{tool}");
            assert!(!dir.exists(), "{tool} made the folder again");
        }
        std::fs::rename(&away, &dir).unwrap();
        assert!(s.call_tool("get_project", &json!({ "id": id })).is_ok());
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// The reason of a failed call is logged by its code.
#[test]
fn the_log_knows_the_missing_folder() {
    let e = "jobs_folder_missing: the jobs folder /home/x is gone";
    assert_eq!(crate::protocol::error_code(e), "jobs_folder_missing");
}

/// ERR-04: an image answer reaches the client as its content only, so the
/// notice of the new jobs folder waits: the next call by id is refused.
#[test]
fn an_image_answer_does_not_use_up_the_notice_of_a_new_jobs_folder() {
    let _settings = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let base = temp("image");
    unsafe { std::env::set_var("TECTORA_CONFIG_DIR", base.join("cfg")) };
    let (a, b) = (base.join("libA"), base.join("libB"));
    set_jobs_dir(&a);
    let mut s = Server::from_settings();
    let id = house(&mut s);
    set_jobs_dir(&b);
    std::fs::create_dir_all(&b).unwrap();
    let pdf = b.join("plan.pdf");
    std::fs::write(&pdf, line_pdf()).unwrap();
    let r = s
        .handle(
            &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
            "name": "view_drawing", "arguments": { "path": pdf.display().to_string() } } }),
        )
        .unwrap();
    let shown = r["result"]["content"].as_array().unwrap();
    assert!(shown.iter().any(|c| c["type"] == "image"), "no image");
    let e = s
        .call_tool("get_project", &json!({ "id": id }))
        .unwrap_err();
    assert!(e.contains("jobs folder changed"), "{e}");
    assert!(e.contains("libA") && e.contains("libB"), "{e}");
    let _ = std::fs::remove_dir_all(&base);
}

/// ERR-20: a message with an id is a request, whatever its method is called.
#[test]
fn a_request_named_like_a_notification_is_answered() {
    let mut s = server();
    let method = "notifications/x";
    let r = s
        .handle(&json!({ "jsonrpc": "2.0", "id": 900, "method": method }))
        .expect("no answer");
    assert_eq!(
        (&r["id"], &r["error"]["code"]),
        (&json!(900), &json!(-32601))
    );
    for m in [method, "notifications/initialized"] {
        assert!(
            s.handle(&json!({ "jsonrpc": "2.0", "method": m }))
                .is_none()
        );
    }
}

/// ERR-08 / WALLS-12 / RES-19 / SES-05: 1.0 is the whole number 1 wherever
/// the shared readers read one, as the tools' schemas say.
#[test]
fn a_whole_number_written_with_a_point_is_taken() {
    let mut s = server();
    let id = house(&mut s);
    for change in [
        json!({ "index": 1.0, "material": 2.0 }),
        json!({ "indices": [0.0, 2.0], "eave_height": 3.2 }),
        json!({ "index": 0, "priority": 1.0 }),
    ] {
        let r = edges(&mut s, &id, &change).unwrap_or_else(|e| panic!("{change}: {e}"));
        assert_eq!(r["saved"], true, "{change}: {r}");
    }
    let p = s.store.load(&id).unwrap();
    assert_eq!(p.parts[0].edges[1].material, 2);
    assert_eq!(p.parts[0].edges[0].priority, 1);
    for (tool, args) in [
        (
            "transform_part",
            json!({ "id": id, "part": 0.0, "op": "move", "dx": 1, "dy": 0, "copies": 1.0, "summary": "x" }),
        ),
        (
            "edit_walls",
            json!({ "id": id, "part": 0.0, "summary": "x",
            "operations": [{ "op": "bend_wall", "index": 0.0, "bulge": 0.5, "segments": 4.0 }] }),
        ),
        (
            "set_part_height",
            json!({ "id": id, "part": 1.0, "eave_height": 4, "summary": "x" }),
        ),
    ] {
        s.call_tool(tool, &args)
            .unwrap_or_else(|e| panic!("{tool}: {e}"));
    }
}

/// The same readers name the argument and the value of any other number.
#[test]
fn a_number_that_is_not_whole_or_out_of_bounds_is_refused_in_words() {
    let mut s = server();
    let id = house(&mut s);
    let change = |c: Value| json!({ "id": id, "changes": [c], "summary": "x" });
    let part = |tool: &str, part: Value| match tool {
        "set_part_height" => json!({ "id": id, "part": part, "height": 5, "summary": "x" }),
        _ => json!({ "id": id, "part": part, "changes": [], "summary": "x" }),
    };
    for (tool, args, says) in [
        (
            "update_edges",
            change(json!({ "index": 1.5, "pitch_deg": 30 })),
            "index` must be a whole number, not 1.5",
        ),
        (
            "update_edges",
            change(json!({ "index": -1, "pitch_deg": 30 })),
            "`index` must be an edge number from 0, not -1",
        ),
        (
            "update_edges",
            change(json!({ "indices": [0, -2], "pitch_deg": 30 })),
            "`indices[1]` must be an edge number from 0, not -2",
        ),
        (
            "update_edges",
            part("update_edges", json!(-1)),
            "`part` must be a part index from 0, not -1",
        ),
        (
            "set_part_height",
            part("set_part_height", json!(-1)),
            "`part` must be a whole number from 0, not -1",
        ),
        (
            "set_part_height",
            part("set_part_height", json!(1e30)),
            "`part` must be at most ",
        ),
        (
            "update_edges",
            change(json!({ "index": 0, "material": 0 })),
            "`material` must be a whole number from 1, not 0",
        ),
        (
            "update_edges",
            change(json!({ "index": 0, "material": 256 })),
            "`material` must be at most 255, not 256",
        ),
        (
            "update_edges",
            change(json!({ "index": 0, "pitch_deg": 1e308 })),
            "`pitch_deg` is out of range",
        ),
        (
            "update_edges",
            change(json!({ "index": 0, "breaks": [null] })),
            "breaks[0]: missing argument `height`",
        ),
        (
            "update_edges",
            change(json!({ "index": 1, "half_hip": { "height": 4, "pitch_deg": null } })),
            "half_hip: missing argument `pitch_deg`",
        ),
        (
            "transform_part",
            json!({ "id": id, "op": "move", "dx": 1e308, "dy": 0, "summary": "x" }),
            "`dx` is out of range",
        ),
        (
            "transform_part",
            json!({ "id": id, "op": "move", "dx": 1, "dy": 0, "copies": -1, "summary": "x" }),
            "`copies` must be a whole number from 0, not -1",
        ),
        (
            "set_outline",
            json!({ "id": id, "points": [[0, 0], [5, 0], [5, 1e308]], "summary": "x" }),
            "`points[2]` is out of range",
        ),
        (
            "set_outline",
            json!({ "id": id, "points": 5, "summary": "x" }),
            "`points` must be array, not 5",
        ),
    ] {
        let e = refused(&mut s, &id, tool, &args);
        assert!(e.contains(says), "{tool} {args}: {e}");
    }
}

/// ERR-09 / WALLS-08: null is left out, in a change of walls, in the
/// defaults of a new building and in the entries of its walls.
#[test]
fn null_for_an_optional_argument_is_left_out() {
    let mut s = server();
    let id = house(&mut s);
    let nulls = json!({ "gable": null, "eave_height": null, "overhang": null, "material": null,
        "priority": null, "clad": null, "roof_continues": null });
    let with = |more: Value| {
        let mut v = nulls.clone();
        for (k, x) in more.as_object().unwrap() {
            v[k] = x.clone();
        }
        v
    };
    for (change, walls) in [
        (
            json!({ "index": 0, "indices": null, "all": null, "pitch_deg": 30 }),
            vec![0],
        ),
        (
            json!({ "index": null, "indices": [2], "pitch_deg": 31 }),
            vec![2],
        ),
        (
            json!({ "index": null, "all": true, "eave_height": 3.3 }),
            vec![],
        ),
    ] {
        let before = s.store.load(&id).unwrap();
        edges(&mut s, &id, &with(change.clone())).unwrap_or_else(|e| panic!("{change}: {e}"));
        let after = s.store.load(&id).unwrap();
        for (i, (was, is)) in (before.parts[0].edges.iter())
            .zip(&after.parts[0].edges)
            .enumerate()
        {
            assert_eq!(
                was.pitch_deg != is.pitch_deg,
                walls.contains(&i),
                "{change} wall {i}"
            );
            assert_eq!(
                (was.material, was.priority, was.clad),
                (is.material, is.priority, is.clad)
            );
        }
    }
    // Every selector null is no selector.
    let e = refused(
        &mut s,
        &id,
        "update_edges",
        &json!({ "id": id, "summary": "x",
        "changes": [{ "index": null, "indices": null, "pitch_deg": 30 }] }),
    );
    assert!(e.contains("missing argument `index`"), "{e}");
    let part = json!({ "points": [[20, 0], [26, 0], [26, 5], [20, 5]],
        "defaults": with(json!({ "pitch_deg": 33 })),
        "edges": [nulls, null, with(json!({ "gable": true })), null] });
    let r = s.call_tool(
        "add_part",
        &json!({ "id": id, "part": part, "summary": "x" }),
    );
    r.unwrap();
    let p = s.store.load(&id).unwrap();
    assert!(p.parts[1].edges[2].is_gable());
    assert_eq!(p.parts[1].edges[0].pitch_deg, 33.0);
}

/// WALLS-06: the pitch in `defaults` is judged as every other wall pitch.
#[test]
fn a_default_pitch_of_90_or_more_is_refused_as_a_walls_pitch_is() {
    let mut s = server();
    let id = house(&mut s);
    let jobs = s.store.scan().unwrap().0.len();
    let points = json!([[20, 0], [26, 0], [26, 5], [20, 5]]);
    for pitch in [90.0, 95.0, 120.0, 178.0] {
        let part = json!({ "points": points, "defaults": { "pitch_deg": pitch } });
        let says = format!("pitch_deg {pitch} must be below 90");
        let direct = edges(&mut s, &id, &json!({ "index": 0, "pitch_deg": pitch })).unwrap_err();
        assert!(direct.contains(&says), "{direct}");
        let add = json!({ "id": id, "part": part, "summary": "x" });
        let e = refused(&mut s, &id, "add_part", &add);
        assert!(e.contains(&says), "{e}");
        let e = s
            .call_tool(
                "create_project",
                &json!({ "name": "New", "parts": [part], "summary": "x" }),
            )
            .unwrap_err();
        assert!(e.contains(&says), "{e}");
    }
    assert_eq!(s.store.scan().unwrap().0.len(), jobs, "a job was made");
    // Inside the range it is never refused.
    let part = json!({ "points": points, "defaults": { "pitch_deg": 89.998 } });
    let add = json!({ "id": id, "part": part, "summary": "x" });
    s.call_tool("add_part", &add).unwrap();
}

/// The house with every eave at `pitch`.
fn at_pitch(p: &Project, pitch: f64) -> Project {
    let mut p = p.clone();
    for e in p.parts[0].edges.iter_mut().filter(|e| !e.is_gable()) {
        e.pitch_deg = pitch;
    }
    p
}

/// WR-06 (`DATA-006`): another writer steepens the roof between the load and
/// the save of an offer. The offer is merged onto that roof and stores its
/// figures, not those of the roof before.
#[test]
fn an_offer_merged_onto_another_roof_stores_the_figures_of_that_roof() {
    let mut s = server();
    let offer = |p: &mut Project| {
        p.result_snapshot = Some(take_checked(p).unwrap());
        p.job.status = tectora_core::JobStatus::Offer;
    };
    // As `store_result`: the figures without a new status.
    let result = |p: &mut Project| p.result_snapshot = Some(take_checked(p).unwrap());
    for (what, act) in [("offer", offer as fn(&mut Project)), ("result", result)] {
        let id = house(&mut s);
        let loaded = s.store.load(&id).unwrap();
        let mut ours = loaded.clone();
        act(&mut ours);
        let theirs = at_pitch(&loaded, 50.0);
        s.store
            .save_as(Some(id.clone()), &theirs, "Codex", "Steeper")
            .unwrap();
        s.save_onto_current(&id, &loaded, &ours, what).unwrap();
        let saved = s.store.load(&id).unwrap();
        assert_eq!(saved.parts, theirs.parts, "{what}: the other edit is lost");
        assert_eq!(saved.job.status, ours.job.status);
        let stored = saved.result_snapshot.as_ref().unwrap().roof_area;
        let area = |p: &Project| take_checked(p).unwrap().roof_area;
        assert!((area(&theirs) - area(&loaded)).abs() > 1.0);
        assert!((stored - area(&theirs)).abs() < 1e-9, "{what}: {stored}");
    }
}

/// The result an earlier offer stored stays the offer's when the status goes
/// on, merged onto another roof or not.
#[test]
fn a_merged_order_keeps_the_figures_of_its_offer() {
    let mut s = server();
    let id = house(&mut s);
    let status = json!({ "id": id, "status": "offer", "summary": "offer" });
    s.call_tool("update_job", &status).unwrap();
    let loaded = s.store.load(&id).unwrap();
    let mut ours = loaded.clone();
    ours.job.status = tectora_core::JobStatus::Ordered;
    s.store
        .save_as(
            Some(id.clone()),
            &at_pitch(&loaded, 50.0),
            "Codex",
            "Steeper",
        )
        .unwrap();
    s.save_onto_current(&id, &loaded, &ours, "ordered").unwrap();
    let saved = s.store.load(&id).unwrap();
    assert_eq!(saved.job.status, tectora_core::JobStatus::Ordered);
    assert_eq!(saved.result_snapshot, loaded.result_snapshot);
}

/// HALFHIP-BOUND: a half-hip and a pitch break are at most as high as an
/// eave, in every tool that takes them. A higher one the job already holds
/// stays, also when the list it is in is sent again (`INP-002`).
#[test]
fn a_half_hip_or_a_break_above_1000_m_is_refused_as_an_eave_is() {
    let mut s = server();
    let id = house(&mut s);
    let points = json!([[20, 0], [26, 0], [26, 5], [20, 5]]);
    let half_hip = |h: f64| json!({ "gable": true, "half_hip": { "height": h, "pitch_deg": 40 } });
    let breaks = |h: f64| json!({ "gable": false, "breaks": [{ "height": h, "pitch_deg": 30 }] });
    let shapes: [(&dyn Fn(f64) -> Value, &str); 2] = [
        (&half_hip, "a half-hip height is at most 1000 m, not 1000.1"),
        (
            &breaks,
            "a pitch break height is at most 1000 m, not 1000.1",
        ),
    ];
    for (fields, says) in shapes {
        let calls = |h: f64| {
            let mut change = fields(h);
            change["index"] = json!(1);
            let whole = json!({ "points": points, "defaults": fields(h) });
            let wall = json!({ "points": points, "edges": [{}, fields(h), {}, {}] });
            let mut calls = vec![(
                "update_edges",
                json!({ "id": id, "part": 0, "changes": [change], "summary": "x" }),
            )];
            for part in [whole, wall] {
                calls.push((
                    "add_part",
                    json!({ "id": id, "part": part, "summary": "x" }),
                ));
                calls.push((
                    "create_project",
                    json!({ "name": "New", "parts": [part], "summary": "x" }),
                ));
            }
            calls
        };
        let jobs = s.store.scan().unwrap().0.len();
        for (tool, args) in calls(1000.1) {
            let e = refused(&mut s, &id, tool, &args);
            assert!(e.contains(says), "{tool}: {e}");
        }
        assert_eq!(s.store.scan().unwrap().0.len(), jobs, "a job was made");
        for (tool, args) in calls(1000.0) {
            s.call_tool(tool, &args)
                .unwrap_or_else(|e| panic!("{tool} {args}: {e}"));
        }
    }

    let id = house(&mut s);
    let mut p = s.store.load(&id).unwrap();
    p.parts[0].edges[0].breaks = vec![tectora_core::PitchBreak {
        height: 1200.0,
        pitch_deg: 20.0,
    }];
    s.store.save(Some(id.clone()), &p).unwrap();
    let list = |more: f64| {
        json!({ "index": 0, "breaks": [{ "height": more, "pitch_deg": 30 },
            { "height": 1200, "pitch_deg": 20 }] })
    };
    edges(&mut s, &id, &list(5.0)).unwrap();
    let e = edges(&mut s, &id, &list(1100.0)).unwrap_err();
    assert!(e.contains("at most 1000 m, not 1100"), "{e}");
}
