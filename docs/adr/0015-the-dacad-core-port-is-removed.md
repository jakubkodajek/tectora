# ADR-0015: The DACAD core port is removed

- **Status:** Proposed (drafted 2026-12-25 with the removal on branch
  `worker/remove-port`; only Jakub accepts). When accepted it completes the
  supersession of ADR-0003 and amends ADR-0013 ("the port stays byte-exact as
  the second opinion") and ADR-0014 (the port as fallback and second opinion)
- **Date:** 2026-12-25
- **Deciders:** Jakub Kodajek

## Context

Tectora's own roof core calculates every pitched roof since the switch
(`DEP-006`). The port of DACAD's core stayed in the repository as a second
engine: about 16,000 lines in `dcore/`, `modell/`, `coresol/` and `engine/`,
and around them what repaired its results (the sweep engine, the
departures). No build that ships called it any more; the test suites ran
twice, and every change of the roof code had to serve two cores. On
2026-12-22 Jakub asked for the old core to be removed completely.

The port was also evidence: it answered what DACAD gives for a roof no
capture covers, and it was byte-identical to DACAD on 1,356 captures.

## Options considered

1. **Keep the port as a crate only tests use** - a second opinion on any new
   roof; but the code, its fixtures and its rules ("byte-exact") stay to be
   maintained, for an opinion that is DACAD's deviation wherever the two
   cores differ.
2. **Remove the port, keep figures as data** - DACAD's captured results stay
   as they are, and what the port gave for a fixed set of roofs is frozen
   before it goes; no second implementation can be asked about a new roof.
3. **Remove the port and everything it produced** - smallest repository; the
   own core loses regression data with an independent origin.

## Decision

Option 2. The port, its fallbacks and departures, the choice of an engine and
the tools and stage files that only checked the port are deleted. A building
the core does not calculate is refused by name (`not_covered` with a
`reason`) and has no roof; nothing else is asked for it.

What stays as evidence:

- DACAD's captured results in `tests/fixtures/dacad_cases`, `dacad_norms` and
  `multiroof`, and the five captured sets outside the repository;
- the port's figures in `tests/fixtures/port_frozen`: areas and line totals of
  600 random plain roofs, the notices of the fixture jobs and the price-sheet
  lists of the window jobs. They are never written anew; a difference is
  decided by hand derivation (`MODEL-016`);
- `docs/spec/deviations.md`, what DACAD does that Tectora does not.

The rules of the port (`CORE-001`, `CORE-002`, `CORE-004`, `DEP-001`,
`DEP-002`, `DEP-005`) are retired in the spec, not renumbered. The last commit
with the port is `c5cc6f8d`; the history is not rewritten, so the port can be
read and built there.

## Consequences

- Positive: one core, one definition of a correct roof (`MODEL` rules), one
  run of every test, about 70,000 lines of code and stage data less.
- Negative / risks: what DACAD would give for a new roof can only be asked of
  DACAD itself or of a build of `c5cc6f8d`; there is no path back to the
  port's results in the app but an older release.
- The price-sheet list and the other exports are unchanged: their code is not
  touched, and their output was compared before and after.
- Follow-ups for the owner: the guardrail files that still describe the port
  (`AGENTS.md`, `.claude/`, the workflows); the calculation error kinds only
  the port could raise (`open_faces`, `no_solution`, `non_convex_opening`,
  `cut`, `geometry`, `no_end`) and their texts; names in code and tests that
  still say "own core".

## Sources

- Owner request 2026-12-22; ADR-0003, ADR-0013, ADR-0014; `docs/spec/model.md`
  (`MODEL-015`, `MODEL-016`), `docs/spec/roof.md` (`DEP-006`),
  `docs/spec/deviations.md`; `docs/core-verification.md`.
