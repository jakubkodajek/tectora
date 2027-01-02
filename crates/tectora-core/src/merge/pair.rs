//! Which item of a changed list is which item of the list it came from.
//!
//! The model gives walls, buildings and roof objects no id, so an item is
//! told by where it stands: a mirrored building lists its walls the other way
//! round, a deleted building moves the later ones up. What this module cannot
//! tell is a conflict of the whole list, never a guess by number.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use serde_json::Value;

use super::{same, step};

const NULL: Value = Value::Null;

/// The value `k` of `v`, null where it has none.
pub(super) fn get<'a>(v: &'a Value, k: &str) -> &'a Value {
    v.get(k).unwrap_or(&NULL)
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct P(f64, f64);

/// Corners this near are one, m: exports and maps round to millimetres.
const SAME: f64 = 1e-6;

/// How far a corner may lie from where a turn or a mirror takes it, m: its own
/// rounding to millimetres and that of the two corners the motion is read from.
const FIT: f64 = 5e-3;

/// Walls whose directions differ by less than this sine run the same way.
const PARALLEL: f64 = 5e-3;

impl P {
    fn of(v: &Value) -> Option<P> {
        Some(P(v.get("x")?.as_f64()?, v.get("y")?.as_f64()?))
    }
    fn to(self, o: P) -> P {
        P(o.0 - self.0, o.1 - self.1)
    }
    fn len(self) -> f64 {
        self.0.hypot(self.1)
    }
    fn is(self, o: P) -> bool {
        self.to(o).len() <= SAME
    }
    /// The corner by its micrometres, one number for one place.
    fn key(self) -> (i64, i64) {
        let micro = |v: f64| (v / SAME).round() as i64;
        (micro(self.0), micro(self.1))
    }
}

/// The walls of a building (a ring) or of a dormer (a chain with an `end`).
#[derive(Clone, Copy)]
pub(super) struct Walls<'a> {
    pub(super) list: &'a [Value],
    pub(super) end: Option<&'a Value>,
}

/// How the walls of a changed list lie to the ones they came from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Fit {
    /// In place, moved or resized: wall `i` is wall `i`.
    Same,
    /// Turned: wall `i` is wall `i`, its corners and direction are not.
    Turned,
    /// The same outline, its list begun this many walls later.
    Shifted(usize),
    /// Mirrored: the last wall is the first one.
    Mirrored,
}

impl Fit {
    /// The number wall `i` of `n` has now.
    pub(super) fn at(self, i: usize, n: usize) -> usize {
        match self {
            Fit::Same | Fit::Turned => i,
            Fit::Shifted(k) => (i + k) % n,
            Fit::Mirrored => n - 1 - i,
        }
    }
    pub(super) fn in_order(self) -> bool {
        matches!(self, Fit::Same | Fit::Turned)
    }
}

