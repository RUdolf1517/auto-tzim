# Configuration reference

> **Status: specification, no implementation.** Every field below is contracted; no parser exists yet.
> Related: [architecture](architecture.md) · [safety](safety.md) · [cli](cli.md) · [state](state.md)

Configuration is one TOML file. There are no environment-variable overrides of policy: the only environment variable
the program honours is `AUTO_TZIM_HOME`, which relocates *all* files (config, state, logs) at once, so that a test
cannot accidentally touch a user's state.

## 1. Location and permissions

| Platform | Config | State and logs |
| --- | --- | --- |
| macOS | `~/Library/Application Support/auto-tzim/config.toml` | `~/Library/Application Support/auto-tzim/state/` |
| Linux | `${XDG_CONFIG_HOME:-~/.config}/auto-tzim/config.toml` | `${XDG_STATE_HOME:-~/.local/state}/auto-tzim/` |
| any (tests) | `$AUTO_TZIM_HOME/config.toml` | `$AUTO_TZIM_HOME/state/` |

Directories are created `0700` where the platform supports it, the config, the state files and the log files
`0600`. The file is written to a temporary name in the same directory, flushed, `fsync`ed, renamed over the original,
and the directory is `fsync`ed. A config that fails to parse is **never** overwritten or "repaired": commands fail
with exit `2` and a message naming the problem.

## 2. Top-level fields

| Field | Type | Default | Rules |
| --- | --- | --- | --- |
| `schema` | integer | required | must be `1`; any other value is a validation error, not a migration |
| `[installation]` | table | required | see §3 |
| `[[folder]]` | array of tables | `[]` | zero folders is valid: the program then does nothing |

**Unknown fields are errors.** A typo such as `recurse = true` must not be silently ignored, because the user would
then believe a rule is active while it is not. The error names the field and the accepted one it resembles, for
example: `unknown field "folder[0].recurse": did you mean "recursive"?`.

## 3. `[installation]`

| Field | Type | Default | Rules |
| --- | --- | --- | --- |
| `tzim_path` | string | `""` | empty means "find `tzim` on `PATH`", resolved at run time. A non-empty value must be **absolute, an existing regular file and executable**, otherwise `config validate` fails with `tzim_path_missing` / `tzim_path_not_executable` ([D-54](manager/DECISIONS.md)) |
| `mode` | enum | `confirm` | `confirm` \| `auto` (D-29). `confirm` shows a proposal and installs only on approval; `auto` installs without asking. `--auto` / `--mode` on the command line overrides it per run. The **default** value is `confirm` — destruction by default is not a convenience — but an explicit `mode = "auto"` in the file is valid: the user said so ([D-54](manager/DECISIONS.md)) |
| `update_policy` | enum | `notify` | reserved: the key is accepted and has no effect in v0.1, because there is no `update-check` command (D-28). `scheduled` is rejected with a message saying so |
| `allowed_major_versions` | array of integers | `[0]` | reserved with `update_policy` and used only once `update-check` exists in v0.2 (D-28); the key is accepted and validated now so a config file does not have to change later |
| `state_retention_days` | integer | `90` | Age at which an approved apply can prune saved plans and finalized history. Set to `0` to keep these records indefinitely. Recovery records that are still needed are kept. |

## 4. `[[folder]]`

Every field is listed; nothing is implicit.

| Field | Type | Default | Rules |
| --- | --- | --- | --- |
| `name` | string | the folder's basename at add time | **the folder's identifier**, and the only handle any command takes ([D-43](manager/DECISIONS.md)). 1–120 characters after trimming, no control characters, no leading or trailing space. Must be unique — compared case-insensitively, stored as typed. `folder edit OLD --name NEW` renames; see §7 |
| `root` | string | required | absolute, existing directory; canonicalised; must not be `/`, `$HOME` itself, or a system directory; must not contain `AUTO_TZIM_HOME` (D-08) |
| `enabled` | bool | `true` | a disabled folder is not scanned and not run |
| `recursive` | bool | **`true`** | `true` (default) walks subfolders; `false` means the top level only ([D-58](manager/DECISIONS.md)). The summary states which one applied, and how many directories were walked |
| `include_hidden` | bool | `false` | hidden files and directories; `.tzim-*.tmp` stays excluded even when this is `true` (R-14) |
| `cross_filesystems` | bool | `false` | whether discovery may cross a mount point; `false` refuses and records the boundary |
| `follow_symlinks` | bool | `false` | **immutable in v0.1**: any value other than `false` is rejected, because the walk is `lstat`-based by design |
| `allow_hard_links` | bool | `false` | `false` means `st_nlink > 1` is `hardlink_skip`; `true` is reserved and rejected in v0.1 until a verified sibling-safety contract exists |
| `allow_cloud_sync` | bool | `false` | `false` rejects a root matching a known sync root; the check is best-effort and documented as such |
| `formats` | array of strings | `[]` | `[]` means **omit `--formats`** and let the installed `tzim` decide (D-11); the default set is neither reconstructed nor displayed (charter §6-18). Otherwise an allowlist over `png`, `gzip`, `zip`, `ico`, `jpeg`, `tiff`, `zlib`, matched **by file extension, never by reading the file**, with the table fixed in [D-62](manager/DECISIONS.md); a file that does not match is `skipped_policy` `format_not_selected` |
| `transforms` | array of strings | `[]` | **must be empty in the MVP** (charter §6-11, D-05): any value is a validation error with the reason. `formats` is not consent to a structural transformation |
| `exclude_globs` | array of strings | `[".git/**", ".hg/**", ".svn/**"]` | matched against the POSIX relative path as bytes: `*` any bytes except `/`, `**` any bytes including `/`, `?` one byte except `/`, everything else literal — no `[...]` classes, no escapes, no braces, no negation ([D-63](manager/DECISIONS.md)). An empty pattern is a validation error |
| `min_file_age_seconds` | integer | `60` | 0–86400; a file younger than this is `skipped_unstable` |
| `jobs` | integer | `1` | v0.1 accepts only `1`; any other value is rejected with a message that parallel files are a later stage |
| `min_free_bytes` | integer | `268435456` | checked before the run starts; below it the run refuses with exit `6` ([D-03](manager/DECISIONS.md), AC-11) — the code is no longer pending |
| `timeout_seconds` | integer | `900` | per file, 1–21600 (D-10) |
| `[folder.schedule]` | table | — | v0.2; **rejected in v0.1** with a message rather than silently ignored. It describes a *daemon*, which v0.1 does not have; the cooldown that does exist is the `--time` flag on the command line ([D-47](manager/DECISIONS.md)) |
| `[folder.schedule].enabled` | bool | `false` | manual-only default |
| `[folder.schedule].interval_minutes` | integer | `60` | — |

