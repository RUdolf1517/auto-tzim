# Manager index and status board

Role: project manager, reviewer and release gatekeeper for `auto-tzim`. Not a coder; no product code, tests,
generators or CI implementation are written here (see [MANAGER-SPEC.md §2](../../MANAGER-SPEC.md)).

Date of this board: **2026-10-29** (updated after the owner's charter v0.2).

## Where the project stands

| Item | State |
| --- | --- |
| Repository | `RUdolf1517/auto-tzim`, public, MIT, initial commit `dc184df` |
| Specification copies | `SPEC.md` v0.1 (from `tzim`), `MANAGER-SPEC.md` **v0.2** (owner, 2026-10-29) — [provenance](../spec/PROVENANCE.md), [conflicts resolved](../spec/CONFLICTS.md) |
| Charter v0.2 findings | P-01/P-02/P-03 **decided by the owner** (charter §16); recorded as D-01…D-05, D-18, D-19 |
| GitHub issues AT-01…AT-09 | **created** — [#1](https://github.com/RUdolf1517/auto-tzim/issues/1) … [#9](https://github.com/RUdolf1517/auto-tzim/issues/9) |
| Versions | v0.1 MVP defined and gate-ready · v0.2 scheduler + TUI + `update-check` · v0.3 controlled update · v0.4 desktop GUI · v1.0 is the contract freezing, not a feature. See [roadmap](../roadmap.md) |
| Product decisions 2026-11-01 | Four, all recorded: read `--capabilities` (D-26), surface the refusal `reason` (D-27), no network in v0.1 (D-28), and **two modes sharing one install path** (D-29) |
| Consolidated assignment | **prepared and filed** as [#10](https://github.com/RUdolf1517/auto-tzim/issues/10); **B-01 cleared on 2026-10-30** (`tzim` PR #84 merged, tracker idle, v0.16.1 released 2026-11-01). Start now waits on the contract drift below, not on the charter |
| Upstream request | [RUdolf1517/tzim#85](https://github.com/RUdolf1517/tzim/issues/85) — capabilities + structured reasons. **Delivered**: implemented in `tzim` PR #91, shipped in v0.16.0. My duplicate #86 is closed |
| Acceptance matrix | [GATES.md](GATES.md) — **17 acceptance rows, 23 invariants**, pre-registered |
| Risk register | [RISK-REGISTER.md](RISK-REGISTER.md) — 26 rows, four of them promoted to charter requirements in v0.2 |
| Product documentation | 20 documents under `docs/`, all marked "specification, no implementation"; 52 files on `main` in total |
| Product code in this repository | none, by design |
| Documentation on `main` | **merged** — PR [#11](https://github.com/RUdolf1517/auto-tzim/pull/11), merge commit `1328919`, 45 files. Landed with `--admin` because `main` requires a review and GitHub forbids self-approval — see [OWNER-ACTIONS](OWNER-ACTIONS.md) §6a |
| Decisions awaiting owner | D-07 (update source), D-09 (hash cap), D-15 (dependency pin) — manager defaults in force |
| Release readiness | not applicable; nothing is releasable and nothing claims to be |
| Owner actions needed | [OWNER-ACTIONS.md](OWNER-ACTIONS.md) — remaining: repo description and topics, the docs-only `tzim` PR for the spec pair, and the deferred §6a decision. Nothing here blocks the MVP any more |
| Contract drift | **[open](https://github.com/RUdolf1517/auto-tzim/blob/main/docs/audits/2026-11-01-tzim-v0.16.1.md)** — `tzim` v0.16.0 shipped `--capabilities`, `reason_code` and JSON schema 2; ten findings, six severity A. Three need an owner answer ([Q11–Q13](QUESTIONS-TO-OWNER.md)) |
| Known defect I introduced | I filed `tzim#86` without re-listing the open issues; **`tzim#85` already covered the same request**. **Closed** — and the mistake is recorded in [STATUS-LOG](STATUS-LOG.md), not deleted |
| GitHub-permission limits | Reads, creations, pull requests and `--admin` merges work; **issue edits, comments, closures and label attaches return 403**. Labels are in place (#1…#9 `v0.1`, #10 `manager`+`assignment`) — attached by the owner, since I could not |

## Documents

| Document | Purpose |
| --- | --- |
| [PREFLIGHT-2026-10-29.md](PREFLIGHT-2026-10-29.md) | Charter §3 preconditions, each with evidence and its blocking effect |
| [TZIM-STUDY-2026-10-29.md](TZIM-STUDY-2026-10-29.md) | Independent study of `tzim`: the contract we may rely on, and the machine-interface gaps |
| [DECISIONS.md](DECISIONS.md) | Decision log; proposals are marked as such and are not requirements until approved |
| [QUESTIONS-TO-OWNER.md](QUESTIONS-TO-OWNER.md) | What only the owner can answer, with a recommended default for each |
| [RISK-REGISTER.md](RISK-REGISTER.md) | Risks, levels, the control that closes each, and the evidence that proves it |
| [ROADMAP-ISSUES.md](ROADMAP-ISSUES.md) | AT-01…AT-09 with acceptance criteria and required evidence; later stages sketched only |
| [GATES.md](GATES.md) | Pre-registered MVP acceptance matrix: specification clause → behavioural evidence |
| [FIXTURE-CORPUS.md](FIXTURE-CORPUS.md) | Frozen corpus: every case by ID, expected outcome, the gate row it proves |
| [EVIDENCE-PROTOCOL.md](EVIDENCE-PROTOCOL.md) | How a handoff is verified: commands, reconciliations, the six controls I run myself |
| [HANDOFF-TEMPLATE.md](HANDOFF-TEMPLATE.md) | The §12 handoff as a fill-in form, plus the artifact bundle it must point at |
| [REVIEW-TEMPLATE.md](REVIEW-TEMPLATE.md) | The review report: binding, CI, reconciliation, matrix, controls, findings, one verdict |
| [UPSTREAM.md](UPSTREAM.md) | The `tzim` issues and PRs that affect us, what we rely on, and how a change becomes visible |
| [STATUS-LOG.md](STATUS-LOG.md) | Dated record of every manager action and decision, with artifacts |
| [reviews/REVIEW-a4e9b1e.md](reviews/REVIEW-a4e9b1e.md) | Review of the AT-02 draft at `a4e9b1e` — what is verified, what blocks it |
| [ANSWERS-AT-02-2026-11-04.md](ANSWERS-AT-02-2026-11-04.md) | The answers given to the coder's seven questions, as decisions |
| [KICKOFF-AT-03.md](KICKOFF-AT-03.md) | The copy-paste starting message for AT-03, and the two questions it answers in advance |
| [problems/](problems/README.md) | The three problem notes P-01…P-03, now **decided** — kept as the analysis behind D-02, D-04 and D-18/D-19 |
| [ASSIGNMENT-AT-MVP-DRAFT.md](ASSIGNMENT-AT-MVP-DRAFT.md) | Charter §11 assignment for the MVP — **prepared, filed as #10, not started** |
| [OWNER-ACTIONS.md](OWNER-ACTIONS.md) | The `gh` commands the owner has to run, why each is needed, and how to verify it |

Product documentation lives outside this directory, in `docs/`: [architecture](../architecture.md), [cli](../cli.md),
[config](../config.md), [safety](../safety.md), [guarantees](../guarantees.md), [formats](../formats.md),
[state](../state.md), [privacy](../privacy.md), [update](../update.md), [testing](../testing.md),
[testing harness](../testing-harness.md), [roadmap](../roadmap.md), [releases](../releases.md),
[dependencies](../dependencies.md), [limitations](../limitations.md), [recovery](../recovery.md),
[FAQ](../faq.md).

## Evidence legend

Every factual claim in these documents is labelled, per charter §12, as one of:

- **independently verified** — the manager re-derived it from raw material (checksums, JSON rows, aggregates,
  CI logs at a named SHA);
- **source-inspected** — read in source code or documentation at a named commit, not executed;
- **tool-executed** — produced by a command the manager ran, with the command recorded;
- **coder-reported** — asserted by whoever wrote the code, not yet checked.

Claims in the pre-flight and study documents are `source-inspected` or `tool-executed`; nothing in this
repository is `coder-reported` yet, because no code exists.

## Environment limits of the manager session (declared, not a blocker for documentation)

- `tzim` could **not be executed** here: the release assets are served from
  `release-assets.githubusercontent.com`, which this session cannot reach, and no Rust toolchain is available.
  Every `tzim` claim is therefore `source-inspected` against the tree at `d4e4597`, not `tool-executed`.
  Behavioural confirmation of the pinned binary is an MVP task (AT-08) and a CI gate.
- The language moved to Rust on 2026-11-01 (D-33); the earlier Python notes in this log are history. CI must
  pin its own interpreter.
