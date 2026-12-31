//! Whether a job's figures may become a price list or an offer (`DATA-006`):
//! one check for the app's Export dialog, MCP `export_list` and the step from draft to an offer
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

/// The hand-drawn faces of `project` with an outline and the towers that
/// calculate: the roofs a job has beside its buildings. What the calculation
/// leaves out, a face of fewer than three corners or a tower with a problem
/// (`tower_size`), is no roof (`DATA-006`). A face with a pitch no face has
/// counts here and is a problem of the job (`INP-007`).
pub(crate) fn roofs_beside(project: &Project) -> usize {
    let faces = (project.manual_faces.iter()).filter(|f| f.points.len() >= 3);
    let towers = (project.towers.iter()).filter(|t| t.problems().is_empty());
    faces.count() + towers.count()
}

/// No building and nothing else with a roof: the job has no figures at all.
pub fn is_empty(project: &Project) -> bool {
    project.parts.is_empty() && roofs_beside(project) == 0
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
    // A face without an outline is no problem of the job (it opens and is
    // told by its warning), and its area is missing all the same.
    if let Some(i) = (project.manual_faces.iter()).position(|f| f.points.len() < 3) {
        return Err(Refused::NotCalculated(format!(
            "ManualFace index {i} is left out of the calculation (manual_face_too_few_corners)"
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
