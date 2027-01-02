//! Three-way merge of project JSON, used to revert a recorded change while
//! keeping the edits made after it (`Store::revert_to`).
//!
//! `base` is the version the change produced, `ours` is the current file
//! (base plus the user's later edits), `theirs` is the version before the
//! change. Values only one side changed are taken from that side. Where both
//! sides changed the same value in different ways the merge refuses and
//! names the place: the later edit and the revert disagree, and neither may
//! win silently.
//!
//! A point is one value: its x is never taken from one side and its y from the
//! other. So is the outline of one building or dormer: where both sides moved
//! its corners, and not to the same places, every corner that differs is a
//! conflict, also one only one side moved. The other values of the walls merge
//! on.
//!
//! In a list both sides changed, an item is told by where it stands, never by
//! its number alone ([`pair`]): walls are paired through a mirror, a turn or
//! another first wall, and the list keeps the order of the side that changed
//! it. Buildings, roof objects and other items merge one by one while each is
//! still the item of its number. A list that cannot be paired without a guess
//! (an item deleted and another added, a mirrored outline that does not tell
//! its walls apart, another length) is a conflict of the whole list.

use serde_json::{Map, Value};

mod pair;
use pair::{Fit, Items, Walls, get};
use std::collections::HashMap;

/// Where both sides changed the same value: JSON paths such as
/// `parts[0].edges[3].pitch_deg`.
pub type Conflicts = Vec<String>;

/// [`merge3`] that always gives a value: where both sides changed the same
/// value `ours` stays, and the places are named (the review's baseline,
/// ADR 0007).
pub fn merge3_keep_ours(base: &Value, ours: &Value, theirs: &Value) -> (Value, Conflicts) {
    let m = merge3_moved(base, ours, theirs);
    (m.value, m.conflicts)
}

/// A list in a new order ([`Merged::moved`]).
pub type Moved = (String, Vec<Option<usize>>);

/// What [`merge3_moved`] made.
pub struct Merged {
    pub value: Value,
    /// The places where `ours` stayed ([`merge3_keep_ours`]), as they are in
    /// `value`.
    pub conflicts: Conflicts,
    /// The lists that took a new order from `theirs`: the path, and for each
    /// item of `ours` its number in `value`; `None` where that is not known
    /// but makes no difference to `value` (walls that are alike).
    pub moved: Vec<Moved>,
}

/// [`merge3_keep_ours`] that also says which lists came out in another order.
pub fn merge3_moved(base: &Value, ours: &Value, theirs: &Value) -> Merged {
    let mut m = Merger::default();
    let value = m.value(base, ours, theirs, "");
    Merged {
        value,
        conflicts: m.conflicts,
        moved: m.moved,
    }
}

pub fn merge3(base: &Value, ours: &Value, theirs: &Value) -> Result<Value, Conflicts> {
    let m = merge3_moved(base, ours, theirs);
    if m.conflicts.is_empty() {
        Ok(m.value)
    } else {
        Err(m.conflicts)
    }
}

/// Two versions of a job, asked whether a path leads to the same thing in both.
pub struct Paths<'a> {
    a: &'a Value,
    b: &'a Value,
    /// The lists asked for so far.
    lists: HashMap<String, List<'a>>,
}

enum List<'a> {
    /// Every item is the one of its number, or none can be told to be.
    All(bool),
    Items(Box<Items<'a>>),
}

impl<'a> Paths<'a> {
    pub fn new(a: &'a Value, b: &'a Value) -> Paths<'a> {
        Paths {
            a,
            b,
            lists: HashMap::new(),
        }
    }

    /// Whether `path` leads to the same thing in both: in every list on the way
    /// its item is the one of that number in both. False where that cannot be
    /// told.
    pub fn same(&mut self, path: &str) -> bool {
        path.match_indices('[').all(|(at, _)| {
            let (list, rest) = (&path[..at], &path[at + 1..]);
            let Some(Ok(i)) = rest.split(']').next().map(str::parse::<usize>) else {
                return false;
            };
            let (a, b) = (self.a, self.b);
            let read = (self.lists)
                .entry(list.to_string())
                .or_insert_with(|| List::read(a, b, list));
            match read {
                List::All(same) => *same,
                List::Items(items) => items.in_place(i),
            }
        })
    }
}

impl<'a> List<'a> {
    fn read(a: &'a Value, b: &'a Value, list: &str) -> List<'a> {
        let (Some(x), Some(y)) = (value_at(a, list), value_at(b, list)) else {
            return List::All(false);
        };
        let (Some(xs), Some(ys)) = (x.as_array(), y.as_array()) else {
            return List::All(false);
        };
        let owner = list.rsplit_once('.').map_or("/", |(owner, _)| owner);
        if pair::walls_at(list) && xs.len() == ys.len() && !same(x, y) {
            let walls = |v| value_at(v, owner).and_then(Walls::of);
            if let (Some(p), Some(q)) = (walls(a), walls(b))
                && let Some(fits) = pair::fits(&p, &q)
            {
                return List::All(matches!(fits[..], [f] if f.in_order()));
            }
        }
        List::Items(Box::new(Items::new(list, xs, ys)))
    }
}

