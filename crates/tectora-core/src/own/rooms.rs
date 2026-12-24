//! An outline that touches itself at one corner is two rooms that meet
//! there (`MODEL-002`): each is a building of its own to the kernel, their
//! roofs are joined as those of two buildings are (`MODEL-018`), and the
//! result is one roof again, under the walls as drawn.

use tectora_roof::V2;
use tectora_roof::predicates::{DRAWN_EPS, on_the_lowest, segment_distance};

use crate::check::{EAVE_HEIGHT, RoofWarning};
use crate::geom::{Point2, perimeter, signed_area};
use crate::model::{Project, RoofPart};
use crate::planar::inside;
use crate::result::{RoofGeometry, WindowCut, add_material_area};

use super::OwnError;
use super::gap::Gap;

/// The fewest walls a room has.
const ROOM_WALLS: usize = 3;

/// A job whose buildings of two rooms are given room by room.
pub(super) struct Rooms {
    pub(super) job: Project,
    /// Of every building of `job` the building it is or is a room of, and
    /// the walls of that one its walls are.
    of: Vec<(usize, Vec<usize>)>,
}

/// `project` with every building whose outline touches itself at one corner
/// as its two rooms; `None` where there is none.
pub(super) fn parted(project: &Project) -> Option<Rooms> {
    let found: Vec<Option<[Vec<usize>; 2]>> = project.parts.iter().map(rooms_of).collect();
    if found.iter().all(Option::is_none) {
        return None;
    }
    let mut out = Rooms {
        job: project.clone(),
        of: Vec::new(),
    };
    out.job.parts.clear();
    for (k, (part, rooms)) in project.parts.iter().zip(found).enumerate() {
        let Some(rooms) = rooms else {
            out.job.parts.push(part.clone());
            out.of.push((k, (0..part.edges.len()).collect()));
            continue;
        };
        let mut parts = [room(part, &rooms[0]), room(part, &rooms[1])];
        level(&mut parts);
        out.job.parts.extend(parts);
        out.of.extend(rooms.map(|walls| (k, walls)));
    }
    Some(out)
}

/// The building of the walls `walls` of `part`, a run of them that comes
/// back to its start within `DRAWN_EPS`.
fn room(part: &RoofPart, walls: &[usize]) -> RoofPart {
    let mut out = part.clone();
    out.edges = walls.iter().map(|&i| part.edges[i].clone()).collect();
    out.edges[0].start = corner(part, walls);
    out
}

/// Puts the eaves of the two `rooms` at the corner they share on one height
/// where they are level as drawn (`MODEL-002`): on the lowest of them, with every
/// wall of the rooms that has such an eave.
fn level(rooms: &mut [RoofPart; 2]) {
    // The walls of a room that meet at the corner are its first and last.
    let eaves: Vec<(f64, usize)> = (rooms.iter().enumerate())
        .flat_map(|(k, r)| [r.edges.first(), r.edges.last()].map(|e| (k, e)))
        .filter_map(|(k, e)| Some((e.filter(|e| !e.is_gable())?.eave_height, k)))
        .collect();
    let lowest = on_the_lowest(&eaves.iter().map(|e| e.0).collect::<Vec<_>>());
    let of_both =
        |z: f64| [0, 1].map(|k| (0..eaves.len()).any(|i| lowest[i] == z && eaves[i].1 == k));
    for e in rooms.iter_mut().flat_map(|r| &mut r.edges) {
        let at = eaves.iter().position(|(z, _)| *z == e.eave_height);
        if let Some(i) = at.filter(|&i| of_both(lowest[i]) == [true; 2]) {
            e.eave_height = lowest[i];
        }
    }
}

/// The corner at which the room `walls` closes: where the lines of its last
/// and its first wall meet, so that both stay as they are drawn; the middle
/// between their ends where that is farther off than the two may be.
fn corner(part: &RoofPart, walls: &[usize]) -> Point2 {
    let n = part.edges.len();
    let at = |i: usize| part.edges[i % n].start;
    let (first, last) = (walls[0], walls[walls.len() - 1]);
    let (p, q) = (at(first), at(last + 1));
    if p == q {
        return p;
    }
    let (a, b) = (at(last), at(first + 1));
    let (u, v) = ((q.x - a.x, q.y - a.y), (b.x - p.x, b.y - p.y));
    let across = u.0 * v.1 - u.1 * v.0;
    let s = ((p.x - a.x) * v.1 - (p.y - a.y) * v.0) / across;
    let meet = Point2::new(a.x + u.0 * s, a.y + u.1 * s);
    let near = |x: Point2| x.distance(p) <= DRAWN_EPS && x.distance(q) <= DRAWN_EPS;
    if meet.x.is_finite() && meet.y.is_finite() && near(meet) {
        meet
    } else {
        Point2::new((p.x + q.x) / 2.0, (p.y + q.y) / 2.0)
    }
}

