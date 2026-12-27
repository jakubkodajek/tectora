# Hunt ledgers

One `<run>.json` per run of the `tectora-hunt` skill (`YYYY-MM-DD-<scope>`).
Format and status rules: `.claude/skills/tectora-hunt/ledger.md`; checked by
`scripts/hunt_ledger.py` (`make spec`, CI). List what is still open in all
runs with `python3 scripts/hunt_ledger.py --open`.

## 2026-12-26-nonsense

The first hunt (PR 102, 57f4f79..6407c9d), run before this format: 89 findings
in round 1, 26 in round 2 and 14 in round 3, and those of its verifiers, fixers
and reviewers, 191 in all. It was converted on 2026-12-27 and keeps its own
fields beside the ones of the format:

- `closed_by`: the rule and the commits (a package's where the reports name no
  single one); `first_decision`: one that was replaced; `round`, `stage`, `note`.
- `verdicts`: from the verifier files only, oldest first.
- `first_status`: what the ledger said before. `verified` stayed `verified`.
  "not independently verified" is `fixed`, or `decided` where no regression test
  can be named (texts). `partial` is `reopened` where the verifier's case still
  stands, `fixed` where the rest was fixed and verified under another id (`note`).
  "left as decided" is `no_change` or `other_thread`, "owner question" `owner`.
- `class`: the severity as first given. Where that is a review's (S1 to S4, gap)
  or missing, `severity` was set from the title when converting.
- `first_oracle`: the tests as first listed, with their files, where a name in
  `oracle` was shortened to its title or the test was renamed since.
- `former_id`: a review's id as its report has it (`nonsense-102b/MATH-001` is
  `REV102B-MATH-001`), as these repeat between reviews.

`source` lies in `target/`, which git ignores; the reproduction is in the write-up.