/// The value at `path` in `v`, a path as [`merge3`] names its conflicts
/// (`parts[0].edges[3].pitch_deg`, `/` for the whole value). `None` when
/// the path does not parse or leads nowhere; a missing key is `Null`, as
/// the merge treats it.
pub fn value_at<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    const NULL: Value = Value::Null;
    if path == "/" {
        return Some(v);
    }
    let mut cur = v;
    for seg in path.split('.') {
        let (key, mut rest) = match seg.find('[') {
            Some(i) => (&seg[..i], &seg[i..]),
            None => (seg, ""),
        };
        if key.is_empty() && rest.is_empty() {
            return None;
        }
        if !key.is_empty() {
            cur = match cur {
                Value::Object(m) => m.get(key).unwrap_or(&NULL),
                Value::Null => &NULL,
                _ => return None,
            };
        }
        while !rest.is_empty() {
            let end = rest.find(']')?;
            let i: usize = rest.get(1..end)?.parse().ok()?;
            cur = cur.as_array()?.get(i)?;
            rest = &rest[end + 1..];
            if !rest.is_empty() && !rest.starts_with('[') {
                return None;
            }
        }
    }
    Some(cur)
}

/// Whether two values are the same for the merge: a missing key, `null`
/// and an empty list alike.
pub fn same_value(a: &Value, b: &Value) -> bool {
    same(a, b)
}

#[cfg(test)]
thread_local! {
    /// Values and corners looked at, for the tests at the limits of a job.
    static STEPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts `n` values or corners looked at (nothing outside tests).
#[inline]
fn step(n: usize) {
    #[cfg(test)]
    STEPS.with(|s| s.set(s.get() + n));
    let _ = n;
}

/// Treats a missing key, `null` and an empty list alike (the store leaves
/// them out of its files).
fn same(a: &Value, b: &Value) -> bool {
    step(1);
    fn empty(v: &Value) -> bool {
        v.is_null() || v.as_array().is_some_and(Vec::is_empty)
    }
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            // Each pair once: objects nest, and twice each would double at
            // every level.
            (x.iter()).all(|(k, v)| same(v, y.get(k).unwrap_or(&Value::Null)))
                && (y.iter()).all(|(k, v)| x.contains_key(k) || empty(v))
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b))
        }
        _ => (empty(a) && empty(b)) || a == b,
    }
}

/// The new order of the `n` walls of `path` as far as both `ways` say it.
fn known(path: &str, n: usize, ways: [&[Moved]; 2]) -> Vec<Moved> {
    let at = |way: &[Moved], i: usize| match way.first() {
        Some((_, to)) => to.get(i).copied().flatten(),
        None => Some(i),
    };
    if ways.iter().all(|w| w.is_empty()) {
        return Vec::new();
    }
    let to = (0..n).map(|i| at(ways[0], i).filter(|a| at(ways[1], i) == Some(*a)));
    vec![(path.to_string(), to.collect())]
}

/// The keys of a point's coordinates.
const COORDS: [&str; 3] = ["x", "y", "z"];

/// Whether one of the objects is a point or has a place, and both sides changed
/// it, not to the same one.
fn two_points([base, ours, theirs]: [&Value; 3]) -> bool {
    let place = |v: &Value| v.get("x").is_some() && v.get("y").is_some();
    let differ = |a: &Value, b: &Value| COORDS.iter().any(|k| !same(get(a, k), get(b, k)));
    (place(base) || place(ours) || place(theirs))
        && differ(ours, base)
        && differ(theirs, base)
        && differ(ours, theirs)
}

#[derive(Default)]
struct Merger {
    conflicts: Conflicts,
    moved: Vec<Moved>,
}

impl Merger {
    fn value(&mut self, base: &Value, ours: &Value, theirs: &Value, path: &str) -> Value {
        if same(ours, base) {
            return theirs.clone();
        }
        if same(theirs, base) || same(ours, theirs) {
            return ours.clone();
        }
        if pair::point_at(path) {
            return self.conflict(ours, path);
        }
        match (ours, theirs) {
            (Value::Object(o), Value::Object(t)) => {
                let torn = two_points([base, ours, theirs]);
                let coord = |k: &String| COORDS.contains(&k.as_str());
                if torn && o.keys().chain(t.keys()).all(coord) {
                    return self.conflict(ours, path);
                }
                // The end of a dormer's walls is a corner of its outline.
                let ends = ([base, ours, theirs].iter()).any(|v| v.get("end").is_some());
                let apart = ends
                    && pair::walls_at(&format!("{path}.edges"))
                    && Walls::of_each([base, ours, theirs])
                        .is_some_and(|w| pair::two_outlines(w, Fit::Same, Fit::Same));
                let empty = Map::new();
                let b = base.as_object().unwrap_or(&empty);
                let mut out = Map::new();
                let mut seen = std::collections::HashSet::new();
                for k in o.keys().chain(t.keys()) {
                    if !seen.insert(k) {
                        continue;
                    }
                    let at = if path.is_empty() {
                        k.clone()
                    } else {
                        format!("{path}.{k}")
                    };
                    let walls = pair::walls_at(&at)
                        .then(|| Walls::of_each([base, ours, theirs]))
                        .flatten();
                    let (mine, other) = (get(ours, k), get(theirs, k));
                    let v = match walls.and_then(|w| self.walls(w, &at, apart)) {
                        Some(v) => v,
                        None if (torn && coord(k)) || (apart && k == "end") => {
                            if same(mine, other) {
                                mine.clone()
                            } else {
                                self.conflict(mine, &at)
                            }
                        }
                        None => self.value(b.get(k).unwrap_or(&Value::Null), mine, other, &at),
                    };
                    if !v.is_null() {
                        out.insert(k.clone(), v);
                    }
                }
                Value::Object(out)
            }
            (Value::Array(o), Value::Array(t)) => {
                let paired = |b: &&Vec<Value>| {
                    let (mut ours, mut theirs) = (Items::new(path, b, o), Items::new(path, b, t));
                    b.len() == o.len()
                        && b.len() == t.len()
                        && (0..b.len()).all(|i| {
                            same(&o[i], &b[i])
                                || same(&t[i], &b[i])
                                || (ours.in_place(i) && theirs.in_place(i))
                        })
                };
                match base.as_array().filter(paired) {
                    Some(b) => Value::Array(self.items(b, o, t, path)),
                    None => self.conflict(ours, path),
                }
            }
            _ => self.conflict(ours, path),
        }
    }

