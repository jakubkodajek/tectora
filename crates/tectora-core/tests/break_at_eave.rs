//! `INP-002`, `MODEL-006`, `MODEL-007`: a pitch break a hair below its wall's
//! eave or half-hip. No write introduces one; one a job was stored with is
//! calculated as the break at that height, never with the two pitches
//! swapped.

use serde_json::json;
use tectora_core::check::WarningKind;
use tectora_core::edit::check_written;
use tectora_core::model::{HalfHip, PitchBreak};
use tectora_core::{EdgeDef, Project};

mod support;

use support::{G, Roof, calc, cos, kinds, rect, tan};

/// Heights below 3.0 that a stored job may have, to the full 5 mm.
const BELOW: [f64; 5] = [2.9999999, 2.999, 2.998, 2.996, 2.995];

/// The hip house 10 x 8 m, 40 degrees, eaves at 3.0.
fn house(overhang: f64) -> Project {
    rect(10.0, 8.0, [(40.0, 3.0, overhang); 4])
}

fn to_60(height: f64) -> Vec<PitchBreak> {
    vec![PitchBreak {
        height,
        pitch_deg: 60.0,
    }]
}

/// `p` written to a job file and read back.
fn stored(p: &Project) -> Project {
    Project::from_json(&serde_json::to_string(p).unwrap()).expect("the job opens")
}

/// [`house`] with a break to 60 degrees at `height` on wall `wall`.
fn broken(wall: usize, height: f64, overhang: f64) -> Project {
    let mut p = house(overhang);
    p.parts[0].edges[wall].breaks = to_60(height);
    p
}

/// Everything the calculation gives, the 3D corners included.
fn all_of(r: &Roof) -> String {
    format!("{:?}", r.geos)
}

/// The end planes at 40 degrees meet 5 tan 40 up; there the plane at 60
/// from the eave of a 10 m wall is 5 tan 40 / tan 60 in, a triangle.
#[test]
fn a_stored_break_a_hair_below_the_eave_is_the_break_at_the_eave() {
    let at = calc(&broken(0, 3.0, 0.0));
    let steep = 10.0 * (5.0 * tan(40.0) / tan(60.0)) / 2.0;
    let want = steep / cos(60.0) + (80.0 - steep) / cos(40.0);
    assert!((at.area - want).abs() < 1e-6, "{} {want}", at.area);
    assert_eq!(at.line("c"), 0.0);
    for overhang in [0.0, 0.5] {
        for wall in 0..4 {
            let at = calc(&broken(wall, 3.0, overhang));
            for h in BELOW {
                let got = calc(&stored(&broken(wall, h, overhang)));
                let what = format!("wall {wall}, overhang {overhang}, break at {h}");
                assert_eq!(got.area, at.area, "{what}");
                assert_eq!(got.lines, at.lines, "{what}");
                assert_eq!(all_of(&got), all_of(&at), "{what}");
            }
        }
    }
}

/// The breaks above it stay, whatever their order in the job.
#[test]
fn the_breaks_above_a_stored_one_at_the_eave_stay() {
    let roof = |h: f64, turned: bool| {
        let mut p = broken(0, h, 0.5);
        let breaks = &mut p.parts[0].edges[0].breaks;
        breaks.push(PitchBreak {
            height: 4.0,
            pitch_deg: 30.0,
        });
        if turned {
            breaks.reverse();
        }
        calc(&stored(&p))
    };
    let at = roof(3.0, false);
    assert!(at.line("c") > 1.0);
    for h in BELOW {
        assert_eq!(all_of(&roof(h, false)), all_of(&at), "{h}");
        assert_eq!(all_of(&roof(h, true)), all_of(&at), "{h} turned");
    }
}

/// 40 degrees from the half-hip at 5.0, 60 from the break: one within 5 mm
/// below the half-hip is the break at it, as `INP-002` counts them one
/// height. The warning it has stays.
#[test]
fn a_stored_break_a_hair_below_the_half_hip_is_the_break_at_it() {
    let roof = |h: f64| {
        let mut p = broken(1, h, 0.0);
        let e = &mut p.parts[0].edges[1];
        e.pitch_deg = G;
        e.half_hip = Some(HalfHip {
            height: 5.0,
            pitch_deg: 40.0,
        });
        calc(&stored(&p))
    };
    let at = roof(5.0);
    assert_eq!(at.line("c"), 0.0);
    for h in [4.9999999, 4.999, 4.998, 4.996, 4.995] {
        let got = roof(h);
        assert_eq!(got.area, at.area, "{h}");
        assert_eq!(got.lines, at.lines, "{h}");
        assert_eq!(kinds(&got, 0), [WarningKind::BreakBelowHalfHip], "{h}");
    }
}