impl<'a> Walls<'a> {
    /// The walls of `owner`, a building or a dormer.
    pub(super) fn of(owner: &'a Value) -> Option<Walls<'a>> {
        Some(Walls {
            list: owner.get("edges")?.as_array()?,
            end: owner.get("end"),
        })
    }

    /// The walls of one building or dormer in `base`, `ours` and `theirs`.
    pub(super) fn of_each(owners: [&'a Value; 3]) -> Option<[Walls<'a>; 3]> {
        let [b, o, t] = owners.map(Walls::of);
        Some([b?, o?, t?])
    }

    /// The corners, a chain's end last. `None` where one has no place.
    fn corners(&self) -> Option<Vec<P>> {
        let starts = self.list.iter().map(|w| w.get("start").and_then(P::of));
        let end = self.end.map(P::of);
        starts.chain(end).collect()
    }

    /// Whether the walls are where `other` has them, their directions too.
    pub(super) fn same_place(&self, other: &Walls) -> bool {
        self.list.len() == other.list.len()
            && same(self.end.unwrap_or(&NULL), other.end.unwrap_or(&NULL))
            && (self.list.iter().zip(other.list)).all(|(a, b)| {
                ["start", "direction_rad"]
                    .iter()
                    .all(|k| same(get(a, k), get(b, k)))
            })
    }
}

/// A move in the plan with a turn, or a turn over first.
#[derive(Debug, Clone, Copy)]
struct Motion {
    from: P,
    to: P,
    cos: f64,
    sin: f64,
    /// -1 where it turns the outline over.
    side: f64,
    /// The distance of the two corners it was read from.
    long: f64,
}

impl Motion {
    /// Everything stays where it is.
    const NONE: Motion = Motion {
        from: P(0.0, 0.0),
        to: P(0.0, 0.0),
        cos: 1.0,
        sin: 0.0,
        side: 1.0,
        long: f64::INFINITY,
    };

    /// The one that takes `p` to `q` and `far` to `there`.
    fn new([p, far]: [P; 2], [q, there]: [P; 2], flip: bool) -> Option<Motion> {
        let (u, v) = (p.to(far), q.to(there));
        let (long, new) = (u.len(), v.len());
        if !(long > SAME && (long - new).abs() <= FIT) {
            return None;
        }
        let side = if flip { -1.0 } else { 1.0 };
        let (ux, uy) = (u.0, side * u.1);
        Some(Motion {
            from: p,
            to: q,
            cos: (ux * v.0 + uy * v.1) / (long * new),
            sin: (ux * v.1 - uy * v.0) / (long * new),
            side,
            long,
        })
    }

    /// Whether it takes `p` to `q`, but for rounding.
    fn takes(&self, p: P, q: P) -> bool {
        step(1);
        let d = self.from.to(p);
        let (x, y) = (d.0, self.side * d.1);
        let at = P(
            self.to.0 + x * self.cos - y * self.sin,
            self.to.1 + x * self.sin + y * self.cos,
        );
        at.to(q).len() <= FIT * (d.len() / self.long).max(1.0)
    }
}

/// The motion, turned over when `flip`, that takes the most corners `k` of `a`
/// to the corners `to(k)` of `b`, and how many.
fn matched(a: &[P], b: &[P], flip: bool, to: impl Fn(usize) -> usize) -> (usize, Option<Motion>) {
    let m = a.len();
    let mut best = (0, None);
    // Across the outline rounding turns it the least; a wall tells it where the
    // building was made longer.
    for over in [m / 2, 1] {
        for k in 0..m {
            let far = (k + over) % m;
            let Some(motion) = Motion::new([a[k], a[far]], [b[to(k)], b[to(far)]], flip) else {
                continue;
            };
            let count = (0..m).filter(|&i| motion.takes(a[i], b[to(i)])).count();
            if count > best.0 {
                best = (count, Some(motion));
            }
            if count == m {
                return best;
            }
        }
        if 2 * best.0 > m {
            break;
        }
    }
    best
}

/// Whether two walls that meet at a corner run on in one line.
fn straight(before: P, at: P, after: P) -> bool {
    let (u, v) = (before.to(at), at.to(after));
    let both = u.len() * v.len();
    both > SAME * SAME
        && u.0 * v.0 + u.1 * v.1 > 0.0
        && (u.0 * v.1 - u.1 * v.0).abs() <= PARALLEL * both
}

/// Whether every wall runs the way the wall of its number did.
fn same_ways(a: &[P], b: &[P], ring: bool) -> bool {
    let m = a.len();
    step(m);
    let walls = if ring { m } else { m.saturating_sub(1) };
    (0..walls).all(|i| {
        let j = (i + 1) % m;
        let (u, v) = (a[i].to(a[j]), b[i].to(b[j]));
        let both = u.len() * v.len();
        if both <= SAME * SAME {
            return u.len() <= SAME && v.len() <= SAME;
        }
        u.0 * v.0 + u.1 * v.1 > 0.0 && (u.0 * v.1 - u.1 * v.0).abs() <= PARALLEL * both
    })
}

/// How many values of two walls differ, but for where they stand.
fn edited(a: &Value, b: &Value) -> usize {
    let (Some(x), Some(y)) = (a.as_object(), b.as_object()) else {
        return usize::from(a != b);
    };
    x.keys()
        .chain(y.keys().filter(|k| !x.contains_key(*k)))
        .filter(|k| !matches!(k.as_str(), "start" | "direction_rad" | "source"))
        .filter(|k| !same(get(a, k), get(b, k)))
        .count()
}

/// The walls of one building or dormer in two versions, as many in both.
struct Pair<'a> {
    base: &'a [Value],
    side: &'a [Value],
    /// Their corners, a chain's end last.
    a: Vec<P>,
    b: Vec<P>,
    ring: bool,
    /// Every wall runs the way the one of its number did.
    ways: bool,
}

impl Pair<'_> {
    /// The number corner `k` has now.
    fn corner(&self, fit: Fit, k: usize) -> usize {
        let m = self.a.len();
        match fit {
            Fit::Same | Fit::Turned => k,
            Fit::Shifted(by) => (k + by) % m,
            Fit::Mirrored => (self.base.len() - k) % m,
        }
    }

