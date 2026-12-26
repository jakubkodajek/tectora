//! Whether a job's figures may leave Tectora (`DATA-006`): one check for the
//! app's export, MCP `export_list` and the step from draft to an offer
//! ([`crate::snapshot::take_checked`]).

use crate::Project;
use crate::check::{RoofWarning, WarningKind};
use crate::model::Problem;
use crate::result::RoofGeometry;
use crate::snapshot::Refused;

/// What keeps a job's figures from being whole ([`blocks`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Blocks {
    /// The buildings without a roof.
    pub without_roof: Vec<usize>,
    /// The input the calculation left out.
    pub problems: Vec<Problem>,
    /// The buildings with a face that lost more than it has
    /// ([`WarningKind::CutExceedsFace`]): the price list books such a window
    /// whole and comes out below zero.
    pub cuts: Vec<(usize, RoofWarning)>,
}

/// No building, hand-drawn face or tower: the job has no figures at all.
pub fn is_empty(project: &Project) -> bool {
    project.parts.is_empty() && project.manual_faces.is_empty() && project.towers.is_empty()
}

/// What is missing or below zero in the figures of `project`, whose roofs
/// are `geos` (`calc::generate_project`); `None` when nothing is.
pub fn blocks(geos: &[RoofGeometry], project: &Project) -> Option<Blocks> {
    let found = Blocks {
        without_roof: (geos.iter().enumerate())
            .filter(|(_, g)| g.error.is_some())
            .map(|(i, _)| i)
            .collect(),
        problems: project.problems(),
        cuts: (geos.iter().enumerate())
            .flat_map(|(i, g)| g.warnings.iter().map(move |w| (i, w)))
            .filter(|(_, w)| w.kind == WarningKind::CutExceedsFace)
            .map(|(i, w)| (i, w.clone()))
            .collect(),
    };
    (found != Blocks::default()).then_some(found)
}

/// The part of [`check`] that needs no roof: a job with no figures, or with
/// input the calculation leaves out.
pub fn check_input(project: &Project) -> Result<(), Refused> {
    if is_empty(project) {
        return Err(Refused::NoBuilding);
    }
    // Input the calculation leaves out (a building with a wall shorter than
    // 1 cm, …) is missing from the figures (review UX-002).
    if let Some(p) = project.problems().first() {
        // Indices from 0, as `calc.problems` and every MCP tool (ERR-007).
        let edge = p
            .edge
            .map(|e| format!(", edge index {e}"))
            .unwrap_or_default();
        return Err(Refused::NotCalculated(format!(
            "{:?} index {}{edge} is left out of the calculation ({})",
            p.item, p.index, p.code
        )));
    }
    Ok(())
}

/// Refuses the figures of a job that has none, whose roof is not calculated
/// as a whole, or that has a face below zero. `geos` are its roofs.
pub fn check(geos: &[RoofGeometry], project: &Project) -> Result<(), Refused> {
    check_input(project)?;
    let Some(b) = blocks(geos, project) else {
        return Ok(());
    };
    // A part the core gives no roof for counts 0 m²: storing that as the
    // offer's figures would hide the problem (review ERR-003, DR-001).
    if let Some(i) = b.without_roof.first() {
        return Err(Refused::NotCalculated(format!(
            "part index {i} has no roof"
        )));
    }
    match b.cuts.first() {
        Some((i, w)) => {
            let what = w.item.map_or("more is cut from a face".to_string(), |n| {
                format!("roof window index {n}")
            });
            Err(Refused::CutExceedsFace(format!(
                "part index {i}: {what}, {:.2} m2 more than the face has",
                w.value
            )))
        }
        None => Ok(()),
    }
}

/// [`check`] of a job from outside, its roofs calculated within the bound of
/// every calculation ([`crate::work::calculate`]).
pub fn checked(project: &Project) -> Result<(), Refused> {
    project.check_limits().map_err(Refused::OutOfRange)?;
    check_input(project)?;
    crate::work::calculate(|| check(&crate::calc::generate_project(project), project))?
}
