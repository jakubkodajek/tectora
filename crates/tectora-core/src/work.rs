//! A bound on the work of one calculation of a whole job (audit HUNTIO-004).
//!
//! The joins of several buildings (`own/joined.rs`) compare every face and edge of
//! every building with every other one. For separate buildings that is
//! quick; for buildings on top of each other (a job saved fifty times onto
//! itself, one rotate with many copies, a hostile bundle) it grows with a
//! high power of their number: 10 stacked copies take a second, 25 take
//! 50 s, 200 never end. The calculating entry points (app commands, the CLI, the MCP
//! calculating and export tools) run in [`bounded`]: the hot loops count
//! their steps with [`tick`], and when a job has used [`LIMIT`] steps the
//! calculation stops with [`TooComplex`] instead of keeping a core busy for
//! minutes. It is counted, not timed, so the
//! same job gives the same answer on every machine. A step is one edge
//! compared with another; the reference cases need well under 1 % of the
//! limit.

use std::cell::Cell;

/// Steps one bounded calculation may take: about 5 s of a release build on
/// an ordinary laptop (25 stacked copies of a 10-wall building need more;
/// 10 copies need about 74 million, every reference case under 1 million).
pub const LIMIT: u64 = 250_000_000;
/// Overrides [`LIMIT`] (tests of the CLI and the MCP server, which run a
/// debug build in a child process).
pub const LIMIT_ENV: &str = "TECTORA_WORK_LIMIT";

/// [`LIMIT`], or the number in [`LIMIT_ENV`].
pub fn limit() -> u64 {
    static L: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *L.get_or_init(|| {
        std::env::var(LIMIT_ENV)
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(LIMIT)
    })
}

/// The English reason given when the limit is reached; the app shows its
/// own text for the code [`CODE`].
pub const TOO_COMPLEX: &str = "the design is too complex to calculate: its buildings overlap too much or it has too many walls. Remove copies of buildings that lie on top of each other or split the job";

/// The stable code of [`TOO_COMPLEX`] (`app/src/lib/errors.ts`).
pub const CODE: &str = "too_complex";

thread_local! {
    /// Steps left in the running bounded calculation; `None` outside one.
    static LEFT: Cell<Option<u64>> = const { Cell::new(None) };
}

/// The panic payload that stops a calculation over its limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooComplex;

impl std::fmt::Display for TooComplex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(TOO_COMPLEX)
    }
}

/// Counts `n` steps of the running bounded calculation and stops it once
/// its limit is used up. Outside [`bounded`] it does nothing.
#[inline]
pub(crate) fn tick(n: usize) {
    LEFT.with(|left| {
        if let Some(l) = left.get() {
            let n = n as u64;
            if l < n {
                left.set(Some(0));
                // `resume_unwind`: no panic message on stderr.
                std::panic::resume_unwind(Box::new(TooComplex));
            }
            left.set(Some(l - n));
        }
    });
}

/// [`tick`] for the steps the own roof core counts
/// (`tectora_roof::work::metered`): it stops the core the same way.
pub(crate) fn charge(n: u64) {
    tick(usize::try_from(n).unwrap_or(usize::MAX));
}

/// Whether a bounded calculation is running on this thread.
pub fn active() -> bool {
    LEFT.with(|l| l.get().is_some())
}

/// Whether a panic payload is the stop of [`tick`].
pub fn is_too_complex(payload: &(dyn std::any::Any + Send)) -> bool {
    payload.is::<TooComplex>()
}

/// Runs `f` with [`limit`] steps; [`TooComplex`] when it needs more. Inside
/// another bounded calculation it shares that one's steps and lets the
/// outer one answer.
pub fn bounded<T>(f: impl FnOnce() -> T) -> Result<T, TooComplex> {
    let Some(left) = SHARED.with(|s| s.get()) else {
        return bounded_by(limit_here(), f).0;
    };
    let (r, used) = bounded_by(left, f);
    SHARED.with(|s| s.set(Some(left - used)));
    r
}

/// [`limit`], or the one a test holds this thread to.
fn limit_here() -> u64 {
    #[cfg(test)]
    if let Some(limit) = TEST_LIMIT.with(|l| l.get()) {
        return limit;
    }
    limit()
}

thread_local! {
    /// Steps left to all the bounded calculations of a running [`shared`].
    static SHARED: Cell<Option<u64>> = const { Cell::new(None) };
}

