//! A job cut down to one of its buildings or to its bare walls, for the
//! calculations that look at a building by itself.

use crate::model::Project;

/// `project` with only its building `k` (and every dormer, chimney,
/// opening and window: those beside the building apply to nothing).
pub(crate) fn only_part(project: &Project, k: usize) -> Project {
    let mut alone = project.clone();
    alone.parts = project.parts.get(k).cloned().into_iter().collect();
    alone
}

/// `project` without dormers, chimneys, openings and windows.
pub(crate) fn without_objects(project: &Project) -> Project {
    let mut bare = project.clone();
    bare.dormers.clear();
    bare.chimneys.clear();
    bare.roof_openings.clear();
    bare.windows.clear();
    bare
}
