# Hunts

One JSON ledger per hunt for roofs, values and edits that make no sense in the
real world. `2026-12-26-nonsense.json` is the first (PR 102, 57f4f79..6407c9d).

How the loop ran, in rounds, with nobody judging their own work:

1. Finders (read-only, one area each) keep only what a script reproduces.
2. The orchestrator decides each finding: refuse, tell, fix, no change, owner.
3. Fixers work in their own worktree, failing test first, and touch no existing test.
4. Verifiers with a fresh context re-run the finding on the merged branch and try
   variations; the default verdict is "not fixed". What fails goes back to a fixer.
5. Code and math reviewers read the merged diff; then finders hunt on the fixed
   tree. It stops when a round brings no new A or B finding, or after four rounds.

Fields: `class` A silently wrong figures in an offer, B nonsense accepted with the
figures sane or told, C cosmetic (reviews: S1 to S4, gap); `decision` is the one in force, `first_decision` an
earlier one it replaced; `closed_by` the rule and commits the reports name (a
package's commits where they name no single one); `verdicts` come from the verifier
files only, oldest first. `status` is one of:

- `verified` / `partial`: the last verdict; the note says what became of the rest.
- `not independently verified`: fixed, but no verifier judged that fix.
- `left as decided`, `owner question`, `open`: nothing (more) was built.

Review ids carry the review's name (`nonsense-102b/MATH-001`), as they repeat.
The sources are in `target/work/nonsense` and `target/review`, which git ignores.