/// Runs `f`, whose [`bounded`] calculations have one [`limit`] together: each
/// starts with what the ones before it left. One that runs out answers for
/// itself, and `f` goes on. Inside another one it shares that one's steps.
/// The job before a write has one too in all they do [`apart`].
pub fn shared<T>(f: impl FnOnce() -> T) -> T {
    if SHARED.with(|s| s.get()).is_some() {
        return f();
    }
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            SHARED.with(|s| s.set(None));
            SHARED_BEFORE.with(|s| s.set(None));
        }
    }
    SHARED.with(|s| s.set(Some(limit_here())));
    SHARED_BEFORE.with(|s| s.set(Some(limit_here())));
    let _reset = Reset;
    f()
}

thread_local! {
    /// Steps left for [`of_before`] in a running [`apart`].
    static BEFORE: Cell<Option<u64>> = const { Cell::new(None) };
    /// The same for all of them in a running [`shared`].
    static SHARED_BEFORE: Cell<Option<u64>> = const { Cell::new(None) };
}

/// Runs `f`, a [`calculate`] of the rules that judge a write by the job after
/// it and the job before it: what it measures [`of_before`] has a [`limit`] of
/// its own, so a job that calculates inside the bound by itself is judged
/// whatever it was before. Inside another calculation both share that one's
/// steps.
pub fn apart<T>(f: impl FnOnce() -> T) -> T {
    if active() {
        return f();
    }
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            let left = BEFORE.with(|b| b.take());
            SHARED_BEFORE.with(|s| {
                if s.get().is_some() {
                    s.set(left);
                }
            });
        }
    }
    let left = SHARED_BEFORE.with(|s| s.get()).unwrap_or_else(limit_here);
    BEFORE.with(|b| b.set(Some(left)));
    let _reset = Reset;
    f()
}

/// [`apart`] for `rules`, and where only what they measured [`of_before`] ran
/// out of its steps the answer of `held`, the same rules against a job before
/// that is quick to measure: a job that calculates by itself is judged whatever
/// it was before. `held` starts with the steps `rules` had, also in a running
/// [`shared`].
pub fn apart_or<T>(
    rules: impl FnOnce() -> Result<T, Refusal>,
    held: impl FnOnce() -> Result<T, Refusal>,
) -> Result<T, Refusal> {
    if active() {
        return rules();
    }
    // What compares objects has its steps once for both.
    one_comparison(|| apart_or_once(rules, held))
}

fn apart_or_once<T>(
    rules: impl FnOnce() -> Result<T, Refusal>,
    held: impl FnOnce() -> Result<T, Refusal>,
) -> Result<T, Refusal> {
    let had = SHARED.with(|s| s.get());
    let (answer, ran_out) = apart(|| (rules(), BEFORE.with(|b| b.get()) == Some(0)));
    if !(ran_out && matches!(answer, Err(Refusal::TooComplex))) {
        return answer;
    }
    if had.is_some() {
        SHARED.with(|s| s.set(had));
        SHARED_BEFORE.with(|s| s.set(Some(limit_here())));
    }
    apart(held)
}

thread_local! {
    /// Steps left for [`compare`] in a running [`one_comparison`].
    static COMPARING: Cell<Option<u64>> = const { Cell::new(None) };
}

/// Runs `f`, the check of one write: all it does in [`compare`] has one
/// [`limit`] together, apart from the steps of the job. Inside another one it
/// shares that one's.
pub fn one_comparison<T>(f: impl FnOnce() -> T) -> T {
    if COMPARING.with(|c| c.get()).is_some() {
        return f();
    }
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            COMPARING.with(|c| c.set(None));
        }
    }
    COMPARING.with(|c| c.set(Some(limit_here())));
    let _reset = Reset;
    f()
}

/// Runs `f`, which compares two objects of a job before and after a write, on
/// the steps of the running [`one_comparison`]; [`TooComplex`] when they are
/// used up. The calculation it runs in goes on with the steps it had.
pub(crate) fn compare<T>(f: impl FnOnce() -> T) -> Result<T, TooComplex> {
    if !active() {
        return Ok(f());
    }
    let Some(left) = COMPARING.with(|c| c.get()) else {
        return Ok(f());
    };
    /// Puts the steps of the calculation back, whatever became of `f`.
    struct Back(Option<u64>);
    impl Drop for Back {
        fn drop(&mut self) {
            let left = LEFT.with(|l| l.replace(self.0));
            COMPARING.with(|c| c.set(left));
        }
    }
    let r = {
        let _back = Back(LEFT.with(|l| l.replace(Some(left))));
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
    };
    match r {
        Ok(v) => Ok(v),
        Err(p) if is_too_complex(&*p) => Err(TooComplex),
        Err(p) => std::panic::resume_unwind(p),
    }
}

