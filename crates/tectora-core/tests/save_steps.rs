//! `INP-007`: a save of the editor may carry more than one edit. What single
//! saves take one by one is taken when the saves come together
//! (`commands::check_write_stepwise`; review 2026-12-27 ERR-007, TEST-003).
//!
//! The house is an L, 10 m wide and 10 m deep with a wing of 6 m, eaves all
//! round. With its corner (10, 0) deleted, half of the roof window reaches
//! past the new eave, where a stored window may stay and go along with its
//! building, and where no edit may put one.

use tectora_core::commands::{
    CommandError, MAX_SAVE_STEPS, RestoredObjects, check_write, check_write_restoring,
    check_write_stepwise, transform_part,
};
use tectora_core::edit::corners::delete_corner;
use tectora_core::edit::plain_edge;
use tectora_core::edit::transform::PlanMap;
use tectora_core::geom::Point2;
use tectora_core::model::{Project, RoofPart, RoofWindow};

fn l_house() -> Project {
    let corners = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 6.0),
        (6.0, 6.0),
        (6.0, 10.0),
        (0.0, 10.0),
    ];
    let mut p = Project::new("House");
    p.parts.push(RoofPart::new(
        "House",
        corners
            .iter()
            .map(|&(x, y)| plain_edge(Point2::new(x, y), 35.0, 3.0, 0.5))
            .collect(),
    ));
    p.windows.push(RoofWindow {
        x: 4.0,
        y: 1.45,
        width: 0.8,
        height: 0.8,
    });
    p
}

/// The corner (10, 0) deleted, as Delete in the editor does it.
fn corner_deleted(p: &Project) -> Project {
    let mut p = p.clone();
    delete_corner(&mut p.parts[0].edges, 1);
    assert_eq!(p.parts[0].edges.len(), 5);
    p
}

/// The building with what lies on it moved, as the editor moves it.
fn moved(p: &Project, dx: f64, dy: f64) -> Project {
    let answer = transform_part(p, 0, PlanMap::Move { dx, dy }, 0).unwrap();
    serde_json::from_value(answer["project"].clone()).unwrap()
}

/// The window alone put beside the roof.
fn window_off(p: &Project) -> Project {
    let mut p = p.clone();
    p.windows[0].x += 40.0;
    p
}

fn renamed(p: &Project, name: &str) -> Project {
    let mut p = p.clone();
    p.name = name.into();
    p
}

fn none() -> RestoredObjects {
    RestoredObjects::default()
}

/// The refusal of the save as one write.
fn as_one(before: &Project, after: &Project) -> CommandError {
    check_write_restoring(Some(before), after, &none()).expect_err("refused as one write")
}

/// ERR-007: the corner beside a window deleted, then the building moved. Each
/// save alone is taken, the two in one save were refused.
#[test]
fn edits_taken_one_by_one_are_taken_in_one_save() {
    let job = l_house();
    check_write(None, &job).expect("the window is on the roof");
    let cut = corner_deleted(&job);
    let after = moved(&cut, 7.0, 4.0);
    assert_eq!(after.windows[0].x, job.windows[0].x + 7.0, "it goes along");
    check_write(Some(&job), &cut).expect("the corner deleted, saved alone");
    check_write(Some(&cut), &after).expect("the building moved, saved alone");
    let e = as_one(&job, &after);
    assert_eq!(e.code, "out_of_range", "{e:?}");
    assert!(e.detail.contains("object_off_roof"), "{e:?}");

    let steps = [cut.clone()];
    assert_eq!(
        check_write_stepwise(Some(&job), &steps, &after, &none()),
        Ok(())
    );
    // Also with the last state in the list, a state twice, and more edits.
    let steps = [job.clone(), cut.clone(), cut.clone(), after.clone()];
    assert_eq!(
        check_write_stepwise(Some(&job), &steps, &after, &none()),
        Ok(())
    );
    let last = renamed(&moved(&after, -3.0, 0.0), "Other");
    let steps = [cut, after];
    assert_eq!(
        check_write_stepwise(Some(&job), &steps, &last, &none()),
        Ok(())
    );
}

/// A chain is as good as its worst step, wherever that one is; the refusal is
/// that of the job on screen.
#[test]
fn a_step_no_single_save_takes_is_still_refused() {
    let job = l_house();
    // The window moved off by itself, in the first step or in the last one.
    let off = window_off(&job);
    check_write(Some(&job), &off).expect_err("no save takes it alone");
    let after = renamed(&off, "Other");
    let one = as_one(&job, &after);
    assert_eq!(one.code, "out_of_range");
    for steps in [
        vec![off.clone()],
        vec![renamed(&job, "Other")],
        vec![renamed(&job, "Other"), off.clone()],
    ] {
        let got = check_write_stepwise(Some(&job), &steps, &after, &none());
        assert_eq!(got, Err(one.clone()));
    }
    // In between: moved off the roof, then the building cut and moved. The
    // steps before and after it pass alone.
    let cut = corner_deleted(&off);
    check_write(Some(&off), &cut).expect("alone it passes");
    let after = moved(&cut, 7.0, 4.0);
    check_write(Some(&cut), &after).expect("alone it passes");
    let steps = [off, cut];
    let got = check_write_stepwise(Some(&job), &steps, &after, &none());
    assert_eq!(got, Err(as_one(&job, &after)));
    // A list that leaves the edit between out helps nobody.
    let cut = corner_deleted(&job);
    let after = moved(&cut, 7.0, 4.0);
    let got = check_write_stepwise(Some(&job), &[renamed(&job, "Other")], &after, &none());
    assert_eq!(got, Err(as_one(&job, &after)));
    // Nor does a new job have steps.
    let got = check_write_stepwise(None, &[after.clone()], &after, &none());
    assert_eq!(got, check_write_restoring(None, &after, &none()));
    assert!(got.is_err());
}

