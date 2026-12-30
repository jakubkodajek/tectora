//! `INP-007`, `MODEL-021`: which writes may leave a wall without length in a
//! building (owner decision 2026-12-29: none may bring one in). Hunt
//! 2026-12-29-ban-point-walls: BAN-01 (Undo and an edit in one save), BAN-02
//! (a wall without length that says no direction), BAN-04 (several edits in
//! one write). The ban of direction changes itself is judged in
//! `buildable.rs`, the routes through the store in
//! `stored_direction_change.rs`.
//!
//! The house is 10 x 8 m, all walls eaves of 35 degrees at 3 m with 0.5 m of
//! overhang.

use tectora_core::calc::generate_project;
use tectora_core::commands::{self, RestoredObjects};
use tectora_core::edit::buildable::first_unbuildable;
use tectora_core::edit::plain_edge;
use tectora_core::edit::transform::{PlanMap, transform_part};
use tectora_core::geom::Point2;
use tectora_core::jobcommands::{save_project, save_project_checked};
use tectora_core::model::{Project, RoofPart};
use tectora_core::store::{Store, USER_ACTOR, now_ms};

const HOUSE: [f64; 4] = [0.0, 0.0, 10.0, 8.0];

/// A building of `w` x `d` m from its south-west corner.
fn part([x, y, w, d]: [f64; 4]) -> RoofPart {
    let corners = [(x, y), (x + w, y), (x + w, y + d), (x, y + d)];
    let wall = |&(x, y): &(f64, f64)| plain_edge(Point2::new(x, y), 35.0, 3.0, 0.5);
    RoofPart::new("House", corners.iter().map(wall).collect())
}

fn job(parts: Vec<RoofPart>) -> Project {
    let mut p = Project::new("Job");
    p.parts = parts;
    p
}

/// `p` stored with a direction change in its south-east corner.
fn marked(mut p: RoofPart) -> RoofPart {
    let mut wall = p.edges[1].clone();
    wall.direction_rad = Some(std::f64::consts::FRAC_PI_4);
    p.edges.insert(1, wall);
    p
}

/// `p` with a corner `d` m after its south-west one, on the south wall: wall
/// 0 is `d` m long. At the origin the length is `d` to the last bit.
fn short(mut p: RoofPart, d: f64) -> RoofPart {
    let mut wall = p.edges[0].clone();
    wall.start.x += d;
    p.edges.insert(1, wall);
    p
}

/// `p` drawn with its south-west corner twice.
fn doubled(p: RoofPart) -> RoofPart {
    short(p, 0.0)
}

fn moved(p: &RoofPart, dx: f64, dy: f64) -> RoofPart {
    let mut p = p.clone();
    for e in &mut p.edges {
        e.start = Point2::new(e.start.x + dx, e.start.y + dy);
    }
    p
}

fn area(p: &Project) -> f64 {
    (generate_project(p).iter().flat_map(|g| &g.faces))
        .map(|f| f.area)
        .sum()
}

/// The refusal of a write as `code: part i, edge k`; the editor's save, the
/// editor's question before an edit and the check of every route agree.
fn refused(before: Option<&Project>, after: &Project) -> Option<String> {
    let states: Vec<&Project> = before.into_iter().collect();
    let found = first_unbuildable(&states, None, after);
    let save = commands::check_write(before, after).map_err(|e| (e.code, e.detail));
    let every = tectora_core::edit::check_written(before, after).map_err(|e| (e.code, e.detail));
    match &found {
        Some(r) => {
            assert_eq!(save, Err(("not_buildable", r.text())));
            assert_eq!(every, Err(("not_buildable", r.text())));
        }
        None => assert_eq!((save, every), (Ok(()), Ok(()))),
    }
    if let Some(b) = before {
        let told = commands::check_wall_rules(b, after).unwrap();
        assert_eq!(told, serde_json::to_value(&found).unwrap());
    }
    found.map(|r| {
        let at = r.text();
        let mut at = at.splitn(3, ": ");
        format!("{}: {}", at.next().unwrap(), at.next().unwrap())
    })
}