thread_local! {
    /// Steps left for [`again`] in a running [`bounded`] calculation.
    static AGAIN: Cell<Option<u64>> = const { Cell::new(None) };
}

/// Runs `f`, a second look at a roof that is calculated already, on steps
/// apart from those of the running calculation, which goes on with what it had:
/// all of them in one calculation have its limit together. `None` when they are
/// used up.
pub(crate) fn again<T>(f: impl FnOnce() -> T) -> Option<T> {
    if !active() {
        return Some(f());
    }
    let had = AGAIN.with(|a| a.take())?;
    /// Puts the steps of the calculation back, whatever became of `f`.
    struct Back(Option<u64>);
    impl Drop for Back {
        fn drop(&mut self) {
            let left = LEFT.with(|l| l.replace(self.0));
            AGAIN.with(|a| a.set(left));
        }
    }
    let r = {
        let _back = Back(LEFT.with(|l| l.replace(Some(had))));
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
    };
    match r {
        Ok(v) => Some(v),
        Err(p) if is_too_complex(&*p) => None,
        Err(p) => std::panic::resume_unwind(p),
    }
}

/// [`of_before`] where `f` measures the job before a write (`was`), else `f`.
pub(crate) fn of_side<T>(was: bool, f: impl FnOnce() -> T) -> T {
    if was { of_before(f) } else { f() }
}

/// Runs `f`, which measures the job before a write, on the steps
/// [`apart`] keeps for that; elsewhere, and inside itself, on those
/// of the running calculation.
pub(crate) fn of_before<T>(f: impl FnOnce() -> T) -> T {
    if !active() {
        return f();
    }
    let Some(before) = BEFORE.with(|b| b.take()) else {
        return f();
    };
    /// Puts the steps of the job after back, also when `f` runs out of its own.
    struct Back(Option<u64>);
    impl Drop for Back {
        fn drop(&mut self) {
            let left = LEFT.with(|l| l.replace(self.0));
            BEFORE.with(|b| b.set(left));
        }
    }
    let _back = Back(LEFT.with(|l| l.replace(Some(before))));
    f()
}

#[cfg(test)]
thread_local! {
    /// The limit [`bounded`] uses on this thread instead of [`limit`]
    /// ([`with_limit`]).
    static TEST_LIMIT: Cell<Option<u64>> = const { Cell::new(None) };
}

/// Runs `f` with every [`bounded`] calculation it starts on this thread
/// held to `limit` steps, so a test sees what an entry point does with a
/// roof over its bound (audit 2026-11-22 TEST-801).
#[cfg(test)]
pub(crate) fn with_limit<T>(limit: u64, f: impl FnOnce() -> T) -> T {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            TEST_LIMIT.with(|l| l.set(None));
        }
    }
    TEST_LIMIT.with(|l| l.set(Some(limit)));
    let _reset = Reset;
    f()
}

/// Runs `f` in one [`one_comparison`], and the steps it used of it: those that
/// [`compare`] counts apart from the job's.
#[cfg(test)]
pub(crate) fn compared<T>(f: impl FnOnce() -> T) -> (T, u64) {
    let left = || COMPARING.with(|c| c.get()).expect("in a comparison");
    one_comparison(|| {
        let had = left();
        let r = f();
        (r, had - left())
    })
}

/// [`bounded`] with its own limit, and the steps used (tests, calibration).
pub fn bounded_by<T>(limit: u64, f: impl FnOnce() -> T) -> (Result<T, TooComplex>, u64) {
    if active() {
        return (Ok(f()), 0);
    }
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            LEFT.with(|l| l.set(None));
            AGAIN.with(|a| a.set(None));
        }
    }
    LEFT.with(|l| l.set(Some(limit)));
    AGAIN.with(|a| a.set(Some(limit)));
    let reset = Reset;
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    let used = limit - LEFT.with(|l| l.get()).unwrap_or(0);
    drop(reset);
    match r {
        Ok(v) => (Ok(v), used),
        Err(p) if is_too_complex(&*p) => (Err(TooComplex), used),
        Err(p) => std::panic::resume_unwind(p),
    }
}

