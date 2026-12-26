# Running the hunt without a person

The deterministic half (edit fuzzer, ledgers, property tests, mutants) runs
in CI with no model and no secret. The agentic half needs Claude, so it runs
on the owner's subscription or an API key and is set up **only with the
owner's go**. Two ways Anthropic documents:

- **Cloud scheduled task** (formerly routine,
  https://code.claude.com/docs/en/routines): a saved prompt plus this
  repository, run on Anthropic's cloud on a schedule or on a GitHub event
  (`pull_request.opened`, with branch filters). "Scheduled tasks draw down
  subscription usage the same way interactive sessions do"; no secret in the
  repository. It pushes to a `claude/` branch. Created at
  https://claude.ai/code/routines or with `/schedule` in Claude Code.
- **GitHub Action** `anthropics/claude-code-action`
  (https://code.claude.com/docs/en/github-actions): needs the repository
  secret `CLAUDE_CODE_OAUTH_TOKEN` (`claude setup-token`; uses the
  subscription) or `ANTHROPIC_API_KEY` (API billing), plus GitHub Actions
  minutes. A workflow change is a guardrail change (owner's label).

The cloud task is the default here: no secret to keep and the CI guard stays
as it is.

## Task 1: hunt every pull request (GitHub trigger)

Trigger: `pull_request.opened` and `pull_request.synchronize`, base `main`.
Model: Fable. Prompt:

```
Pull request {{pull_request.number}} of jakubkodajek/Tectora, branch
{{pull_request.head.ref}}. Check it out. Run the tectora-hunt skill with scope
`changed`, one round, finders and verifiers only: do NOT fix and do NOT push
to the pull request's branch (its own session owns it). Write the ledger to
memory/hunts/<date>-pr{{pull_request.number}}.json on a new branch
claude/hunt-pr{{pull_request.number}} and push it. Post one comment on the pull
request: the verified findings (id, severity, one line, repro command), the
counts, and the ledger path, ending with the Claude Code footer. If nothing
was found, comment the attacks tried in one line each. Never merge, label or
approve.
```

## Task 2: weekly whole-app hunt (schedule)

Schedule: Sundays 02:00 Europe/Prague. Model: Fable. Prompt:

```
Repository jakubkodajek/Tectora, branch main. Run the tectora-hunt skill with
scope `whole`, at most 2 rounds, on a new branch claude/hunt-<date>. Fix
what the decisions allow, verify, commit the ledger memory/hunts/<date>-whole.json
with the fixes, run scripts/check.sh, push the branch and open a DRAFT pull
request assigned to jakubkodajek: the round counts, the fixed and verified
findings, the bounds chosen, and the `owner` entries as questions. Never
merge, tag, label or force-push. Also read the last night's Hunt workflow run
(fuzzer counterexamples) and add its counterexamples to the ledger first.
```