    /// `ours`, with `path` named as a place both sides changed.
    fn conflict(&mut self, ours: &Value, path: &str) -> Value {
        self.conflicts.push(if path.is_empty() {
            "/".into()
        } else {
            path.to_string()
        });
        ours.clone()
    }

    /// Three lists merged item by item.
    fn items(&mut self, b: &[Value], o: &[Value], t: &[Value], path: &str) -> Vec<Value> {
        b.iter()
            .zip(o)
            .zip(t)
            .enumerate()
            .map(|(i, ((b, o), t))| self.value(b, o, t, &format!("{path}[{i}]")))
            .collect()
    }

    /// The walls of one building or dormer both sides changed, each merged with
    /// the wall it was. `None` where only one side changed them, their number
    /// is not the same or they have no places: merged as any list. `apart`: both
    /// sides changed the outline of a dormer, its end counted, so its corners
    /// stay those of `ours` in any case.
    fn walls(&mut self, [b, o, t]: [Walls; 3], path: &str, apart: bool) -> Option<Value> {
        let n = b.list.len();
        let vo = || Value::Array(o.list.to_vec());
        if o.list.len() != n || t.list.len() != n {
            return apart.then(|| self.conflict(&vo(), path));
        }
        let alike = |a: &Walls, b: &Walls| a.list.iter().zip(b.list).all(|(a, b)| same(a, b));
        if !apart && (alike(&o, &b) || alike(&t, &b) || alike(&o, &t)) {
            return None;
        }
        let (Some(fits_o), Some(fits_t)) = (pair::fits(&b, &o), pair::fits(&b, &t)) else {
            return apart.then(|| self.conflict(&vo(), path));
        };
        // Every way the walls can be paired; the answer counts only where it is
        // the same in all of them.
        let mut found: Option<(Merger, Value)> = None;
        for (fo, ft) in (fits_o.iter()).flat_map(|o| fits_t.iter().map(move |t| (*o, *t))) {
            let Some((m, v)) = Merger::paired([b, o, t], fo, ft, path) else {
                return Some(self.conflict(&vo(), path));
            };
            match &mut found {
                Some((f, w)) if *w != v || f.conflicts != m.conflicts => {
                    return Some(self.conflict(&vo(), path));
                }
                Some((f, _)) => f.moved = known(path, n, [&f.moved, &m.moved]),
                None => found = Some((m, v)),
            }
        }
        let Some((m, v)) = found else {
            return Some(self.conflict(&vo(), path));
        };
        self.conflicts.extend(m.conflicts);
        self.moved.extend(m.moved);
        Some(v)
    }

    /// The walls of a building whose corners both sides moved: each corner that
    /// differs is a conflict, the other values are merged.
    fn corners_of_ours(&mut self, [b, o, t]: [Walls; 3], path: &str) -> Value {
        let mut theirs = t.list.to_vec();
        for (i, (wall, base)) in theirs.iter_mut().zip(b.list).enumerate() {
            if !same(get(&o.list[i], "start"), get(wall, "start")) {
                self.conflicts.push(format!("{path}[{i}].start"));
            }
            if let Some(wall) = wall.as_object_mut() {
                wall.insert("start".into(), get(base, "start").clone());
            }
        }
        Value::Array(self.items(b.list, o.list, &theirs, path))
    }