    fn cost(&self, fit: Fit) -> usize {
        let n = self.base.len();
        (self.base.iter().enumerate())
            .map(|(i, w)| edited(w, &self.side[fit.at(i, n)]))
            .sum()
    }

    /// Whether the numbers of `fit` say wrongly which wall is which, the
    /// building moved by `motion`: a corner stands where one of another number
    /// has gone, so one was deleted and another put in; or a corner put into a
    /// wall took the number of one that was deleted.
    fn renumbered(&self, fit: Fit, motion: &Motion) -> bool {
        let (n, m) = (self.base.len(), self.a.len());
        (0..m).any(|k| {
            let to = self.corner(fit, k);
            if motion.takes(self.a[k], self.b[to]) {
                return false;
            }
            if self.b.iter().any(|q| motion.takes(self.a[k], *q)) {
                return true;
            }
            if !self.ring && (k == 0 || k == m - 1) {
                return false;
            }
            let line = |c: &[P], i: usize| straight(c[(i + m - 1) % m], c[i], c[(i + 1) % m]);
            let (before, this) = ((k + n - 1) % n, k % n);
            let (first, second) = (fit.at(before, n), fit.at(this, n));
            // The second half of a split wall is like the first.
            let halves = edited(&self.side[first], &self.side[second]) == 0
                && edited(&self.base[before], &self.base[this]) > 0;
            let split = line(&self.b, to);
            (split && !line(&self.a, k)) || (halves && (split || !self.ways))
        })
    }

    /// Whether wall `i` is wall `i`: where it stood (`true`), or moved, resized
    /// or turned.
    fn in_order(&self) -> Option<(Fit, bool)> {
        let m = self.a.len();
        let stay = (self.a.iter().zip(&self.b))
            .filter(|(p, q)| p.is(**q))
            .count();
        let here = !self.renumbered(Fit::Same, &Motion::NONE);
        if 2 * stay >= m && here {
            return Some((Fit::Same, true));
        }
        let (count, motion) = matched(&self.a, &self.b, false, |k| k);
        let known = motion.is_none_or(|by| !self.renumbered(Fit::Same, &by));
        if 2 * count > m {
            let fit = if self.ways { Fit::Same } else { Fit::Turned };
            return known.then_some((fit, false));
        }
        // Resized: walls in one line do not tell which of them is which.
        let line =
            (1..m.saturating_sub(1)).any(|k| straight(self.a[k - 1], self.a[k], self.a[k + 1]));
        (self.ways && known && here && !line).then_some((Fit::Same, false))
    }

    /// Whether one vector takes every corner to the one of its number: the
    /// building stands or was moved, nothing else.
    fn moved_only(&self) -> bool {
        step(self.a.len());
        let by = self.a[0].to(self.b[0]);
        (self.a.iter().zip(&self.b)).all(|(p, q)| by.to(p.to(*q)).len() <= FIT)
    }

