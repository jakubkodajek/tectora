//! A write is judged by calculated roofs. Elsewhere a roof whose calculation
//! panics counts as none (a tool then finds no host, a drawing no line);
//! while a write is judged that would let the write through unchecked, so
//! there the panic goes on to [`crate::work::calculate`], and the write is
//! refused with `internal` (`INP-007`, issue #118).

use std::cell::Cell;

use crate::model::Project;
use crate::result::RoofGeometry;

thread_local! {
    /// Whether this thread judges a write now ([`judging`]).
    static JUDGING: Cell<bool> = const { Cell::new(false) };
}

/// Sets `flag` until dropped, also by a panic.
struct While(&'static std::thread::LocalKey<Cell<bool>>, bool);

impl While {
    fn set(flag: &'static std::thread::LocalKey<Cell<bool>>) -> Self {
        While(flag, flag.replace(true))
    }
}

impl Drop for While {
    fn drop(&mut self) {
        self.0.set(self.1);
    }
}

/// Runs the object rules `f` of a write: inside, [`roof_or_none`] hides no
/// panic. The caller runs in [`crate::work::calculate`].
pub(super) fn judging<T>(f: impl FnOnce() -> T) -> T {
    let _on = While::set(&JUDGING);
    f()
}

/// The calculated roof of `project`; none when the calculation panics, unless
/// a write is judged by it.
pub(crate) fn roof_or_none(project: &Project) -> Vec<RoofGeometry> {
    let calculate = || {
        #[cfg(any(test, feature = "test-hooks"))]
        fail_if(Fault::Roof);
        crate::calc::generate_project(project)
    };
    if JUDGING.get() {
        return calculate();
    }
    crate::model::guarded(calculate).unwrap_or_default()
}

/// What panics in [`while_failing`].
#[cfg(any(test, feature = "test-hooks"))]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fault {
    /// Working out what two objects share, as a fault of the clipper would.
    Shared,
    /// The calculation of a roof an object is judged by.
    Roof,
}

#[cfg(any(test, feature = "test-hooks"))]
thread_local! {
    static FAIL_SHARED: Cell<bool> = const { Cell::new(false) };
    static FAIL_ROOF: Cell<bool> = const { Cell::new(false) };
}

#[cfg(any(test, feature = "test-hooks"))]
fn switch(fault: Fault) -> &'static std::thread::LocalKey<Cell<bool>> {
    match fault {
        Fault::Shared => &FAIL_SHARED,
        Fault::Roof => &FAIL_ROOF,
    }
}

/// Runs `f` while `fault` panics on this thread. For tests only, those of the
/// MCP server too (feature `test-hooks`).
#[cfg(any(test, feature = "test-hooks"))]
pub fn while_failing<T>(fault: Fault, f: impl FnOnce() -> T) -> T {
    let _on = While::set(switch(fault));
    f()
}

