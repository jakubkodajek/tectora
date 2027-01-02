//! What the numbers written on a sheet tell of its dimensions.
//!
//! Each number is of one span of one dimension line, as long as it says: one
//! that is read already, or two places on a line near it that lie as far
//! apart. They are given out together, so that the number of the next line of
//! a stack takes no mark off this one, and a line whose marks were not
//! recognised is read by its numbers, and says so. The numbers of a table
//! tell nothing of its rules.

use std::collections::{HashMap, HashSet};

use super::tables::Tables;
use super::{
    Doubt, Found, GridIndex, MARK_MIN_MM, MIN_MARK_DEG, MIN_SPAN_MM, OVERRUN_MM, SAME_MARK_MM,
    SQUARE_DEG, TOUCH_MM, angle_between, is_near, same_pen,
};
use crate::numbers::{Label, Number};
use crate::{Segment, round};

/// A number this close to a dimension line, from edge to line, is beside it,
/// sheet mm.
const BESIDE_MM: f64 = 3.0;
/// A number lies this close to the middle of its dimension, sheet mm.
const CENTRED_MM: f64 = 2.5;
/// A number agrees with a drawn length within this share, and with what the
/// plot rounds, sheet mm.
const AGREES: f64 = 0.01;
const AGREES_MM: f64 = 0.15;
/// The slash of a dimension is shorter than this, sheet mm.
const SLASH_MM: f64 = 7.0;
/// A number moved off its short dimension lies this close to it, sheet mm.
const MOVED_MM: f64 = 10.0;
/// What it counts, in mm, that a number lies on the side of a line where the
/// others of the sheet do not.
const OTHER_SIDE_MM: f64 = 2.0;
/// The same for a span that is not read as one.
const NOT_READ_MM: f64 = 0.5;
/// The same for a number that is written across its line.
const ACROSS_MM: f64 = 3.0;
/// Fewest numbers that tell the scale of a sheet on which no chain is read by
/// its marks.
const MIN_TELLING: usize = 3;
/// A dimension shorter than this has no room for its number, sheet mm.
const NO_ROOM_MM: f64 = 8.0;
/// How often the spans of a chain are looked at again after some were left out.
const MAX_ROUNDS: usize = 16;
/// Lines looked at for one number at most, the nearest first.
const MAX_LINES_OF_ONE: usize = 12;
/// And for one that is as long as the number says only at another scale than
/// most numbers are written at.
const OTHER_SCALE_MM: f64 = 1.0;
/// For so few of them every line of the sheet is looked at, which takes less
/// time than sorting all lines by where they lie.
const FEW: usize = 24;
/// Places looked at on one line for one number at most.
const MAX_PLACES: usize = 400;

/// A place on a line where others meet it as marks do.
struct Place {
    t: f64,
    /// The lines that meet it there.
    by: Vec<Meets>,
}

#[derive(Clone, Copy)]
struct Meets {
    line: usize,
    width: f64,
    square: bool,
    /// How far it runs over the line.
    over: f64,
}

impl Meets {
    fn is_like(&self, other: &Meets) -> bool {
        self.square == other.square && same_pen(self.width, other.width)
    }
}

/// A dimension line a number can be of.
#[derive(Clone, Copy)]
struct Beside {
    /// Its index among the lines, and how far along it the number lies, mm.
    line: usize,
    t: f64,
    /// How far the number is from it, or over it, mm.
    off: f64,
    /// The number is written along it, and on its upper side as it is read.
    along: bool,
    above: bool,
}

/// A number with two places it can stand between.
#[derive(Clone, Copy)]
struct Fit {
    number: usize,
    line: usize,
    from: f64,
    to: f64,
    cost: f64,
}

/// The mm (or cm, m) a mm of the sheet stands for.
#[derive(Default)]
struct Scales {
    /// In order.
    all: Vec<f64>,
    /// The one most numbers are written at.
    main: Option<f64>,
    /// Chains read by their marks tell them.
    by_marks: bool,
}

impl Scales {
    fn agree(&self, n: &Number, span: f64) -> bool {
        let ratio = n.value / span;
        if self.all.is_empty() {
            return !n.is_size && round_scale(ratio).is_some();
        }
        // In order, so only those close to it are looked at.
        let first = self.all.partition_point(|k| *k < 0.8 * ratio);
        let near = self.all[first..].iter().take_while(|k| **k <= 1.25 * ratio);
        span > 0.0 && near.copied().any(|k| agrees(n, span, k))
    }

