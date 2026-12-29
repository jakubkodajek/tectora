//! The app's save with the states the editor went through (`INP-007`,
//! `commands::check_write_stepwise`) down to the file and the change log. The
//! rule itself is tested in `save_steps.rs`; the house is the one there.

use tectora_core::commands::{RestoredObjects, transform_part};
use tectora_core::edit::corners::delete_corner;
use tectora_core::edit::plain_edge;
use tectora_core::edit::transform::PlanMap;
use tectora_core::geom::Point2;
use tectora_core::jobcommands::{save_project, save_project_checked};
use tectora_core::model::{Project, RoofPart, RoofWindow};
use tectora_core::store::{CheckedSave, Store, USER_ACTOR};

/// A library with the L-shaped house in it, its corner deleted beside the
/// window, and the building then moved.
struct Case {
    store: Store,
    id: String,
    job: Project,
    cut: Project,
    after: Project,
}

impl Case {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("tectora-steps-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(dir).unwrap();
        let corners = [
            (0.0, 0.0),
            (10.0, 0.0),
            (10.0, 6.0),
            (6.0, 6.0),
            (6.0, 10.0),
            (0.0, 10.0),
        ];
        let wall = |&(x, y): &(f64, f64)| plain_edge(Point2::new(x, y), 35.0, 3.0, 0.5);
        let mut job = Project::new("House");
        let part = RoofPart::new("House", corners.iter().map(wall).collect());
        job.parts.push(part);
        job.windows.push(RoofWindow {
            x: 4.0,
            y: 1.45,
            width: 0.8,
            height: 0.8,
        });
        let id = store.save_as(None, &job, USER_ACTOR, "Made").unwrap();
        let mut cut = job.clone();
        delete_corner(&mut cut.parts[0].edges, 1);
        let answer = transform_part(&cut, 0, PlanMap::Move { dx: 7.0, dy: 4.0 }, 0).unwrap();
        let after = serde_json::from_value(answer["project"].clone()).unwrap();
        Case {
            store,
            id,
            job,
            cut,
            after,
        }
    }

    fn stored(&self) -> Project {
        self.store.load(&self.id).unwrap()
    }

    fn log(&self) -> Vec<u8> {
        let name = format!(".activity/{}.jsonl", self.id);
        std::fs::read(self.store.dir.join(name)).unwrap()
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.store.dir);
    }
}

#[test]
fn a_checked_save_with_its_steps_writes_the_file() {
    let c = Case::new("checked");
    let log = c.log();
    // Without them it answers as before, and writes nothing.
    for steps in [None, Some(vec![])] {
        let e = save_project_checked(&c.store, &c.id, &c.after, &c.job, None, steps).unwrap_err();
        assert_eq!(e.code, "out_of_range", "{e:?}");
        assert!(e.detail.contains("object_off_roof"), "{e:?}");
        assert_eq!(c.stored(), c.job);
    }
    let steps = Some(vec![c.cut.clone()]);
    let saved = save_project_checked(&c.store, &c.id, &c.after, &c.job, None, steps).unwrap();
    assert!(matches!(saved, CheckedSave::Saved { .. }), "{saved:?}");
    assert_eq!(c.stored(), c.after);
    assert!(c.log() == log, "the editor's save is not logged");
}

#[test]
fn a_plain_save_with_its_steps_writes_the_file() {
    let c = Case::new("plain");
    let id = || Some(c.id.clone());
    let e = save_project(&c.store, id(), &c.after, None, None).unwrap_err();
    assert_eq!(e.code, "out_of_range", "{e:?}");
    assert_eq!(c.stored(), c.job);
    let restored = Some(RestoredObjects::default());
    let steps = Some(vec![c.cut.clone()]);
    save_project(&c.store, id(), &c.after, restored, steps).unwrap();
    assert_eq!(c.stored(), c.after);
}

/// The steps say how the job was edited, not what the file holds: another
/// program's save in between is still a conflict, and nothing is written.
#[test]
fn a_save_with_steps_never_writes_over_another_programs_save() {
    let c = Case::new("conflict");
    let mut theirs = c.job.clone();
    theirs.notes = "theirs".into();
    c.store
        .save_as(Some(c.id.clone()), &theirs, "claude", "Notes")
        .unwrap();
    let steps = Some(vec![c.cut.clone()]);
    let answer = save_project_checked(&c.store, &c.id, &c.after, &c.job, None, steps).unwrap();
    let CheckedSave::Conflict { current } = answer else {
        panic!("{answer:?}");
    };
    assert_eq!(*current, theirs);
    assert_eq!(c.stored(), theirs);
}

/// A check that fails inside refuses the save on this route too (issue #118);
/// the failing check needs the feature `test-hooks`, which the workspace's
/// test run has.
#[cfg(feature = "test-hooks")]
#[test]
fn a_check_that_fails_inside_stays_internal_with_steps() {
    use tectora_core::edit::judging::{Fault, while_failing};
    let c = Case::new("internal");
    while_failing(Fault::Roof, || {
        let steps = Some(vec![c.cut.clone()]);
        let e = save_project_checked(&c.store, &c.id, &c.after, &c.job, None, steps).unwrap_err();
        assert_eq!(e.code, "internal", "{e:?}");
    });
    assert_eq!(c.stored(), c.job);
}