/// A half-hip a hair below the eave needs no such rule: its roof goes over
/// into the one at the eave, by no more than the height asks.
#[test]
fn a_stored_half_hip_a_hair_below_the_eave_is_nearly_the_one_at_the_eave() {
    let roof = |h: f64| {
        let mut p = house(0.0);
        let e = &mut p.parts[0].edges[0];
        e.pitch_deg = G;
        e.half_hip = Some(HalfHip {
            height: h,
            pitch_deg: 60.0,
        });
        calc(&stored(&p))
    };
    let at = roof(3.0);
    for h in BELOW {
        let got = roof(h);
        assert!((got.area - at.area).abs() < 0.03, "{h}: {}", got.area);
        for code in ["F", "G", "T", "c"] {
            let off = (got.line(code) - at.line(code)).abs();
            assert!(off < 0.01, "{h}: {code} {}", got.line(code));
        }
    }
}

type Change = Box<dyn Fn(&mut EdgeDef)>;

#[test]
fn a_write_refuses_a_break_a_hair_below_the_eave() {
    let before = house(0.0);
    let write = |change: &dyn Fn(&mut EdgeDef)| {
        let mut after = before.clone();
        change(&mut after.parts[0].edges[0]);
        (
            check_written(Some(&before), &after),
            check_written(None, &after),
        )
    };
    let mut refused: Vec<(String, Change)> = (BELOW.iter())
        .map(|&h| {
            let set: Change = Box::new(move |e| e.breaks = to_60(h));
            (format!("break at {h}"), set)
        })
        .collect();
    refused.push((
        "eave put above its break".into(),
        Box::new(|e| {
            e.breaks = to_60(3.0);
            e.eave_height = 3.002;
        }),
    ));
    for (what, change) in &refused {
        let (edit, new) = write(change);
        for (route, r) in [("edit", edit), ("new job", new)] {
            let e = r.expect_err(&format!("{what}, {route}"));
            assert_eq!(e.code, "wall_rule", "{what}, {route}");
            assert!(
                e.detail.starts_with("edge 0: break_below_eave: "),
                "{what}, {route}: {}",
                e.detail
            );
        }
    }
    // On the eave, by what the digits of a sum leave too, and above it.
    for h in [3.0, 0.1 + 2.9, 3.0_f64.next_down(), 3.001] {
        let (edit, new) = write(&|e: &mut EdgeDef| e.breaks = to_60(h));
        assert!(edit.is_ok() && new.is_ok(), "{h}: {edit:?} {new:?}");
    }
}

#[test]
fn a_stored_break_a_hair_below_the_eave_stops_no_other_edit() {
    let was = stored(&broken(0, 2.998, 0.5));
    assert!(was.problems().is_empty());
    let mut edit = was.clone();
    edit.parts[0].edges[2].material = 2;
    let mut moved = was.clone();
    for e in &mut moved.parts[0].edges {
        e.start.x += 20.0;
    }
    let mut copied = was.clone();
    copied.parts.push(moved.parts[0].clone());
    for (what, after) in [("edit", &edit), ("move", &moved), ("copy", &copied)] {
        let r = check_written(Some(&was), after);
        assert!(r.is_ok(), "{what}: {r:?}");
    }
    // Another wall's break there is new, unless it is this wall copied.
    let mut worse = was.clone();
    worse.parts[0].edges[1].breaks = to_60(2.997);
    let e = check_written(Some(&was), &worse).unwrap_err();
    assert!(e.detail.starts_with("edge 1: break_below_eave"), "{e:?}");
}