    /// What it counts that `span` is as long as `n` says only at another scale
    /// than most.
    fn other(&self, n: &Number, span: f64) -> f64 {
        let at_main = self.main.is_none_or(|k| agrees(n, span, k));
        if at_main { 0.0 } else { OTHER_SCALE_MM }
    }

    /// By how much `span` is not as long as `n` says, mm.
    fn error(&self, n: &Number, span: f64) -> f64 {
        let off = |k: f64| (n.value / k - span).abs();
        match round_scale(n.value / span) {
            Some(k) if self.all.is_empty() => off(k),
            _ => self.all.iter().map(|k| off(*k)).fold(1e3, f64::min),
        }
    }
}

fn agrees(n: &Number, span: f64, k: f64) -> bool {
    (n.value - k * span).abs() <= k * (AGREES * span + AGREES_MM)
}

/// The usual scale (1:10, 1:20, 1:25, 1:50, 1:100, 1:200, …; in mm, cm or m)
/// that `ratio` is, if any.
fn round_scale(ratio: f64) -> Option<f64> {
    if ratio.is_nan() || ratio <= 0.0 || ratio.is_infinite() {
        return None;
    }
    let power = 10f64.powf(ratio.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0]
        .iter()
        .map(|k| k * power)
        .find(|k| (ratio - k).abs() <= AGREES * k)
}

/// What the numbers told of the lines that are no chain by their marks.
#[derive(Default)]
pub(super) struct Told {
    /// Those that are one by their numbers.
    pub(super) chains: HashSet<usize>,
    /// The rules of tables.
    pub(super) rules: HashSet<usize>,
    /// The chains that are rules of large tables.
    pub(super) in_tables: HashSet<usize>,
}

/// Gives the chains the numbers written beside them, and adds the chains on
/// `bare` lines that only their numbers tell.
pub(super) fn with_numbers(
    chains: &mut Vec<Found>,
    bare: &[usize],
    lines: &[Segment],
    labels: &[(Label, &str)],
    numbers: &[Number],
) -> Told {
    if numbers.is_empty() {
        return Told {
            in_tables: rules_of(chains, lines, labels),
            ..Told::default()
        };
    }
    if chains.is_empty() && bare.is_empty() {
        return Told::default();
    }
    let mut sheet = Sheet::new(chains, bare, lines, labels, numbers);
    // Numbers stand on one side of their lines all over a sheet: the one on
    // which more of them find a span, and closer by.
    sheet.give();
    let above = (sheet.fit(), std::mem::take(&mut sheet.given));
    sheet.above = false;
    sheet.give();
    if sheet.fit() <= above.0 {
        sheet.given = above.1;
    }
    let more = sheet.beside_only();
    let (spans, places) = (sheet.given_spans(), &sheet.places);
    for c in chains.iter_mut() {
        if let Some(spans) = spans.get(&c.line) {
            c.number = true;
            tell(c, spans, &places[&c.line], lines);
        }
        c.number |= more.contains(&c.line);
    }
    let known: HashSet<usize> = chains.iter().map(|c| c.line).collect();
    let mut told = Told::default();
    let rules = bare.iter().filter(|l| sheet.rules.contains(l));
    told.rules.extend(rules);
    let in_tables = known.iter().filter(|l| sheet.rules.contains(l));
    told.in_tables.extend(in_tables);
    let mut new: Vec<_> = spans.iter().filter(|(l, _)| !known.contains(l)).collect();
    new.sort_by_key(|(l, _)| **l);
    for (&line, spans) in new {
        let by_marks = sheet.scales.by_marks;
        if let Some(c) = read(line, spans, &places[&line], lines, by_marks) {
            chains.push(c);
            told.chains.insert(line);
        }
    }
    told
}

/// The chains that are rules of large tables on a page without numbers.
fn rules_of(chains: &[Found], lines: &[Segment], labels: &[(Label, &str)]) -> HashSet<usize> {
    if labels.is_empty() || chains.is_empty() {
        return HashSet::new();
    }
    let index = (labels.len() > FEW).then(|| GridIndex::new(lines, super::CELL_MM));
    let tables = Tables::new(labels, lines, index.as_ref());
    let is_rule = |l: &usize| tables.of_rule(*l).is_some_and(|t| tables.is_large(t));
    chains.iter().map(|c| c.line).filter(is_rule).collect()
}

