# Changelog

Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), versions follow [Semantic
Versioning](https://semver.org/spec/v2.0.0.html).

The first public release is pending. See the [README](README.md) to build the CLI from source.

## [Unreleased]

### CLI 0.1.0 development

- Added read-only plans and plan-bound apply in confirmation and automatic modes.
- Added local status, history, logs, pause and resume, and configurable state retention.
- Added journaled replacement and crash recovery. A source change detected before replacement is recorded as `skipped_changed`.
- Added terminal progress and color controls, quiet output, and JSON output for automation.
- Added a GitHub Actions workflow to build the four CLI distribution packages and generate `SHA256SUMS`.

### Fixed — the leftovers of the sweep, and the audit closed (2026-11-02)

A re-read of every document against the decisions, instead of trusting the sweep that produced them. It found four
things that were still wrong, and they are worth naming because each one is the kind of error that survives review:

- **The v0.1 network claim was alive in nine files.** [README](README.md), [SECURITY](SECURITY.md),
  [guarantees](docs/guarantees.md) (A2 and A6), [architecture](docs/architecture.md), [faq](docs/faq.md),
  [CONTRIBUTING](CONTRIBUTING.md) and [cli](docs/cli.md) §2.11 still described the single `update-check` request that
  [D-28](docs/manager/DECISIONS.md) removed, and [config](docs/config.md) still said a key was "used only by
  `update-check`". `update-check` is now documented as a command that **does not exist in v0.1** and exits `2` if typed,
  which is what AC-9 and corpus `W-02` already asserted. The documents disagreed with the gate that tests them; the gate
  was right.
- **Python idioms had survived in five acceptance rows.** `shell=False`, `stdin=DEVNULL`, `import urllib.request`,
  `socket.socket`, `os.replace` and "no `pty` import" were still the evidence demanded by AC-5, INV-8, INV-14 and INV-15
  after [D-33](docs/manager/DECISIONS.md). They now demand Rust: `std::process::Command` with one `.arg()` per item, no
  `sh -c`, `Stdio::null()`, a source check that keeps `std::net` behind one test guard, and a planted
  `TcpStream::connect` as the control that proves the check can fail.
- **The assignment still told the coder to build SQLite.** Step 5 of
  [ASSIGNMENT-AT-MVP-DRAFT](docs/manager/ASSIGNMENT-AT-MVP-DRAFT.md) said "SQLite state" and `shell=False` — in the file
  the coder is meant to work from, one day after [D-35](docs/manager/DECISIONS.md) removed the database. Fixed, and the
  D-35 pointer is now explicit.
- **`reason_code` was decided but never written down.** [D-27](docs/manager/DECISIONS.md) surfaced it as `reason`;
  `cli.md` did not mention the field at all. It is now in §2.8 and §3, and corpus `A-12` gives an unknown code a case.

### Added — the 2026-11-01 audit is closed, with the check behind each finding

[docs/audits/2026-11-01-tzim-v0.16.1.md](docs/audits/2026-11-01-tzim-v0.16.1.md) carries `Status: closed` and a
close-out table mapping all ten findings to the document that now carries each one. The finding text is unchanged, as
that folder's rule requires. The close-out says what it does not claim: **nothing was executed**, so it closes actions,
not behaviour — the pinned binary in AT-08 is the first thing that can test the contract.

Three corpus rows were added the same day — `A-11` (`--capabilities`: good document, wrong capability schema, wrong
result schema, flag rejected, missing key), `A-12` (an unknown `reason_code` passed through, never mapped) and `X-17`
(`EPIPE` does not replace an earned exit `1`) — and two were reworded (`A-01` now takes its version from the pin file,
`R-01` now names the prompting child it stands for). Adding rows to a frozen corpus is allowed here for one reason only:
**there is no code and no result yet**, so nothing is being edited *after* a result is known. The reason is written in
the commit and in the close-out.

### Resolved — `main` protection is machine gates only, and the blocker was a placeholder

[D-24](docs/manager/DECISIONS.md) is applied (2026-11-02). Two deletions, and the second is the instructive one:

- the **review requirement** went first, because it returned `403` to be satisfied: GitHub forbids approving your own pull
  request at every permission level, so the rule could only end in `--admin`;
- the pull request stayed `blocked` afterwards, with `review_decision: null`. My note had said a blocked pull request with
  no configured checks "can only come from a required review" — the `204` disproves it, which is why the account of this
  is in the file with the error intact;
- the admin dump showed why: a required status check named **`test`**, in a repository with **zero workflows**. Nothing
  could ever report it, so every pull request against `main` was blocked permanently. Deleted too.

Verified from this session rather than accepted: `pulls/16` answers `mergeable_state: clean`, and `branches/main` reports
`required_status_checks.enforcement_level: "off"` with the branch still `protected: true`. **Standing obligation:** when
AT-01 lands CI, required checks come back with the context the workflow actually reports — a check nobody reports protects
nothing, which is exactly what this rule demonstrated.

### Prepared — the brief for AT-02, and three gaps it would have let a coder invent

[HANDOFF-AT-02](docs/manager/HANDOFF-AT-02.md) is written, ready and **not started**: twelve acceptance points, five
negative controls that have to be shown red on purpose, six traps, and one line of CI that AT-01 promised and never got
(F-18).

Writing the brief found three questions the documents did not answer, and a coder would have answered them by accident:
the format of a folder id ([D-43](docs/manager/DECISIONS.md) — a ULID, hand-rolled, because twenty lines beat a
dependency and sorting beats a UUID), what "known cloud-sync root" actually means ([D-44](docs/manager/DECISIONS.md) — a
built-in list, path comparison only, documented as best-effort, escapable with one flag), and how a symlinked root
behaves on macOS where `/tmp` is a link ([D-45](docs/manager/DECISIONS.md) — the last component is refused, intermediate
ones are resolved). Each would have been baked into stored data by the first commit.

### Decided — eight questions on AT-03, answered before the code exists

The coder stopped instead of guessing, eight times, and every stop was on a place where two documents disagreed or a document
was silent. They are now rules (D-59…D-65):

- **what a plan records** — `argv` is the profile-owned part only, `--` always, the **relative** path (an absolute one would make
  the hash depend on where the tree lives), `root` plus `root_raw_b64`, and "byte-identical" means the **rows**, because the id
  and `created` must differ;
- **a plan is published, not replaced** — `fs::hard_link`, which fails instead of overwriting, so a colliding id exits `7` rather
  than destroying an approved plan; `state.md`'s "atomic replacement" applies to the mutable files only;
- **the order of the gates** — excluded name first, so a hard-linked orphan temp is not a row at all;
- **the format policy reads a name, never a file** — and `D-26`'s "`--formats` is still never passed" was wrong: it is passed when
  the profile sets it, and only the *derivation from the capability document* is forbidden (corpus `P-02` had been contradicting it);
- **globs are three wildcards** with everything else literal, so "malformed" does not exist;
- **the directory race is a named limitation**, with the guarantee narrowed to what is true: no plan ever contains a row outside
  the root, and a swap aborts the scan;
- **the 10 000-entry budget** exists at last — 15 s in a debug build, printed by the test.

Two corrections of my own: `N-05`/`N-06` in the corpus named a payload containing `/tmp/…`, which is not a single filename on
Unix, so the case could never have run; and the AT-03 brief's `D-26` reading, above.

### Decided — a folder means the folder and everything in it

The owner asked whether `auto-tzim ~/Downloads` walks the subfolders. The answer was *no, unless you pass `--recursive`* —
and that default was wrong in the quietest possible way. Downloads with 41 images at the top level and 1 300 below would plan
the 41, print a summary and never mention the rest: not skipped, not refused, simply never looked at. The user reads "done",
sees a disk that did not shrink, and concludes the program does not work. Every other refusal in this project is loud.

[D-58](docs/manager/DECISIONS.md): `recursive` defaults to **`true`**, `--no-recursive` limits a run to the top level, and
every scan/run summary **states the scope** — directories walked, deepest level, and each limit that applied with its count
(`3 subfolders not walked (mount point)`), including the reason when zero candidates were found. Non-recursive was never the
safe reading; the boundaries that matter — no symlinks, no mount points, depth 64, `.git` excluded, cloud roots refused,
plan and identity re-check before any install — all stay exactly where they were.

Also fixed while there: the [D-46](docs/manager/DECISIONS.md) row that still described `--time 24` as a file-age filter, which
[D-47](docs/manager/DECISIONS.md) had already corrected to a cooldown after the owner said so.

### Decided — five folders, five plans: the batch rule reaches the read-only path

The owner asked the question the documents should have answered themselves: *"почему обход папки? их же может быть
несколько"*. Several — and both the AT-03 brief ("`lstat` on every entry of one approved root") and `cli.md` §2.5
(`scan [PATH | --folder NAME]`) were written in the singular. [D-49](docs/manager/DECISIONS.md) had already decided batches
for `run`; the read-only path never got the same treatment, and a coder reading the brief would have built a single-root tool
and had to rewrite the planner.

[D-57](docs/manager/DECISIONS.md): `scan` / `auto-tzim PATH… --dry-run` takes several paths, validates **all of them before a
directory is read**, writes **no plan file anywhere** if one is refused (exit `2`), plans a duplicate root once, refuses
overlap with `overlapping_roots`, and prints in the order typed. Each folder gets its own plan — own id, own hash, own
`plans/<plan_id>.json`, each naming its canonical root — because `--plan ID` binds one folder and D-52's hash covers one
tree's rows. Two acceptance points were added to the brief: a refused batch leaves no plan behind, and scanning `A` alone
produces the same hash as scanning `A B`.

### Decided — validation splits in two, so an unplugged disk cannot brick the config

Reviewing `b1b6d5a` found the trap my own D-54 answer had set: `load()` validates the whole config, and that validation asked
the filesystem whether each root exists. Store a profile on an external disk, unplug it, and **every** command exits `2` —
including `folder remove`. The only repair left is hand-editing TOML, in a tool whose purpose is to avoid that.

[D-56](docs/manager/DECISIONS.md) splits the two questions: **structure** (is this a well-formed document?) is checked on
every load and save; **environment** (does the world still match?) is checked by `config validate`, by `folder add`, and at
run time. Nothing is weakened — a corrupt config is still never overwritten, `folder add` still refuses a missing root — and
`config validate` becomes the command that tells the user the disk is not there. Recorded as **F-22**.

### Decided — seven grey areas in AT-02, and one promise the code broke

The coder asked instead of guessing, seven times, and the answers are now rules ([D-54](docs/manager/DECISIONS.md)):

- **an explicit `mode = "auto"` is valid** — only the *default* must be `confirm`; the implementation had read the rule as
  "accept only `confirm`", which is a different sentence and would have made the second mode unusable from the file;
- **a non-empty `tzim_path` must exist, be a regular file and be executable** — a named path that is not there is a typo, and
  that is what `validate` is for;
- **`--allow-cloud-sync` / `--no-allow-cloud-sync` exist** on `folder add` and `folder edit`, because a documented escape
  hatch that needs hand-edited TOML is not reachable from the tool that exists to avoid hand-edited TOML;
- **the permissions control is accepted as a whole-protection check**, with one added repair test so the `chmod` layer is
  proven too — the alternative was briefly making a file world-writable to prove a single call, which is worse than the gap;
- **lock metadata is diagnostics** (`started_at`, host omitted when unknown, no dependency for OS-reported values);
- **stale temp cleanup is legal because the lock is held** — without the lock the coder was right to refuse it;
- **`config validate` takes no lock and creates nothing.**

That last one was a real defect, not a question: taking the lock created `$AUTO_TZIM_HOME/locks/`, while `cli.md` §2.2
promises a command that inspects "without touching state". It was also unnecessary — config writes are atomic renames, so a
reader always sees a whole file. Recorded as **F-21**.

[D-55](docs/manager/DECISIONS.md) settles the runner question for now: measure `macos-15-intel` if you like, but switching is
a decision, and AT-02's merge does not wait on GitHub's capacity — it waits on a green run that exists, and `41900805601` is
green on both platforms at `a4e9b1e`.

### Changed before the code — the toolchain moves to 1.89, for a lock that dies with its process

AT-02 needs a lock around the read-modify-write of `config.toml`. Rust **1.82** has none in `std`, and a plain lock file —
create exclusively, delete on exit — is not deleted when the process is `SIGKILL`ed, so every later `folder add` is blocked
until a human removes a file. For a tool whose alternative is a lost folder entry, that is the wrong failure.

[D-53](docs/manager/DECISIONS.md): **MSRV 1.82 → 1.89**, where `File::lock` / `try_lock` / `unlock` were stabilised, and
`std` implements them with `flock` on Unix. No `unsafe`, no wrapper crate, no C. The lock is owned by the kernel, so it is
released when the holder dies — the `SIGKILL` case stops existing rather than becoming a ritual.

The `unsafe` FFI option was not silly: it is small, and it works. It was refused because it puts the one property this
project claims never to have into the codebase for a capability `std` ships, and every later reviewer would have to re-verify
it. The wrapper-crate option was refused for the usual reason: a dependency, an allowlist entry and a review, to wrap a call
`std` makes.

The bump is free today and will never be this cheap again — nothing is published, and no user has an old toolchain pinned.
D-40's principle is untouched (*the MSRV is the toolchain CI runs*), only the number moved, and the next bump gets the same
test: a concrete API, never "newest".

`state.md` §5 is rewritten with it: no stale locks exist any more, the file is never deleted, its contents are diagnostics
for the human reading exit `8`, and `config.lock` (AT-02) and `run.lock` (AT-05) share one helper.

### Prepared — a full queue for the coder, and the language said once more

The owner asked for maximum work, so the coder now has a schedule instead of one brief: [CODER-QUEUE](docs/manager/CODER-QUEUE.md).
It opens with the rules that keep getting argued — **it is Rust**, toolchain 1.82.0, no Python in the product
([D-33](docs/manager/DECISIONS.md), [D-41](docs/manager/DECISIONS.md)), no crate that compiles C or opens a socket — and
then says how to work: one stage, one pull request, a negative control shown red, no self-merge, never touch the gate
documents. The queue is AT-02 → AT-03 → AT-04 → AT-05 → AT-06 → AT-08, each gated on the **review saying PASS**, not on a
merge.

[HANDOFF-AT-03](docs/manager/HANDOFF-AT-03.md) is written and waiting: 13 acceptance points, five negative controls, the
corpus cases it must satisfy by ID, and one seam worth the whole page — the planner produces `argv` and never runs it, which
is what keeps AT-04 from becoming a rewrite.

[D-52](docs/manager/DECISIONS.md) answers the four questions AT-03 would otherwise have answered by accident: what a plan id
is, what exactly gets hashed, in what order, and how deep a walk may go. A plan is an event, so its id is random and its hash
is content; the hash carries the identity tuple and the argv, and deliberately not the clock, the mode or the id.

### Planned — the macOS queue, assigned to the coder

Four incidents in one day, and the timings say why: on every green run today the macOS jobs started **10–11 minutes** after
the run was created while Ubuntu started in **3 seconds**; on PR #30 two of them were never acquired at all and were
cancelled at fifteen minutes. The jobs are not slow, they are queueing — four simultaneous requests for a scarce arm64
runner on every push.

[D-51](docs/manager/DECISIONS.md): a check that reads manifests runs once, on Linux, because a licence database has no
operating system; macOS keeps the job that actually tests the platform. Eight jobs become five and the scarce slot is asked
for once instead of four times, with `concurrency` to cancel superseded runs and `timeout-minutes` so nothing wedges.

Also written down, because they are the tempting fixes: `continue-on-error`, `|| true`, calling a cancelled job passed, and
dropping macOS are all forbidden. `macos-15-intel` is allowed only with measured evidence on both architectures. Part B of
the AT-02 brief carries seven acceptance points, including five consecutive runs with queue times — a workflow change whose
evidence is "it should be faster now" has not been tested.

### Changed before the code — several folders in one command

`auto-tzim ~/downloads ~/Pictures/raw ~/tmp/incoming --time 24 --auto` ([D-49](docs/manager/DECISIONS.md)). One command is a
**batch**, and a single-path tool never has to answer the six questions a batch does — so they are answered here rather
than invented in a `for` loop: one bad path means **nothing is processed anywhere** (`2`, fail closed); a path inside
another path of the same batch is refused (`overlapping_roots`, or a file is planned twice); the same path twice is
de-duplicated; the lock is taken once; each folder gets its **own** run record under a shared `batch_id`, because
"last run of this folder" must not become a scan over a multi-folder blob; and `confirm` still asks **once**, for all of it.

Inside a batch, the clock and the exit code are per folder ([D-50](docs/manager/DECISIONS.md)): a folder still inside its
`--time` window is skipped and named while the others proceed, and `6` now means exactly "no folder ran". That refinement
is written down because `6` outranks `1` — without it, one folder's clock would hide a failed file in another folder and
hand a scheduler the wrong answer.

### Changed before the code — `--time` is a cooldown, and `--auto` is silent

Two corrections from the owner, both of which change behaviour rather than wording.

**`--time 24` is an interval, not an age filter** ([D-47](docs/manager/DECISIONS.md)). I had written it as "only files that
have not changed in 24 hours"; the owner meant *compress this folder once every 24 hours*. A cooldown is the feature that
makes `0 * * * * auto-tzim /path --time 24 --auto` safe to run hourly, so the flag now does that: keyed by canonical root,
consumed when processing starts (a crashing run cannot loop), never consumed by `--dry-run`, refused with exit `6`
\`too_soon\`, and \`--force\` overrides the clock and nothing else. It lives in \`state/last-compression.json\`.

**`--auto` shows nothing** ([D-48](docs/manager/DECISIONS.md)): no plan, no question, one summary line. Without it the plan
is printed and one answer is required. The plan is still built in both modes, still hashed, still re-checked per file — the
mode deletes the conversation, not the machinery.

Still not a scheduler: `[folder.schedule]` remains rejected in v0.1 because it describes a daemon, and `auto-tzim` has none.

### Changed before the code — the path comes first

The owner wrote the CLI he wants in one line and it was not in the specification:

```sh
auto-tzim /home/user/downloads --time 24 --auto
```

Mine was `folder add` → `scan` → `run --once --mode auto`: three verbs and a config file before the user could do the
thing they installed the program for. [D-46](docs/manager/DECISIONS.md) now says the path is the first argument, `--time`
filters by age in hours, and `--auto` installs without asking.

Nothing about safety moved. Every run still builds a plan, hashes it and records it before touching a file — `--auto`
removes the conversation, never the plan — and every file is re-checked against that plan immediately before install.
What genuinely changed is [D-20](docs/manager/DECISIONS.md)'s requirement for an *externally stored* plan from a previous
`scan`: in `confirm` mode the plan shown and the plan executed are the same object, so the extra step bought nothing.
`--plan <ID>` keeps the old binding for scripts.

Propagated to nine documents, because a shape that lives only in `cli.md` is a shape the coder builds differently: the
`6` rows in `safety.md`, `faq.md`, `recovery.md`, `limitations.md`, `testing.md` and the exit table no longer say "no plan
yet"; `folder add` is marked optional in `cli.md`; `config.toml` with zero folders is valid and runs a path from the
command line.

### Changed before the code — a folder is identified by its name

The owner rejected my ULID proposal with one sentence: *"у каждой папки будет свое название"* — each folder has its own
name. That is the better answer, and [D-43](docs/manager/DECISIONS.md) now says so: `name` **is** the identifier, there
is no `id`, the default is the root's basename, it must be unique case-insensitively, every subcommand takes `NAME`, and
a rename is an edit that does not rewrite history already written.

I argued from durability and missed what the user does all day: type the thing. An opaque handle turns every command into
copy-paste out of `config.toml`, and the first support question of the project would have been "which `01J…` is my photos
folder". The one thing a name costs — history keeps the name it was written with — is the correct behaviour anyway.

[D-44](docs/manager/DECISIONS.md) and [D-45](docs/manager/DECISIONS.md) were confirmed in the same breath: a folder under
a known cloud-sync root is **refused** (best-effort path comparison, one documented flag to override), and a root that is
itself a symlink is refused while intermediate components are resolved.

Propagated rather than left as a paragraph: `config.md` §4 lost its `id` field and its example line, `cli.md` §2.3–2.5
take `NAME`, `state.md` records `folder` as a snapshot, and the AT-02 brief gained acceptance point 7a — a duplicate name
in a different case must be refused.

The review and the brief were merged as `c0c575a`. On that pull request the macOS `deny` job was **never acquired by a
runner** — GitHub's arm64 capacity — and was cancelled after fifteen minutes; a rerun was refused, and the same job ran
green on the merge commit. Recorded as [R-27](docs/manager/RISK-REGISTER.md), because a cancelled job is `not-run` and
`not-run` is never `passed`, even when the pull request changes only Markdown.

Two documents were also corrected: `config.md` still called the `min_free_bytes` exit code "pending" though D-03 and
AC-11 had answered it, and `dependencies.md` still said the pin checker had no test — it does, and I had watched it go
red the same afternoon. The decision index had silently lost six rows; it now has 45 against 45 sections, in order.

### Accepted — AT-01 passes, and it is the first merge through a real gate

[REVIEW-017ae80](docs/manager/reviews/REVIEW-017ae80.md): **PASS**. Six acceptance points reproduced — the installed
binary is named `auto-tzim`, `--help`/`--version` exit `0` on Linux and macOS, an unknown argument exits `2` with an empty
stdout, both manifests carry the registry metadata, an unpinned dependency still fails CI, and nothing beyond help and
version exists. No file, socket or process API appears anywhere in `src/`.

The one control this environment allowed, I ran: broke `scripts/check-pins.py` on purpose and watched its self-test go red
with `'*': expected 1, got 0`, then restored it. A checker with an untested control is a checker nobody has seen work.

The review is **post-merge** and says so: the owner merged #21 at 12:19:03Z, thirty-five seconds after the run finished
green at 12:18:32Z. The order was right; the report simply cannot gate a merge that already happened, and its value is
that AT-01's evidence is now pinned to a SHA anyone can re-check.

Also fixed by the codebase existing: the branch protection that had to lose its placeholder `test` context ([D-24](docs/manager/DECISIONS.md))
can now require the **real** contexts this workflow produces.

### Withdrawn — the packaging gate, and the day it cost

Three review rounds chased a check that cannot pass. `cargo package` does not merely build a tarball: it resolves the
crate's dependencies **against the registry**, so in a workspace whose CLI depends on an unpublished sibling it fails by
construction. On Cargo 1.82 `--no-verify` does not help — it skips the build, not the resolution — and the "guard step
that asserts the expected failure" I invented existed only to be red.

[D-42](docs/manager/DECISIONS.md) withdraws [D-39](docs/manager/DECISIONS.md) and states what should have been obvious:
**nothing in this project publishes.** Publication is a release action (D-36) and AT-01 needs none of it. "Publishable"
means the manifests carry what a registry requires — a property, checkable in one line — while packaging itself is
verified at release, core first, by the owner, once.

Cost, recorded rather than smoothed over: two red CI runs, one useless step, three review rounds, and a week of telling
people that a check which cannot fail is decoration — before writing one that could only fail.

### Reviewed — AT-01 round two: four fixed, the red explained, two decisions

[REVIEW-ebfae55](docs/manager/reviews/REVIEW-ebfae55.md). F-01 (fmt + clippy), F-02 (a real integration test), F-04
(actions pinned to full SHAs) and F-05 (the binary now depends on the core and takes its version from it) are fixed and
verified from the job that ran past them — not from the handoff.

The head is red, and the coder was right not to call it green: `cargo package -p auto-tzim` fails because cargo strips
the `path` and looks for `auto-tzim-core` on crates.io, where it does not exist yet. That is not a defect, it is the
dependency D-34 asks for meeting a registry that has nothing in it. [D-39](docs/manager/DECISIONS.md) fixes what the
accepted evidence is: full verification for the core, `--no-verify` plus an assertion on the packaged manifest for the
CLI, and a **guard that asserts the expected failure** — because a permanently red step is ignored within a week, while a
step that asserts red stays honest and flips on the day the core is published.

Two more decisions, both answering questions that were waiting on the manager rather than the owner: [D-40](docs/manager/DECISIONS.md)
withdraws my own recommendation to match `tzim`'s 1.88 — `auto-tzim` does not build `tzim`, so the MSRV is simply the
toolchain CI runs — and [D-41](docs/manager/DECISIONS.md) allows CI-only tooling to be Python while the product stays
Rust, on condition that the pin checker gets a self-test.

### Reviewed — AT-01, six acceptance points pass, ten findings### Reviewed — AT-01, six acceptance points pass, ten findings

First code review of the project: [REVIEW-514b06f](docs/manager/reviews/REVIEW-514b06f.md). The skeleton arrived with
the six AT-01 points met and verifiable — installed binary named `auto-tzim`, `--help`/`--version` at `0` on both
platforms, an unknown argument at `2` with an empty stdout, both crates packagable, and a negative control that actually
goes red (an unpinned dependency failed CI at `7149d7c`; a C dependency failed it at `dcb9190`, rejected by both the
deny list and the allowlist).

**Verdict: NOT READY**, on ten findings, one High. The High one is that the CI executes `dtolnay/rust-toolchain@master` —
whatever that branch points at, on every run, with the job's token. In a project that refuses a C library it cannot
audit, an unpinned action is the same objection with worse consequences. The others are cheap and belong in the skeleton:
`cargo test` runs **zero tests**; two CI gates promised by `docs/dependencies.md` and `CONTRIBUTING.md` (fmt, clippy) do
not exist; the MSRV is not declared in any manifest, so `cargo install` users get an opaque error instead of a clean
refusal, and the chosen `1.82.0` is older than `tzim`'s own `1.88`; and the two crates do not depend on each other, which
makes "publishable" trivially true today.

Also new: [D-38](docs/manager/DECISIONS.md), because "no C, no network" is now enforced by code and the mechanism needed
saying — exact pins, a deny-by-default allowlist, an explicit deny list, and review as the only step that can judge a
crate's behaviour. `cargo-deny` cannot classify C or sockets; the allowlist is a forcing function for review, not a
classifier.

### Changed — a documentation merge is not a governance event any more### Changed — a documentation merge is not a governance event any more

[D-37](docs/manager/DECISIONS.md): a pull request that touches only Markdown is merged by the manager without a round
trip, with a STATUS-LOG line like every other merge. The opposite rule made sense while every merge needed `--admin`;
once the review rule and the placeholder `test` check were gone it became a permission prompt with no decision behind it
— five of them in one day's work. The boundary is mechanical and checked before each merge: any non-`.md` file, any
`.github/` path, or any change to an acceptance row, a decision or a fixture expected value still goes to the owner.

### Started — the assignment was re-read against every decision first

The owner authorised the start on 2026-11-02. Before any coder was pointed at it, the assignment and AT-01…AT-09 were
read line by line against D-01…D-36, and the pass found **twelve discrepancies**, five of them severity A — each of the
kind that would have cost a rewrite rather than a review:

- the status block still said the start was blocked by a gate that closed on 2026-10-30;
- the **invocation counter contradicted the capability probe** in six documents: D-26 makes a scan spawn `--version` and
  `--capabilities`, the gates still demanded "exactly one `--version`", and a coder satisfying one row would fail the
  other. [GATES](docs/manager/GATES.md) AC-2 now defines two buckets — flag-only probes and path invocations — and every
  other document uses those words;
- AC-2's positive control implied an apply's path invocations name files in the user's folder, which INV-20 forbids: they
  name **staged copies**;
- AT-01 named `auto-tzim-cli` (renamed by D-36) and carried a fragment of the Python text;
- AT-09's acceptance still described capabilities as "version + binary hash" and `skipped_by_tzim` as generic, both
  superseded by D-26/D-27.

All twelve are fixed in the repository and listed with their evidence in
[READINESS-2026-11-02](docs/manager/READINESS-2026-11-02.md). The assignment now says what "AT-01 done" means, and the
start is scope-limited to that skeleton.

**One thing is still stale and it is the copy a coder reads:** issues #1…#9 have not been edited since 2026-10-29 and
still describe a Python package, `SQLite state` and a version window starting at `0.13.9`. Issue writes return `403` to
this session; the regeneration loop is in READINESS §4.

### Closed — the assignment issue now matches the file

Issue #10 was refreshed on 2026-11-02: `updatedAt` moved off 2026-10-29 for the first time, the body is 171 lines against
the file's 170, and the diff is one trailing blank line. `SQLite dumps` is gone, `--mode` and `--capabilities` are in, and
the copy carries the banner saying which document wins.

Two attempts to send it had failed first, both on my commands: a path that the chat rendered into a markdown link, and a
glob run from `/` where there is no clone. Neither sent anything — the line count stayed at 122 — which is why
[OWNER-ACTIONS](docs/manager/OWNER-ACTIONS.md) §6b now leads with a form that fetches the body from the API and needs
neither a clone nor a working directory.

[D-25](docs/manager/DECISIONS.md) is marked satisfied with that: every severity-A finding is closed, the audit is closed,
and the assignment a coder reads is the current one. Nothing in this repository now blocks a first line of code except the
owner's go-ahead.

### Added — charter v0.2 and the MVP issue set (2026-10-29)

- `MANAGER-SPEC.md` updated to the owner's **version 0.2**: nineteen invariants (invariant 2 rewritten around a read-only
  candidate plan, 11 around an empty `transforms`, new 18 on fabricated capabilities and 19 on exit codes), and §16
  with the decisions on P-01/P-02/P-03.
- [docs/spec/CONFLICTS.md](docs/spec/CONFLICTS.md): the four places where the older technical specification and the
  charter disagree, with the resolution.
- Nine MVP issues ([#1](https://github.com/RUdolf1517/auto-tzim/issues/1)…[#9](https://github.com/RUdolf1517/auto-tzim/issues/9)),
  the consolidated assignment ([#10](https://github.com/RUdolf1517/auto-tzim/issues/10), prepared and blocked on charter
  §3.2), and one upstream request
  ([RUdolf1517/tzim#86](https://github.com/RUdolf1517/tzim/issues/86)) for a capabilities / structured-reasons API.
- Decision log revised: D-01…D-05, D-18, D-19 (owner, charter v0.2) and D-20…D-23 (plan binding, no PTY, upstream issue,
  candidate plan is not a promise).
- Acceptance matrix revised: 13 acceptance rows and 19 invariants, including the read-only scan proof by invocation
  counter, the `6/7/8/130/143` exit-code matrix and the precedence pairs.
- Product documentation updated for the new contract: scan is a local read-only planner, `tzim --dry-run` is forbidden,
  `skipped_by_tzim` replaces `skipped_refused`, and the exit codes are `0/1/2/3/5/6/7/8/130/143` with `4` unused.

### Added — pre-registration completed

- [FIXTURE-CORPUS.md](docs/manager/FIXTURE-CORPUS.md): the corpus frozen before implementation — ~110 cases by ID
  (`N-*` names, `K-*` kinds, `S-*` stability, `P-*` policy, `A-*` adapter, `R-*` runner, `L-*` locks, `X-*` exit codes,
  `W-*`/`D-*` network and docs) with the expected outcome of each and the gate row it proves.
- [EVIDENCE-PROTOCOL.md](docs/manager/EVIDENCE-PROTOCOL.md): how a handoff is verified — SHA binding, CI runs, artifact
  checksums, row reconciliation with `jq`, byte evidence, the read-only-plan proof, the executed exit-code matrix, six
  negative controls the reviewer performs personally, and the four claim marks.

### Changed — no C in the build, and state is plain files

`rusqlite` is gone ([D-35](docs/manager/DECISIONS.md)); state and history are JSONL files and atomically replaced JSON
under `AUTO_TZIM_HOME`. The trade is stated rather than implied: no SQL queries and no cross-file transactions, in exchange
for a build with no C in it and a history a user can read with `cat`. The three primitives that replace a database —
`atomic_write`, `append_line`, `create_exclusive` — and the single-writer rule they rest on are in
[state.md](docs/state.md) §2. Recovery, retention, schema versioning and the exit code for corrupt state are unchanged; the
fixture cases `L-04`/`L-06` now describe a malformed JSONL line instead of a corrupt database.

### Changed — `cargo install`, and the crate keeps its hyphen

[D-36](docs/manager/DECISIONS.md): distribution is GitHub releases + Homebrew + `cargo install auto-tzim`. The CLI crate is
renamed from `auto-tzim-cli` to `auto-tzim` so that the published name produces the right binary — a crate name is forever,
so it is decided before publication rather than after. A `cargo`-installed binary is updated by asking `cargo`, not by
replacing the file, because cargo keeps its own bookkeeping in `.crates.toml`.

### Changed — the implementation language is Rust

The owner's decision, 2026-11-01 ([D-33](docs/manager/DECISIONS.md)): `auto-tzim` is a Rust workspace, not a Python
package. `SPEC.md` §4.1 recommends Python 3.12+, and it is **not edited** — it is pinned with a recorded SHA-256, so the
override is recorded as a decision and the conflict is filed as [C-5](docs/spec/CONFLICTS.md). Every document that
described the Python stack was rewritten the same day: dependencies, releases, testing harness, contributing,
architecture, third-party notices, and the acceptance rows that asserted "no `urllib` import".

What the change buys, concretely: installation is a static binary with no interpreter and no environment to corrupt;
self-update becomes the same atomic `rename` the `tzim` repository already uses, instead of surgery on `site-packages`;
and the zero-network invariant stops being a test and becomes a property of the artifact — there is no HTTP client in
`std`, so an outbound request would have to appear as a dependency in `Cargo.lock`, where CI sees it.

What it costs: the Qt GUI, which loses mature `PySide6` and gains `cxx-qt`. [D-34](docs/manager/DECISIONS.md) answers that
by splitting the artifact rather than by pretending the cost is small — three front doors (CLI, TUI, Qt), three binaries,
three installs, one core crate.

### Changed — the roadmap is versioned

[roadmap.md](docs/roadmap.md) rewritten around versions instead of features: each one states what a user gets, the new
risk it introduces, what is deliberately out of scope, the gate that has to be passed, and what would stop it. v1.0 is
defined as the point where the contract stops moving rather than as a feature release, and v0.2+ carries no issue set yet —
deliberately, because a breakdown written before v0.1 ships describes software nobody has used.
`update-check` moved to v0.2 in [update.md](docs/update.md) with D-28, and the manager page gained the versions-to-issues
mapping.

### Changed — four product decisions, and what they cost

- **The adapter reads `tzim --capabilities`** ([D-26](docs/manager/DECISIONS.md)) and fails closed on an unexpected schema
  pair. Cost: a scan is now two spawns, so the harness counting rule changed with it rather than failing a correct build.
- **Refusal reasons are surfaced** ([D-27](docs/manager/DECISIONS.md)): a `reason` field beside the verbatim `note`; the
  prose is still never parsed.
- **`update-check` leaves the MVP** ([D-28](docs/manager/DECISIONS.md)): v0.1 makes no network request at all, `urllib`
  leaves the dependencies, exit `5` becomes reserved, and charter §17.5 is overridden without editing the pinned `SPEC.md`.
- **Two operating modes** ([D-29](docs/manager/DECISIONS.md)): `confirm` (default — a proposal, then install on approval)
  and `auto` (no prompt). One install path, staged copies, a journaled swap, and a rule that an original is deleted only
  after its verified replacement is in place. Invariant 12 is rewritten with the single approval gate inside it; invariant
  16 stays true and gains the ordering guarantee beside it.

New acceptance rows AC-14…AC-17, invariants 20…23, and corpus cases `M-01`…`M-14` carry the mechanics.

### Added — the repository files `tzim` has, and we did not

- [SECURITY.md](SECURITY.md): private reporting, and a scope written for a tool whose job is to move files — a write to
  the source folder during a scan is a vulnerability, a `tzim` format bug is not.
- [OWNERS.md](OWNERS.md) and [.github/CODEOWNERS](.github/CODEOWNERS): who decides what, which role may write which path,
  and why `CODEOWNERS` is a declaration and not an enforced rule while the only identity able to approve is the author.
- [THIRD-PARTY.md](THIRD-PARTY.md): the licence list for packagers — one runtime dependency, and `tzim` invoked rather
  than linked.
- [docs/audits/](docs/audits/README.md): the frozen-audit convention, adopted from `tzim`, with its first entry.
- [docs/manager/DOC-MODEL.md](docs/manager/DOC-MODEL.md): every document here mapped onto `tzim`'s, with the reason for
  each difference and for each omission.

### Found — the contract moved under the documentation

- [docs/audits/2026-11-01-tzim-v0.16.1.md](docs/audits/2026-11-01-tzim-v0.16.1.md): `tzim` v0.16.0 shipped
  `--capabilities`, a stable `reason_code` and JSON result schema 2; v0.16.1 is the current release. Ten findings, six
  severity A, each with the affected `file:line`. Six documents carry a banner pointing at it.
- **B-01 is cleared**: `tzim` PR #84 merged on 2026-10-30, the upstream tracker has no open issues or pull requests, and
  three releases shipped. Charter §3.2 is satisfied — the start is now gated by the drift, not by the blocker
  ([D-25](docs/manager/DECISIONS.md)).

### Changed — documentation now lives on `main`

- The complete documentation set was transferred to `main` by pull request
  [#11](https://github.com/RUdolf1517/auto-tzim/pull/11) (merge commit `1328919`, 44 files, markdown only). `main` is a
  protected branch with a required review and GitHub forbids approving one's own pull request, so the merge used
  `--admin` on the owner's instruction; the governance consequence is written down in
  [docs/manager/OWNER-ACTIONS.md](docs/manager/OWNER-ACTIONS.md) §6a rather than left implicit.

### Added — the missing half of the records

- [testing-harness.md](docs/testing-harness.md): the harness contract the review protocol already relied on — the fake
  `tzim` scenario switchboard, the invocation-log schema (the proof that a scan is read-only), `run-case <ID>`, the pinned
  binary fetcher with checksum enforcement, and the evidence bundle layout.
- [HANDOFF-TEMPLATE.md](docs/manager/HANDOFF-TEMPLATE.md) and [REVIEW-TEMPLATE.md](docs/manager/REVIEW-TEMPLATE.md): charter
  §12 as fill-in forms, plus the four claim marks and the single allowed verdict.
- [UPSTREAM.md](docs/manager/UPSTREAM.md): the `tzim` items that affect this project (`#85` canonical, `#86` my duplicate,
  `#83` prompt contract, `#82` JPEG default, PR #84), what we rely on, and how a change would become visible.
- [STATUS-LOG.md](docs/manager/STATUS-LOG.md): dated record of every action and decision on 2026-10-29, including the
  duplicate-issue mistake and its root cause.
- [docs/faq.md](docs/faq.md): short answers with pointers, for users and for the next reviewer.

### Fixed — a duplicate upstream issue of my own making

- `tzim#86` (filed by this project) duplicates `tzim#85`, which already described the same capabilities /
  structured-reasons request and was created twelve minutes earlier. #85 is canonical; #86 should be closed. The
  reference in assignment #10 to `#85` was correct and my earlier "correction" of it was the error. Root cause: the
  upstream issue was filed without re-listing the open issues first.

### Added — documentation set

- Specification copies (`SPEC.md` v0.1, `MANAGER-SPEC.md`) with provenance and checksums
  ([docs/spec/PROVENANCE.md](docs/spec/PROVENANCE.md)).
- Manager documentation: launch pre-flight against the charter's six preconditions, an independent study of `tzim`
  (contract surface, machine-interface gaps, behaviour that changes the safety design), a decision log with unapproved
  proposals, questions to the owner, a risk register, the issue breakdown AT-01…AT-09, a pre-registered acceptance
  matrix, and a draft MVP assignment.
- Problem notes P-01…P-03: the missing machine interface in `tzim`, the fact that a `tzim` dry run writes a temporary
  candidate into the destination directory, and the gap/collision in the exit-code tables.
- Product documentation set: architecture, CLI reference, configuration reference, safety model, guarantees, formats,
  state/history/locks, privacy, updates, testing strategy, roadmap, releases, dependencies, limitations, recovery, and
  contributing rules.

### Not implemented

- Everything else. `auto-tzim` v0.1 has not been started: there is no package, no CLI, no test, no CI and no release.
  The owner's decision of 2026-10-29 was to produce the complete documentation first.

## [0.1.0] — not started

Reserved for the MVP described in [`docs/roadmap.md`](docs/roadmap.md) and accepted against
[`docs/manager/GATES.md`](docs/manager/GATES.md).
