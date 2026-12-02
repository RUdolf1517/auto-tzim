# Recovery

## Interrupted run

Use `auto-tzim status` and `auto-tzim history --limit 20` to inspect the latest run. A handled SIGINT or SIGTERM records the current and remaining files as interrupted. After an abrupt process exit, a record may still say `running` until the next apply takes the run lock and recovers it. Earlier completed replacements remain in place.

If `SIGKILL` stops the CLI while `tzim` is processing, the child may outlive the CLI. Its input is the staged copy. The next apply cleans up the private staging directory during recovery.

## Backup left beside a file

An interrupted install can leave a sibling named `.auto-tzim-old-<run-id>-<sequence>`. Keep it and the local state directory. The next apply replays the journal before processing new files.

- If the original was moved aside and the replacement never appeared, recovery restores the original from the backup.
- If a replacement appeared, recovery checks its inode and SHA-256 against the journal before removing the backup.
- If apply detects a source edit before moving the original, it records `skipped_changed`. Recovery of an interrupted discard checks and removes only the reservation it created beside the source.
- If the current path or backup conflicts with the journal, apply stops and preserves the files for inspection.

Use the run ID to locate `state/runs/<run-id>/journal.jsonl` and `files.jsonl` under the config directory. If the run reports unresolved recovery, preserve the original, replacement, backup and journal before attempting a manual repair.

Successful installation removes the old bytes after the verified replacement and its directory are synced. Recovery covers interrupted installs. Restoring a prior completed version requires your own backup.

## Lock contention

Exit `8` means the kernel lock is held. `status` can show the holder PID and start time. Wait for that run to complete or interrupt it deliberately. The kernel releases the lock when the process exits. The lock file stays on disk and must not be deleted.

## Related references

[State layout](state.md), [CLI and exit codes](cli.md), [safety criteria](safety.md).