/// The numbers of a sheet and the lines they are beside.
struct Sheet<'a> {
    numbers: &'a [Number],
    /// The places of the chains read, by their line.
    read: HashMap<usize, Vec<f64>>,
    beside: Vec<Vec<Beside>>,
    places: HashMap<usize, Vec<Place>>,
    scales: Scales,
    tables: Tables,
    /// The lines no number is given to: the rules of tables.
    rules: HashSet<usize>,
    /// Whether numbers stand above their lines here.
    above: bool,
    /// The span each number is given.
    given: Vec<Option<Fit>>,
}

impl<'a> Sheet<'a> {
    fn new(
        chains: &[Found],
        bare: &[usize],
        lines: &[Segment],
        labels: &[(Label, &str)],
        numbers: &'a [Number],
    ) -> Self {
        let read: HashMap<usize, Vec<f64>> =
            chains.iter().map(|c| (c.line, c.at.clone())).collect();
        let on: Vec<usize> = (chains.iter().map(|c| c.line))
            .chain(bare.iter().copied())
            .collect();
        let beside = beside(&on, lines, numbers);
        let wanted: HashSet<usize> = beside.iter().flatten().map(|b| b.line).collect();
        let index = (wanted.len().max(labels.len()) > FEW && !wanted.is_empty())
            .then(|| GridIndex::new(lines, super::CELL_MM));
        let places = places(&wanted, &read, lines, index.as_ref());
        let tables = Tables::new(labels, lines, index.as_ref());
        let mut sheet = Sheet {
            numbers,
            read,
            beside,
            places,
            scales: Scales::default(),
            tables,
            rules: HashSet::new(),
            above: true,
            given: Vec::new(),
        };
        sheet.scales = sheet.find_scales();
        sheet.rules = sheet.find_rules();
        sheet
    }

    /// The rules of tables, and of those whose own marks make them a chain
    /// only the ones of large tables. Where nothing tells the scale, no number
    /// is as long as its cell.
    fn find_rules(&self) -> HashSet<usize> {
        let has_scale = !self.scales.all.is_empty();
        let fits = |i: usize, span: f64| has_scale && self.scales.agree(&self.numbers[i], span);
        let fitting = (0..self.numbers.len()).filter(|&i| self.fits_its_cell(i, &fits));
        let tables = self.tables_with(fitting);
        let lines = self.beside.iter().flatten().map(|b| b.line);
        lines
            .filter(|l| {
                let table = self.tables.of_rule(*l).filter(|t| tables.contains(t));
                table.is_some_and(|t| !self.read.contains_key(l) || self.tables.is_large(t))
            })
            .collect()
    }

    /// Whether number `i` is as long as a span of a rule of its cell.
    fn fits_its_cell(&self, i: usize, fits: &impl Fn(usize, f64) -> bool) -> bool {
        let Some(table) = self.tables.of_text(self.numbers[i].label) else {
            return false;
        };
        let mut rules = (self.beside[i].iter())
            .filter(|b| b.along && self.tables.of_rule(b.line) == Some(table));
        rules.any(|b| self.pairs(b).iter().any(|(from, to)| fits(i, to - from)))
    }

    /// The tables of the sheet, when the numbers `fitting` fit their cells.
    fn tables_with(&self, fitting: impl Iterator<Item = usize>) -> HashSet<usize> {
        let mut of_table: HashMap<usize, usize> = HashMap::new();
        for i in fitting {
            if let Some(t) = self.tables.of_text(self.numbers[i].label) {
                *of_table.entry(t).or_default() += 1;
            }
        }
        self.tables.are_tables(&of_table)
    }