/// Why a guarded, bounded calculation gave no result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Over [`limit`]: [`TOO_COMPLEX`].
    TooComplex,
    /// The calculation panicked ([`crate::model::guarded`]'s text).
    Failed(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::TooComplex => f.write_str(TOO_COMPLEX),
            Refusal::Failed(d) => f.write_str(d),
        }
    }
}

impl From<Refusal> for String {
    fn from(r: Refusal) -> String {
        r.to_string()
    }
}

/// Runs `f` in [`bounded`] and [`crate::model::guarded`]: the way every
/// calculating entry point (app command, CLI, MCP tool, export) runs a
/// calculation of a whole job.
pub fn calculate<T>(f: impl FnOnce() -> T) -> Result<T, Refusal> {
    match bounded(|| crate::model::guarded(f)) {
        Ok(Ok(v)) => Ok(v),
        Ok(Err(d)) if d == TOO_COMPLEX => Err(Refusal::TooComplex),
        Ok(Err(d)) => Err(Refusal::Failed(d)),
        Err(TooComplex) => Err(Refusal::TooComplex),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_calculation_over_its_limit_stops_and_the_next_one_starts_afresh() {
        let (r, used) = bounded_by(10, || {
            for _ in 0..5 {
                tick(3);
            }
        });
        assert_eq!(r, Err(TooComplex));
        assert_eq!(used, 10);
        assert!(!active());
        let (r, used) = bounded_by(10, || tick(4));
        assert_eq!((r, used), (Ok(()), 4));
        // Outside a bounded calculation nothing is counted.
        tick(usize::MAX);
    }

    #[test]
    fn shared_calculations_use_one_limit_up() {
        with_limit(10, || {
            shared(|| {
                assert_eq!(bounded(|| tick(6)), Ok(()));
                assert_eq!(shared(|| bounded(|| tick(6))), Err(TooComplex));
                assert_eq!(bounded(|| tick(1)), Err(TooComplex));
            });
            assert_eq!(bounded(|| tick(10)), Ok(()));
        });
    }

    #[test]
    fn the_job_before_is_measured_on_steps_of_its_own() {
        let judged = |f: &dyn Fn()| apart(|| calculate(f));
        with_limit(10, || {
            let both = |n| {
                tick(6);
                of_before(|| of_before(|| tick(n)));
                tick(4);
            };
            assert_eq!(judged(&|| both(10)), Ok(()));
            assert_eq!(judged(&|| both(11)), Err(Refusal::TooComplex));
            assert_eq!(calculate(|| both(1)), Err(Refusal::TooComplex));
            // Inside another calculation nothing is added to its steps.
            let inner = || judged(&|| both(1));
            assert_eq!(calculate(inner), Err(Refusal::TooComplex));
            // One allowance each for all that run in `shared`.
            shared(|| {
                assert_eq!(judged(&|| of_before(|| tick(6))), Ok(()));
                let more = judged(&|| of_before(|| tick(6)));
                assert_eq!(more, Err(Refusal::TooComplex));
                assert_eq!(judged(&|| tick(10)), Ok(()));
            });
            assert_eq!(judged(&|| both(10)), Ok(()));
        });
    }

    /// A second look costs the calculation nothing, also when it runs out.
    #[test]
    fn a_second_look_has_steps_of_its_own() {
        let (r, used) = bounded_by(10, || {
            tick(6);
            assert_eq!(again(|| tick(7)), Some(()));
            assert_eq!(again(|| tick(4)), None);
            assert_eq!(again(|| tick(1)), None);
            tick(4);
        });
        assert_eq!((r, used), (Ok(()), 10));
        assert_eq!(again(|| tick(usize::MAX)), Some(()));
    }

    #[test]
    fn a_nested_calculation_shares_the_outer_limit() {
        let (r, _) = bounded_by(10, || {
            let inner = bounded(|| tick(8));
            assert_eq!(inner, Ok(()));
            // An inner guard does not swallow the stop.
            let caught = crate::model::guarded(|| tick(8));
            unreachable!("{caught:?}");
        });
        assert_eq!(r, Err(TooComplex));
    }
}
