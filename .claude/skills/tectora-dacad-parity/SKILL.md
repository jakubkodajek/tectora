---
name: tectora-dacad-parity
description: >-
  Adds or fixes a roof feature that DACAD has or gives otherwise: find DACAD's
  behaviour from its outputs, help and reverse engineering as evidence, write
  or cite the docs/spec rule, build it in Tectora's own roof core, compare it
  with DACAD's captured results, then expose it in the editor and the MCP.
  Use when the user says "add <DACAD feature>",
  "port Trapezzerlegung / Bahnenteilung / Sparren ...", "the roof differs from
  DACAD", "match DACAD", "is this what DACAD does", or picks an open item from
  memory/features.json.
---

# tectora-dacad-parity

`docs/spec/` says what is correct (`MODEL` for the roof core, `GEO` and `DEP`
for every result); DACAD is evidence, not authority. A feature is done when
its rule is written and Tectora follows it, every difference from DACAD's
captured results is listed with its reason (`MODEL-016`), the user can do it in
the editor, an AI can do it over MCP, and none of it says "DACAD" on screen.

## The rules

- **From evidence, not from a guess or old code.** What DACAD does comes from
  its own outputs (`.DAD` results, captured files), its help file and reverse
  engineering of `DACAD DE.exe`; what is right comes from the spec rule and its
  source (`docs/spec/README.md`, Source). Never from the old Python Tectora and
  never from what merely looks right. Where DACAD is wrong, Tectora follows the
  rule and the difference is listed; where a result is right but odd, add a
  localized warning in the UI.
- **Clean repository.** Never commit `.DAD` files, `DACAD*.exe`, DLLs, licence
  data, the help file or decompiled code. Fixtures in `tests/fixtures/` are
  DACAD's outputs for our own synthetic inputs, named by case (`C67_…`).
  Paths to private material come from env vars (`TECTORA_OWN_ROOFS`, `DACAD_ROUND`, …).
- **Write down what you learned.** Behaviour found by RE is named in the
  source of the rule it backs, or in `docs/spec/deviations.md` when Tectora
  does otherwise. The next person must not have to rediscover it.

## Step 1: what DACAD does

1. Find the command in DACAD's menu (its string table and help file) and the
   `memory/features.json` item it belongs to.
2. List its inputs, its options and what it changes in the result: which line
   codes (T, F, G, K, O, P, S, W…), which areas, which errors.
3. Make the smallest inputs that isolate each rule: one case per rule, plus the
   edge cases (zero length, 90° pitch, touching parts, negative overhang).
4. Get DACAD's answer for each case (run DACAD, or the emulator of its
   core if one is set up in the session). Mark every rule as **measured**
   (from a DACAD run) or **guess**. Guesses do not ship as DACAD's
   behaviour.

## Step 2: the rule, then fixtures

Cite the `docs/spec/` rule the feature follows, or write it with its source
and oracle; a rule that changes a roof result is Jakub's decision. Derive the
expected figures of the test cases by hand from the rule.

Put DACAD's outputs for the new cases in `tests/fixtures/<area>/` and write the
failing test in `crates/tectora-core/tests/` that compares Tectora with them,
areas and line totals within DACAD's own rounding (2 decimals). Where the rule
decides otherwise than DACAD, list the difference with its reason. Watch
it fail for the right reason.

## Step 3: build it in the core

- Roof geometry in the kernel `crates/tectora-roof`, with the tolerances of its
  `predicates.rs` (`MODEL-013`); the way from a job to it and back in
  `crates/tectora-core/src/own/`; everything else in `crates/tectora-core`.
- New model fields: add them to `model/mod.rs` with serde defaults and follow
  the format-version bump list in `.claude/rules/core.md` (version, migration,
  schema hash, schema, edit parity cases, `check_limits`).
- Editor operations go in `edit/`, so the UI and the MCP share them.

## Step 4: prove it

```bash
cargo test -p tectora-roof                      # the kernel
cargo test -p tectora-core                      # fixtures, analytic, invariants
cargo test --workspace
PROPTEST_CASES=5000 cargo test --release -p tectora-core --test properties
```

Every old fixture must still pass. If an old case changes, stop: either the new
rule is wrong or the old figure was. Find out which by hand derivation
(`MODEL-016`) or with a DACAD run.

## Step 5: expose it

- **UI**: the editor control, in the DACAD-like place but simpler. Texts in all
  four languages (`tectora-i18n`), no DACAD terms on screen.
- **MCP**: a tool or a parameter in `crates/tectora-mcp`, documented in
  `src/guide.md` and `docs/ai-integration.md`; every write takes a `summary`.
  Update `integrations/skills/tectora-roof/SKILL.md` if the drawing workflow
  changes.
- **Preview**: check it in the browser preview (`tectora-ui-preview`).

## Step 6: record it

- Note the item in `memory/features.json` (set `passes` once `make check`
  passed and every acceptance line holds) and the feature list in both
  READMEs if users see it.
- PR description: the cases, measured vs guess, fixtures added, and every
  difference from DACAD with its reason.

## Output

The spec rule, fixtures, tests, the core change, the UI control, the MCP tool, features.json
updated, and a summary: cases measured, cases passing, anything still a guess.
