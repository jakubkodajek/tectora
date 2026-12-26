---
paths:
  - "crates/tectora-roof/src/**"
  - "crates/tectora-core/src/**"
  - "crates/tectora-mcp/src/**"
  - "crates/tectora-cli/src/**"
---

# Rules for the roof core and its callers

- `docs/spec/model.md` (`MODEL`) and `docs/spec/roof.md` (`CORE`, `GEO`,
  `DEP`) are the normative lists; the lines below are how to work with the
  code. A behaviour change edits its rule and oracle first.

- The roof core is the kernel `crates/tectora-roof` and its adapter `own/`,
  built from the `MODEL` rules. Its geometric decisions use the tolerances
  of `crates/tectora-roof/src/predicates.rs` and no others (`MODEL-013`).
- A rule change in the roof logic needs its source (a derivation by hand, a
  DACAD fixture, DACAD.HLP, a measured case, a dated decision:
  `docs/spec/README.md`) named in the commit or the PR.
- DACAD's captured results and the frozen figures of the former core
  (`tests/fixtures/port_frozen`) are evidence, not authority: a difference
  is listed with its reason (`MODEL-016`) or is a defect.
- A roof the core calculates stays as the rules give it, even when it is
  geometrically odd; add a plausibility warning in `check/` instead. A
  figure that is wrong for the user is a question for the spec (`GEO-008`,
  proposed; `OPEN-007`), never a change in the code first.
- What the core refuses is named and nothing else calculates it
  (`DEP-006`): a building gets the error `not_covered` with its `reason`, a
  dormer the warning `DormerNotCalculated` (`own::left_out`), and the others
  keep their roofs.
- The departures from DACAD are the closed list of `DEP-003`. A roof that
  fails the core's own check is never returned (`MODEL-014`). Never loosen
  that check or `check::sound` to let a case through: an error is better
  than a wrong roof.
- Everything reachable from a job file, bundle, Tauri command or MCP call
  runs inside `model::guarded` after the limits check: no `unwrap`, slice
  indexing or unbounded loop on untrusted data.
- An editor operation lives in `edit/` and is called by both the Tauri
  command and the MCP tool; every MCP write takes a `summary`.
- A model change updates `docs/tectora.schema.json` (step 4 below).
- Expected values (`tests/fixtures/`, the schema) are never rewritten from
  the code they check without the rule and the reason: the bash hook wants
  `TECTORA_WRITE_REASON`, the branch wants an `Expected-values:` trailer.
- Format-version bump (ADR 0004: every model field raises it), in this
  order:
  1. raise `SCHEMA_VERSION` in `crates/tectora-core/src/model/mod.rs`;
  2. add the migration from the old version in `model/migrate.rs`, so older
     files open;
  3. record the new version's hash in `tests/fixtures/schema_versions.json`
     (the `schema` test prints it; the older entries stay);
  4. `TECTORA_WRITE_REASON='DATA-001 <why>' TECTORA_WRITE_SCHEMA=1 cargo test -p tectora-core --test schema`;
  5. `TECTORA_WRITE_REASON='DATA-001 <why>' TECTORA_WRITE_EDIT_CASES=1 cargo test -p tectora-core --test edit_parity`
     (the edit parity cases carry the version);
     the commit carries `Expected-values: DATA-001 <why>`
     (`scripts/check_expected.py`);
  6. check the new field against `check_limits` (`model/limits.rs`): only
     roof input is scanned; metadata gets limits on its counts and never
     refuses the roof for its values.
- `cargo fmt --all --check` stays clean; add no new `cargo clippy --workspace --all-targets` warnings (33 existed on 2026-11-07, most of them `neg_cmp_op_on_partial_ord` in `edit/calc.rs`).