/// Whose eave a wall of a building of two rooms has.
pub(crate) struct RoomEave {
    second: bool,
    /// The lowest eave of the building it is level with as drawn, as `level`
    /// has them; `None` for a gable.
    level: Option<f64>,
}

impl RoomEave {
    /// The two walls are of two rooms and their eaves are apart: their
    /// overhangs run through each other as those of two buildings do.
    pub(crate) fn apart(&self, other: &RoomEave) -> bool {
        self.second != other.second && (self.level.is_none() || self.level != other.level)
    }
}

/// Of every wall of `part` its room and its eave there, where its outline is two
/// rooms that meet at a corner.
pub(crate) fn room_eaves(part: &RoofPart) -> Option<Vec<RoomEave>> {
    let walls = tectora_roof::work::metered(crate::work::charge, || rooms_of(part))?;
    let mut rooms = [room(part, &walls[0]), room(part, &walls[1])];
    level(&mut rooms);
    let eaves = (rooms.iter().flat_map(|r| &r.edges)).filter(|e| !e.is_gable());
    let heights: Vec<f64> = eaves.map(|e| e.eave_height).collect();
    let mut levels = on_the_lowest(&heights).into_iter();
    let mut out: Vec<(usize, RoomEave)> = Vec::with_capacity(part.edges.len());
    for (k, (walls, room)) in walls.iter().zip(&rooms).enumerate() {
        out.extend(walls.iter().zip(&room.edges).map(|(&w, e)| {
            let level = (!e.is_gable()).then(|| levels.next()).flatten();
            (
                w,
                RoomEave {
                    second: k == 1,
                    level,
                },
            )
        }));
    }
    out.sort_by_key(|(w, _)| *w);
    Some(out.into_iter().map(|(_, eave)| eave).collect())
}

/// The two rooms of `part`, each its walls in drawing order from the corner
/// they share: the outline comes back to one of its corners, within
/// `DRAWN_EPS`, just once, both runs go round the way the outline does, and
/// apart from that corner no wall of the one comes that near to the other.
fn rooms_of(part: &RoofPart) -> Option<[Vec<usize>; 2]> {
    let n = part.edges.len();
    if n < 2 * ROOM_WALLS {
        return None;
    }
    let pts = part.outline();
    let mut met: Option<(usize, usize)> = None;
    for i in 0..n {
        crate::work::tick(n);
        for j in i + ROOM_WALLS..n {
            if n - (j - i) >= ROOM_WALLS && pts[i].distance(pts[j]) <= DRAWN_EPS {
                if met.is_some() {
                    return None;
                }
                met = Some((i, j));
            }
        }
    }
    let (i, j) = met?;
    let rooms = [(i..j).collect(), (j..n).chain(0..i).collect::<Vec<_>>()];
    let whole = signed_area(&pts);
    let rings: Vec<Vec<Point2>> = rooms.iter().map(|w| room(part, w).outline()).collect();
    let same_way = |r: &Vec<Point2>| {
        let area = signed_area(r);
        area * whole > 0.0 && area.abs() > DRAWN_EPS * perimeter(r)
    };
    (rings.iter().all(same_way) && meet_only_there(&rings[0], &rings[1])).then_some(rooms)
}

/// Whether the rings `a` and `b`, which meet at the first corner of each,
/// lie beside each other and touch nowhere else.
fn meet_only_there(a: &[Point2], b: &[Point2]) -> bool {
    let v = |p: Point2| V2::new(p.x, p.y);
    let walls = |r: &[Point2]| -> Vec<(V2, V2)> {
        (0..r.len())
            .map(|k| (v(r[k]), v(r[(k + 1) % r.len()])))
            .collect()
    };
    let (wa, wb) = (walls(a), walls(b));
    // The ends of a wall that are not the corner the rooms share.
    let ends = |w: &[(V2, V2)], k: usize| {
        let mut out = Vec::with_capacity(2);
        if k > 0 {
            out.push(w[k].0);
        }
        if k + 1 < w.len() {
            out.push(w[k].1);
        }
        out
    };
    let apart = |k: usize, m: usize| {
        let ((p, q), (r, s)) = (wa[k], wb[m]);
        let clear = |x: V2, a: V2, b: V2| segment_distance(x, a, b) > DRAWN_EPS;
        let side = |a: V2, b: V2, x: V2| (b - a).cross(x - a);
        let shared = (k == 0 || k + 1 == wa.len()) && (m == 0 || m + 1 == wb.len());
        let crossing = side(p, q, r) * side(p, q, s) < 0.0 && side(r, s, p) * side(r, s, q) < 0.0;
        // Two walls at the shared corner may cross there by what the corner
        // is drawn off by; farther out one of their ends would be near.
        ends(&wa, k).into_iter().all(|x| clear(x, r, s))
            && ends(&wb, m).into_iter().all(|x| clear(x, p, q))
            && (shared || !crossing)
    };
    crate::work::tick(wa.len() * wb.len());
    (0..wa.len()).all(|k| (0..wb.len()).all(|m| apart(k, m)))
        && !inside(b, a[1])
        && !inside(a, b[1])
}