    /// The walls merged as `ours` lies to `base` by `fo` and `theirs` by `ft`.
    /// `None` where that cannot be done: both sides put them in another order,
    /// one turned or mirrored the building and the other moved its corners, both
    /// moved corners of a list one of them begins elsewhere, or both changed one
    /// value of a wall that has another number now.
    fn paired([b, o, t]: [Walls; 3], fo: Fit, ft: Fit, path: &str) -> Option<(Merger, Value)> {
        let turns = |f: Fit| matches!(f, Fit::Turned | Fit::Mirrored);
        if (turns(fo) && !t.same_place(&b)) || (turns(ft) && !o.same_place(&b)) {
            return None;
        }
        let mut m = Merger::default();
        let torn = pair::two_outlines([b, o, t], fo, ft);
        if fo.in_order() && ft.in_order() {
            if torn {
                let v = m.corners_of_ours([b, o, t], path);
                return Some((m, v));
            }
            let v = m.items(b.list, o.list, t.list, path);
            return Some((m, Value::Array(v)));
        }
        if torn || (!fo.in_order() && !ft.in_order()) {
            return None;
        }
        let n = b.list.len();
        let mut out = vec![Value::Null; n];
        for (i, wall) in b.list.iter().enumerate() {
            let (io, it) = (fo.at(i, n), ft.at(i, n));
            let at = if fo.in_order() { it } else { io };
            out[at] = m.value(wall, &o.list[io], &t.list[it], path);
        }
        if !m.conflicts.is_empty() {
            return None;
        }
        m.moved.clear();
        if !ft.in_order() {
            let to = (0..n).map(|i| Some(ft.at(i, n))).collect();
            m.moved.push((path.to_string(), to));
        }
        Some((m, Value::Array(out)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn takes_each_side_where_only_it_changed() {
        let base = json!({ "a": 1, "b": [1, 2], "c": { "x": 1 } });
        let ours = json!({ "a": 1, "b": [1, 5], "c": { "x": 1 } });
        let theirs = json!({ "a": 2, "b": [1, 2], "c": { "x": 1, "y": 3 } });
        assert_eq!(
            merge3(&base, &ours, &theirs).unwrap(),
            json!({ "a": 2, "b": [1, 5], "c": { "x": 1, "y": 3 } })
        );
    }

    #[test]
    fn missing_null_and_empty_list_are_the_same() {
        let base = json!({ "a": 1 });
        let ours = json!({ "a": 1, "d": [] });
        let theirs = json!({ "a": 2, "d": null });
        assert_eq!(merge3(&base, &ours, &theirs).unwrap(), theirs);
        let ours = json!({ "a": 1, "d": [], "e": 5 });
        assert_eq!(
            merge3(&base, &ours, &theirs).unwrap(),
            json!({ "a": 2, "e": 5 })
        );
    }

    #[test]
    fn both_sides_changing_one_value_is_a_conflict() {
        let base = json!({ "parts": [{ "pitch": 44 }] });
        let ours = json!({ "parts": [{ "pitch": 40 }] });
        let theirs = json!({ "parts": [{ "pitch": 35 }] });
        assert_eq!(
            merge3(&base, &ours, &theirs).unwrap_err(),
            vec!["parts[0].pitch".to_string()]
        );
        // The same change on both sides is no conflict.
        assert_eq!(merge3(&base, &theirs, &theirs).unwrap(), theirs);
    }

    #[test]
    fn value_at_follows_the_paths_the_merge_names() {
        let v = json!({ "parts": [{ "edges": [{ "pitch_deg": 40 }, { "pitch_deg": 25 }] }], "notes": "n" });
        assert_eq!(
            value_at(&v, "parts[0].edges[1].pitch_deg"),
            Some(&json!(25))
        );
        assert_eq!(value_at(&v, "notes"), Some(&json!("n")));
        assert_eq!(value_at(&v, "missing"), Some(&Value::Null));
        assert_eq!(value_at(&v, "/"), Some(&v));
        for bad in [
            "parts[9].edges",
            "parts[x]",
            "parts[0",
            "notes.x.y",
            "",
            "parts[0]x",
        ] {
            assert_eq!(value_at(&v, bad), None, "{bad}");
        }
        // Each conflict the merge names leads to the value it kept.
        let base = json!({ "parts": [{ "pitch": 44 }], "d": [1, 2] });
        let ours = json!({ "parts": [{ "pitch": 40 }], "d": [1, 3] });
        let theirs = json!({ "parts": [{ "pitch": 35 }], "d": [1] });
        let (merged, conflicts) = merge3_keep_ours(&base, &ours, &theirs);
        for c in conflicts {
            assert_eq!(value_at(&merged, &c), value_at(&ours, &c), "{c}");
        }
    }

    #[test]
    fn a_list_resized_on_both_sides_is_a_conflict() {
        let base = json!({ "d": [1, 2] });
        let ours = json!({ "d": [1, 3] });
        let theirs = json!({ "d": [1] });
        assert_eq!(merge3(&base, &ours, &theirs).unwrap_err(), vec!["d"]);
    }

    fn wall(x: f64, y: f64, pitch: f64) -> Value {
        json!({ "start": { "x": x, "y": y }, "pitch_deg": pitch, "overhang": 0.5 })
    }

    /// The pitches of the walls of `v` in their order.
    fn pitches(v: &Value) -> Vec<f64> {
        let walls = v["edges"].as_array().unwrap();
        walls
            .iter()
            .map(|w| w["pitch_deg"].as_f64().unwrap())
            .collect()
    }

    /// The L-shaped outline has no symmetry: each wall is known.
    fn l_shape(pitches: [f64; 6]) -> Value {
        let c = [
            (0., 0.),
            (14., 0.),
            (14., 7.),
            (7., 7.),
            (7., 12.),
            (0., 12.),
        ];
        let walls = c.iter().zip(pitches).map(|(c, p)| wall(c.0, c.1, p));
        json!({ "name": "L", "edges": walls.collect::<Vec<_>>() })
    }

    #[test]
    fn walls_whose_list_begins_at_another_corner_are_paired_by_their_corners() {
        let base = l_shape([35., 60., 35., 35., 35., 35.]);
        let theirs = l_shape([35.; 6]);
        let mut ours = base.clone();
        let walls = ours["edges"].as_array_mut().unwrap();
        walls.rotate_left(2);
        walls[0]["overhang"] = 0.9.into();
        let m = merge3(&base, &ours, &theirs).unwrap();
        assert_eq!(pitches(&m), [35.; 6]);
        assert_eq!(m["edges"][0]["overhang"], json!(0.9));
        assert_eq!(m["edges"][0]["start"], ours["edges"][0]["start"]);
    }

    #[test]
    fn a_wall_both_sides_changed_in_a_mirrored_list_is_a_conflict_of_the_list() {
        // Mirrored at x = 7: the last wall first, each from its other end.
        let mirrored = |v: &Value| {
            let walls = v["edges"].as_array().unwrap();
            let n = walls.len();
            let back = (0..n).map(|i| {
                let (w, next) = (&walls[n - 1 - i], &walls[(n - i) % n]);
                let mut w = w.clone();
                w["start"] = next["start"].clone();
                w["start"]["x"] = (14.0 - w["start"]["x"].as_f64().unwrap()).into();
                w
            });
            json!({ "name": "L", "edges": back.collect::<Vec<_>>() })
        };
        let base = l_shape([35., 60., 35., 35., 35., 35.]);
        let theirs = l_shape([35.; 6]);
        assert_eq!(
            pitches(&merge3(&base, &mirrored(&base), &theirs).unwrap()),
            [35.; 6]
        );
        let ours = mirrored(&l_shape([35., 50., 35., 35., 35., 35.]));
        assert_eq!(merge3(&base, &ours, &theirs).unwrap_err(), ["edges"]);
        let (kept, _) = merge3_keep_ours(&base, &ours, &theirs);
        assert_eq!(kept, ours);
        // A corner one side moved has no place on the other's mirror image.
        let mut theirs = theirs;
        theirs["edges"][1]["start"]["x"] = 15.0.into();
        let r = merge3(&base, &mirrored(&base), &theirs);
        assert_eq!(r.unwrap_err(), ["edges"]);
    }

    #[test]
    fn the_walls_of_a_mirrored_dormer_are_paired_from_its_end() {
        let dormer = |p: [f64; 3], mirrored: bool| {
            let x = |x: f64| if mirrored { 12.0 - x } else { x };
            let mut c = [(4., 5.), (4., 1.), (6., 1.), (6., 5.)];
            let mut p = p;
            if mirrored {
                c.reverse();
                p.reverse();
            }
            let walls = c.iter().zip(p).map(|(c, p)| wall(x(c.0), c.1, p));
            json!({ "dormers": [{
                "edges": walls.collect::<Vec<_>>(), "end": { "x": x(c[3].0), "y": c[3].1 },
            }] })
        };
        let base = dormer([90., 40., 70.], false);
        let theirs = dormer([90., 40., 90.], false);
        let ours = dormer([90., 40., 70.], true);
        assert_eq!(
            merge3(&base, &ours, &theirs).unwrap(),
            dormer([90., 40., 90.], true)
        );
    }

    /// Two writers, one moves a building without a doubt which wall is which,
    /// the other changes any wall of it (A-R1).
    #[test]
    fn a_symmetric_building_that_was_only_moved_is_merged() {
        let shapes: [&[(f64, f64)]; 3] = [
            &[(0., 0.), (8., 0.), (8., 8.), (0., 8.)],
            &[(4., 0.), (8., 4.), (4., 8.), (0., 4.)],
            &[(4., 0.), (8., 2.), (8., 6.), (4., 8.), (0., 6.), (0., 2.)],
        ];
        for corners in shapes {
            let house = |by: (f64, f64), steep: Option<usize>| {
                let walls = corners.iter().enumerate().map(|(i, c)| {
                    let pitch = if steep == Some(i) { 60.0 } else { 35.0 };
                    wall(c.0 + by.0, c.1 + by.1, pitch)
                });
                json!({ "parts": [{ "name": "S", "edges": walls.collect::<Vec<_>>() }] })
            };
            for by in [(0.5, 0.0), (8.0, 0.0), (4.0, 4.0), (0.0, -30.25)] {
                for i in 0..corners.len() {
                    let (base, moved) = (house((0., 0.), None), house(by, None));
                    let (steep, want) = (house((0., 0.), Some(i)), house(by, Some(i)));
                    assert_eq!(
                        merge3(&base, &moved, &steep).as_ref(),
                        Ok(&want),
                        "{by:?} {i}"
                    );
                    assert_eq!(
                        merge3(&base, &steep, &moved).as_ref(),
                        Ok(&want),
                        "{by:?} {i}"
                    );
                    // The pitch reverted on the building moved since.
                    assert_eq!(
                        merge3(&steep, &want, &base).as_ref(),
                        Ok(&moved),
                        "{by:?} {i}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_path_leads_to_the_same_thing_only_while_its_item_has_its_number() {
        let l = |p: f64| l_shape([35., p, 35., 35., 35., 35.]);
        let mut other = l(35.0);
        other["name"] = "M".into();
        for w in other["edges"].as_array_mut().unwrap() {
            w["start"]["x"] = (w["start"]["x"].as_f64().unwrap() + 40.0).into();
        }
        let a = json!({ "parts": [l(35.0), other.clone()], "notes": "a" });
        let edited = json!({ "parts": [l(60.0), other.clone()], "notes": "b" });
        let swapped = json!({ "parts": [other, l(35.0)] });
        for path in ["parts[0].edges[1].pitch_deg", "parts[1].name", "notes", "/"] {
            assert!(Paths::new(&a, &edited).same(path), "{path}");
        }
        assert!(!Paths::new(&a, &swapped).same("parts[0].edges[1].pitch_deg"));
        for bad in ["parts[7].name", "parts[x]", "parts[", "notes[0]", "[[0]]"] {
            assert!(!Paths::new(&a, &edited).same(bad), "{bad}");
        }
    }

    /// The values looked at by `f`.
    fn looked_at<T>(f: impl FnOnce() -> T) -> (T, usize) {
        STEPS.with(|s| s.set(0));
        let out = f();
        (out, STEPS.with(std::cell::Cell::get))
    }

    /// How many values `v` holds.
    fn values(v: &Value) -> usize {
        1 + match v {
            Value::Array(a) => a.iter().map(values).sum(),
            Value::Object(o) => o.values().map(values).sum(),
            _ => 0,
        }
    }

    /// The largest lists a job may hold, every item changed on both sides
    /// (review CODE-001): each value is looked at a bounded number of times,
    /// not once for every other item.
    #[test]
    fn a_merge_at_the_limits_of_a_job_looks_at_each_value_a_few_times() {
        use crate::model::{MAX_OBJECTS, MAX_PART_WALLS, MAX_PARTS, MAX_WALLS};
        const EACH: usize = 40;
        // A ring of `n` corners at (x, y); `spin` gives it no symmetry.
        let ring = |n: usize, x: f64, y: f64| {
            let point = move |k: usize| {
                let a = k as f64 * std::f64::consts::TAU / n as f64;
                let r = 1.0 + 0.3 * (k * k % 7) as f64;
                json!({ "x": x + r * a.cos(), "y": y + r * a.sin() })
            };
            (0..n).map(point).collect::<Vec<_>>()
        };
        let at = |i: usize| ((i % 25) as f64 * 5.0, (i / 25) as f64 * 5.0);
        let faces = |dx: f64, pitch: f64, apart: bool| {
            let face = |i: usize| {
                let (x, y) = if apart { at(i) } else { (0.0, 0.0) };
                json!({ "points": ring(MAX_PART_WALLS, x + dx, y), "pitch_deg": pitch })
            };
            json!({ "manual_faces": (0..MAX_OBJECTS).map(face).collect::<Vec<_>>() })
        };
        let lines = |dx: f64, material: u8| {
            let line = |i: usize| {
                let (x, y) = at(i);
                json!({ "a": [x + dx, y, 3.0], "b": [x + dx, y + 2.0, 3.0], "material": material })
            };
            json!({ "manual_lines": (0..MAX_OBJECTS).map(line).collect::<Vec<_>>() })
        };
        let parts = |count: usize, dx: f64, pitch: f64| {
            let part = |i: usize| {
                let (x, y) = at(i);
                let wall = |c: Value| json!({ "start": c, "pitch_deg": pitch, "overhang": 0.5 });
                let walls = ring(MAX_WALLS / count, x + dx, y).into_iter().map(wall);
                json!({ "name": format!("H{i}"), "edges": walls.collect::<Vec<_>>() })
            };
            json!({ "parts": (0..count).map(part).collect::<Vec<_>>() })
        };
        let cases = [
            (
                "faces",
                faces(0., 35., true),
                faces(0.25, 35., true),
                faces(0., 30., true),
            ),
            (
                "faces on faces",
                faces(0., 35., false),
                faces(0.25, 35., false),
                faces(0., 30., false),
            ),
            ("lines", lines(0., 2), lines(0.25, 2), lines(0., 1)),
            (
                "parts",
                parts(MAX_PARTS, 0., 35.),
                parts(MAX_PARTS, 0.25, 35.),
                parts(MAX_PARTS, 0., 30.),
            ),
        ];
        for (what, base, ours, theirs) in cases {
            let (m, steps) = looked_at(|| merge3(&base, &ours, &theirs));
            let size = 3 * values(&base);
            println!("{what}: {steps} for {size} values");
            assert!(m.is_ok(), "{what}: {:?}", m.map(|_| ()));
            assert!(steps <= EACH * size, "{what}: {steps} for {size} values");
        }
        // The motion of an outline is looked for from each of its corners.
        let largest = |dx, pitch| parts(MAX_WALLS / MAX_PART_WALLS, dx, pitch);
        let (m, steps) =
            looked_at(|| merge3(&largest(0., 35.), &largest(0.25, 35.), &largest(0., 30.)));
        println!("largest parts: {steps}");
        assert!(m.is_ok(), "{:?}", m.map(|_| ()));
        assert!(steps <= 30 * MAX_WALLS * MAX_PART_WALLS, "{steps}");
    }

    /// Unknown keys may nest objects 32 deep.
    #[test]
    fn a_deeply_nested_value_is_looked_at_once() {
        let nested = |leaf: u8| (0..32).fold(json!(leaf), |v, _| json!({ "k": v }));
        let (m, steps) = looked_at(|| merge3(&nested(1), &nested(1), &nested(2)));
        assert_eq!(m.unwrap(), nested(2));
        assert!(steps <= 200, "{steps}");
    }

    /// Unknown keys may nest lists named as the model's: only its own walls
    /// are paired (A-R4).
    #[test]
    fn unknown_lists_named_edges_are_not_paired_as_walls() {
        // One wall with an end: turned or mirrored is all the same to it.
        let nested = |turned: bool, leaf: u8| {
            let (x, y) = if turned { (10.0, 15.0) } else { (5.0, 0.0) };
            let at = if turned { 10.0 } else { 0.0 };
            (0..12).fold(json!(leaf), |v, _| {
                let (start, end) = (json!({ "x": at, "y": at }), json!({ "x": x, "y": y }));
                json!([{ "start": start, "end": end, "edges": v }])
            })
        };
        let job = |turned, leaf| json!({ "parts": [], "mine": nested(turned, leaf)[0] });
        let (base, ours, theirs) = (job(false, 1), job(true, 1), job(false, 2));
        let (_, steps) = looked_at(|| merge3(&base, &ours, &theirs));
        assert!(
            steps <= 100 * values(&base),
            "{steps} for {}",
            values(&base)
        );
    }

    /// A design that holds a building, a dormer and every kind of roof object.
    fn full() -> Value {
        json!({
            "parts": [rect(12., 8.)],
            "dormers": [{
                "edges": [wall(4., 5., 90.), wall(4., 1., 40.), wall(6., 1., 70.)],
                "end": { "x": 6.0, "y": 5.0 },
            }],
            "windows": [{ "x": 2.0, "y": 1.0, "width": 0.8, "height": 1.2 }],
            "chimneys": [{ "corners": square(4., 5.), "height": 9.0 }],
            "roof_openings": [{ "corners": square(9., 5.) }],
            "towers": [{ "center": { "x": 30.0, "y": 30.0 }, "width": 3.0 }],
            "manual_lines": [{ "a": [0.0, 0.0, 0.0], "b": [5.0, 1.0, 0.0], "code": "F" }],
        })
    }

    fn square(x: f64, y: f64) -> Value {
        let c = [(0., 0.), (1., 0.), (1., 1.), (0., 1.)];
        c.map(|(a, b)| json!({ "x": x + a, "y": y + b })).into()
    }

    fn outline(corners: [(f64, f64); 4]) -> Value {
        json!({ "name": "R", "edges": corners.map(|(x, y)| wall(x, y, 35.)) })
    }

    fn rect(w: f64, d: f64) -> Value {
        outline([(0., 0.), (w, 0.), (w, d), (0., d)])
    }

    /// `v` with the value at each JSON pointer moved by so much.
    fn with(v: &Value, by: &[(String, f64)]) -> Value {
        let mut v = v.clone();
        for (at, by) in by {
            let n = v.pointer_mut(at).unwrap_or_else(|| panic!("{at}"));
            *n = (n.as_f64().unwrap() + by).into();
        }
        v
    }

    /// Each point of [`full`]: the pointers of its x and y, and the places a
    /// conflict of it names.
    fn points() -> Vec<([String; 2], Vec<&'static str>)> {
        let xy = |at: &str| [format!("{at}/x"), format!("{at}/y")];
        vec![
            (
                xy("/parts/0/edges/2/start"),
                vec!["parts[0].edges[2].start"],
            ),
            (
                xy("/dormers/0/edges/0/start"),
                vec!["dormers[0].edges[0].start"],
            ),
            (xy("/dormers/0/end"), vec!["dormers[0].end"]),
            (xy("/windows/0"), vec!["windows[0].x", "windows[0].y"]),
            (xy("/chimneys/0/corners/1"), vec!["chimneys[0].corners[1]"]),
            (
                xy("/roof_openings/0/corners/3"),
                vec!["roof_openings[0].corners[3]"],
            ),
            (xy("/towers/0/center"), vec!["towers[0].center"]),
            (
                ["/manual_lines/0/b/0".into(), "/manual_lines/0/b/1".into()],
                vec!["manual_lines[0].b"],
            ),
        ]
    }

    #[test]
    fn a_point_both_sides_moved_is_a_conflict_and_never_one_neither_gave() {
        let base = full();
        for ([x, y], named) in points() {
            let moved = |dx: f64, dy: f64| {
                let by = [(x.clone(), dx), (y.clone(), dy)];
                with(
                    &base,
                    &by.into_iter().filter(|b| b.1 != 0.0).collect::<Vec<_>>(),
                )
            };
            for (ours, theirs) in [
                (moved(0.5, 0.0), moved(0.0, 0.25)),
                (moved(0.0, 0.25), moved(0.5, 0.0)),
                (moved(0.5, 0.0), moved(0.25, 0.25)),
                (moved(0.5, 0.25), moved(0.25, 0.5)),
            ] {
                assert_eq!(merge3(&base, &ours, &theirs).unwrap_err(), named, "{x}");
                let (kept, conflicts) = merge3_keep_ours(&base, &ours, &theirs);
                assert_eq!(
                    (&kept, conflicts),
                    (&ours, named.iter().map(|s| s.to_string()).collect())
                );
            }
        }
    }

    #[test]
    fn a_point_one_side_moved_or_both_alike_is_taken() {
        let base = full();
        for ([x, y], _) in points() {
            let moved = with(&base, &[(x.clone(), 0.5), (y, 0.25)]);
            let mut noted = base.clone();
            noted["notes"] = "call back".into();
            noted["windows"][0]["width"] = 0.9.into();
            noted["parts"][0]["edges"][2]["pitch_deg"] = 50.0.into();
            noted["dormers"][0]["edges"][0]["pitch_deg"] = 80.0.into();
            noted["manual_lines"][0]["label"] = "L".into();
            let mut want = moved.clone();
            for at in [
                "/notes",
                "/windows/0/width",
                "/parts/0/edges/2/pitch_deg",
                "/dormers/0/edges/0/pitch_deg",
                "/manual_lines/0/label",
            ] {
                let (owner, key) = at.rsplit_once('/').unwrap();
                want.pointer_mut(owner).unwrap()[key] = noted.pointer(at).unwrap().clone();
            }
            // A roof object moved and changed on two sides is still itself.
            assert_eq!(merge3(&base, &moved, &noted).as_ref(), Ok(&want), "{x}");
            assert_eq!(merge3(&base, &noted, &moved).as_ref(), Ok(&want), "{x}");
            assert_eq!(merge3(&noted, &want, &want).as_ref(), Ok(&want), "{x}");
            let mut both = moved.clone();
            both["notes"] = "call back".into();
            assert_eq!(merge3(&base, &both, &moved).as_ref(), Ok(&both), "{x}");
        }
    }

    /// OUTB-02: 12 x 2 and 2 x 8 m were stored as 2 x 2 m.
    #[test]
    fn two_outlines_of_one_building_are_never_put_together() {
        let job = |house: Value| json!({ "parts": [house] });
        let base = job(rect(12., 8.));
        let cases = [
            (rect(12., 2.), rect(2., 8.), vec![1, 2, 3]),
            // Each side moved another corner.
            (
                outline([(0., 0.), (14., 0.), (12., 8.), (0., 8.)]),
                outline([(0., 0.), (12., 0.), (12., 8.), (0., 10.)]),
                vec![1, 3],
            ),
            // One side moved the house, the other a corner.
            (
                outline([(5., 0.), (17., 0.), (17., 8.), (5., 8.)]),
                outline([(0., 0.), (12., 0.), (12., 9.), (0., 8.)]),
                vec![0, 1, 2, 3],
            ),
        ];
        for (a, b, corners) in cases {
            for (ours, theirs) in [(&a, &b), (&b, &a)] {
                let (ours, theirs) = (job(ours.clone()), job(theirs.clone()));
                let named: Vec<String> = (corners.iter())
                    .map(|i| format!("parts[0].edges[{i}].start"))
                    .collect();
                let (kept, conflicts) = merge3_keep_ours(&base, &ours, &theirs);
                assert_eq!((&kept, &conflicts), (&ours, &named));
                assert_eq!(merge3(&base, &ours, &theirs), Err(named));
            }
            // The same outline from both is no conflict.
            let (one, mut two) = (job(a.clone()), job(a));
            two["parts"][0]["edges"][0]["pitch_deg"] = 50.0.into();
            assert_eq!(merge3(&base, &one, &two).as_ref(), Ok(&two));
        }
    }

    #[test]
    fn two_outlines_of_one_dormer_are_never_put_together() {
        let base = full();
        let at = |p: &str, by: f64| with(&base, &[(format!("/dormers/0{p}"), by)]);
        let (front, end) = (at("/edges/1/start/y", -0.5), at("/end/y", 0.5));
        let named = ["dormers[0].edges[1].start", "dormers[0].end"];
        for (ours, theirs) in [(&front, &end), (&end, &front)] {
            let (kept, conflicts) = merge3_keep_ours(&base, ours, theirs);
            assert_eq!(
                (&kept, &conflicts[..]),
                (ours, &named.map(String::from)[..])
            );
        }
        // A wall deleted on one side, the end moved on the other.
        let mut fewer = base.clone();
        let walls = fewer["dormers"][0]["edges"].as_array_mut().unwrap();
        walls.remove(1);
        for (ours, theirs) in [(&fewer, &end), (&end, &fewer)] {
            let (kept, conflicts) = merge3_keep_ours(&base, ours, theirs);
            assert_eq!(&kept, ours);
            assert_eq!(conflicts, ["dormers[0].edges", "dormers[0].end"]);
        }
    }

    #[test]
    fn a_new_outline_takes_the_other_sides_wall_values() {
        let job = |house: Value| json!({ "parts": [house] });
        let base = job(rect(12., 8.));
        let corner = job(outline([(0., 0.), (12., 0.), (14., 10.), (0., 8.)]));
        for moved in [job(rect(12., 2.)), corner] {
            let (mut values, mut want) = (base.clone(), moved.clone());
            for v in [&mut values, &mut want] {
                v["parts"][0]["edges"][1]["pitch_deg"] = 60.0.into();
                v["parts"][0]["edges"][2]["overhang"] = 0.8.into();
            }
            assert_eq!(merge3(&base, &moved, &values).as_ref(), Ok(&want));
            assert_eq!(merge3(&base, &values, &moved).as_ref(), Ok(&want));
        }
        // Beside two outlines the values of the walls merge on.
        let ours = job(rect(12., 2.));
        let mut theirs = job(rect(2., 8.));
        theirs["parts"][0]["edges"][1]["pitch_deg"] = 60.0.into();
        let (kept, conflicts) = merge3_keep_ours(&base, &ours, &theirs);
        assert_eq!(pitches(&kept["parts"][0]), [35., 60., 35., 35.]);
        assert_eq!(
            kept["parts"][0]["edges"][1]["start"],
            ours["parts"][0]["edges"][1]["start"]
        );
        assert_eq!(conflicts.len(), 3, "{conflicts:?}");
    }

    /// A list begun at another corner moved none; one that moved a corner too
    /// has another outline.
    #[test]
    fn an_outline_listed_from_another_corner_is_the_same_outline() {
        let base = l_shape([35., 60., 35., 35., 35., 35.]);
        let listed = |by: f64| {
            let mut v = base.clone();
            let walls = v["edges"].as_array_mut().unwrap();
            walls[4]["start"]["y"] = (12.0 + by).into();
            walls.rotate_left(2);
            v
        };
        let mut corner = base.clone();
        corner["edges"][1]["start"]["x"] = 15.0.into();
        let mut want = listed(0.0);
        want["edges"][5]["start"]["x"] = 15.0.into();
        assert_eq!(merge3(&base, &listed(0.0), &corner).as_ref(), Ok(&want));
        assert_eq!(merge3(&base, &corner, &listed(0.0)).as_ref(), Ok(&want));
        for (ours, theirs) in [(listed(1.0), corner.clone()), (corner, listed(1.0))] {
            assert_eq!(merge3(&base, &ours, &theirs).unwrap_err(), ["edges"]);
        }
    }
}