    fn fits(&self) -> Vec<Fit> {
        let (n, m) = (self.base.len(), self.a.len());
        let own = self.in_order();
        let mut others = Vec::new();
        // Corners that stand, but for one deleted and one put in: no other way
        // explains that unless it does so for every corner.
        let mut spoilt = false;
        if let Some(by) = self.later() {
            if self.renumbered(Fit::Shifted(by), &Motion::NONE) {
                spoilt = true;
            } else {
                others.push(Fit::Shifted(by));
            }
        }
        let (count, motion) = matched(&self.a, &self.b, true, |k| self.corner(Fit::Mirrored, k));
        let mirrored = 2 * count > m
            && (count == m || !spoilt)
            && motion.is_some_and(|by| !self.renumbered(Fit::Mirrored, &by));
        if mirrored {
            others.push(Fit::Mirrored);
        }
        let least = others.iter().map(|f| self.cost(*f)).min();
        others.retain(|f| Some(self.cost(*f)) == least);
        let Some((fit, stands)) = own else {
            return others;
        };
        let cost = self.cost(fit);
        // A mirror image edited since is told from it no more.
        if !mirrored && n > 1 && 2 * count >= m && self.cost(Fit::Mirrored) < cost {
            return Vec::new();
        }
        match least {
            // Only moved, unless another way explains it better.
            Some(l) if l >= cost && self.moved_only() => vec![fit],
            // Resized, turned, mirrored or listed from another corner: all the
            // same to an even outline.
            Some(l) if l < cost && !stands => others,
            Some(l) if l > cost => vec![fit],
            Some(_) => [vec![fit], others].concat(),
            None => vec![fit],
        }
    }

    /// By how many walls later the list of a ring begins, where most corners
    /// stand where they stood.
    fn later(&self) -> Option<usize> {
        let m = self.a.len();
        if !self.ring {
            return None;
        }
        step(m);
        let at: HashMap<_, usize> = self
            .b
            .iter()
            .enumerate()
            .map(|(j, q)| (q.key(), j))
            .collect();
        let mut votes = vec![0usize; m];
        for (i, p) in self.a.iter().enumerate() {
            if let Some(j) = at.get(&p.key()) {
                votes[(j + m - i) % m] += 1;
            }
        }
        (1..m).find(|&by| 2 * votes[by] > m)
    }
}

/// The ways the walls `side` can have come from as many walls `base`, the ones
/// that take the fewest edits: more than one where the outline does not tell
/// them apart, none where it is another one or corners were deleted and put in.
/// Of ways that are as good, the one that moves every corner by one vector is the
/// answer: a building that was only moved is never in doubt. Walls that stand
/// where they stood are always among the answers, with what would explain the
/// edits better. `None`: the walls have no places to tell them by.
pub(super) fn fits(base: &Walls, side: &Walls) -> Option<Vec<Fit>> {
    let (a, b) = (base.corners()?, side.corners()?);
    if base.list.is_empty() || side.list.len() != base.list.len() || b.len() != a.len() {
        return Some(Vec::new());
    }
    let ring = base.end.is_none() && side.end.is_none();
    let pair = Pair {
        base: base.list,
        side: side.list,
        ways: same_ways(&a, &b, ring),
        a,
        b,
        ring,
    };
    Some(pair.fits())
}

/// Whether both sides moved a corner of the walls of `base`, an end or their
/// number counted, and the two outlines differ. `fo` and `ft` say where its walls
/// are on each side: a list that only begins at another corner moved none.
pub(super) fn two_outlines([b, o, t]: [Walls; 3], fo: Fit, ft: Fit) -> bool {
    let differ = |(a, fa): (&Walls, Fit), (b, fb): (&Walls, Fit)| {
        let n = a.list.len();
        b.list.len() != n
            || !same(a.end.unwrap_or(&NULL), b.end.unwrap_or(&NULL))
            || (0..n).any(|i| {
                let (p, q) = (&a.list[fa.at(i, n)], &b.list[fb.at(i, n)]);
                !same(get(p, "start"), get(q, "start"))
            })
    };
    let (base, ours, theirs) = ((&b, Fit::Same), (&o, fo), (&t, ft));
    differ(ours, base) && differ(theirs, base) && differ(ours, theirs)
}

/// The lists whose items have a place of their own.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Buildings and dormers, told by the corners of their walls.
    Walled,
    /// Roof objects, told by these values.
    Placed(&'static [&'static str]),
    /// Anything else: told by all it is.
    Plain,
}