    /// The scales of the sheet: what number a mm stands for where a number
    /// lies at the middle of a span. Two that agree are no chance; without
    /// such the usual scale that explains the most numbers.
    fn find_scales(&self) -> Scales {
        let mut of_spans: Vec<f64> = Vec::new();
        for (n, beside) in self.numbers.iter().zip(&self.beside) {
            let read = beside.iter().filter(|b| b.along);
            let first = read.filter_map(|b| Some((b, self.read.get(&b.line)?)));
            let centred = first.take(1).find_map(|(b, at)| {
                let centred = |w: &&[f64]| ((w[0] + w[1]) / 2.0 - b.t).abs() <= CENTRED_MM;
                at.windows(2).find(centred)
            });
            if let Some(w) = centred.filter(|_| !n.is_size) {
                of_spans.push(n.value / (w[1] - w[0]));
            }
        }
        of_spans.sort_by(f64::total_cmp);
        let groups: Vec<&[f64]> = (of_spans.chunk_by(|a, b| b - a <= AGREES * a))
            .filter(|g| g.len() >= 2)
            .collect();
        // Marks read wrongly can agree too, so of the unusual scales only one
        // that explains as much as any usual one.
        let usual = |g: &&&[f64]| round_scale(g[g.len() / 2]).is_some();
        let most = groups.iter().filter(usual).map(|g| g.len()).max();
        let kept = groups.iter().filter(|g| usual(g) || Some(g.len()) >= most);
        let mut scales: Vec<(usize, f64)> = kept
            .map(|g| (g.len(), g[g.len() / 2]))
            .map(|(count, k)| (count, round_scale(k).unwrap_or(k)))
            .collect();
        if most.is_none() {
            scales.extend(self.scale_of_places());
        }
        if scales.is_empty() {
            let single = of_spans.iter().filter_map(|k| round_scale(*k));
            scales.extend(single.map(|k| (1, k)));
        }
        let main = scales.iter().max_by_key(|s| s.0).map(|s| s.1);
        let mut all: Vec<f64> = scales.into_iter().map(|s| s.1).collect();
        all.sort_by(f64::total_cmp);
        let by_marks = most.is_some();
        Scales {
            all,
            main,
            by_marks,
        }
    }

    /// The usual scale at which the most numbers, three at least, lie between
    /// two places as far apart as they say, those in tables not counted.
    fn scale_of_places(&self) -> Option<(usize, f64)> {
        let mut told: HashMap<i64, (f64, Vec<usize>)> = HashMap::new();
        for (i, beside) in self.beside.iter().enumerate() {
            let n = &self.numbers[i];
            let mut of_this: HashMap<i64, f64> = HashMap::new();
            for b in beside.iter().filter(|b| b.along && !n.is_size) {
                for (from, to) in self.pairs(b) {
                    if let Some(k) = round_scale(n.value / (to - from)) {
                        of_this.insert((k.log10() * 1000.0).round() as i64, k);
                    }
                }
            }
            for (key, k) in of_this {
                told.entry(key).or_insert((k, Vec::new())).1.push(i);
            }
        }
        let count = |(k, fitting): &(f64, Vec<usize>)| {
            let fits = |i: usize, span: f64| round_scale(self.numbers[i].value / span) == Some(*k);
            let in_cells = fitting.iter().copied();
            let tables = self.tables_with(in_cells.filter(|&i| self.fits_its_cell(i, &fits)));
            let free = |i: &&usize| {
                let table = self.tables.of_text(self.numbers[**i].label);
                table.is_none_or(|t| !tables.contains(&t))
            };
            (fitting.iter().filter(free).count(), *k)
        };
        let best = (told.values().filter(|t| t.1.len() >= MIN_TELLING))
            .map(count)
            .max_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
        best.filter(|b| b.0 >= MIN_TELLING)
    }

    /// The places around the number at `b` that it is in the middle of.
    fn pairs(&self, b: &Beside) -> Vec<(f64, f64)> {
        let Some(places) = self.places.get(&b.line) else {
            return Vec::new();
        };
        let at = |k: f64| places.partition_point(|p| p.t < k);
        let middle = at(b.t);
        let mut out = Vec::new();
        for a in places[..middle].iter().rev().take(MAX_PLACES) {
            let other = 2.0 * b.t - a.t;
            let from = at((other - 2.0 * CENTRED_MM).max(b.t));
            let ends = places[from..].iter().take(MAX_PLACES);
            let ends = ends.take_while(|p| p.t <= other + 2.0 * CENTRED_MM);
            let long = ends.filter(|p| p.t - a.t >= MIN_SPAN_MM);
            out.extend(long.map(|p| (a.t, p.t)));
        }
        out
    }

    /// The span read at `b` that is as long as number `i` says.
    fn read_span(&self, i: usize, b: &Beside) -> Option<(f64, f64)> {
        let fits = |w: &&[f64]| {
            ((w[0] + w[1]) / 2.0 - b.t).abs() <= CENTRED_MM
                && self.scales.agree(&self.numbers[i], w[1] - w[0])
        };
        let w = self.read.get(&b.line)?.windows(2).find(fits)?;
        Some((w[0], w[1]))
    }