## 5. What validation refuses, with the reason

Two of the rows below are **environment** checks and the rest are **structure** checks ([D-56](manager/DECISIONS.md)).
Structure is checked on every load and every save; environment — the root exists, is a directory, is not a symlink; a
tzim_path exists and is executable — is checked by `config validate`, by `folder add`, and at run time. A folder on an
unplugged disk therefore keeps its profile usable: list, edit, disable and remove all work, and `config validate` is the
command that reports `root_missing`.

| Input | Result | Why |
| --- | --- | --- |
| `root = "/"`, `"$HOME"`, `"/usr"`, `"/etc"`, `"/System"`, `"/var"`, `"/bin"`, `"/sbin"`, platform analogues | error `forbidden_root` | the allowlist must be narrow; a whole home directory is the classic "it optimized everything" report |
| `root = ""`, `"."`, `"../photos"`, a relative path | error `root_not_absolute` | the plan must not depend on the working directory |
| a root that is a file, a symlink, or missing — **environment** | error `root_not_a_directory` / `root_is_symlink` / `root_missing` | canonicalisation must not launder a link |
| a root containing `AUTO_TZIM_HOME`, or inside it | error `state_inside_root` | the program must not plan its own state directory or logs (D-08) |
| a known cloud-sync root without `allow_cloud_sync = true` | error `cloud_sync_root` | conflicts with a sync client are silent data races |
| a NUL byte, a control character, a duplicate `name`, a duplicate `root` | error `duplicate_name` / `duplicate_root` | ambiguity is not a feature: two folders that print the same cannot be told apart by the user typing a command |
| `follow_symlinks = true`, `allow_hard_links = true`, `jobs > 1`, `[folder.schedule]` | error `not_in_v01` | each names the reason and the stage that will look at it again |
| `transforms = [...]` | error `transforms_forbidden` | charter §6-11: confirmation-required transformations do not run in the MVP. The field exists so the opt-in has a home; it must be empty (D-05) |

## 6. A complete example

```toml
schema = 1

[installation]
tzim_path = ""                 # find `tzim` on PATH
mode = "confirm"
allowed_major_versions = [0]

[[folder]]
name = "Project images"
root = "/Users/example/Pictures/project"
enabled = true
recursive = true
include_hidden = false
cross_filesystems = false
follow_symlinks = false
allow_hard_links = false
allow_cloud_sync = false
formats = []
transforms = []
exclude_globs = [".git/**", ".hg/**", ".svn/**"]
min_file_age_seconds = 60
jobs = 1
min_free_bytes = 268435456
timeout_seconds = 900
```

A folder added with `auto-tzim folder add ~/Pictures/project` produces the same block with `name = "project"` — the
basename, unless `--name` says otherwise — and **does not process anything**: adding a folder arms a plan, nothing more.

## 7. Editing rules

- `folder edit` takes the same fields as `folder add`; every change is validated before it is written, and an invalid
  change leaves the file byte-identical (AC-7).
- **Renaming is an edit**, `folder edit OLD --name NEW`. The profile is rewritten and nothing else changes; history rows
  already written keep the name the folder had when they were written, because a name is a label, not a key into the
  past ([D-43](manager/DECISIONS.md)). Renaming to a name another folder holds is `duplicate_name`.
- Removing a folder removes its profile and its cached eligibility records. It never deletes, moves or modifies a
  user file, and it never rewrites history that already happened.
- Disabling a folder keeps its history and its cache; enabling it again does not re-process files whose identity and
  policy are unchanged (D-06).
- The file may be edited by hand: the schema is the contract, and the program will not "helpfully" reorder or
  reformat it beyond the block it changed.
