//! The eave outline alone (MODEL-002), for a roof without planes.

use super::*;

/// The eave outline of `walls` (counter-clockwise, closed) as [`roof`] starts
/// from it where no wall stands back, and nothing after it: the outline
/// counter-clockwise, then the eaves round each courtyard the overhangs close,
/// clockwise. Whether the planes over it close says nothing here.
pub fn eaves(walls: &[Wall]) -> Result<Vec<Vec<V2>>, RoofError> {
    // From the start every pose has, as a roof is (MODEL-012).
    let mut walls = walls.to_vec();
    let start = canonical_start(&walls);
    walls.rotate_left(start);
    let (mut groups, _) = groups(&walls)?;
    from_corners(&mut groups);
    meet_facing(&mut groups);
    let loops = eave_loops(&groups, &vec![false; groups.len()])?;
    Ok((loops.iter())
        .map(|l| l.iter().map(|(p, _)| *p).collect())
        .collect())
}