    /// The spans number `i` can be of, the likeliest first: on each line near
    /// it the one that is read, or else two places as far apart as it says.
    fn fits(&self, i: usize) -> Vec<Fit> {
        let n = &self.numbers[i];
        let of_line = |b: &Beside| {
            let is_read = self.read.contains_key(&b.line);
            if self.rules.contains(&b.line) || !is_read && self.scales.all.is_empty() {
                return None;
            }
            let read = (self.read_span(i, b))
                .map(|(from, to)| ((from, to), self.scales.other(n, to - from)));
            if read.is_some_and(|r| r.1 == 0.0) {
                return read;
            }
            let own = self.read.get(&b.line);
            let strange = |t: f64| {
                let known = own.is_some_and(|at| is_near(at, t, SAME_MARK_MM));
                if known { 0.0 } else { 0.2 }
            };
            let pairs = self.pairs(b).into_iter().filter(|_| b.along);
            pairs
                .filter(|(from, to)| self.scales.agree(n, to - from))
                .map(|(from, to)| {
                    let centre = ((from + to) / 2.0 - b.t).abs();
                    let off = self.scales.error(n, to - from) + 0.1 * centre;
                    let off = off + self.scales.other(n, to - from);
                    ((from, to), NOT_READ_MM + off + strange(from) + strange(to))
                })
                .chain(read)
                .min_by(|a, b| a.1.total_cmp(&b.1))
        };
        let fits = self.beside[i].iter().filter_map(|b| {
            let ((from, to), more) = of_line(b)?;
            let other = b.along && b.above != self.above;
            let side = if other { OTHER_SIDE_MM } else { 0.0 };
            Some(Fit {
                number: i,
                line: b.line,
                from,
                to,
                cost: b.off + more + side + if b.along { 0.0 } else { ACROSS_MM },
            })
        });
        let mut fits: Vec<Fit> = fits.collect();
        fits.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        fits
    }

    /// Gives each number its span, the likeliest first, and no two numbers
    /// spans that overlap. A number goes to another of its spans where one
    /// that has only this one needs it.
    fn give(&mut self) {
        self.given = vec![None; self.numbers.len()];
        let fits: Vec<Vec<Fit>> = (0..self.numbers.len()).map(|i| self.fits(i)).collect();
        let mut order: Vec<&Fit> = fits.iter().flatten().collect();
        order.sort_by(|a, b| {
            let shorter = || (a.to - a.from).total_cmp(&(b.to - b.from));
            a.cost.total_cmp(&b.cost).then_with(shorter)
        });
        type Key = (usize, i64, i64);
        let key = |f: &Fit| -> Key { (f.line, (f.from * 2.0) as i64, (f.to * 2.0) as i64) };
        let mut owner: HashMap<Key, usize> = HashMap::new();
        let mut on_line: HashMap<usize, Vec<Fit>> = HashMap::new();
        let is_free = |on_line: &HashMap<usize, Vec<Fit>>, f: &Fit| {
            let apart = |s: &Fit| f.to <= s.from + SAME_MARK_MM || f.from >= s.to - SAME_MARK_MM;
            on_line.get(&f.line).is_none_or(|all| all.iter().all(apart))
        };
        for f in order {
            if self.given[f.number].is_none() && is_free(&on_line, f) {
                owner.insert(key(f), f.number);
                on_line.entry(f.line).or_default().push(*f);
                self.given[f.number] = Some(*f);
            }
        }
        for i in 0..fits.len() {
            if self.given[i].is_some() {
                continue;
            }
            // A way from span to span to a free one, the shortest first.
            let mut from: HashMap<Key, (usize, Fit)> = HashMap::new();
            let mut next = std::collections::VecDeque::from([i]);
            let mut free = None;
            'search: while let Some(n) = next.pop_front() {
                for f in &fits[n] {
                    if from.contains_key(&key(f)) {
                        continue;
                    }
                    from.insert(key(f), (n, *f));
                    if let Some(&o) = owner.get(&key(f)) {
                        next.push_back(o);
                    } else if is_free(&on_line, f) {
                        on_line.entry(f.line).or_default().push(*f);
                        free = Some(key(f));
                        break 'search;
                    }
                }
            }
            while let Some(k) = free {
                let (n, f) = from[&k];
                free = self.given[n].map(|was| key(&was));
                owner.insert(k, n);
                self.given[n] = Some(f);
            }
        }
    }

    /// How well the numbers fit the spans given them: how many have one, and
    /// then how likely these are.
    fn fit(&self) -> (usize, i64) {
        let given = || self.given.iter().flatten();
        let cost: f64 = given().map(|f| f.cost).sum();
        (given().count(), -(cost * 1000.0) as i64)
    }

    /// The spans that have a number, by their line and in order.
    fn given_spans(&self) -> HashMap<usize, Vec<(f64, f64)>> {
        let mut out: HashMap<usize, Vec<(f64, f64)>> = HashMap::new();
        for f in self.given.iter().flatten() {
            out.entry(f.line).or_default().push((f.from, f.to));
        }
        for spans in out.values_mut() {
            spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        out
    }

    /// The lines of chains with a number beside them that is as long as one of
    /// their spans, but moved off it: there was no room over it.
    fn beside_only(&self) -> HashSet<usize> {
        let mut out = HashSet::new();
        for (i, beside) in self.beside.iter().enumerate() {
            if self.given[i].is_some() {
                continue;
            }
            let n = &self.numbers[i];
            let moved = |b: &&Beside| {
                let room = n.half[0] + MOVED_MM;
                let on = self.read.get(&b.line);
                (on.filter(|_| !self.rules.contains(&b.line))).is_some_and(|at| {
                    at.windows(2).any(|w| {
                        b.t >= w[0] - room
                            && b.t <= w[1] + room
                            && self.scales.agree(n, w[1] - w[0])
                    })
                })
            };
            out.extend(beside.iter().find(moved).map(|b| b.line));
        }
        out
    }
}

