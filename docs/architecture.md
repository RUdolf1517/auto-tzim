# Architecture

`auto-tzim` is a Rust CLI for macOS and Linux. `tzim` owns format detection, optimization and format verification. `auto-tzim` owns the plan, subprocess lifecycle, verification of the subprocess report and staged bytes, journaled installation and history. A refusal from `tzim` is recorded as an outcome.

## Code map

| Location | Responsibility |
| --- | --- |
| `crates/auto-tzim/src/main.rs` | CLI parsing, preflight, interactive approval and output |
| `crates/auto-tzim/src/signals.rs` | SIGINT and SIGTERM delivery to the apply runner |
| `crates/auto-tzim-core/src/config.rs`, `batch.rs` | Config validation and resolution of canonical folder roots |
| `discovery.rs`, `stability.rs`, `planner.rs` in the core crate | Read-only walk, file identity, canonical plan rows and plan publication |
| `adapter.rs`, `runner.rs` | Binary capability probes, per-file process management and bounded report parsing |
| `apply.rs`, `staging.rs`, `install.rs` | Apply orchestration, private staging, durable installation and journal replay |
| `history.rs`, `eligibility.rs`, `cooldown.rs`, `pause.rs` | Run records, decision cache, per-root cooldown and pause flag |
| `crates/auto-tzim-harness` | Fake binary for adapter integration tests |

## Apply data flow

1. Resolve the requested roots, take the run lock, check the preconditions and build deterministic plan rows. When `--plan ID` is supplied, compare the saved plan rows with the current plan.
2. In confirmation mode, print the proposal to stderr and ask for approval on a terminal. In auto mode, apply the internal plan.
3. Verify each source against its planned identity. Copy it into private staging and run `tzim` with a single staged path, an argv array and null stdin.
4. For an optimized result, check the report against the staged output and bind the SHA-256 digest to the original plan row.
5. Recheck the original, persist the installation journal and move the original aside. Publish the verified staged inode at the source path with a hard link, sync the directory and remove the original backup. Hard-link publication refuses to overwrite a path that appeared in the meantime and requires staging on the same filesystem.
6. Write each outcome to local history. Before the next apply, replay incomplete installation journals and reconcile interrupted runs.

For failure modes and production constraints, see [safety](safety.md), [state](state.md) and [recovery](recovery.md).
