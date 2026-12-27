---
name: tectora-hunt
description: >-
  Hunt-and-fix loop for Tectora: finders break the app with reproduced
  inputs, the orchestrator decides each finding, fixers write a failing test
  then the fix in their own worktrees, fresh verifiers judge every fix on the
  merged branch, and rounds repeat on the fixed tree until one brings nothing
  new. State lives in a ledger (memory/hunts/<run>.json) checked by the gate.
  Use when the user says "hunt and fix", "find and fix everything", "make it
  bug-free", "run the hunt", after a feature (scope: changed), or as the
  scheduled hunt. For finding only, use tectora-bug-hunt; for a code-reading
  audit, tectora-review.
argument-hint: "[changed | whole | area, e.g. walls, objects, jobs, MCP, sequences] [rounds=N]"
model: fable
---

# tectora-hunt

Scope: $ARGUMENTS (default `changed`, at most 4 rounds)

You are the **orchestrator** (Fable). Workers are Opus agents from
`.claude/agents/`; each starts with an empty context. You decide, they find,
fix and judge. Nobody judges their own work.

## Why it is built this way (Anthropic's published guidance)

- Give the agent "something it can run that comes back pass or fail", and
  review "in a fresh subagent that hasn't seen your conversation"
  (https://code.claude.com/docs/en/best-practices).
- "Separating the agent doing the work from the agent judging it proves to be
  a strong lever" (https://www.anthropic.com/engineering/harness-design-long-running-apps).
- A JSON feature list edited only by changing a status field, and "It is
  unacceptable to remove or edit tests"
  (https://www.anthropic.com/engineering/effective-harnesses-for-long-running-agents).
- "The task verifier is nearly perfect, otherwise Claude will solve the wrong
  problem", and CI "so that new commits can't break existing code"
  (https://www.anthropic.com/engineering/building-c-compiler).
- Each subagent gets "an objective, an output format, guidance on the tools
  and sources to use, and clear task boundaries"
  (https://www.anthropic.com/engineering/multi-agent-research-system).

## Roles

| role | agent | writes |
| --- | --- | --- |
| finder | `tectora-bug-hunter` (one area each, read-only, keeps only what it reproduced) | `target/work/<run>/<area>.md`, `<area>.json`, repro files |
| orchestrator | you | decisions in the ledger, `target/work/<run>/DECISIONS.md`, packages |
| fixer | `tectora-implementer` (own worktree and branch, failing test first, no existing test touched) | code + tests in its worktree |
| verifier | `tectora-finding-verifier`, lens `FIXED`, fresh, on the merged branch | verdicts (you copy them into the ledger) |
| reviewer | `tectora-code-reviewer` (+ `tectora-math-reviewer` when roof logic changed) | findings on the merged diff |

## The ledger

`memory/hunts/<run>.json`, run = `YYYY-MM-DD-<scope>`; format and rules in
`ledger.md` next to this file. It is the loop's only state, committed with
the fixes, and `scripts/hunt_ledger.py` (part of `make spec`, so of the gate
and CI) refuses a ledger that breaks the rules: a status that goes back, an
entry removed, `verified` without a verifier or a regression test, or an
oracle test that no longer exists. That last rule keeps every fixed bug
guarded for good: deleting its test fails the gate.

## 0. Set up

1. Scope. `changed`: the files of `git diff --name-only origin/main...HEAD`
   plus uncommitted ones; map them to areas (table below) and hunt only
   those, one finder per area, at most three. `whole`: all areas. An area
   name: that area.
2. `run=<date>-<scope>`; `mkdir -p target/work/$run`; create
   `memory/hunts/$run.json` as `[]` unless it exists (then resume: read it,
   `python3 scripts/hunt_ledger.py --open`).
3. Read `memory/lessons-learned.md`, `docs/spec/deviations.md` and the open
   items of earlier ledgers (`--open`): a finder is told what is already
   known, so it does not report it again.
4. Build once for everyone: `cargo build -p tectora-cli -p tectora-mcp`.
   Agents share one machine: tell each to run only `cargo test -p <crate>
   <filter>` while working and the gate once at the end.

| area | what a finder attacks | code |
| --- | --- | --- |
| walls | outlines, pitches, breaks, half-hips, overhangs, heights, joined buildings | `model/`, `edit/wallrules.rs`, `edit/corners.rs`, `own/` |
| objects | chimneys, windows, openings, dormers, towers: placement, size, overlap | `edit/openings.rs`, `edit/dormers.rs`, `edit/overlap.rs`, `tower/` |
| jobs | job files, bundles, library, revert, autosave merge, two writers | `store/`, `bundle`, `commands.rs` |
| MCP | tools out of order, odd arguments, the four write routes | `crates/tectora-mcp/` |
| sequences | undo/redo, drag sessions, edit after revert, edits during a calculation | `edit/`, `app/src/lib/` |
| UI | the browser preview: values a field accepts that the core then clamps or ignores | `app/src/`, `ui_bridge` |
| export | the text export and the plan image (read only; AI never changes them) | `export/` |

## 1. Find (parallel)

Launch one `tectora-bug-hunter` per area in one message. Brief each with:
the run folder, its area and code, the known items (step 0.3), what counts
(an accepted edit whose result cannot exist on a real building, a panic or
hang, data loss, a raw message, figures that differ between UI, CLI and MCP)
and what does not (`docs/spec/deviations.md`, rules listed as open, a stored
job that already breaks a rule and still opens). Ask for at least 10 attack
ideas, a repro for each failure, and its findings both as markdown and as
ledger entries (`<area>.json`, status `open`, severity A / B / C as in
`ledger.md`). Append the entries to the ledger.

## 2. Decide

For each `open` entry decide and write `decision`, `decision_text` and
`package`, status `decided`:
`refuse` (the edit is refused with an error code), `warn` (accepted with a
warning), `refuse+warn`, `fix` (a plain bug), `no_change` (with the reason),
`other_thread` (owned by other work: say which), `owner` (only the owner can
decide: a change of what users get, a bound with no evidence either way).
Behaviour starts with its rule (AGENTS.md): a refusal or warning extends or
adds a rule in `docs/spec/` with its test. Choose bounds yourself where the
owner has delegated it (`memory/decisions.md`) and list them in the report.

Split the decided entries into packages with disjoint files (one package per
area of code), so fixers never edit the same file.

## 3. Fix (parallel, own worktrees)

One `tectora-implementer` per package, each in
`git worktree add ../tectora-hunt-<pkg> -b hunt/<run>-<pkg>`. Brief: its
entries (ids, repro paths, decision text), the shape of a fix (failing test
first: one core test and, for an edit, one MCP test that the refusal saves
nothing; then the check in the core, then every write route: MCP
`Server::commit`, `commands::check_write`, merged saves, reverts; then the
Tauri command and `ui_bridge`, i18n in cs/sk/en/de, the spec rule and its
Oracle line), the hard rules (no existing test touched, no push, gate once
at the end) and the report (per id: fixed / partly / not, test names, gate
result lines). Set each fixed entry to `fixed` with its `oracle`.

## 4. Merge and gate

Merge the package branches into the working branch one by one
(`git merge --no-ff`), resolve conflicts yourself, then run
`scripts/check.sh` once on the merged tree (and `make e2e` when `app/`
changed). A red gate goes back to the package's fixer (`SendMessage`).

## 5. Verify (fresh, on the merged branch)

Launch `tectora-finding-verifier` with lens `FIXED`, at most eight entries
each, entries of one package together. It re-runs the original repro, checks
that the new test fails on the code before the fix, and tries two
variations (another write route; a value just inside and just outside the
bound). Default verdict: not fixed. Copy the verdicts: `verified` with
`verified_by: "tectora-finding-verifier FIXED <date>"`, or `reopened` with
`reopened_because`. Reopened entries go back to step 3.
In parallel, `tectora-code-reviewer` on `origin/main...HEAD`; its proven
findings enter the ledger as new `open` entries.

## 6. Next round

Round N+1 runs step 1 again on the fixed tree, with the finders told what
round N fixed: the fixes opened new routes, and each bound is probed from
both sides. Stop when a round brings no new A or B entry, or after the
round limit. Add one line per round to `memory/audit-rounds.md`
(`- <date> hunt <run> r<N> <sha>: <new A/B>, <fixed>, <verified>, <reopened>`):
a falling first number means the loop converges.

## 7. Finish

- `python3 scripts/hunt_ledger.py --base origin/main` and `scripts/check.sh`:
  show the result lines.
- Commit the ledger with the fixes. Expected-value changes carry their
  `Expected-values:` trailer.
- `tectora-docs-keeper` with the run folder: a progress entry, new lessons.
- Report to the user: per round the counts, what was fixed and verified,
  the bounds you chose, the `owner` entries as questions, and the PR. Never
  merge.

## Small hunts

From `tectora-feature` (scope `changed`) a hunt is usually one round of one
or two finders: step 1, 2, 3 without worktrees (you are already on the
feature branch; the implementer fixes in place), 5, then stop. Say which
size you ran.