/// The lines `on` that each of `numbers` lies beside, the nearest first.
fn beside(on: &[usize], lines: &[Segment], numbers: &[Number]) -> Vec<Vec<Beside>> {
    let segs: Vec<Segment> = on.iter().map(|&l| lines[l]).collect();
    let index = (numbers.len() > FEW).then(|| GridIndex::new(&segs, super::CELL_MM));
    let of_number = |n: &Number| {
        let (s, c) = n.angle_deg.to_radians().sin_cos();
        let arm = |[dx, dy]: [f64; 2], k: f64| Segment {
            a: [n.mid[0] - k * dx, n.mid[1] - k * dy],
            b: [n.mid[0] + k * dx, n.mid[1] + k * dy],
            width: 0.0,
            dashed: false,
        };
        let mut near: Vec<usize> = match &index {
            Some(index) => {
                let mut near = index.near(&arm([c, s], n.half[0] + BESIDE_MM));
                near.extend(index.near(&arm([-s, c], n.half[1] + BESIDE_MM)));
                near
            }
            None => (0..segs.len()).collect(),
        };
        near.sort_unstable();
        near.dedup();
        let mut close: Vec<(f64, Beside)> = (near.into_iter())
            .filter_map(|k| {
                let l = &segs[k];
                let len = l.length();
                let (dx, dy) = ((l.b[0] - l.a[0]) / len, (l.b[1] - l.a[1]) / len);
                let turn = (c * dx + s * dy).abs();
                let across = (s * dx - c * dy).abs();
                let (x, y) = (n.mid[0] - l.a[0], n.mid[1] - l.a[1]);
                let t = x * dx + y * dy;
                let off = (x * dy - y * dx).abs() - across * n.half[0] - turn * n.half[1];
                let room = turn * n.half[0] + across * n.half[1] + BESIDE_MM;
                let along = turn > 0.98;
                // Level numbers beside an upright line, or aslant.
                let most = if along || turn < 0.02 {
                    BESIDE_MM
                } else {
                    BESIDE_MM / 2.0
                };
                // The foot of the number on the line, seen as it is read: y
                // goes down the sheet.
                let foot = [l.a[0] + t * dx - n.mid[0], l.a[1] + t * dy - n.mid[1]];
                let beside = off <= most && t >= -room && t <= len + room;
                let past = (-t).max(t - len).max(0.0);
                let it = Beside {
                    line: on[k],
                    t,
                    // One that lies over the line is not written for it.
                    off: off.abs(),
                    along,
                    above: -foot[0] * s + foot[1] * c > 0.0,
                };
                beside.then_some((it.off + past, it))
            })
            .collect();
        close.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.line.cmp(&b.1.line)));
        close.truncate(MAX_LINES_OF_ONE);
        close.into_iter().map(|c| c.1).collect()
    };
    numbers.iter().map(of_number).collect()
}

