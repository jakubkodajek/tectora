//! What a write may not do to the job data (`DATA-006`): blank the name,
//! take a job without any building out of the draft with no stored result,
//! or store a result with an area below zero. No calculation: whether the
//! roof itself is whole is asked where its figures are taken
//! ([`crate::export::ready`]).
//!
//! Only what the write brings in is refused: a job stored that way opens
//! and stays editable (`INP-003`), and Undo back to it is never refused.

use serde::Deserialize;

use crate::model::{JobStatus, Project};
use crate::snapshot::ResultSnapshot;

/// The job data of an earlier state of the job that Undo or Redo put back.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct JobState {
    pub name: String,
    pub status: JobStatus,
    pub result_snapshot: Option<ResultSnapshot>,
}

impl JobState {
    pub fn of(p: &Project) -> Self {
        Self {
            name: p.name.clone(),
            status: p.job.status,
            result_snapshot: p.result_snapshot.clone(),
        }
    }
}

/// Whether an area of a stored result is below zero.
fn below_zero(r: &ResultSnapshot) -> bool {
    r.roof_area < 0.0 || r.area_by_material.iter().any(|m| m.area < 0.0)
}

/// Refuses what `after` brings in against `before` and the earlier states
/// `restored`, with its code (`invalid_input`, `no_building`,
/// `not_calculated`) and the reason in English.
pub fn check_job_write(
    before: Option<&Project>,
    after: &Project,
    restored: &[JobState],
) -> Result<(), (&'static str, String)> {
    if !crate::edit::has_visible(&after.name)
        && before.is_none_or(|b| b.name != after.name)
        && restored.iter().all(|r| r.name != after.name)
    {
        return Err(("invalid_input", "the job name must not be empty".into()));
    }
    let bare = after.job.status != JobStatus::Draft
        && after.result_snapshot.is_none()
        && crate::export::ready::is_empty(after);
    if bare
        && before.is_none_or(|b| b.job.status == JobStatus::Draft)
        && !(restored.iter()).any(|r| r.status == after.job.status && r.result_snapshot.is_none())
    {
        return Err((
            "no_building",
            "a job without a building and without a stored result stays a draft".into(),
        ));
    }
    if let Some(r) = after.result_snapshot.as_ref().filter(|r| below_zero(r))
        && before.and_then(|b| b.result_snapshot.as_ref()) != Some(r)
        && (restored.iter()).all(|s| s.result_snapshot.as_ref() != Some(r))
    {
        return Err((
            "not_calculated",
            "the stored result has an area below zero".into(),
        ));
    }
    Ok(())
}