/// A dormer on such a wall stands on the plane of the wall's profile too.
#[test]
fn a_dormer_on_a_wall_with_a_stored_break_at_the_eave_keeps_its_host() {
    let roof = |h: f64| {
        let mut v = serde_json::to_value(broken(0, h, 0.5)).unwrap();
        let wall = |x: f64, y: f64, pitch: f64| json!({ "start": { "x": x, "y": y }, "pitch_deg": pitch, "eave_height": 5.5, "overhang": 0.0 });
        v["dormers"] = json!([{
            "edges": [wall(4.0, 2.0, 35.0), wall(4.0, 0.5, G), wall(6.0, 0.5, 35.0)],
            "end": { "x": 6.0, "y": 2.0 },
            "host_wall": [{ "x": 0.0, "y": 0.0 }, { "x": 10.0, "y": 0.0 }],
        }]);
        calc(&Project::from_json(&v.to_string()).expect("the job opens"))
    };
    let at = roof(3.0);
    assert_eq!(kinds(&at, 0), []);
    let plain = calc(&broken(0, 3.0, 0.5));
    assert!((at.area - plain.area).abs() > 0.1, "the dormer has a roof");
    for h in BELOW {
        assert_eq!(all_of(&roof(h)), all_of(&at), "{h}");
    }
}

/// 2.7 - 2.695 is a hair more than 5 mm as binary numbers and 3.3 - 3.295 a hair
/// less: whether the building has a roof is the same at every eave height typed
/// to the decimetre (`LEVEL_SLACK`). 6 mm below is a wrong input at each.
#[test]
fn a_stored_break_five_millimetres_below_has_its_roof_at_every_eave_height() {
    let typed = |mm: u32| f64::from(mm) / 1000.0;
    let job = |eave: u32, height: u32| {
        let mut p = rect(10.0, 8.0, [(40.0, typed(eave), 0.5); 4]);
        p.parts[0].edges[0].breaks = to_60(typed(height));
        stored(&p)
    };
    let mut bad = Vec::new();
    for eave in (2000..8000).step_by(100) {
        let (at, near) = (calc(&job(eave, eave)), job(eave, eave - 5));
        assert!(at.area > 100.0, "{eave}: {}", at.area);
        let got = calc(&near);
        if !near.problems().is_empty() || all_of(&got) != all_of(&at) {
            bad.push(format!("{eave}: {} for {}", got.area, at.area));
        }
        let far = job(eave, eave - 6);
        let codes: Vec<_> = far.problems().iter().map(|p| p.code).collect();
        assert_eq!(codes, ["break_below_eave"], "{eave}");
        assert_eq!(calc(&far).area, 0.0, "{eave}");
        // To the millimetre below, a new one is refused all the same.
        let e = check_written(None, &near).unwrap_err();
        assert!(e.detail.starts_with("edge 0: break_below_eave"), "{e:?}");
    }
    assert!(bad.is_empty(), "{} of 60: {bad:#?}", bad.len());
}

/// The same below a half-hip 2 m above the eave (`MODEL-007`).
#[test]
fn a_stored_break_five_millimetres_below_a_half_hip_is_at_it_at_every_height() {
    let typed = |mm: u32| f64::from(mm) / 1000.0;
    for eave in (2000..8000).step_by(100) {
        let roof = |height: u32| {
            let mut p = rect(10.0, 8.0, [(40.0, typed(eave), 0.0); 4]);
            let e = &mut p.parts[0].edges[1];
            e.pitch_deg = G;
            e.half_hip = Some(HalfHip {
                height: typed(eave + 2000),
                pitch_deg: 40.0,
            });
            e.breaks = to_60(typed(height));
            calc(&stored(&p))
        };
        let (at, got) = (roof(eave + 2000), roof(eave + 1995));
        assert!(at.area > 80.0, "{eave}: {}", at.area);
        assert_eq!((got.area, &got.lines), (at.area, &at.lines), "{eave}");
    }
}