/// The places on the lines beside numbers, where others meet them as marks do.
fn places(
    wanted: &HashSet<usize>,
    read: &HashMap<usize, Vec<f64>>,
    lines: &[Segment],
    index: Option<&GridIndex>,
) -> HashMap<usize, Vec<Place>> {
    let on_line = |l: usize| {
        let on = &lines[l];
        let len = on.length();
        let (dx, dy) = ((on.b[0] - on.a[0]) / len, (on.b[1] - on.a[1]) / len);
        let across = |p: [f64; 2]| (p[1] - on.a[1]) * dx - (p[0] - on.a[0]) * dy;
        let mut met: Vec<(f64, Meets)> = Vec::new();
        let near = index.map(|i| i.near(on));
        for k in near.unwrap_or_else(|| (0..lines.len()).collect()) {
            let m = &lines[k];
            let (sa, sb) = (across(m.a), across(m.b));
            if sa * sb > 0.0 && sa.abs().min(sb.abs()) > TOUCH_MM {
                continue;
            }
            let turn = angle_between(m.angle_deg(), on.angle_deg());
            let square = turn >= SQUARE_DEG;
            let long = m.length();
            if k == l || long < MARK_MIN_MM || turn < MIN_MARK_DEG || !square && long > SLASH_MM {
                continue;
            }
            let k_on = if sa == sb {
                0.0
            } else {
                (sa / (sa - sb)).clamp(0.0, 1.0)
            };
            let p = [0, 1].map(|i| m.a[i] + k_on * (m.b[i] - m.a[i]));
            let t = (p[0] - on.a[0]) * dx + (p[1] - on.a[1]) * dy;
            if t >= -TOUCH_MM && t <= len + TOUCH_MM {
                let meets = Meets {
                    line: k,
                    width: m.width,
                    square,
                    over: if sa * sb > 0.0 {
                        0.0
                    } else {
                        sa.abs().min(sb.abs())
                    },
                };
                met.push((t, meets));
            }
        }
        met.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut out: Vec<Place> = Vec::new();
        for (t, by) in met {
            match out.last_mut() {
                Some(p) if t - p.t < SAME_MARK_MM => p.by.push(by),
                _ => out.push(Place { t, by: vec![by] }),
            }
        }
        // The places read stay as they are.
        let met = out.len();
        for &t in read.get(&l).into_iter().flatten() {
            let k = out[..met].partition_point(|p| p.t <= t - SAME_MARK_MM);
            match out[..met].get_mut(k) {
                Some(p) if p.t < t + SAME_MARK_MM => p.t = t,
                _ => out.push(Place { t, by: Vec::new() }),
            }
        }
        out.sort_by(|a, b| a.t.total_cmp(&b.t));
        out
    };
    wanted.iter().map(|&l| (l, on_line(l))).collect()
}

/// The places outside `spans` that can be marks too: where a line in the pen of
/// the marks that the numbers tell stands at the end of the dimension line, or
/// between two of these spans.
fn more_marks(spans: &[(f64, f64)], places: &[Place], len: f64) -> Vec<f64> {
    let told = |t: f64| (spans.iter()).any(|s| (s.0 - t).abs().min((s.1 - t).abs()) < SAME_MARK_MM);
    let marks: Vec<Meets> = (places.iter().filter(|p| told(p.t)))
        .flat_map(|p| p.by.iter().copied())
        .collect();
    // The pen most of them have: others lie at some of them by chance.
    let ends = places.iter().filter(|p| told(p.t)).count();
    let like = |m: &Meets| marks.iter().filter(|k| k.is_like(m)).count() * 4 >= ends * 3;
    let (first, last) = (spans[0].0, spans[spans.len() - 1].1);
    let covered = |t: f64| {
        spans
            .iter()
            .any(|s| t > s.0 - SAME_MARK_MM && t < s.1 + SAME_MARK_MM)
    };
    let at_end = |t: f64| t.min(len - t) <= OVERRUN_MM;
    (places.iter())
        .filter(|p| !covered(p.t) && (at_end(p.t) || p.t > first && p.t < last))
        .filter(|p| p.by.iter().any(like))
        .map(|p| p.t)
        .collect()
}