/// Whether the list at `path` holds the walls of a building or a dormer, the
/// only ones told by their outline; `edges` is that of one merged on its own. A
/// job may carry unknown keys of any name and depth.
pub(super) fn walls_at(path: &str) -> bool {
    let item = (path.strip_prefix("parts[")).or_else(|| path.strip_prefix("dormers["));
    path == "edges"
        || item
            .and_then(|rest| rest.strip_suffix("].edges"))
            .is_some_and(|i| i.parse::<usize>().is_ok())
}

/// Whether the list at `path` is the coordinates of one point: an end of a
/// hand-drawn line, a place on a drawing's sheet.
pub(super) fn point_at(path: &str) -> bool {
    let line = path
        .strip_prefix("manual_lines[")
        .and_then(|rest| rest.split_once("]."));
    line.is_some_and(|(_, end)| matches!(end, "a" | "b"))
        || (path.starts_with("evidence.")
            && [".origin_sheet_mm", ".at_sheet_mm"]
                .iter()
                .any(|k| path.ends_with(k)))
}

/// How the items of the list at the path `list` are told.
fn kind(list: &str) -> Kind {
    match list {
        "parts" | "dormers" => Kind::Walled,
        "windows" => Kind::Placed(&["x", "y"]),
        "chimneys" | "roof_openings" => Kind::Placed(&["corners"]),
        "towers" => Kind::Placed(&["center"]),
        "manual_lines" => Kind::Placed(&["a", "b"]),
        "manual_faces" => Kind::Placed(&["points"]),
        _ => Kind::Plain,
    }
}

/// Writes `v` into `h` so that values that are the [`same`] come out alike.
fn digest(v: &Value, h: &mut DefaultHasher) {
    step(1);
    let empty = |v: &Value| v.is_null() || v.as_array().is_some_and(Vec::is_empty);
    match v {
        _ if empty(v) => 0u8.hash(h),
        Value::Array(a) => {
            (1u8, a.len()).hash(h);
            a.iter().for_each(|v| digest(v, h));
        }
        Value::Object(o) => {
            let mut keys: Vec<&String> = o.iter().filter(|e| !empty(e.1)).map(|e| e.0).collect();
            keys.sort_unstable();
            (2u8, keys.len()).hash(h);
            for k in keys {
                k.hash(h);
                digest(&o[k], h);
            }
        }
        Value::Number(n) => {
            // Zero has two signs and one place.
            let v = n.as_f64().unwrap_or(0.0) + 0.0;
            (3u8, v.to_bits()).hash(h);
        }
        Value::Null | Value::Bool(_) | Value::String(_) => (4u8, v.to_string()).hash(h),
    }
}

/// Where the items of a list stand, worked out once for the whole list.
enum Places {
    /// The corners of each building or dormer, and which of them have each.
    Walled {
        corners: Vec<HashSet<(i64, i64)>>,
        at: HashMap<(i64, i64), Vec<usize>>,
    },
    /// One number for one place.
    One { of: Vec<u64>, all: HashSet<u64> },
}

impl Places {
    fn new(kind: Kind, list: &[Value]) -> Places {
        if kind == Kind::Walled {
            let corners = |v| Walls::of(v).and_then(|w| w.corners()).unwrap_or_default();
            let corners: Vec<HashSet<_>> = (list.iter())
                .map(|v| corners(v).into_iter().map(P::key).collect())
                .collect();
            let mut at: HashMap<_, Vec<usize>> = HashMap::new();
            for (i, c) in corners.iter().enumerate() {
                step(c.len());
                c.iter().for_each(|c| at.entry(*c).or_default().push(i));
            }
            return Places::Walled { corners, at };
        }
        let place = |v: &Value| {
            let mut h = DefaultHasher::new();
            match kind {
                Kind::Placed(keys) => keys.iter().for_each(|k| digest(get(v, k), &mut h)),
                _ => digest(v, &mut h),
            }
            h.finish()
        };
        let of: Vec<u64> = list.iter().map(place).collect();
        let all = of.iter().copied().collect();
        Places::One { of, all }
    }