impl Rooms {
    /// The roofs of the buildings of `project`, whose rooms have the roofs
    /// `geos`.
    pub(super) fn whole(&self, project: &Project, geos: Vec<RoofGeometry>) -> Vec<RoofGeometry> {
        let windows: Vec<usize> = (project.windows.iter())
            .filter_map(|w| crate::planar::window_face(&geos, w).map(|(room, _)| room))
            .collect();
        let mut out = vec![RoofGeometry::default(); project.parts.len()];
        let mut cuts: Vec<(usize, Vec<WindowCut>)> = Vec::new();
        for ((k, walls), mut geo) in self.of.iter().zip(geos) {
            self.as_drawn(*k, walls, &mut geo);
            let mut own = std::mem::take(&mut geo.window_cuts);
            for w in &mut own {
                w.face += out[*k].faces.len();
            }
            cuts.push((*k, own));
            add(&mut out[*k], geo);
        }
        // The windows stand in the order of the job, not room by room.
        let mut cuts: Vec<_> = (cuts.into_iter())
            .map(|(k, own)| (k, own.into_iter()))
            .collect();
        for room in windows {
            let (k, own) = &mut cuts[room];
            out[*k].window_cuts.extend(own.next());
        }
        for (k, own) in cuts {
            out[k].window_cuts.extend(own);
        }
        for (g, part) in out.iter_mut().zip(&project.parts) {
            wall_by_wall(g, signed_area(&part.outline()) < 0.0);
            g.joined_with.sort_unstable();
            g.joined_with.dedup();
        }
        out
    }

    /// Why a building of `project` has no roof, `e` for its room.
    pub(super) fn why(&self, e: OwnError) -> OwnError {
        match e {
            OwnError::NotCovered(Gap::CladGable { part, edge }) => {
                let (part, edge) = match self.of.get(part) {
                    Some((k, walls)) => (*k, walls.get(edge).copied().unwrap_or(edge)),
                    None => (part, edge),
                };
                OwnError::NotCovered(Gap::CladGable { part, edge })
            }
            e => e,
        }
    }

    /// Names the walls and buildings of `geo`, the roof of a room of the
    /// building `k` with its walls `walls`, by the numbers of the job.
    fn as_drawn(&self, k: usize, walls: &[usize], geo: &mut RoofGeometry) {
        let wall = |e: usize| walls.get(e).copied().unwrap_or(e);
        for f in &mut geo.faces {
            f.edge = wall(f.edge);
        }
        for c in &mut geo.clad_faces {
            c.edge = wall(c.edge);
        }
        // The eaves of the rooms are those of one building, which tells the ones
        // near one height itself.
        let eaves = |w: &RoofWarning| w.code.as_deref() == Some(EAVE_HEIGHT);
        geo.warnings.retain(|w| !eaves(w));
        for e in geo.warnings.iter_mut().flat_map(|w| &mut w.edges) {
            *e = wall(*e);
        }
        for j in &mut geo.joined_with {
            *j = self.of.get(*j).map_or(*j, |(of, _)| *of);
        }
        geo.joined_with.retain(|j| *j != k);
    }
}

/// Adds the roof of one more room to the roof of its building.
fn add(to: &mut RoofGeometry, mut room: RoofGeometry) {
    to.append_minus(&mut room);
    to.faces.append(&mut room.faces);
    to.lines.append(&mut room.lines);
    to.gables.append(&mut room.gables);
    to.clad_area += room.clad_area;
    to.clad_faces.append(&mut room.clad_faces);
    for (material, area) in room.clad_materials {
        add_material_area(&mut to.clad_materials, material, area);
    }
    to.openings.append(&mut room.openings);
    to.other_cuts += room.other_cuts;
    to.cut_lines.append(&mut room.cut_lines);
    to.footprints.append(&mut room.footprints);
    for w in room.warnings {
        if !to.warnings.contains(&w) {
            to.warnings.push(w);
        }
    }
    to.joined_with.append(&mut room.joined_with);
}

/// Puts the faces of a roof in the order of its walls counter-clockwise,
/// the dormers' last (`GEO-011`): `clockwise` as its outline is drawn.
fn wall_by_wall(g: &mut RoofGeometry, clockwise: bool) {
    let place = |edge: usize| match edge {
        usize::MAX => (true, 0),
        e if clockwise => (false, usize::MAX - e),
        e => (false, e),
    };
    let mut order: Vec<usize> = (0..g.faces.len()).collect();
    order.sort_by_key(|&i| place(g.faces[i].edge));
    for w in &mut g.window_cuts {
        w.face = (order.iter().position(|&i| i == w.face)).unwrap_or(w.face);
    }
    g.faces = order.iter().map(|&i| g.faces[i].clone()).collect();
    g.clad_faces.sort_by_key(|c| place(c.edge));
}
