//! A job the own core refuses as a whole, without the buildings it
//! refuses alone (`DEP-006`).

use crate::model::{Dormer, Project};
use crate::openings::inside;
use crate::result::RoofGeometry;

use super::dormer::{host_probe, named_wall};
use super::{covers, generate_without_towers, nearest_building};

/// The roofs of the buildings the own core keeps of a job it refuses as a
/// whole.
pub(crate) struct Kept {
    /// The buildings refused alone, left out with their dormers.
    pub(crate) refused: Vec<usize>,
    /// Every other building with its roof, under the job's numbers of its
    /// buildings and dormers.
    pub(crate) roofs: Vec<(usize, RoofGeometry)>,
}

/// The own core's roofs of a job of two or more buildings it refuses as a
/// whole (`DEP-006`): each building refused or stopped on alone, with the
/// dormers that belong to it ([`building_of`]), is left out with them, and
/// the others are calculated and joined as if it were not there. `None`
/// where no building or every building is refused alone, and where the
/// others are refused together too. The project's towers' shafts are among
/// its chimneys, as for [`super::generate_shafted`].
pub(crate) fn generate_without_refused(project: &Project) -> Option<Kept> {
    let n = project.parts.len();
    if n < 2 {
        return None;
    }
    let of: Vec<Option<usize>> = (project.dormers.iter())
        .map(|d| building_of(project, d))
        .collect();
    let mut bare = project.clone();
    bare.towers.clear();
    // The roofs of the buildings `parts` and their dormers, and the job's
    // number of each of these.
    let run = |parts: &[usize]| -> Option<(Vec<RoofGeometry>, Vec<usize>)> {
        let ids: Vec<usize> = (0..of.len())
            .filter(|&i| of[i].is_some_and(|k| parts.contains(&k)))
            .collect();
        let mut some = bare.clone();
        some.parts = parts.iter().map(|&k| project.parts[k].clone()).collect();
        some.dormers = ids.iter().map(|&i| project.dormers[i].clone()).collect();
        covers(&some).ok()?;
        let geos = generate_without_towers(&some).ok()?;
        (geos.len() == parts.len()).then_some((geos, ids))
    };
    let refused: Vec<usize> = (0..n).filter(|&k| run(&[k]).is_none()).collect();
    if refused.is_empty() || refused.len() == n {
        return None;
    }
    let keep: Vec<usize> = (0..n).filter(|k| !refused.contains(k)).collect();
    let (geos, ids) = run(&keep)?;
    let mut roofs: Vec<(usize, RoofGeometry)> = keep.iter().copied().zip(geos).collect();
    for (_, g) in &mut roofs {
        for j in &mut g.joined_with {
            *j = keep.get(*j).copied().unwrap_or(*j);
        }
        for w in &mut g.warnings {
            w.dormer = w.dormer.map(|d| ids.get(d).copied().unwrap_or(d));
        }
    }
    Some(Kept { refused, roofs })
}

/// The building the dormer `d` belongs to (`DEP-006`): the one whose wall it
/// names, else the one whose wall outline has the point its host is looked
/// for at, just behind the middle of its front (`MODEL-020`); of several, or
/// of all where none has it, the one nearest to the start of its first wall.
fn building_of(project: &Project, d: &Dormer) -> Option<usize> {
    if let Some((k, _)) = named_wall(&project.parts, d) {
        return Some(k);
    }
    let all = 0..project.parts.len();
    let over: Vec<usize> = host_probe(d).map_or_else(Vec::new, |at| {
        crate::work::tick(project.parts.iter().map(|p| p.edges.len()).sum());
        (all.clone())
            .filter(|&k| inside(&project.parts[k].outline(), at))
            .collect()
    });
    if over.is_empty() {
        nearest_building(project, d, all)
    } else {
        nearest_building(project, d, over)
    }
}
