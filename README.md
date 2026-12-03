# auto-tzim

`auto-tzim` plans and applies file optimizations using an installed [`tzim`](https://github.com/RUdolf1517/tzim). It selects files in explicitly named folders, runs `tzim` on temporary copies, and records the results locally. When an optimization succeeds, `auto-tzim` installs the verified copy using a recovery journal.

**Development status.** The CLI can build plans, apply them in confirmation or automatic mode, recover interrupted installs, and show local history. The first public release is pending full MVP acceptance and verification of the distribution packages.

## Build and try it

Use Rust 1.89.0 and an installed `tzim` from the supported 0.16.x series. The adapter checks both the version and the capability document.

```sh
cargo build --locked --workspace
bin=./target/debug/auto-tzim
"$bin" doctor
"$bin" scan /absolute/path/to/test-folder
"$bin" run /absolute/path/to/test-folder --plan PLAN_ID
"$bin" history --limit 10
```

Use a disposable folder for your first apply. `scan` prints the plan ID and writes the plan to local state. It calls `tzim --version` and `tzim --capabilities` without invoking either on a file. In confirmation mode, `run` asks for approval in a terminal. Once the verified replacement is installed and synced, the original is removed. There is no undo.

For unattended processing, use:

```sh
"$bin" /absolute/path/to/test-folder --auto --time 24
```

`--time 24` sets a per-folder cooldown. `--force` bypasses that cooldown. `--dry-run` saves and displays a plan without consuming it. `pause` blocks future apply runs, and `resume` re-enables them. `status` shows the active lock, latest runs and pending plans.

Staging and the target file currently need to be on the same filesystem. Review the [recovery procedure](docs/recovery.md) before removing state files or leftover backups.

## Interfaces

The current CLI package is `auto-tzim` 0.1.0. The planned Ratatui terminal app, `auto-tzim-tui`, has its own version track starting at 0.1.0 and is targeted at project milestone v0.2. The separate desktop app, `auto-tzim-gui`, built with `eframe` / `egui`, is targeted at project milestone v0.4. See the [interface roadmap](docs/roadmap.md#1-project-milestones-and-component-versions).

## Documentation

- [CLI reference](docs/cli.md), [configuration](docs/config.md), [state](docs/state.md) and [recovery](docs/recovery.md)
- [Architecture and code map](docs/architecture.md), [contribution guide](CONTRIBUTING.md) and [dependencies](docs/dependencies.md)
- [Release procedure](docs/releases.md) and [changelog](CHANGELOG.md)
- [Product contract](SPEC.md), [manager charter](MANAGER-SPEC.md), [decisions](docs/manager/DECISIONS.md) and [acceptance gates](docs/manager/GATES.md)
- [Roadmap](docs/roadmap.md) and [issue breakdown](docs/manager/ROADMAP-ISSUES.md)

The CLI and state references include requirements that are still in progress. Their implementation notes identify known discrepancies. The charter, decision log and acceptance gates record the criteria for shipping.