/// Reads the chain `c` again as the numbers of `spans` tell it.
fn tell(c: &mut Found, spans: &[(f64, f64)], places: &[Place], lines: &[Segment]) {
    let on = &lines[c.line];
    let (spans, odd) = agreed(&c.at, spans);
    let Some(last) = spans.last() else {
        c.doubt(odd);
        c.write(on);
        return;
    };
    let (first, last) = (spans[0].0, last.1);
    let inside = |t: f64| {
        let between = |s: &(f64, f64)| t > s.0 + SAME_MARK_MM && t < s.1 - SAME_MARK_MM;
        spans.iter().any(between)
    };
    c.at.retain(|&t| !inside(t));
    // No number says that a line between two spans divides what is there.
    let (between, at_end): (Vec<f64>, Vec<f64>) = (more_marks(&spans, places, on.length()))
        .into_iter()
        .partition(|t| *t > first && *t < last);
    let told = spans.iter().flat_map(|s| [s.0, s.1]).chain(at_end);
    let new: Vec<f64> = told.filter(|&t| !is_near(&c.at, t, SAME_MARK_MM)).collect();
    c.at.extend(new);
    c.at.sort_by(f64::total_cmp);
    c.at.dedup_by(|a, b| (*a - *b).abs() < SAME_MARK_MM);
    c.doubt(between.into_iter().chain(odd).collect());
    c.others
        .retain(|&t| !inside(t) && !is_near(&c.at, t, SAME_MARK_MM));
    c.write(on);
}

/// The `spans` of a chain with marks `at` but for those that add a mark to it
/// with a number on one side only, and the marks these would add. A part with
/// no room for a number needs none, nor one between two new marks.
fn agreed(at: &[f64], spans: &[(f64, f64)]) -> (Vec<(f64, f64)>, Vec<f64>) {
    let (Some(&first), Some(&last)) = (at.first(), at.last()) else {
        return (spans.to_vec(), Vec::new());
    };
    let divides = |t: f64| t > first && t < last && !is_near(at, t, SAME_MARK_MM);
    let (mut good, mut odd) = (spans.to_vec(), Vec::new());
    for _ in 0..MAX_ROUNDS {
        // From a new mark to the next one read, and to the next number's span.
        let is_told = |t: f64, read: Option<&f64>, next: Option<f64>| {
            let to_read = read.map_or(0.0, |m| (m - t).abs());
            let told = next.is_some_and(|n| (n - t).abs() < to_read - SAME_MARK_MM);
            !divides(t) || to_read < NO_ROOM_MM || told
        };
        let keep = |i: usize| {
            let (from, to) = good[i];
            let before = at[..at.partition_point(|m| *m < from)].last();
            let after = at.get(at.partition_point(|m| *m <= to));
            let last = (i > 0).then(|| good[i - 1].1);
            is_told(from, before, last) && is_told(to, after, good.get(i + 1).map(|s| s.0))
        };
        let (kept, not): (Vec<usize>, Vec<usize>) = (0..good.len()).partition(|&i| keep(i));
        if not.is_empty() {
            break;
        }
        odd.extend(not.iter().flat_map(|&i| [good[i].0, good[i].1]));
        good = kept.iter().map(|&i| good[i]).collect();
    }
    (good, odd.into_iter().filter(|t| divides(*t)).collect())
}

/// The chain on a line without one that the numbers of `spans` tell: a single
/// one only where the line ends at its marks, and these are alike or the
/// scale of the sheet is sure (`by_marks`).
fn read(
    line: usize,
    spans: &[(f64, f64)],
    places: &[Place],
    lines: &[Segment],
    by_marks: bool,
) -> Option<Found> {
    let mut c = Found {
        chain: Default::default(),
        line,
        offset: 0.0,
        at: Vec::new(),
        others: Vec::new(),
        dropped: Vec::new(),
        marks: Vec::new(),
        overhang: 0.0,
        pattern: Doubt::None,
        box_side: Doubt::None,
        dashes: false,
        number: true,
        by_numbers: true,
    };
    tell(&mut c, spans, places, lines);
    let near = places.iter().filter(|p| is_near(&c.at, p.t, SAME_MARK_MM));
    c.marks = near.flat_map(|p| p.by.iter().map(|m| m.line)).collect();
    if let [(from, to)] = *spans {
        let marks = |t: f64| {
            let there = places
                .iter()
                .filter(move |p| (p.t - t).abs() < SAME_MARK_MM);
            there.flat_map(|p| &p.by)
        };
        let alike = |a: &Meets, b: &Meets| a.is_like(b) && (a.over - b.over).abs() <= TOUCH_MM;
        let alike = marks(from).any(|a| marks(to).any(|b| alike(a, b)));
        if c.overhang > OVERRUN_MM || !alike && !by_marks {
            return None;
        }
    }
    (!c.chain.dimensions.is_empty() && round(c.chain.sheet_mm, 3) > 0.0).then_some(c)
}
