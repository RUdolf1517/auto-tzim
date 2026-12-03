# Contributing

Build with the pinned Rust 1.89.0 toolchain. The workspace contains the `auto-tzim` CLI, the `auto-tzim-core` library and a test harness.

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
python3 scripts/check-pins.py
```

For a focused CLI change, run `cargo test --locked -p auto-tzim --test config_cli <test_name>`. The test harness can stand in for `tzim`. Use disposable fixtures when testing a real binary or an apply operation.

## Where to work

- Use the [architecture map](docs/architecture.md) to locate CLI, runner and state code.
- Use the [acceptance gates](docs/manager/GATES.md) and [fixture corpus](docs/manager/FIXTURE-CORPUS.md) to decide which cases need evidence.
- Use the [decision log](docs/manager/DECISIONS.md) for changes to older requirements. Keep the original [contract](SPEC.md) and [charter](MANAGER-SPEC.md) available for traceability.

## Changes to safety behavior

Keep codec work and format verification in `tzim`. Keep planning read-only for the approved root. Apply must pass a staged copy to `tzim`, recheck the planned source and retain a recoverable original until the verified replacement is synced. Preserve the run lock, journal and exit-code contracts when changing the CLI or installer.

The confirmation prompt belongs to interactive apply. `--auto` skips the prompt, and `--force` bypasses the cooldown. Neither disables file identity checks. An explicit refusal or verification failure must retain its documented outcome.

For fixes that affect the on-disk format or a release gate, identify the affected records or tests in the PR and include the command and result used to verify the change. Dependency additions require exact pins and allowlist review. See [dependencies](docs/dependencies.md).