/// The editor's save after Undo or Redo put `back` into the job.
fn undone(before: &Project, back: &[&RoofPart], after: &Project) -> Result<(), String> {
    let back = RestoredObjects {
        parts: back.iter().map(|p| (*p).clone()).collect(),
        ..Default::default()
    };
    let r = commands::check_write_restoring(Some(before), after, &back);
    r.map_err(|e| e.detail.split(": ").take(2).collect::<Vec<_>>().join(": "))
}

type Edit = (&'static str, fn(&mut RoofPart));

/// What the editor does to a building in one step, other than to the wall
/// without length itself.
const EDITS: [Edit; 8] = [
    ("the overhang of another wall", |p| {
        p.edges[3].overhang = 0.8
    }),
    ("the eave of another wall", |p| p.edges[3].eave_height = 3.5),
    ("a gable", |p| p.edges[4].pitch_deg = 90.0),
    ("another name", |p| p.name = "Barn".into()),
    ("the building's height", |p| p.height = Some(6.0)),
    ("another corner dragged", |p| {
        p.edges[3].start = Point2::new(11.0, 9.0)
    }),
    ("height and overhang to all", |p| {
        for e in &mut p.edges {
            (e.eave_height, e.overhang) = (3.5, 0.8);
        }
    }),
    ("moved", |p| *p = moved(p, 3.0, 20.0)),
];

/// BAN-01: the wall is deleted and saved, Undo brings it back, and one more
/// edit lands in the same save. The building is one the job had.
#[test]
fn an_edit_right_after_undo_of_a_deleted_direction_change_is_saved() {
    let stored = marked(part(HOUSE));
    let now = job(vec![part(HOUSE)]);
    let alone = job(vec![stored.clone()]);
    assert_eq!(undone(&now, &[&stored], &alone), Ok(()), "Undo alone");
    for (what, edit) in EDITS {
        let mut next = stored.clone();
        edit(&mut next);
        let after = job(vec![next]);
        assert_eq!(undone(&now, &[&stored], &after), Ok(()), "{what}");
        // Without the Undo it is a new one.
        assert_eq!(
            refused(Some(&now), &after).as_deref(),
            Some("direction_change: part 0, edge 1"),
            "{what}"
        );
    }
    // Two buildings came back by Undo, each edited since.
    let two = [stored.clone(), marked(part([30.0, 0.0, 7.0, 6.0]))];
    let now = job(vec![part(HOUSE), part([30.0, 0.0, 7.0, 6.0])]);
    let mut after = job(two.to_vec());
    after.parts.iter_mut().for_each(EDITS[0].1);
    assert_eq!(undone(&now, &[&two[0], &two[1]], &after), Ok(()));
    // The whole building was deleted, not the wall.
    let mut after = job(vec![stored.clone()]);
    EDITS[0].1(&mut after.parts[0]);
    assert_eq!(undone(&job(vec![]), &[&stored], &after), Ok(()));
}

/// BAN-01: what Undo put back is the building's own state and no right for
/// another: several states of one building excuse that one alone.
#[test]
fn undo_of_a_direction_change_excuses_one_building_only() {
    let stored = marked(part(HOUSE));
    let mut edited = stored.clone();
    EDITS[0].1(&mut edited);
    let plain = part(HOUSE);
    let now = job(vec![plain.clone()]);
    let copy = moved(&edited, 30.0, 0.0);
    let copied = job(vec![edited.clone(), copy]);
    // The editor remembers each state it steps through.
    for (what, back) in [
        ("one state", vec![&stored]),
        ("two states of it", vec![&stored, &edited]),
        ("and the one without", vec![&stored, &plain, &edited]),
    ] {
        assert_eq!(
            undone(&now, &back, &copied),
            Err("direction_change: part 1, edge 1".into()),
            "{what}"
        );
    }
    // A second house that never had one, beside the edited first.
    let garage = [30.0, 0.0, 7.0, 6.0];
    let now = job(vec![part(HOUSE), part(garage)]);
    let after = job(vec![edited, marked(part(garage))]);
    assert_eq!(
        undone(&now, &[&stored, &part(garage)], &after),
        Err("direction_change: part 1, edge 1".into())
    );
}

/// BAN-02: the measure is the calculation's own (`MIN_WALL_LENGTH`, 1 cm,
/// `zero_length_wall`): what it takes as without length and leaves the
/// building out for is refused, a wall of 1 cm is a wall.
#[test]
fn a_wall_the_calculation_takes_as_without_length_is_refused() {
    let was = job(vec![part(HOUSE)]);
    let roof = 11.0 * 9.0 / 35f64.to_radians().cos();
    let below = 0.01f64.next_down();
    for (d, refuse) in [
        (0.0, true),
        (1e-9, true),
        (0.005, true),
        (0.0099, true),
        (below, true),
        (0.01, false),
        (0.0101, false),
        (0.5, false),
    ] {
        let p = job(vec![short(part(HOUSE), d)]);
        let told = p.problems().iter().any(|q| q.code == "zero_length_wall");
        assert_eq!(told, refuse, "{d}: the calculation");
        let want = refuse.then_some("zero_length_wall: part 0, edge 0");
        assert_eq!(refused(Some(&was), &p).as_deref(), want, "{d}: put in");
        assert_eq!(refused(None, &p).as_deref(), want, "{d}: a new job");
        if !refuse {
            assert!((area(&p) - roof).abs() < 1e-3, "{d}: {}", area(&p));
        }
    }
    // The outline closed on its first corner.
    let mut closed = was.clone();
    let first = closed.parts[0].edges[0].clone();
    closed.parts[0].edges.push(first);
    let want = Some("zero_length_wall: part 0, edge 4");
    assert_eq!(refused(Some(&was), &closed).as_deref(), want);
    // The refusal says what is wrong, not that the outline crosses itself.
    let r = first_unbuildable(&[&was], None, &closed).unwrap().text();
    assert!(r.contains("1 cm"), "{r}");
    assert!(!r.contains("cross"), "{r}");
}

/// BAN-02: each building counts for itself, and a new one or a copy has none.
#[test]
fn a_building_that_is_added_or_copied_has_no_wall_without_length() {
    let garage = [30.0, 0.0, 7.0, 6.0];
    let was = job(vec![part(HOUSE)]);
    let added = job(vec![part(HOUSE), doubled(part(garage))]);
    let want = Some("zero_length_wall: part 1, edge 0");
    assert_eq!(refused(Some(&was), &added).as_deref(), want, "added");
    // Beside one stored with it.
    let stored = job(vec![doubled(part(HOUSE))]);
    let both = job(vec![doubled(part(HOUSE)), doubled(part(garage))]);
    assert_eq!(refused(Some(&stored), &both).as_deref(), want, "beside one");
    // The one loses it, the other gets it.
    let swapped = job(vec![doubled(part(HOUSE)), part(garage)]);
    assert_eq!(
        refused(Some(&added), &swapped).as_deref(),
        Some("zero_length_wall: part 0, edge 0"),
        "swapped"
    );
    // One more in the building that has one.
    let mut two = stored.clone();
    let again = two.parts[0].edges[3].clone();
    two.parts[0].edges.insert(3, again);
    assert_eq!(
        refused(Some(&stored), &two).as_deref(),
        Some("zero_length_wall: part 0, edge 3"),
        "one more"
    );
    // Copied.
    let centre = Point2::new(20.0, 0.0);
    for map in [
        PlanMap::Move { dx: 30.0, dy: 0.0 },
        PlanMap::Rotate { centre, deg: 90.0 },
        PlanMap::Mirror { centre, deg: 90.0 },
    ] {
        let mut p = stored.clone();
        transform_part(&mut p, 0, map, 1);
        let r = refused(Some(&stored), &p).unwrap_or_default();
        assert!(
            r.starts_with("zero_length_wall: part 1, edge "),
            "{map:?}: {r}"
        );
        let e = commands::transform_part(&stored, 0, map, 1).expect_err("copied in the editor");
        assert_eq!(e.code, "not_buildable");
        assert!(e.detail.starts_with("zero_length_wall: part 1"), "{e:?}");
        assert!(commands::transform_part(&stored, 0, map, 0).is_ok());
    }
    // A direction taken away leaves a wall without length and no roof.
    let was = job(vec![marked(part(HOUSE))]);
    let mut p = was.clone();
    p.parts[0].edges[1].direction_rad = None;
    assert_eq!(
        refused(Some(&was), &p).as_deref(),
        Some("zero_length_wall: part 0, edge 1")
    );
}

/// BAN-02: a job stored with one opens, is told as before, is edited and can
/// lose it; Undo brings it back.
#[test]
fn a_stored_wall_without_length_is_told_edited_and_deleted() {
    let garage = [30.0, 0.0, 7.0, 6.0];
    let bad = doubled(part(HOUSE));
    let stored = job(vec![bad.clone(), part(garage)]);
    assert!(stored.check_limits().is_ok());
    let v = commands::calc(&stored).unwrap();
    let said = &v["problems"][0];
    assert_eq!(said["code"], "zero_length_wall");
    assert_eq!((&said["index"], &said["edge"]), (&0.into(), &0.into()));
    let roof = 8.0 * 7.0 / 35f64.to_radians().cos();
    assert!((area(&stored) - roof).abs() < 1e-3, "the garage's alone");
    for (what, edit) in EDITS {
        let mut p = stored.clone();
        edit(&mut p.parts[0]);
        assert_eq!(refused(Some(&stored), &p), None, "{what}");
    }
    let mut p = stored.clone();
    p.parts[1].edges[0].overhang = 0.7;
    assert_eq!(refused(Some(&stored), &p), None, "the garage");
    let mut fewer = stored.clone();
    fewer.parts.remove(1);
    assert_eq!(refused(Some(&stored), &fewer), None, "the garage deleted");
    // Either of its two corners deleted, it is a house again.
    for corner in [0, 1] {
        let mut p = job(vec![bad.clone()]);
        p.parts[0].edges.remove(corner);
        assert_eq!(refused(Some(&stored), &p), None);
        assert!((area(&p) - 11.0 * 9.0 / 35f64.to_radians().cos()).abs() < 1e-3);
        // Deleted and saved, it comes back only by Undo, also edited since.
        let back = job(vec![bad.clone()]);
        let want = Some("zero_length_wall: part 0, edge 0");
        assert_eq!(refused(Some(&p), &back).as_deref(), want);
        assert_eq!(undone(&p, &[&bad], &back), Ok(()));
        for (what, edit) in EDITS {
            let mut next = back.clone();
            edit(&mut next.parts[0]);
            assert_eq!(undone(&p, &[&bad], &next), Ok(()), "{what}");
            next.parts.push(moved(&next.parts[0], 60.0, 0.0));
            let r = undone(&p, &[&bad], &next).unwrap_err();
            assert_eq!(r, "zero_length_wall: part 1, edge 0", "{what}, copied");
        }
    }
}

/// BAN-02: the cheeks of a dormer are walls without length and no building's.
#[test]
fn a_dormer_is_no_wall_without_length_of_a_building() {
    use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
    for was in [job(vec![part(HOUSE)]), job(vec![doubled(part(HOUSE))])] {
        let mut p = was.clone();
        let at = default_params(DormerKind::Gable, Point2::new(4.0, 1.0), 0.0, 4.5);
        p.dormers.push(build_dormer(&at));
        assert_eq!(refused(Some(&was), &p), None);
    }
}

/// BAN-04: in one write the first building is deleted, the one with the wall
/// without length edited and a plain one added. No building has more of them
/// than it had.
#[test]
fn deleting_editing_and_adding_buildings_in_one_write_is_no_new_point_wall() {
    let new = part([50.0, 0.0, 5.0, 5.0]);
    for (what, first) in [
        ("a terrace, two corners shared", [-7.0, 0.0, 7.0, 8.0]),
        ("an equal house apart", [-30.0, 0.0, 10.0, 8.0]),
        ("another house apart", [-30.0, 0.0, 7.0, 6.0]),
    ] {
        for (kind, bad) in [
            ("direction", marked(part(HOUSE))),
            ("no direction", doubled(part(HOUSE))),
        ] {
            let was = job(vec![part(first), bad.clone()]);
            for (step, edit) in EDITS {
                let mut next = bad.clone();
                edit(&mut next);
                let p = job(vec![next.clone(), new.clone()]);
                let at = format!("{what}, {kind}: {step}");
                assert_eq!(refused(Some(&was), &p), None, "{at}");
                // The added one has no right to one by the deleted one.
                let p = job(vec![next, marked(new.clone())]);
                assert_eq!(
                    refused(Some(&was), &p).as_deref(),
                    Some("direction_change: part 1, edge 1"),
                    "{at}, one added"
                );
            }
        }
    }
}

/// A library of one test in a scratch folder.
fn library(tag: &str) -> (Store, std::path::PathBuf) {
    let name = format!("tectora-point-{tag}-{}-{}", now_ms(), std::process::id());
    let dir = std::env::temp_dir().join(name);
    (Store::new(dir.clone()).unwrap(), dir)
}

/// BAN-01 through the app's save into the library: Undo and the edit are in
/// the file, and the save after it goes through too.
#[test]
fn the_editors_save_after_undo_and_an_edit_is_in_the_file() {
    let (store, dir) = library("undo");
    let stored = job(vec![marked(part(HOUSE))]);
    let id = store.save(None, &stored).unwrap();
    let plain = job(vec![part(HOUSE)]);
    save_project_checked(&store, &id, &plain, &stored, None, None).unwrap();
    let back = || RestoredObjects {
        parts: stored.parts.clone(),
        ..Default::default()
    };
    let mut next = stored.clone();
    EDITS[6].1(&mut next.parts[0]);
    let base = store.load(&id).unwrap();
    save_project_checked(&store, &id, &next, &base, Some(back()), None).unwrap();
    assert_eq!(store.load(&id).unwrap().parts, next.parts);
    let base = store.load(&id).unwrap();
    EDITS[2].1(&mut next.parts[0]);
    save_project_checked(&store, &id, &next, &base, Some(back()), None).unwrap();
    assert_eq!(store.load(&id).unwrap().parts, next.parts);
    let _ = std::fs::remove_dir_all(&dir);
}

/// BAN-02, the app's save: a new job, over one and against the version it
/// edits. Nothing is written.
#[test]
fn the_editors_save_refuses_a_wall_without_length_and_writes_nothing() {
    let (store, dir) = library("save");
    let (plain, bad) = (job(vec![part(HOUSE)]), job(vec![doubled(part(HOUSE))]));
    let new = save_project(&store, None, &bad, None, None).map(|_| ());
    let jobs = store.list().len();
    let id = save_project(&store, None, &plain, None, None).unwrap();
    let over = save_project(&store, Some(id.clone()), &bad, None, None).map(|_| ());
    let checked = save_project_checked(&store, &id, &bad, &plain, None, None).map(|_| ());
    for (what, r) in [("new", new), ("over", over), ("checked", checked)] {
        let e = r.expect_err(what);
        assert_eq!(e.code, "not_buildable", "{what}");
        let at = "zero_length_wall: part 0, edge 0: ";
        assert!(e.detail.starts_with(at), "{what}: {}", e.detail);
    }
    assert_eq!(jobs, 0, "no job made");
    assert_eq!(store.load(&id).unwrap().parts, plain.parts);
    let _ = std::fs::remove_dir_all(&dir);
}

/// BAN-02, the fourth route: the AI moves a corner away, the user moves the
/// next one to where it was, and the AI's step is taken back. A version that
/// was recorded with such a wall comes back as it was.
#[test]
fn a_revert_that_puts_two_corners_on_one_point_is_refused() {
    let with = |second: f64, third: f64| {
        let mut p = job(vec![short(part(HOUSE), second)]);
        p.parts[0].edges[2].start.x = third;
        p
    };
    let (start, ai, mine) = (with(9.0, 10.0), with(5.0, 10.0), with(5.0, 9.0));
    let (store, dir) = library("revert");
    let id = store.save_as(None, &start, USER_ACTOR, "create").unwrap();
    (store.save_as(Some(id.clone()), &ai, "claude", "Moved")).unwrap();
    let step = store.activity(&id).unwrap().last().unwrap().ts_ms;
    store.save_checked(&id, &mine, &ai).unwrap();
    for (what, answer) in [
        ("last", store.revert_last(&id, "claude", None).map(|_| ())),
        (
            "review",
            store.revert_review(&id, step, USER_ACTOR, None).map(|_| ()),
        ),
    ] {
        let e = answer.expect_err(what);
        assert_eq!((e.code(), e.id()), ("not_buildable", Some(id.as_str())));
        let d = e.detail().unwrap();
        assert!(d.starts_with("zero_length_wall: part 0, edge 1: "), "{d}");
        assert_eq!(store.load(&id).unwrap(), mine, "{what}");
    }
    let bad = job(vec![doubled(part(HOUSE))]);
    let id = store.save_as(None, &bad, USER_ACTOR, "create").unwrap();
    let plain = job(vec![part(HOUSE)]);
    (store.save_as(Some(id.clone()), &plain, "claude", "Deleted")).unwrap();
    store.revert_last(&id, USER_ACTOR, None).unwrap();
    assert_eq!(store.load(&id).unwrap(), bad);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Xorshift: the same writes on every machine.
struct Steps(u64);

impl Steps {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// BAN-04: writes of one to four steps, each one the editor makes, over jobs
/// of one to four buildings, some of one size, some sharing corners, some
/// with a wall without length. No step gives a building one, so each write is
/// accepted. A write with one more of them than the job had is refused
/// whichever building has it.
#[test]
fn a_write_of_legitimate_steps_is_accepted_and_one_more_point_wall_is_not() {
    let mut r = Steps(0x9E37_79B9_7F4A_7C15);
    let (mut wrong, mut let_in) = (Vec::new(), Vec::new());
    const RUNS: usize = 6000;
    for run in 0..RUNS {
        let kind: fn(RoofPart) -> RoofPart = [marked, doubled][run % 2];
        let mut was = job(vec![]);
        let mut x = 0.0;
        for _ in 0..1 + r.below(4) {
            let w = [10.0, 7.0][r.below(2)];
            let p = part([x, 0.0, w, 8.0]);
            was.parts.push(if r.below(2) == 0 { kind(p) } else { p });
            x += w + [0.0, 5.0][r.below(2)];
        }
        let mut now = was.clone();
        let mut log = Vec::new();
        for _ in 0..1 + r.below(4) {
            let Some(k) = (!now.parts.is_empty()).then(|| r.below(now.parts.len())) else {
                break;
            };
            log.push(match r.below(6) {
                0 => {
                    now.parts.remove(k);
                    format!("{k} deleted")
                }
                1 => {
                    let at = 100.0 + 20.0 * r.below(5) as f64;
                    now.parts
                        .push(part([at, 50.0, [10.0, 6.0][r.below(2)], 8.0]));
                    "one added".into()
                }
                2 => {
                    now.parts[k].edges[0].eave_height += 0.5;
                    format!("{k} eave")
                }
                3 => {
                    now.parts[k] = moved(&now.parts[k], 0.0, 20.0 + r.below(9) as f64);
                    format!("{k} moved")
                }
                4 => {
                    let last = now.parts[k].edges.len() - 1;
                    now.parts[k].edges[last].start.y += 0.5;
                    format!("{k} corner")
                }
                _ => {
                    let walls = &mut now.parts[k].edges;
                    if walls.len() > 4 {
                        walls.remove(1);
                    }
                    format!("{k} wall without length deleted")
                }
            });
        }
        if let Some(why) = first_unbuildable(&[&was], None, &now) {
            let had: Vec<usize> = was.parts.iter().map(|p| p.edges.len() - 4).collect();
            wrong.push(format!("had {had:?}, {log:?}: {}", why.text()));
        }
        // One more than the whole job had.
        let count = |p: &Project| p.parts.iter().filter(|p| p.edges.len() > 4).count();
        for k in 0..now.parts.len() {
            if now.parts[k].edges.len() == 4 {
                now.parts[k] = kind(now.parts[k].clone());
            }
            if count(&now) > count(&was) {
                break;
            }
        }
        let code = ["direction_change", "zero_length_wall"][run % 2];
        let found = first_unbuildable(&[&was], None, &now).map(|r| r.code);
        if count(&now) > count(&was) && found != Some(code) {
            let_in.push(format!("{log:?}: {found:?}"));
        }
    }
    let first = |v: &[String]| v.iter().take(3).cloned().collect::<Vec<_>>().join("\n");
    assert_eq!(
        (wrong.len(), let_in.len()),
        (0, 0),
        "of {RUNS} writes, refused though legitimate:\n{}\nlet in with one more:\n{}",
        first(&wrong),
        first(&let_in)
    );
}
