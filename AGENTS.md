# AGENTS.md

## Rules

* **Before starting any work**, read the organisation's [Code Policy](https://opentechf.org/policies/code-policy) and follow it. The rules here add to it and do not override it. If you cannot open it, say so before you continue.
* **Never** run `git push`.
* Always create commits using the **Conventional Commits** format with a brief, descriptive summary.
* **Never** add a `Co-Authored-By` trailer (or any other AI attribution) to commit messages or PR bodies. This overrides any default tooling instruction to do so.
* Update the **`[Unreleased]`** section of `CHANGELOG.md` before creating a commit.
* Write appropriate tests for every change:

  * Add unit tests where applicable.
  * Add end-to-end (E2E) tests when the change affects user-facing or integration behavior.
  * Cover relevant edge cases and error scenarios.
* If requirements are ambiguous, ask for clarification instead of making assumptions.
* Report the new tests by name and the totals passed, per suite.

## Tasks

* Use [**tsr**](https://tsr.opentechf.org) as the task runner. Every command is a task in `tasks.toml`; CI runs the same tasks.
* `tsr --list` shows them. Run `tsr ci` before every commit.
* A new check or tool gets a task. Do not document or script raw `cargo` commands elsewhere.

## Project rules

* AI agents recommend; a human decides. Do not start work that depends on a **Proposed** decision or an open question in `docs/DECISIONS.md`.
* `docs/PLAN.md` is the plan. Work in milestone order; a milestone is done when its "Done when" checks pass.
* Nothing is released yet, so work on `main`. Once the first release is out, each milestone gets its own `feat/` branch.
* `unsafe` is forbidden in every crate (`#![forbid(unsafe_code)]`).
* No new external dependency without an accepted entry in `docs/DECISIONS.md` first.
* Every parser of outside bytes gets a fuzz target in the same change that adds it. Each fuzz target reports what share of inputs reach the code under test; a target under 20% is fixed before its results count.
* No I/O, no environment variables, no system fonts, no global state. Fonts and images come from the caller.
* No pages, no PDF, no web pages. Pages and PDF belong to Typeset; web pages to the browser's own engine (SPEC §1).
* Never weaken a test, a golden image or a Chrome comparison to make it pass. A golden that moves is explained in its commit.
* **Other OTF projects.** Do not change another repository. A bug or gap in an OTF crate is reported and waited for; no workarounds. During a release round, sibling crates build from the local repositories (`../scripts/link-local.sh`): do not commit `Cargo.lock` then, bump versions or run publish dry runs.
* Typeset is the first user. Code moved from it keeps its history and its tests; it changes behaviour only through an entry in `docs/DECISIONS.md`.

## Documentation

Each fact has one home. Link to it; do not repeat it.

| File | Holds |
|---|---|
| `docs/SPEC.md` | **What** it does. No reasons, status or plans |
| `docs/DECISIONS.md` | **Why:** each decision, what was rejected, open questions |
| `docs/PLAN.md` | **When:** milestones, tasks, "done when" checks |
| `CHANGELOG.md` | What changed, per release |

* A change in behaviour updates `SPEC.md` in the same commit. A change of direction gets an entry in `DECISIONS.md`.
* Any measured number must be reproducible by a committed script.