/// What was saved until now is saved: the steps are looked at only where the
/// save as one write is refused, and without steps nothing changes.
#[test]
fn a_save_taken_as_one_write_is_not_judged_by_its_steps() {
    let job = l_house();
    // Moved off the roof and back again: as one write only a new name.
    let after = renamed(&job, "Other");
    let steps = [window_off(&job)];
    check_write(Some(&job), &steps[0]).expect_err("no save takes the step alone");
    assert_eq!(
        check_write_stepwise(Some(&job), &steps, &after, &none()),
        Ok(())
    );
    let mut far = job.clone();
    far.parts[0].edges[0].start.x = 1e300;
    assert_eq!(
        check_write_stepwise(Some(&job), &[far], &after, &none()),
        Ok(())
    );
    // The same answer as before without steps, taken or refused.
    let cut = corner_deleted(&job);
    let mut undone = none();
    undone.windows = window_off(&job).windows;
    let mut crossed = job.clone();
    crossed.parts[0].edges[1].start = Point2::new(-5.0, 5.0);
    for (before, after, restored) in [
        (None, job.clone(), none()),
        (None, cut.clone(), none()),
        (Some(&job), cut.clone(), none()),
        (Some(&job), moved(&cut, 7.0, 4.0), none()),
        (Some(&job), window_off(&job), none()),
        (Some(&job), window_off(&job), undone),
        (Some(&job), crossed, none()),
    ] {
        assert_eq!(
            check_write_stepwise(before, &[], &after, &restored),
            check_write_restoring(before, &after, &restored)
        );
    }
}

/// The list comes from outside the core: counted before any work, and each
/// state within the limits (`INP-001`).
#[test]
fn more_states_than_the_limit_are_refused() {
    assert_eq!(MAX_SAVE_STEPS, 32);
    let job = l_house();
    let cut = corner_deleted(&job);
    let after = moved(&cut, 7.0, 4.0);
    let steps = |n: usize| -> Vec<Project> {
        let notes = (1..n).map(|i| renamed(&job, &format!("Name {i}")));
        notes.chain([cut.clone()]).collect()
    };
    // The last step turns the cut job's name back: 32 states still pass.
    assert_eq!(steps(32).len(), 32);
    assert_eq!(
        check_write_stepwise(Some(&job), &steps(32), &after, &none()),
        Ok(())
    );
    let e = check_write_stepwise(Some(&job), &steps(33), &after, &none()).unwrap_err();
    assert_eq!(e.code, "too_many", "{e:?}");
    // Before any work: also where the save would be taken as one write.
    let e = check_write_stepwise(Some(&job), &steps(33), &job, &none()).unwrap_err();
    assert_eq!(e.code, "too_many", "{e:?}");
    // A state over the limits is no step, though the way goes on from it.
    let mut far = cut.clone();
    far.parts[0].edges[0].start.x = 1e300;
    let got = check_write_stepwise(Some(&job), &[far, cut.clone()], &after, &none());
    assert_eq!(got, Err(as_one(&job, &after)));
}

/// The states Undo put back count for every step (`RestoredObjects`): a job
/// stored with its window beside the roof, the window deleted, put back with
/// Undo, then the building cut and moved with it.
#[test]
fn what_undo_put_back_counts_for_every_step() {
    let stored = corner_deleted(&l_house());
    let mut bare = stored.clone();
    bare.windows.clear();
    let mut back = none();
    back.windows = stored.windows.clone();
    back.parts = stored.parts.clone();
    let mut cut = stored.clone();
    delete_corner(&mut cut.parts[0].edges, 2);
    let after = moved(&cut, 7.0, 4.0);
    for (from, to) in [(&stored, &cut), (&cut, &after)] {
        check_write(Some(from), to).expect("alone it passes");
    }
    check_write_restoring(Some(&bare), &after, &back).expect_err("as one write");
    let steps = [stored, cut];
    assert_eq!(
        check_write_stepwise(Some(&bare), &steps, &after, &back),
        Ok(())
    );
    check_write_stepwise(Some(&bare), &steps, &after, &none())
        .expect_err("without the states put back it is a new window beside the roof");
}