    /// Whether another item than `i` stands where item `i` of `other` does. Of
    /// walls it is more than half the corners: terraced houses share the two of
    /// their common wall.
    fn taken(&self, other: &Places, i: usize) -> bool {
        match (self, other) {
            (
                Places::Walled { corners, at },
                Places::Walled {
                    corners: theirs, ..
                },
            ) => {
                let mine = &theirs[i];
                let mut on = vec![0usize; corners.len()];
                mine.iter().filter_map(|c| at.get(c)).flatten().any(|&j| {
                    step(1);
                    on[j] += 1;
                    j != i && 2 * on[j] > mine.len().min(corners[j].len())
                })
            }
            (Places::One { all, .. }, Places::One { of, .. }) => all.contains(&of[i]),
            _ => false,
        }
    }

    /// Whether item `i` stands where it does in `other`.
    fn stays(&self, other: &Places, i: usize) -> bool {
        match (self, other) {
            (Places::Walled { corners: a, .. }, Places::Walled { corners: b, .. }) => {
                2 * a[i].intersection(&b[i]).count() > a[i].len().min(b[i].len())
            }
            (Places::One { of: a, .. }, Places::One { of: b, .. }) => a[i] == b[i],
            _ => false,
        }
    }
}

/// Whether `now` can be `was` after an edit, not another item put in its
/// place: one that was both moved and changed otherwise is not told from it.
fn one_thing(kind: Kind, was: &Value, now: &Value) -> bool {
    if !same(get(was, "id"), get(now, "id")) {
        return false;
    }
    match kind {
        Kind::Plain => true,
        Kind::Placed(place) => {
            let moved = place.iter().all(|k| !same(get(was, k), get(now, k)));
            let (Some(a), Some(b)) = (was.as_object(), now.as_object()) else {
                return true;
            };
            // A turned or mirrored object has another turn too, and a
            // mirrored verge the other side's code.
            let changed = a.keys().chain(b.keys()).any(|k| {
                !place.contains(&k.as_str())
                    && !matches!(k.as_str(), "rotation_deg" | "code")
                    && !same(get(was, k), get(now, k))
            });
            !(moved && changed)
        }
        Kind::Walled => {
            let (Some(a), Some(b)) = (Walls::of(was), Walls::of(now)) else {
                return true;
            };
            let (Some(p), Some(q)) = (a.corners(), b.corners()) else {
                return true;
            };
            let there: HashSet<_> = q.iter().map(|c| c.key()).collect();
            let on = p.iter().filter(|c| there.contains(&c.key())).count();
            if 2 * on >= p.len().min(q.len()) {
                return true;
            }
            if a.list.len() != b.list.len() || p.len() != q.len() {
                return false;
            }
            let (n, m) = (a.list.len(), p.len());
            let half = |count: usize| 2 * count >= m;
            same(get(was, "name"), get(now, "name"))
                && ((on > 0 && same_ways(&p, &q, a.end.is_none()))
                    || half(matched(&p, &q, false, |k| k).0)
                    || half(matched(&p, &q, true, |k| (n - k) % m).0))
        }
    }
}

/// Two versions of a list of as many items.
pub(super) struct Items<'a> {
    kind: Kind,
    base: &'a [Value],
    side: &'a [Value],
    places: Option<(Places, Places)>,
}

impl<'a> Items<'a> {
    /// The list at the path `list` in both versions.
    pub(super) fn new(list: &str, base: &'a [Value], side: &'a [Value]) -> Items<'a> {
        Items {
            kind: kind(list),
            base,
            side,
            places: None,
        }
    }

    /// Whether item `i` of the one is item `i` of the other: edited or moved,
    /// but no other item that took its number.
    pub(super) fn in_place(&mut self, i: usize) -> bool {
        let (Some(was), Some(now)) = (self.base.get(i), self.side.get(i)) else {
            return false;
        };
        // Plain values (names of materials, coordinates) are known by number.
        if self.base.len() != self.side.len()
            || same(was, now)
            || !(was.is_object() && now.is_object())
        {
            return self.base.len() == self.side.len();
        }
        let kind = self.kind;
        let (a, b) = (self.places)
            .get_or_insert_with(|| (Places::new(kind, self.base), Places::new(kind, self.side)));
        let elsewhere = !a.stays(b, i) && (b.taken(a, i) || a.taken(b, i));
        !elsewhere && one_thing(kind, was, now)
    }
}