/// The building's eave height moved carries a break at the eave along, also to
/// a height finer than the millimetre the moved heights are stored to: it
/// stays at the eave, and the house keeps its roof. At whole millimetres
/// nothing is stored otherwise than by the millimetre.
#[test]
fn a_break_at_the_eave_stays_there_when_the_eave_height_is_moved() {
    use tectora_core::edit::height::set_part_eave_height;
    let was = broken(0, 3.0, 0.0);
    let flat = |r: &Roof| (r.area, r.lines.clone());
    let want = flat(&calc(&was));
    assert!((want.0 - 112.845).abs() < 0.001, "{}", want.0);
    let finer = (0..20).map(|k| f64::from(200_043_719 + 30_000_000 * k) / 1e8);
    for eave in [3.0004, 3.1234, 27_182_818.0 / 1e7]
        .into_iter()
        .chain(finer)
    {
        let mut p = was.clone();
        // And one 2 m above the eave, as the millimetre has it.
        p.parts[0].edges[2].breaks = to_60(5.0);
        // Heights are stored to the millimetre (HEIGHT-01): 3.0004 is the
        // 3.0 the house has, so nothing changes.
        let stored = (eave * 1000.0).round() / 1000.0;
        let changed = set_part_eave_height(&mut p, 0, eave).unwrap();
        assert_eq!(changed, stored != 3.0, "{eave}");
        let e = &p.parts[0].edges[0];
        assert_eq!(e.eave_height, stored);
        assert!(e.breaks[0].height >= stored, "{eave}: {:?}", e.breaks);
        assert!(check_written(Some(&was), &p).is_ok(), "{eave}");
        let above = p.parts[0].edges[2].breaks[0].height;
        assert_eq!(above, ((eave + 2.0) * 1000.0).round() / 1000.0);
        p.parts[0].edges[2].breaks.clear();
        let got = flat(&calc(&p));
        assert!((got.0 - want.0).abs() < 1e-6, "{eave}: {} {want:?}", got.0);
        assert!(got.1.keys().eq(want.1.keys()), "{eave}: {:?}", got.1);
        for (code, l) in &got.1 {
            assert!((l - want.1[code]).abs() < 1e-6, "{eave}: {code} {l}");
        }
    }
    for mm in [2000, 2719, 3001, 3123, 4100, 7777] {
        let eave = f64::from(mm) / 1000.0;
        let mut p = was.clone();
        assert!(set_part_eave_height(&mut p, 0, eave).unwrap(), "{eave}");
        assert_eq!(p.parts[0].edges[0].breaks, to_60(eave));
    }
}

/// Eave heights finer than a millimetre, each a whole number of millimetres from
/// the one before: two pairs, and 100 each that round down and up to the
/// millimetre.
fn whole_millimetres_apart() -> Vec<Vec<f64>> {
    let typed = |v: u32| f64::from(v) / 1e4;
    let chain = |last: u32| {
        let at = |k: u32| typed(20_000 + 10 * ((k * k * 37 + k * 911) % 6000) + last);
        (0..=100).map(at).collect()
    };
    vec![
        vec![3.1234, 3.6234],
        vec![3.0004, 4.0004],
        chain(4),
        chain(6),
    ]
}

/// The eave height moved on from one finer than a millimetre, by whole
/// millimetres too: nothing in the way it goes says so, the break is at the eave
/// all the same.
#[test]
fn a_break_at_an_eave_finer_than_a_millimetre_stays_there_when_moved_again() {
    use tectora_core::edit::height::set_part_eave_height;
    let want = calc(&broken(0, 3.0, 0.0));
    let (mut bad, mut moves) = (Vec::new(), 0);
    for chain in whole_millimetres_apart() {
        let mut was = house(0.0);
        for e in &mut was.parts[0].edges {
            e.eave_height = chain[0];
        }
        was.parts[0].edges[0].breaks = to_60(chain[0]);
        for &eave in &chain[1..] {
            moves += 1;
            let mut p = was.clone();
            assert!(set_part_eave_height(&mut p, 0, eave).unwrap(), "{eave}");
            let at = p.parts[0].edges[0].breaks[0].height;
            let got = calc(&p);
            let same =
                (got.area - want.area).abs() < 1e-6 && got.lines.keys().eq(want.lines.keys());
            // Heights are stored to the millimetre (HEIGHT-01).
            let stored = (eave * 1000.0).round() / 1000.0;
            if at < stored || check_written(Some(&was), &p).is_err() || !same {
                bad.push(format!(
                    "{eave}: break at {at}, {} {:?}",
                    got.area, got.lines
                ));
            }
            p.parts[0].edges[0].breaks = to_60(eave);
            was = p;
        }
    }
    let first = bad[..bad.len().min(4)].join("\n");
    assert!(bad.is_empty(), "{} of {moves}:\n{first}", bad.len());
}