#[cfg(any(test, feature = "test-hooks"))]
pub(crate) fn fail_if(fault: Fault) {
    assert!(!switch(fault).get(), "test: the check fails");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{RestoredObjects, check_write, check_write_restoring};
    use crate::edit::check_written;
    use crate::geom::Point2;
    use crate::jobcommands::{save_project, save_project_checked};
    use crate::model::{Chimney, RoofWindow};
    use crate::store::{Store, USER_ACTOR};

    /// The gable house with a chimney.
    fn house() -> Project {
        let mut p = crate::examples::find("gable").unwrap().project();
        let at = |x, y| Point2::new(x, y);
        p.chimneys = vec![Chimney {
            corners: vec![at(4.0, 1.5), at(5.0, 1.5), at(5.0, 2.5), at(4.0, 2.5)],
            height: 9.0,
        }];
        p
    }

    /// `p` with a roof window on its chimney.
    fn with_window(mut p: Project) -> Project {
        p.windows.push(RoofWindow {
            x: 4.2,
            y: 1.6,
            width: 0.5,
            height: 0.5,
        });
        p
    }

    fn library(name: &str) -> Store {
        let dir = format!("tectora-judging-{name}-{}", std::process::id());
        let dir = std::env::temp_dir().join(dir);
        let _ = std::fs::remove_dir_all(&dir);
        Store::new(dir).unwrap()
    }

    /// The save's side of `a_revert_whose_check_fails_is_refused`.
    #[test]
    fn a_save_whose_check_fails_is_refused() {
        let store = library("fails");
        let before = house();
        let after = with_window(before.clone());
        let id = store.save_as(None, &before, USER_ACTOR, "x").unwrap();
        assert_eq!(
            check_write(Some(&before), &after).unwrap_err().code,
            "out_of_range"
        );
        for fault in [Fault::Shared, Fault::Roof] {
            while_failing(fault, || {
                let e = check_write(Some(&before), &after).unwrap_err();
                assert_eq!(e.code, "internal", "{fault:?}: {e:?}");
                assert!(e.detail.contains("the check fails"), "{e:?}");
                let e = check_written(Some(&before), &after).unwrap_err();
                assert_eq!(e.code, "internal", "{fault:?}: {e:?}");
                let e = save_project(&store, Some(id.clone()), &after, None, None).unwrap_err();
                assert_eq!(e.code, "internal", "{fault:?}: {e:?}");
                let e = save_project_checked(&store, &id, &after, &before, None, None).unwrap_err();
                assert_eq!(e.code, "internal", "{fault:?}: {e:?}");
                let e = save_project(&store, None, &after, None, None).unwrap_err();
                assert_eq!(e.code, "internal", "{fault:?}: {e:?}");
            });
            assert_eq!(store.load(&id).unwrap(), before);
            assert_eq!(store.list().len(), 1);
        }
        // Too complex to calculate: not judged.
        crate::work::with_limit(0, || check_write(Some(&before), &after)).unwrap();
        let _ = std::fs::remove_dir_all(&store.dir);
    }

    /// A stored state is not measured again: it saves with another change
    /// beside it, and comes back by Undo, though its check would fail.
    #[test]
    fn a_stored_state_saves_though_its_check_would_fail() {
        use crate::edit::dormers::{DormerKind, build_dormer, default_params};
        let store = library("stored");
        let mut stored = with_window(house());
        let on = Point2::new(3.8, 1.0);
        stored.dormers = vec![build_dormer(&default_params(
            DormerKind::Gable,
            on,
            0.0,
            4.0,
        ))];
        let id = store.save_as(None, &stored, USER_ACTOR, "x").unwrap();
        let mut later = stored.clone();
        later.notes = "later".into();
        let mut bare = stored.clone();
        bare.chimneys.clear();
        bare.dormers.clear();
        bare.windows.clear();
        let mut gone = bare.clone();
        gone.parts.clear();
        let sent = RestoredObjects {
            windows: stored.windows.clone(),
            chimneys: stored.chimneys.clone(),
            dormers: stored.dormers.clone(),
            parts: stored.parts.clone(),
            ..Default::default()
        };
        for fault in [Fault::Shared, Fault::Roof] {
            while_failing(fault, || {
                check_write(Some(&stored), &stored).unwrap();
                check_written(Some(&stored), &later).unwrap();
                save_project(&store, Some(id.clone()), &later, None, None).unwrap();
                for now in [&bare, &gone] {
                    check_write(Some(&stored), now).unwrap();
                    check_write_restoring(Some(now), &stored, &sent)
                        .unwrap_or_else(|e| panic!("{fault:?}: {e:?}"));
                }
            });
            assert_eq!(store.load(&id).unwrap(), later);
        }
        let _ = std::fs::remove_dir_all(&store.dir);
    }

    /// Outside a write's check a roof that cannot be calculated is none.
    #[test]
    fn a_roof_no_write_is_judged_by_fails_as_none() {
        while_failing(Fault::Roof, || {
            assert!(crate::edit::position::bare_roof(&house()).is_empty());
        });
        assert_eq!(crate::edit::position::bare_roof(&house()).len(), 1);
    }
}
