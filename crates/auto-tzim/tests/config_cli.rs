use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

static SANDBOX_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

struct Sandbox {
    root: PathBuf,
}
impl Sandbox {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "auto-tzim-test-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            SANDBOX_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir_all(root.join("home")).unwrap();
        Self { root }
    }
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_auto-tzim"))
            .env("HOME", self.root.join("home"))
            .env("AUTO_TZIM_HOME", self.root.join("config"))
            .env("AT04_LOG", self.root.join("tzim-calls"))
            .args(args)
            .output()
            .unwrap()
    }
    fn run_scenario(&self, args: &[&str], vars: &[(&str, &str)]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_auto-tzim"));
        command
            .env("HOME", self.root.join("home"))
            .env("AUTO_TZIM_HOME", self.root.join("config"))
            .env("AT04_LOG", self.root.join("tzim-calls"));
        for key in [
            "AT04_VERSION",
            "AT04_CAPABILITIES",
            "AT04_FAIL_FLAG",
            "AT04_DELAY_MS",
            "AT04_STDIN_CHECK",
            "AT04_STDOUT_SIZE",
            "AT04_STDERR_SIZE",
        ] {
            command.env_remove(key);
        }
        command
            .envs(vars.iter().copied())
            .args(args)
            .output()
            .unwrap()
    }
    fn fake_tzim(&self) -> PathBuf {
        static FAKE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        FAKE.get_or_init(|| {
            let output =
                std::env::temp_dir().join(format!("auto-tzim-fake-{}", std::process::id()));
            let source =
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../auto-tzim-harness/src/main.rs");
            let result = Command::new("rustc")
                .args(["--edition", "2021"])
                .arg(source)
                .arg("-o")
                .arg(&output)
                .output()
                .expect("build fake");
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            output
        })
        .clone()
    }
    fn configure_tzim(&self) {
        fs::create_dir_all(self.root.join("config")).unwrap();
        let existing = fs::read_to_string(self.config())
            .unwrap_or_else(|_| "schema=1\n[installation]\n".into());
        let line = format!("tzim_path = {:?}", self.fake_tzim().to_str().unwrap());
        let content = if existing.contains("tzim_path = ") {
            existing
                .lines()
                .map(|s| {
                    if s.starts_with("tzim_path = ") {
                        line.as_str()
                    } else {
                        s
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            existing.replacen("[installation]", &format!("[installation]\n{line}"), 1)
        };
        fs::write(self.config(), content).unwrap();
    }
    fn config(&self) -> PathBuf {
        self.root.join("config/config.toml")
    }
    fn folder(&self, name: &str) -> PathBuf {
        let path = self.root.join(name);
        fs::create_dir_all(&path).unwrap();
        path
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn three_errors_are_reported_and_suggested() {
    let s = Sandbox::new();
    fs::create_dir_all(s.root.join("config")).unwrap();
    fs::write(s.config(), "schema=1\n[installation]\n[[folder]]\nname='x'\nroot='/x'\nrecurse=true\nenabled=1\njobs=2\n").unwrap();
    let out = s.run(&["config", "validate"]);
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8(out.stderr).unwrap();
    for text in ["folder[0].recurse", "recursive", "enabled", "jobs"] {
        assert!(err.contains(text), "{err}");
    }
    let folder = s.folder("valid");
    fs::write(
        s.config(),
        format!(
            "schema=1\n[installation]\n[[folder]]\nname='x'\nroot={:?}\njobs=2\n",
            folder.to_str().unwrap()
        ),
    )
    .unwrap();
    let out = s.run(&["config", "validate"]);
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8(out.stderr).unwrap();
    assert_eq!(err.lines().count(), 1, "{err}");
    assert!(err.contains("jobs"));
}

#[test]
fn rejected_edit_does_not_write_and_corrupt_is_preserved() {
    let s = Sandbox::new();
    let folder = s.folder("photos");
    assert!(s
        .run(&["folder", "add", folder.to_str().unwrap()])
        .status
        .success());
    let before = fs::read(s.config()).unwrap();
    let out = s.run(&["folder", "edit", "photos", "--name", ""]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(fs::read(s.config()).unwrap(), before);
    fs::write(s.config(), "invalid [[[\n").unwrap();
    let before = fs::read(s.config()).unwrap();
    let out = s.run(&["folder", "remove", "photos"]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(fs::read(s.config()).unwrap(), before);
}

#[test]
fn containment_and_atomic_batch() {
    let s = Sandbox::new();
    let folder = s.folder("photos");
    let inside = s.folder("config/inside");
    let result = s.run(&[
        "folder",
        "add",
        folder.to_str().unwrap(),
        inside.to_str().unwrap(),
    ]);
    assert_eq!(result.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&result.stderr).contains("state_inside_root"));
    assert!(!s.config().exists());
}

#[test]
fn remove_never_touches_user_files() {
    let s = Sandbox::new();
    let folder = s.folder("photos");
    fs::write(folder.join("image"), b"user content").unwrap();
    assert!(s
        .run(&["folder", "add", folder.to_str().unwrap()])
        .status
        .success());
    assert!(s.run(&["folder", "remove", "photos"]).status.success());
    assert_eq!(fs::read(folder.join("image")).unwrap(), b"user content");
}

#[cfg(unix)]
#[test]
fn permissions_are_private_under_umask_zero() {
    use std::os::unix::fs::PermissionsExt;
    let s = Sandbox::new();
    let folder = s.folder("photos");
    let out = Command::new("sh")
        .args([
            "-c",
            "umask 000; exec \"$1\" folder add \"$2\"",
            "test",
            env!("CARGO_BIN_EXE_auto-tzim"),
        ])
        .arg(&folder)
        .env("HOME", s.root.join("home"))
        .env("AUTO_TZIM_HOME", s.root.join("config"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        fs::metadata(s.config()).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        fs::metadata(s.root.join("config"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
}

#[test]
fn names_are_case_insensitive_and_cloud_roots_rejected() {
    let s = Sandbox::new();
    let first = s.folder("photos");
    let second = s.folder("other");
    assert!(s
        .run(&["folder", "add", first.to_str().unwrap()])
        .status
        .success());
    assert!(s.run(&["folder", "show", "PHOTOS"]).status.success());
    let out = s.run(&[
        "folder",
        "add",
        second.to_str().unwrap(),
        "--name",
        "PHOTOS",
    ]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("duplicate_name"));
    let cloud = s.folder("home/Dropbox/images");
    let out = s.run(&["folder", "add", cloud.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("cloud_sync_root"));
}

#[test]
fn edit_keeps_other_profile_bytes_and_supports_rename() {
    let s = Sandbox::new();
    let a = s.folder("alpha");
    let b = s.folder("beta");
    assert!(s
        .run(&["folder", "add", a.to_str().unwrap(), b.to_str().unwrap()])
        .status
        .success());
    let before = fs::read_to_string(s.config()).unwrap();
    let beta = before.split("[[folder]]").nth(2).unwrap().to_owned();
    let out = s.run(&["folder", "edit", "alpha", "--name", "changed"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let after = fs::read_to_string(s.config()).unwrap();
    assert_eq!(after.split("[[folder]]").nth(2).unwrap(), beta);
    assert!(s.run(&["folder", "show", "changed"]).status.success());
    assert_eq!(s.run(&["folder", "show", "alpha"]).status.code(), Some(2));
}

#[cfg(unix)]
#[test]
fn root_symlinks_are_not_laundered_by_a_trailing_slash() {
    use std::os::unix::fs::symlink;
    let s = Sandbox::new();
    let real = s.folder("real");
    let link = s.root.join("link");
    symlink(real, &link).unwrap();
    let root = format!("{}/", link.display());
    let out = s.run(&["folder", "add", &root]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("root_is_symlink"));
}

#[test]
fn configuration_refusal_matrix() {
    use std::os::unix::fs::symlink;
    let s = Sandbox::new();
    let file = s.root.join("file");
    fs::write(&file, "data").unwrap();
    let actual = s.folder("real");
    let link = s.root.join("link");
    symlink(&actual, &link).unwrap();
    let state_child = s.folder("config/inside");
    let home = s.root.join("home");
    for (value, reason) in [
        ("".to_string(), "root_not_absolute"),
        (".".to_string(), "root_not_absolute"),
        ("relative".to_string(), "root_not_absolute"),
        ("/".to_string(), "forbidden_root"),
        (home.to_string_lossy().into_owned(), "forbidden_root"),
        (file.to_string_lossy().into_owned(), "root_not_a_directory"),
        (link.to_string_lossy().into_owned(), "root_is_symlink"),
        (
            state_child.to_string_lossy().into_owned(),
            "state_inside_root",
        ),
        (s.root.to_string_lossy().into_owned(), "state_inside_root"),
        (
            s.root.join("missing").to_string_lossy().into_owned(),
            "root_missing",
        ),
    ] {
        let output = s.run(&["folder", "add", &value]);
        assert_eq!(output.status.code(), Some(2), "{value}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(reason),
            "{value}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(!s.config().exists());
    }
}

#[test]
fn reserved_values_are_rejected_and_inert_settings_accepted() {
    let s = Sandbox::new();
    let folder = s.folder("photos");
    fs::create_dir_all(s.root.join("config")).unwrap();
    let base = format!("schema = 1\n[installation]\nupdate_policy = 'notify'\nallowed_major_versions = [0]\n[[folder]]\nname = 'photos'\nroot = {:?}\n", folder.to_str().unwrap());
    for (field, reason) in [
        ("follow_symlinks = true\n", "not_in_v01"),
        ("allow_hard_links = true\n", "not_in_v01"),
        ("jobs = 2\n", "not_in_v01"),
        ("[folder.schedule]\nenabled = true\n", "not_in_v01"),
        ("transforms = ['fits-tile']\n", "transforms_forbidden"),
    ] {
        fs::write(s.config(), format!("{base}{field}")).unwrap();
        let out = s.run(&["config", "validate"]);
        assert_eq!(out.status.code(), Some(2), "{field}");
        assert!(String::from_utf8_lossy(&out.stderr).contains(reason));
    }
    fs::write(s.config(), format!("{base}transforms = []\n")).unwrap();
    assert!(s.run(&["config", "validate"]).status.success());
}

#[test]
fn killed_edits_never_leave_a_partial_config() {
    use std::{thread, time::Duration};
    let s = Sandbox::new();
    let folder = s.folder("photos");
    assert!(s
        .run(&["folder", "add", folder.to_str().unwrap()])
        .status
        .success());
    let old = fs::read(s.config()).unwrap();
    assert!(s.run(&["folder", "disable", "photos"]).status.success());
    let new = fs::read(s.config()).unwrap();
    assert_ne!(old, new);
    for i in 0..20 {
        fs::write(s.config(), &old).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_auto-tzim"))
            .env("HOME", s.root.join("home"))
            .env("AUTO_TZIM_HOME", s.root.join("config"))
            .args(["folder", "disable", "photos"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        thread::sleep(Duration::from_micros(((i * 541) % 3000) as u64));
        let _ = child.kill();
        let _ = child.wait();
        let actual = fs::read(s.config()).unwrap();
        assert!(
            actual == old || actual == new,
            "unexpected truncated config"
        );
        assert!(s.run(&["config", "validate"]).status.success());
    }
}

// Compare complete trees (including file bytes), not just their immediate children.
fn tree_snapshot(root: &std::path::Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn walk(root: &std::path::Path, current: &std::path::Path, rows: &mut Vec<(PathBuf, Vec<u8>)>) {
        for entry in fs::read_dir(current).unwrap() {
            let path = entry.unwrap().path();
            let relative = path.strip_prefix(root).unwrap().to_path_buf();
            let kind = fs::symlink_metadata(&path).unwrap().file_type();
            if kind.is_dir() {
                rows.push((relative, b"directory".to_vec()));
                walk(root, &path, rows);
            } else if kind.is_file() {
                rows.push((relative, fs::read(path).unwrap()));
            } else {
                panic!("unexpected entry in isolation test: {}", path.display());
            }
        }
    }
    let mut rows = Vec::new();
    walk(root, root, &mut rows);
    rows.sort();
    rows
}

#[test]
fn override_keeps_home_and_xdg_untouched() {
    let s = Sandbox::new();
    let folder = s.folder("photos");
    let xdg = s.root.join("xdg");
    let state = s.root.join("xdg-state");
    fs::create_dir_all(&xdg).unwrap();
    fs::create_dir_all(&state).unwrap();
    let home = s.root.join("home");
    for root in [&home, &xdg, &state] {
        fs::create_dir_all(root.join("sentinel/nested")).unwrap();
        fs::write(root.join("sentinel/nested/keep"), b"unchanged").unwrap();
    }
    let before_home = tree_snapshot(&home);
    let before_xdg = tree_snapshot(&xdg);
    let before_state = tree_snapshot(&state);
    let out = Command::new(env!("CARGO_BIN_EXE_auto-tzim"))
        .env("HOME", s.root.join("home"))
        .env("XDG_CONFIG_HOME", &xdg)
        .env("XDG_STATE_HOME", &state)
        .env("AUTO_TZIM_HOME", s.root.join("config"))
        .arg("folder")
        .arg("add")
        .arg(folder)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(before_home, tree_snapshot(&home));
    assert_eq!(before_xdg, tree_snapshot(&xdg));
    assert_eq!(before_state, tree_snapshot(&state));
    assert!(s.config().exists());
}

#[test]
fn add_to_explicit_empty_profile_array() {
    let s = Sandbox::new();
    let folder = s.folder("photos");
    fs::create_dir_all(s.root.join("config")).unwrap();
    fs::write(
        s.config(),
        "schema = 1\nfolder = [] # keep this comment\n[installation]\n",
    )
    .unwrap();
    let out = s.run(&["folder", "add", folder.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(s.run(&["config", "validate"]).status.success());
    assert!(fs::read_to_string(s.config())
        .unwrap()
        .contains("# keep this comment"));
}

#[test]
fn edit_preserves_multiline_string_in_another_profile() {
    let sandbox = Sandbox::new();
    let first = sandbox.folder("first");
    let second = sandbox.folder("second");
    fs::create_dir_all(sandbox.root.join("config")).unwrap();
    let original = format!(
        "schema = 1\n[installation]\n\n[[folder]]\nname = 'first'\nroot = {:?}\nexclude_globs = [\"\"\"line one\n[[folder]]\nline three\"\"\"]\n# retain this comment\n\n[[folder]]\nname = 'second'\nroot = {:?}\n",
        first.to_str().unwrap(),
        second.to_str().unwrap()
    );
    fs::write(sandbox.config(), &original).unwrap();
    let result = sandbox.run(&["folder", "edit", "second", "--name", "renamed"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let actual = fs::read_to_string(sandbox.config()).unwrap();
    assert!(
        actual.contains(
            "exclude_globs = [\"\"\"line one\n[[folder]]\nline three\"\"\"]\n# retain this comment"
        ),
        "{actual}"
    );
    assert!(sandbox.run(&["config", "validate"]).status.success());
}

#[test]
fn edit_does_not_destroy_installation_after_folder() {
    let sandbox = Sandbox::new();
    let folder = sandbox.folder("photos");
    fs::create_dir_all(sandbox.root.join("config")).unwrap();
    let original = format!(
        "schema = 1\n[[folder]]\nname = 'photos'\nroot = {:?}\n[installation]\nupdate_policy = 'notify'\n",
        folder.to_str().unwrap()
    );
    fs::write(sandbox.config(), &original).unwrap();
    let result = sandbox.run(&["folder", "edit", "photos", "--name", "renamed"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let text = fs::read_to_string(sandbox.config()).unwrap();
    assert!(text.contains("[installation]\nupdate_policy = 'notify'\n"));
    assert!(sandbox.run(&["config", "validate"]).status.success());
}

#[test]
fn inline_folder_array_supports_edit_remove_and_add() {
    let sandbox = Sandbox::new();
    let first = sandbox.folder("first");
    let second = sandbox.folder("second");
    let third = sandbox.folder("third");
    fs::create_dir_all(sandbox.root.join("config")).unwrap();
    fs::write(sandbox.config(), format!("schema = 1\nfolder = [{{ name = 'first', root = {:?} }}, {{ name = 'second', root = {:?} }}]\n[installation]\n", first.to_str().unwrap(), second.to_str().unwrap())).unwrap();
    for args in [
        vec!["folder", "edit", "first", "--name", "renamed"],
        vec!["folder", "remove", "second"],
        vec!["folder", "add", third.to_str().unwrap()],
    ] {
        let result = sandbox.run(&args);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(sandbox.run(&["config", "validate"]).status.success());
    }
    assert!(sandbox.run(&["folder", "show", "renamed"]).status.success());
    assert!(sandbox.run(&["folder", "show", "third"]).status.success());
    assert_eq!(
        sandbox.run(&["folder", "show", "second"]).status.code(),
        Some(2)
    );
}

#[test]
fn stale_temporary_file_is_never_loaded_as_configuration() {
    let sandbox = Sandbox::new();
    let folder = sandbox.folder("photos");
    fs::create_dir_all(sandbox.root.join("config")).unwrap();
    fs::write(
        sandbox.root.join("config/.config.toml.1.0.tmp"),
        b"corrupt temporary data",
    )
    .unwrap();
    let result = sandbox.run(&["folder", "add", folder.to_str().unwrap()]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(sandbox.run(&["config", "validate"]).status.success());
    assert!(sandbox.run(&["folder", "show", "photos"]).status.success());
}

#[test]
fn quoted_toml_headers_are_preserved_during_edit() {
    let sandbox = Sandbox::new();
    let folder = sandbox.folder("photos");
    fs::create_dir_all(sandbox.root.join("config")).unwrap();
    let original = format!(
        "schema = 1\n[[\"fol\\u0064er\"]] # folder\nname = 'photos'\nroot = {:?}\n[\"installation\"] # installation\nupdate_policy = 'notify'\n",
        folder.to_str().unwrap()
    );
    fs::write(sandbox.config(), &original).unwrap();
    let result = sandbox.run(&["folder", "edit", "photos", "--name", "renamed"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let result = fs::read_to_string(sandbox.config()).unwrap();
    assert!(result.contains("[\"installation\"] # installation\nupdate_policy = 'notify'"));
    assert!(sandbox.run(&["config", "validate"]).status.success());
}

#[test]
fn non_utf8_directory_name_does_not_panic() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    let sandbox = Sandbox::new();
    let path = sandbox
        .root
        .join(OsString::from_vec(b"non-utf8-\xff".to_vec()));
    if let Err(error) = fs::create_dir(&path) {
        // APFS rejects invalid UTF-8 names with EILSEQ; still exercise the
        // CLI with the same non-UTF-8 argument, even if it cannot exist there.
        if !cfg!(target_os = "macos") || error.raw_os_error() != Some(92) {
            panic!("creating non-UTF-8 test directory: {error}");
        }
        eprintln!("macOS: non-UTF-8 directory creation skipped because APFS rejected the bytes: {error}; missing-path CLI still tested");
    }
    let output = Command::new(env!("CARGO_BIN_EXE_auto-tzim"))
        .env("HOME", sandbox.root.join("home"))
        .env("AUTO_TZIM_HOME", sandbox.root.join("config"))
        .args(["folder", "add"])
        .arg(&path)
        .args(["--name", "safe-name"])
        .output()
        .unwrap();
    assert!(!String::from_utf8_lossy(&output.stderr).contains("panicked"));
    assert!(output.status.success() || output.status.code() == Some(2));
    if !output.status.success() {
        assert!(!sandbox.config().exists());
    }
}

#[test]
fn lock_holder_process() {
    let Some(root) = std::env::var_os("AT02_LOCK_HOLDER") else {
        return;
    };
    let root = PathBuf::from(root);
    let _guard =
        auto_tzim_core::config::acquire_lock_file(&root.join("locks/config.lock")).unwrap();
    fs::write(root.join("holder-ready"), std::process::id().to_string()).unwrap();
    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

fn wait_for_file(path: &std::path::Path) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while !path.exists() {
        assert!(
            std::time::Instant::now() < deadline,
            "timed out waiting for {}",
            path.display()
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn lock_contention_reports_pid_and_sigkill_releases_kernel_lock() {
    let sandbox = Sandbox::new();
    let base = sandbox.root.join("config");
    let folder = sandbox.folder("photos");
    assert!(sandbox
        .run(&["folder", "add", folder.to_str().unwrap()])
        .status
        .success());
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "lock_holder_process", "--nocapture"])
        .env("AT02_LOCK_HOLDER", &base)
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    wait_for_file(&base.join("holder-ready"));
    let holder_pid = child.id().to_string();
    let blocked = sandbox.run(&["folder", "disable", "photos"]);
    assert!(sandbox.run(&["config", "validate"]).status.success());
    assert!(sandbox.run(&["folder", "list"]).status.success());
    assert!(sandbox.run(&["folder", "show", "photos"]).status.success());
    assert_eq!(blocked.status.code(), Some(8));
    assert!(String::from_utf8_lossy(&blocked.stderr).contains(&holder_pid));
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(base.join("locks/config.lock").exists());
    let after = sandbox.run(&["folder", "disable", "photos"]);
    assert!(
        after.status.success(),
        "{}",
        String::from_utf8_lossy(&after.stderr)
    );
    assert!(base.join("locks/config.lock").exists());
}

#[test]
fn lock_counter_worker() {
    let Some(root) = std::env::var_os("AT02_COUNTER_WORKER") else {
        return;
    };
    let root = PathBuf::from(root);
    for _ in 0..50 {
        let guard = loop {
            match auto_tzim_core::config::acquire_lock_file(&root.join("locks/config.lock")) {
                Ok(guard) => break guard,
                Err(auto_tzim_core::config::ConfigError::Locked(_)) => std::thread::yield_now(),
                Err(error) => panic!("lock failed: {error}"),
            }
        };
        let counter = root.join("counter");
        let previous: u32 = fs::read_to_string(&counter).unwrap().parse().unwrap();
        std::thread::yield_now();
        fs::write(counter, (previous + 1).to_string()).unwrap();
        drop(guard);
    }
}

#[test]
fn two_processes_serialize_100_counter_updates() {
    let sandbox = Sandbox::new();
    fs::write(sandbox.root.join("counter"), "0").unwrap();
    let start = || {
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "lock_counter_worker", "--nocapture"])
            .env("AT02_COUNTER_WORKER", &sandbox.root)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap()
    };
    let mut a = start();
    let mut b = start();
    assert!(a.wait().unwrap().success());
    assert!(b.wait().unwrap().success());
    assert_eq!(
        fs::read_to_string(sandbox.root.join("counter")).unwrap(),
        "100"
    );
}

#[test]
fn successful_write_cleans_stale_temps_but_failed_write_does_not() {
    let sandbox = Sandbox::new();
    let folder = sandbox.folder("photos");
    fs::create_dir_all(sandbox.root.join("config")).unwrap();
    let stale = sandbox.root.join("config/.config.toml.1.0.tmp");
    let unrelated = sandbox.root.join("config/.config.toml.not-ours.tmp");
    fs::write(&stale, b"stale").unwrap();
    fs::write(&unrelated, b"keep").unwrap();
    fs::write(sandbox.config(), b"broken [[[").unwrap();
    assert_eq!(
        sandbox
            .run(&["folder", "add", folder.to_str().unwrap()])
            .status
            .code(),
        Some(2)
    );
    assert!(stale.exists());
    fs::remove_file(sandbox.config()).unwrap();
    let result = sandbox.run(&["folder", "add", folder.to_str().unwrap()]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(!stale.exists());
    assert_eq!(fs::read(unrelated).unwrap(), b"keep");
}

#[test]
fn unlocked_leftover_lock_file_is_reused() {
    use std::os::unix::fs::PermissionsExt;
    let sandbox = Sandbox::new();
    let path = sandbox.root.join("config/locks/config.lock");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, b"{\"pid\": 999999, \"host\": \"dead\"}").unwrap();
    let folder = sandbox.folder("photos");
    let result = sandbox.run(&["folder", "add", folder.to_str().unwrap()]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(path.exists());
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let metadata = fs::read_to_string(&path).unwrap();
    assert!(metadata.contains("\"pid\":"));
    assert!(metadata.contains("\"started_at\":"));
    assert!(!metadata.contains("\"start_time\":"));
}

#[test]
fn lock_path_symlink_is_refused_without_touching_target() {
    use std::os::unix::fs::symlink;
    let sandbox = Sandbox::new();
    let target = sandbox.root.join("do-not-touch");
    fs::write(&target, b"safe").unwrap();
    let lock = sandbox.root.join("config/locks/config.lock");
    fs::create_dir_all(lock.parent().unwrap()).unwrap();
    symlink(&target, &lock).unwrap();
    let folder = sandbox.folder("photos");
    let result = sandbox.run(&["folder", "add", folder.to_str().unwrap()]);
    assert_eq!(result.status.code(), Some(2));
    assert_eq!(fs::read(target).unwrap(), b"safe");
}

#[test]
fn every_config_command_preserves_corrupt_bytes() {
    let s = Sandbox::new();
    let folder = s.folder("candidate");
    fs::create_dir_all(s.root.join("config")).unwrap();
    let corrupt = b"invalid [[[\n";
    fs::write(s.config(), corrupt).unwrap();
    let path = folder.to_str().unwrap();
    let commands: &[&[&str]] = &[
        &["config", "validate"],
        &["folder", "add", path],
        &["folder", "list"],
        &["folder", "show", "candidate"],
        &["folder", "edit", "candidate", "--name", "new"],
        &["folder", "enable", "candidate"],
        &["folder", "disable", "candidate"],
        &["folder", "remove", "candidate"],
    ];
    for args in commands {
        let output = s.run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(!output.stderr.is_empty(), "{args:?}");
        assert_eq!(fs::read(s.config()).unwrap(), corrupt, "{args:?}");
    }
}

#[test]
fn name_identity_duplicates_rename_and_listing_are_stable() {
    let s = Sandbox::new();
    let first = s.folder("project");
    let other = s.folder("other");
    let path = first.to_str().unwrap();
    assert!(s.run(&["folder", "add", path]).status.success());
    let duplicate_root = s.run(&["folder", "add", path]);
    assert_eq!(duplicate_root.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&duplicate_root.stderr).contains("duplicate_root"));
    let duplicate_name = s.run(&[
        "folder",
        "add",
        other.to_str().unwrap(),
        "--name",
        "Project",
    ]);
    assert_eq!(duplicate_name.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&duplicate_name.stderr).contains("duplicate_name"));
    let lower = s.run(&["folder", "show", "project"]);
    let upper = s.run(&["folder", "show", "Project"]);
    assert!(lower.status.success() && upper.status.success());
    assert_eq!(lower.stdout, upper.stdout);
    let first_list = s.run(&["folder", "list"]);
    let second_list = s.run(&["folder", "list"]);
    assert!(first_list.status.success() && second_list.status.success());
    assert_eq!(first_list.stdout, second_list.stdout);
    assert!(s
        .run(&["folder", "edit", "project", "--name", "trips"])
        .status
        .success());
    let old = s.run(&["folder", "remove", "project"]);
    assert_eq!(old.status.code(), Some(2));
    assert!(s.run(&["folder", "show", "trips"]).status.success());
}

#[test]
fn read_only_commands_do_not_create_or_lock_state() {
    let s = Sandbox::new();
    assert!(!s.root.join("config").exists());
    for args in [
        &["config", "validate"][..],
        &["folder", "list"][..],
        &["folder", "show", "missing"][..],
    ] {
        let out = s.run(args);
        assert_eq!(
            out.status.code(),
            Some(if args[1] == "show" { 2 } else { 0 })
        );
        assert!(!s.root.join("config").exists(), "{args:?}");
    }
}

#[test]
fn mode_and_tzim_path_validation() {
    use std::os::unix::fs::PermissionsExt;
    let s = Sandbox::new();
    fs::create_dir_all(s.root.join("config")).unwrap();
    let validate = |mode: &str, executable: &str| {
        fs::write(
            s.config(),
            format!("schema=1\n[installation]\nmode={mode:?}\ntzim_path={executable:?}\n"),
        )
        .unwrap();
        s.run(&["config", "validate"])
    };
    assert!(validate("auto", "").status.success());
    let invalid = validate("sometimes", "");
    assert_eq!(invalid.status.code(), Some(2));
    let err = String::from_utf8_lossy(&invalid.stderr);
    assert!(err.contains("confirm") && err.contains("auto"));
    let missing = s.root.join("missing");
    let out = validate("confirm", missing.to_str().unwrap());
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("tzim_path_missing"));
    let out = validate("confirm", s.root.to_str().unwrap());
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("tzim_path_not_executable"));
    assert!(String::from_utf8_lossy(&out.stderr).contains("not a regular file"));
    let exe = s.root.join("tzim");
    fs::write(&exe, b"not actually invoked").unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o600)).unwrap();
    let out = validate("confirm", exe.to_str().unwrap());
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("tzim_path_not_executable"));
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(validate("auto", exe.to_str().unwrap()).status.success());
}

#[test]
fn cloud_override_flags_and_permission_repair() {
    use std::os::unix::fs::PermissionsExt;
    let s = Sandbox::new();
    let cloud = s.folder("home/Dropbox/photos");
    let path = cloud.to_str().unwrap();
    let refused = s.run(&["folder", "add", path]);
    assert_eq!(refused.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("cloud_sync_root"));
    assert!(s
        .run(&["folder", "add", path, "--allow-cloud-sync"])
        .status
        .success());
    fs::set_permissions(s.config(), fs::Permissions::from_mode(0o666)).unwrap();
    assert!(s
        .run(&["folder", "edit", "photos", "--allow-cloud-sync"])
        .status
        .success());
    assert_eq!(
        fs::metadata(s.config()).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let before = fs::read(s.config()).unwrap();
    let denied = s.run(&["folder", "edit", "photos", "--no-allow-cloud-sync"]);
    assert_eq!(denied.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&denied.stderr).contains("cloud_sync_root"));
    assert_eq!(fs::read(s.config()).unwrap(), before);
    let ordinary = s.folder("ordinary");
    assert!(s
        .run(&[
            "folder",
            "add",
            ordinary.to_str().unwrap(),
            "--allow-cloud-sync"
        ])
        .status
        .success());
    assert!(s
        .run(&["folder", "edit", "ordinary", "--no-allow-cloud-sync"])
        .status
        .success());
    assert!(s.run(&["folder", "show", "ordinary"]).status.success());
    let conflicting = s.run(&[
        "folder",
        "edit",
        "ordinary",
        "--allow-cloud-sync",
        "--no-allow-cloud-sync",
    ]);
    assert_eq!(conflicting.status.code(), Some(2));
}

#[test]
fn lock_diagnostics_omit_missing_host_and_include_set_host() {
    let s = Sandbox::new();
    let first = s.folder("first");
    let binary = env!("CARGO_BIN_EXE_auto-tzim");
    let mut command = Command::new(binary);
    let out = command
        .env("HOME", s.root.join("home"))
        .env("AUTO_TZIM_HOME", s.root.join("config"))
        .env_remove("HOSTNAME")
        .args(["folder", "add"])
        .arg(first)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let path = s.root.join("config/locks/config.lock");
    let metadata = fs::read_to_string(&path).unwrap();
    assert!(metadata.contains("\"started_at\":"));
    assert!(!metadata.contains("\"host\":"));
    assert!(!metadata.contains("unknown"));
    let second = s.folder("second");
    let out = Command::new(binary)
        .env("HOME", s.root.join("home"))
        .env("AUTO_TZIM_HOME", s.root.join("config"))
        .env("HOSTNAME", "test-host")
        .args(["folder", "add"])
        .arg(second)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let metadata = fs::read_to_string(path).unwrap();
    assert!(metadata.contains("\"host\":\"test-host\""));
}

#[test]
fn unavailable_resources_do_not_block_profile_management() {
    use std::os::unix::fs::PermissionsExt;
    let s = Sandbox::new();
    let root = s.folder("external");
    let exe = s.root.join("tzim");
    fs::write(&exe, b"test executable").unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(s
        .run(&["folder", "add", root.to_str().unwrap()])
        .status
        .success());
    let original = fs::read_to_string(s.config()).unwrap();
    assert!(original.contains("tzim_path = \"\""));
    let configured = original.replace(
        "tzim_path = \"\"",
        &format!("tzim_path = {:?}", exe.to_str().unwrap()),
    );
    fs::write(s.config(), configured).unwrap();
    assert!(s.run(&["config", "validate"]).status.success());
    fs::remove_dir(&root).unwrap();
    fs::remove_file(&exe).unwrap();

    let validation = s.run(&["config", "validate"]);
    assert_eq!(validation.status.code(), Some(2));
    let errors = String::from_utf8_lossy(&validation.stderr);
    assert!(
        errors.contains("root_missing") && errors.contains("tzim_path_missing"),
        "{errors}"
    );
    for args in [
        &["folder", "list"][..],
        &["folder", "show", "external"][..],
        &["folder", "disable", "external"][..],
        &["folder", "edit", "external", "--name", "renamed"][..],
        &["folder", "enable", "renamed"][..],
    ] {
        let out = s.run(args);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let other = s.folder("other");
    let out = s.run(&["folder", "add", other.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let missing_new = s.root.join("missing-new");
    let out = s.run(&["folder", "add", missing_new.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("root_missing"));
    let out = s.run(&["folder", "remove", "renamed"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn structural_validation_still_rejects_invalid_unavailable_profiles() {
    let s = Sandbox::new();
    fs::create_dir_all(s.root.join("config")).unwrap();
    let missing = s.root.join("not-mounted");
    let template = format!(
        "schema=1\n[installation]\n[[folder]]\nname='old'\nroot={:?}\n",
        missing.to_str().unwrap()
    );
    fs::write(
        s.config(),
        format!(
            "{template}[[folder]]\nname='new'\nroot={:?}\n",
            missing.to_str().unwrap()
        ),
    )
    .unwrap();
    let out = s.run(&["folder", "list"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("duplicate_root"));
    fs::write(
        s.config(),
        "schema=1\n[installation]\ntzim_path='relative'\n",
    )
    .unwrap();
    let out = s.run(&["folder", "list"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("must be absolute"));
}

#[test]
fn recursive_default_and_explicit_profile_override() {
    let sandbox = Sandbox::new();
    let first = sandbox.folder("first");
    let second = sandbox.folder("second");
    assert!(sandbox
        .run(&["folder", "add", first.to_str().unwrap()])
        .status
        .success());
    assert!(
        String::from_utf8_lossy(&sandbox.run(&["folder", "show", "first"]).stdout)
            .contains("recursive = true")
    );
    assert!(sandbox
        .run(&["folder", "add", second.to_str().unwrap(), "--no-recursive"])
        .status
        .success());
    assert!(
        String::from_utf8_lossy(&sandbox.run(&["folder", "show", "second"]).stdout)
            .contains("recursive = false")
    );
}

#[test]
fn scan_invalid_batch_refuses_before_creating_state() {
    let s = Sandbox::new();
    let a = s.folder("a");
    let c = s.folder("c");
    let bad = s.root.join("missing");
    let out = s.run(&[
        "scan",
        a.to_str().unwrap(),
        bad.to_str().unwrap(),
        c.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("missing"));
    assert!(!s.root.join("config").exists());
    let link = s.root.join("alias");
    std::os::unix::fs::symlink(&a, &link).unwrap();
    let out = s.run(&[
        "scan",
        c.to_str().unwrap(),
        link.to_str().unwrap(),
        a.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("root_is_symlink"));
    assert!(!s.root.join("config").exists());
    let child = a.join("child");
    fs::create_dir(&child).unwrap();
    let out = s.run(&[a.to_str().unwrap(), child.to_str().unwrap(), "--dry-run"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("overlapping_roots"));
    assert!(!s.root.join("config").exists());
}

#[test]
fn invalid_batch_reports_second_root_even_when_first_cannot_be_read() {
    use std::os::unix::fs::PermissionsExt;
    let s = Sandbox::new();
    let first = s.folder("unreadable-root");
    let missing = s.root.join("not-present");
    fs::set_permissions(&first, fs::Permissions::from_mode(0o000)).unwrap();
    let out = s.run(&["scan", first.to_str().unwrap(), missing.to_str().unwrap()]);
    fs::set_permissions(&first, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("not-present"));
    assert!(!s.root.join("config").exists());
}

#[test]
fn valid_scan_publishes_two_immutable_plans_with_equal_hashes() {
    use std::time::Duration;
    let s = Sandbox::new();
    s.configure_tzim();
    let root = s.folder("pictures");
    let image = root.join("image.png");
    fs::write(&image, b"original").unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&image)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(120))
        .unwrap();
    let mut hashes = Vec::new();
    for invocation in 0..2 {
        let out = if invocation == 0 {
            s.run(&["scan", root.to_str().unwrap()])
        } else {
            s.run(&[root.to_str().unwrap(), "--dry-run"])
        };
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let output = String::from_utf8(out.stdout).unwrap();
        assert!(output.contains("planned \"image.png\""));
        hashes.push(
            output
                .lines()
                .find_map(|line| line.strip_prefix("plan hash: "))
                .unwrap()
                .to_owned(),
        );
    }
    assert_eq!(hashes[0], hashes[1]);
    assert_eq!(fs::read(&image).unwrap(), b"original");
    let files: Vec<_> = fs::read_dir(s.root.join("config/state/plans"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    assert_eq!(files.len(), 2);
    assert_ne!(files[0], files[1]);
    let first = fs::read_to_string(&files[0]).unwrap();
    let second = fs::read_to_string(&files[1]).unwrap();
    assert_ne!(first, second);
    for text in [first, second] {
        assert!(text.contains(&hashes[0]));
        assert!(text.contains("\"status\":\"planned\""));
        assert!(text.contains("\"argv\":[\"--\",\"image.png\"]"));
    }
}

#[test]
fn scan_direct_non_utf8_root_records_exact_bytes() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    let s = Sandbox::new();
    s.configure_tzim();
    let root = s.root.join(OsString::from_vec(b"raw-\xff".to_vec()));
    match fs::create_dir(&root) {
        Ok(()) => (),
        Err(error) if error.raw_os_error() == Some(92) => {
            eprintln!(
                "non-UTF-8 root skipped on {}: filesystem rejects the name: {error}",
                std::env::consts::OS
            );
            return;
        }
        Err(error) => panic!("fixture setup: {error}"),
    }
    let out = Command::new(env!("CARGO_BIN_EXE_auto-tzim"))
        .env("HOME", s.root.join("home"))
        .env("AUTO_TZIM_HOME", s.root.join("config"))
        .arg("scan")
        .arg(&root)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let plan = fs::read_dir(s.root.join("config/state/plans"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let text = fs::read_to_string(plan).unwrap();
    let canonical = fs::canonicalize(&root).unwrap();
    use std::os::unix::ffi::OsStrExt;
    let encoded = auto_tzim_core::planner::base64(canonical.as_os_str().as_bytes());
    assert!(text.contains(&format!("\"root_raw_b64\":\"{encoded}\"")));
    assert!(text.contains("\"root\":"));
}

#[test]
fn scan_profile_formats_filter_without_reading_and_build_sorted_argv() {
    use std::time::Duration;
    let s = Sandbox::new();
    let root = s.folder("pictures");
    for name in ["a.PNG", "b.gz", "c.zip"] {
        let path = root.join(name);
        fs::write(&path, b"not a real image").unwrap();
        fs::OpenOptions::new()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(120))
            .unwrap();
    }
    let added = s.run(&[
        "folder",
        "add",
        root.to_str().unwrap(),
        "--formats",
        "png,gzip",
    ]);
    assert!(
        added.status.success(),
        "{}",
        String::from_utf8_lossy(&added.stderr)
    );
    s.configure_tzim();
    let out = s.run(&["scan", "--folder", "pictures"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("planned \"a.PNG\""));
    assert!(text.contains("planned \"b.gz\""));
    assert!(text.contains("format_not_selected"));
    assert!(!text.contains("planned \"c.zip\""));
    let plan = fs::read_dir(s.root.join("config/state/plans"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let text = fs::read_to_string(plan).unwrap();
    assert!(text.contains("\"argv\":[\"--formats\",\"gzip,png\",\"--\",\"a.PNG\"]"));
}

#[test]
fn valid_scan_only_probes_tzim_and_never_interprets_hostile_names() {
    use std::time::Duration;
    let s = Sandbox::new();
    let root = s.folder("pictures");
    for name in ["dollar$(touch ats_pwned).png", "back`touch ats_pwned2`.png"] {
        let path = root.join(name);
        fs::write(&path, b"x").unwrap();
        fs::OpenOptions::new()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(120))
            .unwrap();
    }
    s.configure_tzim();
    let counter = s.root.join("tzim-calls");
    let out = s.run(&["scan", root.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        text.lines()
            .filter(|line| line.starts_with("planned "))
            .count(),
        2
    );
    assert_eq!(
        fs::read_to_string(counter).unwrap(),
        "--version\n--capabilities\n"
    );
    for name in ["ats_pwned", "ats_pwned2"] {
        assert!(!root.join(name).exists());
        assert!(!std::path::Path::new(name).exists());
    }
}

#[test]
fn empty_exclusion_glob_is_rejected_at_config_load() {
    let s = Sandbox::new();
    let root = s.folder("pictures");
    fs::create_dir_all(s.root.join("config")).unwrap();
    fs::write(s.config(), format!("schema=1\n[installation]\n[[folder]]\nname='pictures'\nroot={:?}\nexclude_globs=['']\n", root.to_str().unwrap())).unwrap();
    let out = s.run(&["scan", "--folder", "pictures"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("exclude_globs: empty pattern"));
    assert!(!s.root.join("config/state/plans").exists());
}

#[test]
fn three_roots_are_ordered_deduplicated_and_independent() {
    use std::time::Duration;
    let s = Sandbox::new();
    s.configure_tzim();
    let roots: Vec<_> = ["alpha", "beta", "gamma"]
        .into_iter()
        .map(|name| s.folder(name))
        .collect();
    for (i, root) in roots.iter().enumerate() {
        let path = root.join(format!("file{i}.png"));
        fs::write(&path, b"x").unwrap();
        fs::OpenOptions::new()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(120))
            .unwrap();
    }
    let out = s.run(&[
        "scan",
        roots[1].to_str().unwrap(),
        roots[0].to_str().unwrap(),
        roots[2].to_str().unwrap(),
        roots[0].to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        fs::read_to_string(s.root.join("tzim-calls")).unwrap(),
        "--version\n--capabilities\n"
    );
    let stdout = String::from_utf8(out.stdout).unwrap();
    let roots_order: Vec<_> = stdout
        .lines()
        .filter(|line| line.starts_with("root: "))
        .collect();
    assert_eq!(roots_order.len(), 3);
    for (line, root) in roots_order.iter().zip([&roots[1], &roots[0], &roots[2]]) {
        assert!(line.contains(root.to_str().unwrap()));
    }
    let plans_dir = s.root.join("config/state/plans");
    let plans: Vec<_> = fs::read_dir(&plans_dir)
        .unwrap()
        .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
        .collect();
    assert_eq!(plans.len(), 3);
    let original = plans
        .iter()
        .find(|text| text.contains(roots[0].to_str().unwrap()))
        .unwrap();
    let rows = |text: &str| {
        text.split_once("\"rows\":[")
            .unwrap()
            .1
            .split_once("],\"skipped\":")
            .unwrap()
            .0
            .to_owned()
    };
    let hash = |text: &str| {
        text.split_once("\"plan_hash\":\"")
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap()
            .to_owned()
    };
    let distinct_hashes: std::collections::HashSet<_> =
        plans.iter().map(String::as_str).map(hash).collect();
    assert_eq!(distinct_hashes.len(), 3);
    let out = s.run(&["scan", roots[0].to_str().unwrap()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let all: Vec<_> = fs::read_dir(&plans_dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .map(|path| fs::read_to_string(path).unwrap())
        .collect();
    assert_eq!(all.len(), 4);
    let repeat = all
        .iter()
        .find(|text| text.contains(roots[0].to_str().unwrap()) && *text != original)
        .unwrap();
    assert_eq!(rows(original), rows(repeat));
    assert_eq!(hash(original), hash(repeat));
}

#[test]
fn scan_rejects_root_containing_default_state_directory() {
    let s = Sandbox::new();
    #[cfg(target_os = "macos")]
    let root = s.root.join("home/Library");
    #[cfg(not(target_os = "macos"))]
    let root = s.root.join("home/.config");
    fs::create_dir_all(&root).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_auto-tzim"))
        .env("HOME", s.root.join("home"))
        .env_remove("AUTO_TZIM_HOME")
        .env_remove("XDG_CONFIG_HOME")
        .arg("scan")
        .arg(&root)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("state_inside_root"));
    assert!(fs::read_dir(root).unwrap().next().is_none());
}

#[test]
fn at03_names_corpus_emits_one_planned_row_per_constructible_name() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    use std::time::Duration;
    let s = Sandbox::new();
    s.configure_tzim();
    let root = s.folder("names");
    let names: &[&[u8]] = &[
        b"plain.png",
        b"with space.png",
        b"two  spaces .png",
        b"semi;colon.png",
        b"dollar$(touch ats_pwned).png",
        b"back`touch ats_pwned2`.png",
        b"quote'single.png",
        b"quote\"double.png",
        b"newline\nname.png",
        b"tab\tname.png",
        b"-leading-dash.png",
        b"--json",
        b"--",
        b"-",
        "emoji-🙂.png".as_bytes(),
        "кириллица.png".as_bytes(),
        "日本語.png".as_bytes(),
        "combining-e\u{301}.png".as_bytes(),
        b"bad\xff.png",
    ];
    let mut created = 0;
    let mut created_names = Vec::new();
    for name in names {
        let path = root.join(OsString::from_vec(name.to_vec()));
        match fs::write(&path, b"x") {
            Ok(()) => {
                fs::OpenOptions::new()
                    .write(true)
                    .open(path)
                    .unwrap()
                    .set_modified(SystemTime::now() - Duration::from_secs(120))
                    .unwrap();
                created += 1;
                created_names.push(name.to_vec());
            }
            Err(error) if *name == b"bad\xff.png" && error.raw_os_error() == Some(92) => {
                eprintln!(
                    "N-17 skipped on {}: filesystem rejects non-UTF-8 name: {error}",
                    std::env::consts::OS
                );
            }
            Err(error) => panic!("fixture: {error}"),
        }
    }
    let out = s.run(&["scan", root.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        text.lines()
            .filter(|line| line.starts_with("planned "))
            .count(),
        created
    );
    let plan_path = fs::read_dir(s.root.join("config/state/plans"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let plan = fs::read_to_string(plan_path).unwrap();
    for name in &created_names {
        let encoded = auto_tzim_core::planner::base64(name);
        let field = format!("\"path_raw_b64\":\"{encoded}\"");
        assert_eq!(plan.matches(&field).count(), 1, "raw path {encoded}");
        let arg = match std::str::from_utf8(name) {
            Ok(value) => auto_tzim_core::planner::json_string(value),
            Err(_) => format!("{{\"b64\":\"{encoded}\"}}"),
        };
        assert!(
            plan.contains(&format!("\"argv\":[\"--\",{arg}]")),
            "argv for {encoded}"
        );
    }
    for name in ["ats_pwned", "ats_pwned2"] {
        assert!(!root.join(name).exists());
        assert!(!std::path::Path::new(name).exists());
    }
    eprintln!(
        "AT03_NAMES planned={created} corpus_names=19 non_utf8_skipped={}",
        19 - created
    );
}

#[test]
fn orphan_temps_are_never_rows_and_reported_once_per_batch() {
    let s = Sandbox::new();
    s.configure_tzim();
    let roots = [s.folder("a"), s.folder("b")];
    for root in &roots {
        fs::write(root.join(".tzim-1.tmp"), b"keep").unwrap();
    }
    let out = s.run(&[
        "scan",
        roots[0].to_str().unwrap(),
        roots[1].to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        text.lines()
            .filter(|line| *line == "diagnostic: orphan_temp")
            .count(),
        1
    );
    for root in &roots {
        assert_eq!(fs::read(root.join(".tzim-1.tmp")).unwrap(), b"keep");
    }
    for entry in fs::read_dir(s.root.join("config/state/plans")).unwrap() {
        let text = fs::read_to_string(entry.unwrap().path()).unwrap();
        assert!(!text.contains("orphan_temp"));
        assert!(!text.contains(".tzim-1.tmp"));
    }
}

const AT04_CAPS: &str = r#"{"capabilities_schema_version":1,"result_schema_version":2,"build_features":{},"compiled_formats":["png"],"default_enabled_formats":["png"],"selection_flags":[],"handler_opt_ins":[],"transformations":[],"confirmation_policies":[]}"#;

#[test]
fn at04_adapter_corpus_versions_schemas_and_tripwires() {
    struct Case {
        id: &'static str,
        vars: Vec<(&'static str, String)>,
        exit: i32,
        calls: usize,
    }
    let mut cases = vec![
        Case {
            id: "A-01/0.16.0",
            vars: vec![("AT04_VERSION", "tzim 0.16.0\n".into())],
            exit: 0,
            calls: 2,
        },
        Case {
            id: "A-01/0.16.1",
            vars: vec![("AT04_VERSION", "tzim 0.16.1\n".into())],
            exit: 0,
            calls: 2,
        },
        Case {
            id: "A-02",
            vars: vec![("AT04_VERSION", "tzim 0.15.0\n".into())],
            exit: 3,
            calls: 1,
        },
        Case {
            id: "A-03/1.0",
            vars: vec![("AT04_VERSION", "tzim 1.0.0\n".into())],
            exit: 3,
            calls: 1,
        },
        Case {
            id: "A-03/0.17",
            vars: vec![("AT04_VERSION", "tzim 0.17.0\n".into())],
            exit: 3,
            calls: 1,
        },
        Case {
            id: "A-04/garbage",
            vars: vec![("AT04_VERSION", "garbage".into())],
            exit: 3,
            calls: 1,
        },
        Case {
            id: "A-04/empty",
            vars: vec![("AT04_VERSION", "".into())],
            exit: 3,
            calls: 1,
        },
        Case {
            id: "A-06",
            vars: vec![("AT04_FAIL_FLAG", "--version".into())],
            exit: 3,
            calls: 1,
        },
        Case {
            id: "A-10",
            vars: vec![("AT04_STDIN_CHECK", "1".into())],
            exit: 0,
            calls: 2,
        },
        Case {
            id: "A-11/a",
            vars: vec![("AT04_CAPABILITIES", AT04_CAPS.into())],
            exit: 0,
            calls: 2,
        },
        Case {
            id: "A-11/b",
            vars: vec![(
                "AT04_CAPABILITIES",
                AT04_CAPS.replace("version\":1", "version\":2"),
            )],
            exit: 3,
            calls: 2,
        },
        Case {
            id: "A-11/c",
            vars: vec![(
                "AT04_CAPABILITIES",
                AT04_CAPS.replace("result_schema_version\":2", "result_schema_version\":3"),
            )],
            exit: 3,
            calls: 2,
        },
        Case {
            id: "A-11/d",
            vars: vec![("AT04_FAIL_FLAG", "--capabilities".into())],
            exit: 3,
            calls: 2,
        },
        Case {
            id: "A-11/e",
            vars: vec![(
                "AT04_CAPABILITIES",
                AT04_CAPS.replace("\"result_schema_version\":2,", ""),
            )],
            exit: 3,
            calls: 2,
        },
        Case {
            id: "A-11/empty",
            vars: vec![("AT04_CAPABILITIES", "".into())],
            exit: 3,
            calls: 2,
        },
        Case {
            id: "A-11/malformed",
            vars: vec![("AT04_CAPABILITIES", "{garbage".into())],
            exit: 3,
            calls: 2,
        },
        Case {
            id: "A-11/wrong-type",
            vars: vec![(
                "AT04_CAPABILITIES",
                AT04_CAPS.replace(
                    "\"compiled_formats\":[\"png\"]",
                    "\"compiled_formats\":true",
                ),
            )],
            exit: 3,
            calls: 2,
        },
        Case {
            id: "A-11/extra",
            vars: vec![(
                "AT04_CAPABILITIES",
                AT04_CAPS.replacen('{', "{\"extra\":true,", 1),
            )],
            exit: 0,
            calls: 2,
        },
        Case {
            id: "schema-float",
            vars: vec![(
                "AT04_CAPABILITIES",
                AT04_CAPS.replace("result_schema_version\":2", "result_schema_version\":2.0"),
            )],
            exit: 3,
            calls: 2,
        },
        Case {
            id: "stdout-limit",
            vars: vec![("AT04_STDOUT_SIZE", "1048577".into())],
            exit: 3,
            calls: 1,
        },
        Case {
            id: "stderr-limit",
            vars: vec![("AT04_STDERR_SIZE", "65537".into())],
            exit: 3,
            calls: 1,
        },
    ];
    eprintln!();
    for case in cases.drain(..) {
        let s = Sandbox::new();
        s.configure_tzim();
        let root = s.folder("root");
        let vars: Vec<_> = case.vars.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let out = s.run_scenario(&["scan", root.to_str().unwrap()], &vars);
        let log = fs::read_to_string(s.root.join("tzim-calls")).unwrap_or_default();
        let lines: Vec<_> = log.lines().collect();
        assert_eq!(
            out.status.code(),
            Some(case.exit),
            "{} stderr={}",
            case.id,
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(lines.len(), case.calls, "{} {log:?}", case.id);
        assert_eq!(lines.first(), Some(&"--version"));
        if case.calls == 2 {
            assert_eq!(lines[1], "--capabilities");
        }
        if case.exit == 3 {
            assert!(String::from_utf8_lossy(&out.stderr).contains("incompatible_tzim"));
            assert!(!s.root.join("config/state/plans").exists());
        } else {
            assert_eq!(
                fs::read_dir(s.root.join("config/state/plans"))
                    .unwrap()
                    .count(),
                1
            );
        }
        eprintln!(
            "AT04_RAW {} exit={} stdout_b64={} stderr_b64={} log_b64={} vars_b64={}",
            case.id,
            out.status.code().unwrap(),
            auto_tzim_core::planner::base64(&out.stdout),
            auto_tzim_core::planner::base64(&out.stderr),
            auto_tzim_core::planner::base64(log.as_bytes()),
            auto_tzim_core::planner::base64(format!("{:?}", case.vars).as_bytes())
        );
        eprintln!(
            "AT04_CASE {} exit={} calls={} log={:?} stderr={:?}",
            case.id,
            case.exit,
            case.calls,
            log,
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn at04_missing_and_non_executable_binary_refused() {
    use std::os::unix::fs::PermissionsExt;
    let s = Sandbox::new();
    s.configure_tzim();
    let root = s.folder("root");
    eprintln!();
    for (label, path) in [
        ("missing", s.root.join("missing")),
        ("not-executable", s.root.join("not-executable")),
    ] {
        if label == "not-executable" {
            fs::copy(s.fake_tzim(), &path).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        }
        fs::write(
            s.config(),
            format!(
                "schema=1\n[installation]\ntzim_path={:?}\n",
                path.to_str().unwrap()
            ),
        )
        .unwrap();
        let out = s.run_scenario(&["scan", root.to_str().unwrap()], &[]);
        assert_eq!(out.status.code(), Some(3));
        assert!(String::from_utf8_lossy(&out.stderr).contains("incompatible_tzim"));
        assert!(!s.root.join("config/state/plans").exists());
        assert!(!s.root.join("tzim-calls").exists());
        eprintln!(
            "AT04_RAW A-05/{label} exit=3 stdout_b64={} stderr_b64={} log_b64=",
            auto_tzim_core::planner::base64(&out.stdout),
            auto_tzim_core::planner::base64(&out.stderr)
        );
        eprintln!(
            "AT04_CASE A-05/{label} exit=3 calls=0 stderr={:?}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn at04_doctor_identity_and_exit_codes() {
    let s = Sandbox::new();
    s.configure_tzim();
    let fake = s.fake_tzim();
    let expected_hash = Command::new("shasum")
        .args(["-a", "256"])
        .arg(&fake)
        .output()
        .unwrap();
    assert!(expected_hash.status.success());
    let expected_hash = String::from_utf8(expected_hash.stdout).unwrap();
    let hash = expected_hash.split_whitespace().next().unwrap();
    let out = s.run_scenario(&["doctor"], &[("AT04_STDIN_CHECK", "1")]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    eprintln!();
    eprintln!(
        "AT04_DOCTOR exit=0 independent_sha256={hash} stdout_b64={} stderr_b64={}",
        auto_tzim_core::planner::base64(&out.stdout),
        auto_tzim_core::planner::base64(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    for part in [
        format!("path={}", fake.display()),
        format!("realpath={}", fs::canonicalize(&fake).unwrap().display()),
        format!("size={}", fs::metadata(&fake).unwrap().len()),
        format!("sha256={hash}"),
        "version=0.16.1".into(),
        "capabilities_schema=1".into(),
        "result_schema=2".into(),
        "adapter=tzim-0.16".into(),
    ] {
        assert!(text.contains(&part), "missing {part}: {text}");
    }
    assert_eq!(
        fs::read_to_string(s.root.join("tzim-calls")).unwrap(),
        "--version\n--capabilities\n"
    );
    let bad_binary = s.run_scenario(&["doctor"], &[("AT04_VERSION", "tzim 0.17.0\n")]);
    assert_eq!(bad_binary.status.code(), Some(3));
    fs::write(s.config(), "malformed [[[").unwrap();
    assert_eq!(s.run_scenario(&["doctor"], &[]).status.code(), Some(2));
    fs::write(
        s.config(),
        format!(
            "schema=1\n[installation]\ntzim_path={:?}\n",
            fake.to_str().unwrap()
        ),
    )
    .unwrap();
    fs::create_dir_all(s.root.join("config/state")).unwrap();
    fs::write(s.root.join("config/state/schema.json"), b"invalid").unwrap();
    assert_eq!(s.run_scenario(&["doctor"], &[]).status.code(), Some(7));
    eprintln!("AT04_DOCTOR_MATRIX exit_success=0 incompatible=3 bad_config=2 bad_state=7");
    fs::write(s.root.join("config/state/schema.json"), br#"{"schema":1}"#).unwrap();
    let run = s.root.join("config/state/runs/run1");
    fs::create_dir_all(&run).unwrap();
    fs::write(run.join("run.json"), br#"{"schema":1}"#).unwrap();
    let journal = run.join("files.jsonl");
    fs::write(&journal, b"{}\n{\"incomplete\":").unwrap();
    let recovered = s.run_scenario(&["doctor"], &[]);
    assert!(recovered.status.success());
    assert!(String::from_utf8_lossy(&recovered.stdout).contains("tail_recovered=true"));
    assert_eq!(fs::read(&journal).unwrap(), b"{}\n{\"incomplete\":");
    fs::write(&journal, b"bad\n{}\n").unwrap();
    assert_eq!(s.run_scenario(&["doctor"], &[]).status.code(), Some(7));
}

#[test]
fn at04_shared_probe_timeout_is_bounded() {
    let s = Sandbox::new();
    s.configure_tzim();
    let root = s.folder("root");
    let now = std::time::Instant::now();
    let out = s.run_scenario(
        &["scan", root.to_str().unwrap()],
        &[("AT04_DELAY_MS", "6000")],
    );
    let elapsed = now.elapsed();
    assert_eq!(out.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&out.stderr).contains("timeout after"));
    assert!(elapsed < std::time::Duration::from_secs(14), "{elapsed:?}");
    assert_eq!(
        fs::read_to_string(s.root.join("tzim-calls")).unwrap(),
        "--version\n--capabilities\n"
    );
    assert!(!s.root.join("config/state/plans").exists());
    eprintln!();
    eprintln!(
        "AT04_TIMEOUT elapsed_ms={} exit=3 calls=2",
        elapsed.as_millis()
    );
}

#[test]
fn at04_empty_profile_ignores_binary_default_formats_p01() {
    let s = Sandbox::new();
    s.configure_tzim();
    let root = s.folder("root");
    let image = root.join("-leading.png");
    fs::write(&image, b"not read").unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&image)
        .unwrap()
        .set_modified(SystemTime::now() - std::time::Duration::from_secs(120))
        .unwrap();
    let out = s.run_scenario(
        &["scan", root.to_str().unwrap()],
        &[("AT04_CAPABILITIES", AT04_CAPS)],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let plan = fs::read_dir(s.root.join("config/state/plans"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let plan = fs::read_to_string(plan).unwrap();
    assert!(
        plan.contains("\"argv\":[\"--\",\"-leading.png\"]"),
        "{plan}"
    );
    assert!(!plan.contains("--formats"));
}

#[test]
fn at04_determinism_across_timezone_and_locale() {
    let s = Sandbox::new();
    s.configure_tzim();
    let root = s.folder("root");
    let file = root.join("a.png");
    fs::write(&file, b"x").unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(SystemTime::now() - std::time::Duration::from_secs(120))
        .unwrap();
    let a = s.run_scenario(
        &["scan", root.to_str().unwrap()],
        &[("TZ", "UTC"), ("LC_ALL", "C")],
    );
    let b = s.run_scenario(
        &["scan", root.to_str().unwrap()],
        &[("TZ", "Pacific/Honolulu"), ("LC_ALL", "POSIX")],
    );
    assert!(a.status.success());
    assert!(b.status.success());
    let stable = |out: &[u8]| {
        String::from_utf8_lossy(out)
            .lines()
            .filter(|line| !line.starts_with("plan id: "))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(stable(&a.stdout), stable(&b.stdout));
}

#[test]
fn at04_a10_forbidden_flag_tripwire_stays_cold() {
    let s = Sandbox::new();
    s.configure_tzim();
    let roots = [s.folder("a"), s.folder("b"), s.folder("c")];
    let out = s.run_scenario(
        &[
            "scan",
            roots[0].to_str().unwrap(),
            roots[1].to_str().unwrap(),
            roots[2].to_str().unwrap(),
        ],
        &[],
    );
    let log = fs::read_to_string(s.root.join("tzim-calls")).unwrap_or_default();
    assert!(
        out.status.success(),
        "A-10 tripwire; log={log:?} stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        log, "--version\n--capabilities\n",
        "A-10: two flag-only and zero path invocations"
    );
}

#[test]
fn at04_probe_receives_null_stdin_even_when_cli_has_input() {
    use std::io::Write;
    use std::process::Stdio;
    let s = Sandbox::new();
    s.configure_tzim();
    let mut process = Command::new(env!("CARGO_BIN_EXE_auto-tzim"))
        .arg("doctor")
        .env("HOME", s.root.join("home"))
        .env("AUTO_TZIM_HOME", s.root.join("config"))
        .env("AT04_LOG", s.root.join("tzim-calls"))
        .env("AT04_STDIN_CHECK", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    process
        .stdin
        .take()
        .unwrap()
        .write_all(b"parent input must not reach child")
        .unwrap();
    let out = process.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        fs::read_to_string(s.root.join("tzim-calls")).unwrap(),
        "--version\n--capabilities\n"
    );
}

#[test]
fn run_auto_installs_only_after_a_matching_plan() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    let s = Sandbox::new();
    s.configure_tzim();
    let probe = s.fake_tzim();
    let fake = s.root.join("apply-tzim");
    fs::write(
        &fake,
        format!(r#"#!/bin/sh
case "$1" in
  --version|--capabilities) exec '{}' "$@" ;;
  --json) ;;
  *) exit 2 ;;
esac
[ "$#" -eq 3 ] && [ "$2" = -- ] || exit 2
case "$3" in
  */state/staging/*/cached-*.png)
    printf '%s\n' "${{3##*/}}" >> "$0.cache-calls"
    printf '%s\n' '{{"type":"file","status":"already_optimal","reason_code":"already_optimal","note":null,"before":8,"after":8,"saved":0}}' '{{"type":"summary","schema":2,"files":1,"optimized":0,"would_optimize":0,"already_optimal":1,"unsupported":0,"skipped":0,"failed":0,"before":8,"after":8,"saved":0,"dry_run":false,"strip_metadata":false}}'
    exit 0 ;;
  */state/staging/*/a-file-error.png)
    printf '%s\n' '{{"type":"file","status":"failed","reason_code":"io_error","note":null,"before":8,"after":8,"saved":0,"error":{{"kind":"io","message":"fixture read error"}}}}' '{{"type":"summary","schema":2,"files":1,"optimized":0,"would_optimize":0,"already_optimal":0,"unsupported":0,"skipped":0,"failed":1,"before":8,"after":8,"saved":0,"dry_run":false,"strip_metadata":false}}'
    exit 1 ;;
  */state/staging/*/broken.png)
    printf 'called\n' >> "$0.invocations"
    printf '%s\n' '{{"type":"file","status":"failed","reason_code":"verify_failed","note":null,"before":8,"after":8,"saved":0,"error":{{"kind":"verify","message":"fixture verification failed"}}}}' '{{"type":"summary","schema":2,"files":1,"optimized":0,"would_optimize":0,"already_optimal":0,"unsupported":0,"skipped":0,"failed":1,"before":8,"after":8,"saved":0,"dry_run":false,"strip_metadata":false}}'
    exit 4 ;;
  */state/staging/*/unexpected.png)
    exit 8 ;;
  */state/staging/*/missing-report-*.png)
    exit 1 ;;
  */state/staging/*/wait.png)
    printf '%s\n' "$$" > "$3.ready"
    exec /bin/sleep 60 ;;
  */state/staging/*/image.png) ;;
  *) exit 2 ;;
esac
printf small > "$3"
printf '%s\n' '{{"type":"file","status":"optimized","reason_code":null,"note":null,"before":8,"after":5,"saved":3}}' '{{"type":"summary","schema":2,"files":1,"optimized":1,"would_optimize":0,"already_optimal":0,"unsupported":0,"skipped":0,"failed":0,"before":8,"after":5,"saved":3,"dry_run":false,"strip_metadata":false}}'
"#, probe.display()),
    ).unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(
        s.config(),
        format!(
            "schema=1\n[installation]\ntzim_path = {:?}\n",
            fake.to_str().unwrap()
        ),
    )
    .unwrap();
    let root = s.folder("pictures");
    let image = root.join("image.png");
    fs::write(&image, b"original").unwrap();
    fs::File::options()
        .write(true)
        .open(&image)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(120))
        .unwrap();
    let root = root.to_str().unwrap();
    let scan = s.run(&["scan", root, "--json"]);
    assert!(
        scan.status.success(),
        "{}",
        String::from_utf8_lossy(&scan.stderr)
    );
    let assert_types = |output: &Output, final_type| {
        use auto_tzim_core::json::{self, Value};
        let rows: Vec<_> = output
            .stdout
            .split(|&byte| byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(|line| json::parse(line).unwrap())
            .collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0].member("type").unwrap(),
            &Value::String("file".into())
        );
        assert_eq!(
            rows[1].member("type").unwrap(),
            &Value::String(String::from(final_type))
        );
        assert!(rows.iter().all(|row| row.integer("schema").unwrap() == 1));
    };
    assert_types(&scan, "plan");
    let state = s.root.join("config/state");
    let cooldown = state.join("last-compression.json");
    assert!(!cooldown.exists());
    let plans = state.join("plans");
    let plan = fs::read_dir(plans).unwrap().next().unwrap().unwrap().path();
    let id = plan.file_stem().unwrap().to_str().unwrap();
    let pending = || {
        let status = s.run(&["status", "--json"]);
        assert!(
            status.status.success(),
            "{}",
            String::from_utf8_lossy(&status.stderr)
        );
        let status = auto_tzim_core::json::parse(&status.stdout).unwrap();
        let auto_tzim_core::json::Value::Array(plans) = status.member("pending_plans").unwrap()
        else {
            panic!("expected pending plans");
        };
        plans.clone()
    };
    let before = pending();
    assert_eq!(before.len(), 1);
    assert_eq!(
        before[0].member("plan_id").unwrap(),
        &auto_tzim_core::json::Value::String(id.into())
    );
    assert_eq!(before[0].integer("rows").unwrap(), 1);
    assert!(before[0].integer("age_seconds").is_ok());
    let refused = s.run(&["run", root, "--plan", id]);
    assert_eq!(refused.status.code(), Some(6));
    assert_eq!(fs::read(&image).unwrap(), b"original");
    let saved = fs::read_to_string(&plan).unwrap();
    let tampered = saved.replace(
        r#""argv":["--","image.png"]"#,
        r#""argv":["--","other.png"]"#,
    );
    assert_ne!(tampered, saved);
    fs::write(&plan, tampered).unwrap();
    let invalid = s.run(&["run", root, "--auto", "--plan", id]);
    assert_eq!(invalid.status.code(), Some(6));
    assert_eq!(fs::read(&image).unwrap(), b"original");
    fs::write(&plan, saved).unwrap();
    let run = s.run(&["run", root, "--auto", "--plan", id]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(fs::read(&image).unwrap(), b"small");
    assert!(pending().is_empty());
    let consumed = fs::read(&cooldown).unwrap();
    let blocked = s.run(&[root, "--auto", "--time", "24"]);
    assert_eq!(blocked.status.code(), Some(6));
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("too_soon"));
    let preview = s.run(&[root, "--dry-run", "--time", "24"]);
    assert!(preview.status.success());
    assert_eq!(fs::read(&cooldown).unwrap(), consumed);

    let stale = s.run(&["run", root, "--auto", "--plan", id]);
    assert_eq!(stale.status.code(), Some(6));
    fs::write(&image, b"original").unwrap();
    fs::File::options()
        .write(true)
        .open(&image)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(120))
        .unwrap();
    let forced = s.run(&[root, "--auto", "--time", "24", "--force", "--json"]);
    assert!(
        forced.status.success(),
        "{}",
        String::from_utf8_lossy(&forced.stderr)
    );
    assert_eq!(fs::read(&image).unwrap(), b"small");
    assert_ne!(fs::read(&cooldown).unwrap(), consumed);
    assert_types(&forced, "run");
    let history_count = |output: &[u8]| {
        use auto_tzim_core::json::{self, Value};
        let record = json::parse(output).unwrap();
        assert_eq!(record.integer("schema").unwrap(), 1);
        assert_eq!(
            record.member("type").unwrap(),
            &Value::String("history".into())
        );
        let Value::Array(rows) = record.member("rows").unwrap() else {
            panic!("expected history rows");
        };
        rows.len()
    };
    let history = s.run(&["history", "--status", "optimized", "--limit", "1", "--json"]);
    assert!(
        history.status.success(),
        "{}",
        String::from_utf8_lossy(&history.stderr)
    );
    let stdout = String::from_utf8(history.stdout).unwrap();
    assert_eq!(history_count(stdout.as_bytes()), 1);
    assert!(stdout.contains(r#""relative_path":"image.png""#));
    assert!(stdout.contains(r#""status":"optimized""#));
    let empty = s.run(&["history", "--status", "failed"]);
    assert!(empty.status.success());
    assert!(empty.stdout.is_empty());
    let empty_json = s.run(&["history", "--status", "failed", "--json"]);
    assert!(empty_json.status.success());
    assert_eq!(history_count(&empty_json.stdout), 0);
    assert_eq!(
        s.run(&["history", "--status", "unknown"]).status.code(),
        Some(2)
    );
    let cache_root = s.folder("cache");
    let cached = ["cached-a.png", "cached-b.png"].map(|name| cache_root.join(name));
    for path in &cached {
        fs::write(path, b"original").unwrap();
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(120))
            .unwrap();
    }
    let cache_root = cache_root.to_str().unwrap();
    let calls = fake.with_extension("cache-calls");
    let probes = s.root.join("tzim-calls");
    let first = s.run(&[cache_root, "--auto"]);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(
        fs::read_to_string(&calls).unwrap(),
        "cached-a.png\ncached-b.png\n"
    );
    fs::write(&probes, b"").unwrap();
    let before_cached_run = fs::read(&cooldown).unwrap();
    let second = s.run(&[cache_root, "--auto"]);
    assert_eq!(fs::read(&cooldown).unwrap(), before_cached_run);
    assert!(
        second.status.success(),
        "{}",
        String::from_utf8_lossy(&second.stderr)
    );
    assert_eq!(
        fs::read_to_string(&probes).unwrap(),
        "--version\n--capabilities\n"
    );
    assert_eq!(
        fs::read_to_string(&calls).unwrap(),
        "cached-a.png\ncached-b.png\n"
    );
    let history = s.run(&[
        "history",
        "--status",
        "already_optimal",
        "--limit",
        "4",
        "--json",
    ]);
    assert!(history.status.success());
    assert_eq!(history_count(&history.stdout), 4);
    fs::File::options()
        .write(true)
        .open(&cached[0])
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(240))
        .unwrap();
    let changed = s.run(&[cache_root, "--auto"]);
    assert!(
        changed.status.success(),
        "{}",
        String::from_utf8_lossy(&changed.stderr)
    );
    assert_eq!(
        fs::read_to_string(&calls).unwrap(),
        "cached-a.png\ncached-b.png\ncached-a.png\n"
    );

    let recoverable = std::path::Path::new(cache_root).join("a-file-error.png");
    fs::write(&recoverable, b"original").unwrap();
    fs::File::options()
        .write(true)
        .open(&recoverable)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(120))
        .unwrap();
    fs::File::options()
        .write(true)
        .open(&cached[1])
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(240))
        .unwrap();
    let partial = s.run(&[cache_root, "--auto"]);
    assert_eq!(partial.status.code(), Some(1));
    assert_eq!(
        fs::read_to_string(&calls).unwrap(),
        "cached-a.png\ncached-b.png\ncached-a.png\ncached-b.png\n"
    );
    let history = s.run(&["history", "--status", "failed", "--limit", "1", "--json"]);
    assert!(history.status.success());
    assert!(String::from_utf8_lossy(&history.stdout).contains(r#""tzim_exit_code":1"#));

    let broken = std::path::Path::new(root).join("broken.png");
    fs::write(&broken, b"original").unwrap();
    fs::File::options()
        .write(true)
        .open(&broken)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(120))
        .unwrap();
    let failed = s.run(&[root, "--auto"]);
    assert_eq!(failed.status.code(), Some(1));
    assert_eq!(fs::read(broken).unwrap(), b"original");
    let history = s.run(&["history", "--status", "failed", "--json"]);
    assert!(history.status.success());
    let stdout = String::from_utf8(history.stdout).unwrap();
    assert!(stdout.contains(r#""tzim_status":"failed""#));
    assert!(stdout.contains(r#""tzim_exit_code":4"#));
    assert!(stdout.contains(r#""reason":"verify_failed""#));
    assert!(stdout.contains(r#""tzim_error_kind":"verify""#));
    assert!(stdout.contains(r#""tzim_error_message":"fixture verification failed""#));
    let repeated = s.run(&[root, "--auto"]);
    assert_eq!(repeated.status.code(), Some(1));
    assert_eq!(
        fs::read_to_string(fake.with_extension("invocations")).unwrap(),
        "called\n"
    );
    fs::remove_file(std::path::Path::new(root).join("broken.png")).unwrap();
    for (name, code, closed_stdout) in [
        ("unexpected.png", 8, None),
        ("missing-report-json.png", 1, Some("--json")),
        ("missing-report-human.png", 1, Some("--no-progress")),
    ] {
        let paths = [name, "zzz.png"].map(|name| std::path::Path::new(root).join(name));
        for path in &paths {
            fs::write(path, b"original").unwrap();
            fs::File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(SystemTime::now() - Duration::from_secs(120))
                .unwrap();
        }
        let status = if let Some(flag) = closed_stdout {
            let mut child = Command::new(env!("CARGO_BIN_EXE_auto-tzim"))
                .env("HOME", s.root.join("home"))
                .env("AUTO_TZIM_HOME", s.root.join("config"))
                .args([root, "--auto", flag])
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap();
            drop(child.stdout.take());
            child.wait().unwrap()
        } else {
            s.run(&[root, "--auto"]).status
        };
        assert_eq!(
            status.code(),
            Some(1),
            "{name}, closed stdout: {closed_stdout:?}"
        );
        let history = s.run(&["history", "--status", "failed", "--limit", "1", "--json"]);
        let stdout = String::from_utf8(history.stdout).unwrap();
        assert!(
            history.status.success()
                && stdout.contains(&format!(r#""relative_path":"{name}""#))
                && stdout.contains(&format!(r#""tzim_exit_code":{code}"#)),
            "{stdout}"
        );
        for path in paths {
            assert_eq!(fs::read(&path).unwrap(), b"original");
            fs::remove_file(path).unwrap();
        }
    }
    let wait_file = std::path::Path::new(root).join("wait.png");
    let later_file = std::path::Path::new(root).join("zzz.png");
    for path in [&wait_file, &later_file] {
        fs::write(path, b"original").unwrap();
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(120))
            .unwrap();
    }
    let staging = state.join("staging");
    for (signal, expected_code, broken_json_output) in [
        ("-TERM", Some(143), false),
        ("-INT", Some(130), false),
        ("-TERM", Some(143), true),
        ("-INT", Some(130), true),
        ("-KILL", None, false),
    ] {
        let previous: std::collections::HashSet<_> = fs::read_dir(&staging)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        let mut command = Command::new(env!("CARGO_BIN_EXE_auto-tzim"));
        command
            .env("HOME", s.root.join("home"))
            .env("AUTO_TZIM_HOME", s.root.join("config"))
            .args([root, "--auto"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        if broken_json_output {
            command.arg("--json").stdout(std::process::Stdio::piped());
        }
        let mut child = command.spawn().unwrap();
        drop(child.stdout.take());
        let started = std::time::Instant::now();
        let ready = loop {
            let ready = fs::read_dir(&staging).unwrap().find_map(|entry| {
                let path = entry.unwrap().path();
                if previous.contains(&path) {
                    return None;
                }
                let pid = fs::read_to_string(path.join("wait.png.ready")).ok()?;
                Some((path, pid.trim().parse::<u32>().ok()?))
            });
            if ready.is_some()
                || started.elapsed() > Duration::from_secs(5)
                || child.try_wait().unwrap().is_some()
            {
                break ready;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let Some((staged_run, tzim_pid)) = ready else {
            let _ = child.kill();
            let _ = child.wait();
            panic!("tzim never reached the signal fixture");
        };
        let active = s.run(&["status", "--json"]);
        assert!(
            active.status.success(),
            "{}",
            String::from_utf8_lossy(&active.stderr)
        );
        let active = auto_tzim_core::json::parse(&active.stdout).unwrap();
        assert_eq!(
            active.member("active").unwrap(),
            &auto_tzim_core::json::Value::Bool(true)
        );
        assert_eq!(
            active.member("active_run").unwrap().integer("pid").unwrap(),
            u64::from(child.id())
        );
        let competing = s.run(&[root, "--auto"]);
        assert_eq!(competing.status.code(), Some(8));
        assert_eq!(s.run(&[root, "--mode", "invalid"]).status.code(), Some(2));
        assert_eq!(s.run(&[root, "--mode", "confirm"]).status.code(), Some(8));
        let sent = Command::new("/bin/kill")
            .args([signal, &child.id().to_string()])
            .status()
            .unwrap();
        assert!(sent.success());
        let started = std::time::Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if started.elapsed() > Duration::from_secs(5) {
                let _ = child.kill();
                let _ = child.wait();
                panic!("CLI did not exit after {signal}");
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(
            status.code(),
            expected_code,
            "{signal}, broken JSON output: {broken_json_output}"
        );
        assert_eq!(fs::read(&wait_file).unwrap(), b"original");
        assert_eq!(fs::read(&later_file).unwrap(), b"original");
        if expected_code.is_none() {
            use auto_tzim_core::json::{self, Value};
            use std::os::unix::process::ExitStatusExt;

            assert_eq!(status.signal(), Some(9));
            let run_id = staged_run.file_name().unwrap().to_str().unwrap();
            let run_dir = state.join("runs").join(run_id);
            let record = run_dir.join("run.json");
            let running = json::parse(&fs::read(&record).unwrap()).unwrap();
            assert_eq!(
                running.member("state").unwrap(),
                &Value::String("running".into())
            );

            let files = run_dir.join("files.jsonl");
            let tail = b"{\"status\":";
            assert!(fs::read(&files).unwrap().is_empty());
            fs::write(&files, tail).unwrap();
            let recovery_root = s.folder("recovery-trigger");
            let recovered = s.run(&[recovery_root.to_str().unwrap(), "--auto"]);
            // Reclaim the fixture child only after recovery has run with it alive.
            assert!(Command::new("/bin/kill")
                .args(["-KILL", &tzim_pid.to_string()])
                .status()
                .unwrap()
                .success());
            assert!(recovered.status.success(), "{:?}", recovered);
            assert!(!staged_run.exists());
            let run = json::parse(&fs::read(&record).unwrap()).unwrap();
            assert_eq!(
                run.member("state").unwrap(),
                &Value::String("interrupted".into())
            );
            assert_eq!(run.member("tail_recovered").unwrap(), &Value::Bool(true));
            let outcome = run.member("interrupted_file").unwrap();
            assert_eq!(
                outcome.member("status").unwrap(),
                &Value::String("interrupted".into())
            );
            assert_eq!(
                outcome.member("relative_path").unwrap(),
                &Value::String("wait.png".into())
            );
            assert_eq!(fs::read(&files).unwrap(), tail);
            assert_eq!(fs::read(&wait_file).unwrap(), b"original");
            assert_eq!(fs::read(&later_file).unwrap(), b"original");
            let history = s.run(&[
                "history",
                "--status",
                "interrupted",
                "--limit",
                "1",
                "--json",
            ]);
            assert!(history.status.success());
            let rows = String::from_utf8(history.stdout).unwrap();
            assert_eq!(history_count(rows.as_bytes()), 1);
            assert!(rows.contains(run_id) && rows.contains(r#""relative_path":"wait.png""#));
            continue;
        }
        let history = s.run(&[
            "history",
            "--status",
            "interrupted",
            "--limit",
            "2",
            "--json",
        ]);
        assert!(history.status.success());
        let rows = String::from_utf8(history.stdout).unwrap();
        assert_eq!(history_count(rows.as_bytes()), 2);
        assert!(rows.contains(r#""relative_path":"wait.png""#));
        assert!(rows.contains(r#""relative_path":"zzz.png""#));
    }
}

#[test]
fn documented_commands_and_preflight_exit_codes() {
    let s = Sandbox::new();
    s.configure_tzim();
    let folder = s.folder("photos");
    let root = folder.to_str().unwrap();
    let assert_code = |args: &[&str], output: Output, expected| {
        assert_eq!(
            output.status.code(),
            Some(expected),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        eprintln!("CLI_EXIT {args:?} code={expected}");
    };
    let commands: &[&[&str]] = &[
        &["config", "validate"],
        &["folder", "add", root],
        &["folder", "list"],
        &["folder", "show", "photos"],
        &["folder", "edit", "photos", "--no-recursive"],
        &["folder", "disable", "photos"],
        &["folder", "enable", "photos"],
        &["doctor"],
        &["scan", root],
        &["run", root, "--dry-run"],
        &["run", root, "--auto"],
        &["status"],
        &["history"],
        &["logs"],
        &["folder", "remove", "photos"],
        &["resume"],
        &["pause"],
    ];
    for &args in commands {
        assert_code(args, s.run(args), 0);
    }

    let apply = &["run", root, "--auto"];
    let bad_binary = &[("AT04_VERSION", "tzim 0.17.0\n")];
    assert_code(apply, s.run(apply), 6);
    assert_code(apply, s.run_scenario(apply, bad_binary), 3);

    let lock = auto_tzim_core::config::acquire_lock_file(&s.root.join("config/locks/run.lock"))
        .unwrap();
    assert_code(apply, s.run_scenario(apply, bad_binary), 8);
    let bad_usage = &["run", root, "--mode", "invalid"];
    assert_code(bad_usage, s.run(bad_usage), 2);

    fs::write(s.root.join("config/state/schema.json"), b"invalid").unwrap();
    assert_code(apply, s.run_scenario(apply, bad_binary), 7);
    drop(lock);
}

#[test]
fn pause_blocks_apply_but_allows_preview_and_resume() {
    let s = Sandbox::new();
    s.configure_tzim();
    let root = s.folder("pause-case");
    let root = root.to_str().unwrap();

    let pause = s.run(&["pause", "--json"]);
    assert!(pause.status.success());
    assert!(String::from_utf8_lossy(&pause.stdout).contains(r#""paused":true"#));
    assert!(s.run(&["pause"]).status.success());
    let status = s.run(&["status", "--json"]);
    assert!(status.status.success());
    let status = auto_tzim_core::json::parse(&status.stdout).unwrap();
    assert_eq!(
        status.member("paused").unwrap(),
        &auto_tzim_core::json::Value::Bool(true)
    );
    assert_eq!(
        status.member("active").unwrap(),
        &auto_tzim_core::json::Value::Bool(false)
    );

    let incompatible = s.run_scenario(
        &[root, "--auto", "--force"],
        &[("AT04_VERSION", "tzim 0.17.0\n")],
    );
    assert_eq!(incompatible.status.code(), Some(3));
    fs::write(s.root.join("tzim-calls"), "").unwrap();
    let blocked = s.run(&[root, "--auto", "--force"]);
    assert_eq!(blocked.status.code(), Some(6));
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("paused"));
    assert_eq!(
        fs::read_to_string(s.root.join("tzim-calls")).unwrap(),
        "--version\n--capabilities\n"
    );
    assert!(s.run(&[root, "--dry-run"]).status.success());

    let resume = s.run(&["resume", "--json"]);
    assert!(resume.status.success());
    assert!(String::from_utf8_lossy(&resume.stdout).contains(r#""paused":false"#));
    assert!(s.run(&["resume"]).status.success());
    assert!(s.run(&[root, "--auto"]).status.success());
    let status = s.run(&["status", "--json"]);
    assert!(status.status.success());
    let status = auto_tzim_core::json::parse(&status.stdout).unwrap();
    assert_eq!(
        status.member("paused").unwrap(),
        &auto_tzim_core::json::Value::Bool(false)
    );
    assert_eq!(
        status.member("active").unwrap(),
        &auto_tzim_core::json::Value::Bool(false)
    );
    let auto_tzim_core::json::Value::Array(runs) = status.member("last_runs").unwrap() else {
        panic!("expected run records");
    };
    assert_eq!(runs.len(), 1);
    assert_eq!(
        runs[0].member("state").unwrap(),
        &auto_tzim_core::json::Value::String("completed".into())
    );
}

#[test]
fn stale_plan_precedes_staging_headroom_and_neither_processes_files() {
    let s = Sandbox::new();
    s.configure_tzim();
    let root = s.folder("storage-case");
    let content = fs::read_to_string(s.config()).unwrap();
    fs::write(
        s.config(),
        format!("{content}\n[[folder]]\nname = \"storage\"\nroot = {:?}\nmin_free_bytes = 9223372036854775807\n", root.to_str().unwrap()),
    ).unwrap();

    let refused = s.run(&["run", "--folder", "storage", "--auto"]);
    assert_eq!(
        refused.status.code(),
        Some(6),
        "{}",
        String::from_utf8_lossy(&refused.stderr)
    );
    assert!(String::from_utf8_lossy(&refused.stderr).contains("min_free_bytes"));
    assert_eq!(
        fs::read_to_string(s.root.join("tzim-calls")).unwrap(),
        "--version\n--capabilities\n"
    );
    fs::write(s.root.join("tzim-calls"), "").unwrap();
    let stale = s.run(&[
        "run",
        "--folder",
        "storage",
        "--auto",
        "--plan",
        "00000000000000000000000000000000",
    ]);
    assert_eq!(stale.status.code(), Some(6));
    assert!(String::from_utf8_lossy(&stale.stderr).contains("stale_plan"));
    assert_eq!(
        fs::read_to_string(s.root.join("tzim-calls")).unwrap(),
        "--version\n--capabilities\n"
    );
    assert!(!s.root.join("config/state/staging").exists());
    assert!(s
        .run(&["run", "--folder", "storage", "--dry-run"])
        .status
        .success());
}

#[test]
fn doctor_and_config_validate_emit_single_json_results() {
    use auto_tzim_core::json::{self, Value};
    let s = Sandbox::new();
    s.configure_tzim();
    let result = |args: &[&str], command: &str| {
        let output = s.run(args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let parsed = json::parse(&output.stdout).unwrap();
        assert_eq!(parsed.integer("schema").unwrap(), 1);
        assert_eq!(
            parsed.member("type").unwrap(),
            &Value::String("result".into())
        );
        assert_eq!(
            parsed.member("command").unwrap(),
            &Value::String(command.into())
        );
        parsed
    };
    let doctor = result(&["doctor", "--json"], "doctor");
    let tzim = doctor.member("tzim").unwrap();
    assert_eq!(tzim.integer("result_schema").unwrap(), 2);
    assert_eq!(
        doctor.member("state").unwrap().member("ok").unwrap(),
        &Value::Bool(true)
    );
    let validation = result(&["config", "validate", "--json"], "config validate");
    assert_eq!(validation.member("valid").unwrap(), &Value::Bool(true));

    fs::write(s.config(), "schema = [").unwrap();
    let invalid = s.run(&["config", "validate", "--json"]);
    assert_eq!(invalid.status.code(), Some(2));
    assert!(invalid.stdout.is_empty());
    assert!(!invalid.stderr.is_empty());
}

#[test]
fn folder_commands_emit_json_profiles() {
    use auto_tzim_core::json::{self, Value};

    let s = Sandbox::new();
    let root = s.folder("json-folder");
    let result = |args: &[&str], action: &str| {
        let output = s.run(args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let record = json::parse(&output.stdout).unwrap();
        assert_eq!(record.integer("schema").unwrap(), 1);
        assert_eq!(
            record.member("command").unwrap(),
            &Value::String(format!("folder {action}"))
        );
        record
    };
    result(&["folder", "add", root.to_str().unwrap(), "--json"], "add");
    result(&["folder", "--json", "list"], "list");
    let show = result(&["folder", "show", "json-folder", "--json"], "show");
    assert_eq!(show.member("last_run").unwrap(), &Value::Null);
    result(
        &[
            "folder",
            "edit",
            "json-folder",
            "--name",
            "renamed",
            "--json",
        ],
        "edit",
    );
    let disabled = result(&["folder", "disable", "renamed", "--json"], "disable");
    let Value::Array(folders) = disabled.member("folders").unwrap() else {
        panic!("expected profiles");
    };
    assert_eq!(folders[0].member("enabled").unwrap(), &Value::Bool(false));
    result(&["folder", "enable", "renamed", "--json"], "enable");
    result(&["folder", "remove", "renamed", "--json"], "remove");
    let empty = result(&["folder", "list", "--json"], "list");
    assert_eq!(empty.member("folders").unwrap(), &Value::Array(Vec::new()));
}

#[test]
fn run_overrides_are_ephemeral_and_explicit_mode_wins() {
    use auto_tzim_core::json::{self, Value};
    use std::time::Duration;

    let s = Sandbox::new();
    s.configure_tzim();
    let path = s.folder("run-options");
    for name in ["keep.png", "exclude.png", "other.jpg"] {
        let file = path.join(name);
        fs::write(&file, b"example").unwrap();
        fs::File::options()
            .write(true)
            .open(file)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(120))
            .unwrap();
    }
    let root = path.to_str().unwrap();
    let before = fs::read(s.config()).unwrap();
    let output = s.run(&[
        root,
        "--dry-run",
        "--json",
        "--name",
        "custom",
        "--formats",
        "png",
        "--exclude",
        "exclude.png",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows: Vec<_> = output
        .stdout
        .split(|&byte| byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| json::parse(line).unwrap())
        .collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(
        rows[0].member("relative_path").unwrap(),
        &Value::String("keep.png".into())
    );
    assert_eq!(
        rows[1].member("folder").unwrap(),
        &Value::String("custom".into())
    );
    assert_eq!(fs::read(s.config()).unwrap(), before);
    assert_eq!(
        s.run(&[root, "--dry-run", "--formats", "bogus"])
            .status
            .code(),
        Some(2)
    );

    let empty = s.folder("empty");
    let root = empty.to_str().unwrap();
    let mut config = before;
    config.extend_from_slice(b"\nmode = \"auto\"\n");
    fs::write(s.config(), config).unwrap();
    assert!(s.run(&[root]).status.success());
    assert_eq!(s.run(&[root, "--mode", "confirm"]).status.code(), Some(6));
}

#[test]
fn doctor_resolves_default_tzim_on_path() {
    let s = Sandbox::new();
    let path = s.folder("bin");
    let fake = s.fake_tzim();
    std::os::unix::fs::symlink(fake, path.join("tzim")).unwrap();
    let output = s.run_scenario(&["doctor", "--json"], &[("PATH", path.to_str().unwrap())]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let record = auto_tzim_core::json::parse(&output.stdout).unwrap();
    let identity = record.member("tzim").unwrap();
    assert_eq!(identity.integer("result_schema").unwrap(), 2);

    let empty = s.folder("empty-bin");
    let missing = s.run_scenario(&["doctor"], &[("PATH", empty.to_str().unwrap())]);
    assert_eq!(missing.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("tzim not found on PATH"));
}

#[test]
fn logs_filters_local_apply_events_and_emits_one_json_object() {
    use auto_tzim_core::json::{self, Value};

    let s = Sandbox::new();
    s.configure_tzim();
    let run = |args: &[&str]| {
        let output = s.run(args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        output
    };
    let read = |folder: &str| {
        let output = run(&["logs", "--folder", folder, "--limit", "1", "--json"]);
        let record = json::parse(&output.stdout).unwrap();
        assert_eq!(record.member("type").unwrap(), &Value::String("log".into()));
        let Value::Array(lines) = record.member("lines").unwrap() else {
            panic!("expected diagnostics");
        };
        lines.clone()
    };
    assert!(read("diagnostic").is_empty());
    let root = s.folder("diagnostic");
    run(&[root.to_str().unwrap(), "--auto", "--name", "diagnostic"]);
    let lines = read("DIAGNOSTIC");
    assert_eq!(lines.len(), 1);
    assert_eq!(
        lines[0].member("event").unwrap(),
        &Value::String("run_finished".into())
    );
    assert!(read("different").is_empty());
    assert!(String::from_utf8_lossy(&run(&["logs"]).stdout).contains("run_finished"));
}

#[test]
fn state_schema_is_initialized_once_and_unknown_versions_fail_closed() {
    let s = Sandbox::new();
    s.configure_tzim();
    let root = s.folder("state-schema");
    let root = root.to_str().unwrap();
    let marker = s.root.join("config/state/schema.json");
    assert!(!marker.exists());
    assert!(s.run(&["scan", root]).status.success());
    let initial = fs::read(&marker).unwrap();
    let schema = auto_tzim_core::json::parse(&initial).unwrap();
    assert_eq!(schema.integer("schema").unwrap(), 1);
    assert!(schema.member("created").is_ok());
    assert!(s.run(&[root, "--auto"]).status.success());
    assert_eq!(fs::read(&marker).unwrap(), initial);

    fs::write(&marker, br#"{"schema":999}"#).unwrap();
    let calls = s.root.join("tzim-calls");
    let before = fs::read(&calls).unwrap();
    for args in [
        vec!["run", root, "--auto"],
        vec!["scan", root],
        vec!["status", "--json"],
        vec!["history", "--json"],
    ] {
        let output = s.run(&args);
        assert_eq!(output.status.code(), Some(7), "{args:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("unsupported state schema: 999"));
    }
    assert_eq!(fs::read(calls).unwrap(), before);
}

#[test]
fn disabled_profile_also_blocks_its_explicit_path() {
    let s = Sandbox::new();
    s.configure_tzim();
    let folder = s.folder("managed");
    let root = folder.to_str().unwrap();
    assert!(s
        .run(&["folder", "add", root, "--name", "saved"])
        .status
        .success());
    assert!(s.run(&["folder", "disable", "saved"]).status.success());
    for args in [
        vec!["scan", "--folder", "saved"],
        vec!["scan", root],
        vec![root, "--auto", "--force"],
    ] {
        let output = s.run(&args);
        assert_eq!(output.status.code(), Some(6), "{args:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("folder_disabled"));
    }
    assert!(s.run(&["folder", "enable", "saved"]).status.success());
    let scan = s.run(&["scan", root, "--json"]);
    assert!(scan.status.success());
    let record = auto_tzim_core::json::parse(&scan.stdout).unwrap();
    assert_eq!(
        record.member("folder").unwrap(),
        &auto_tzim_core::json::Value::String("saved".into())
    );
}

#[test]
fn quiet_processing_preserves_saved_plans_and_requested_json() {
    let s = Sandbox::new();
    s.configure_tzim();
    let folder = s.folder("quiet-case");
    let root = folder.to_str().unwrap();
    let scan = s.run(&["scan", root, "-q"]);
    assert!(scan.status.success());
    assert!(scan.stdout.is_empty());
    assert_eq!(
        fs::read_dir(s.root.join("config/state/plans"))
            .unwrap()
            .count(),
        1
    );

    let run = s.run(&[root, "--auto", "--quiet"]);
    assert!(run.status.success());
    assert!(run.stdout.is_empty());

    let json = s.run(&[root, "--dry-run", "--quiet", "--json"]);
    assert!(json.status.success());
    let record = auto_tzim_core::json::parse(&json.stdout).unwrap();
    assert_eq!(
        record.member("type").unwrap(),
        &auto_tzim_core::json::Value::String("plan".into())
    );

    let refused = s.run(&[root, "--quiet"]);
    assert_eq!(refused.status.code(), Some(6));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("confirmation requires a terminal"));
}

#[test]
fn plan_lifecycle_records_supersession_and_use_without_rewriting_plans() {
    use auto_tzim_core::json::{self, Value};

    let s = Sandbox::new();
    s.configure_tzim();
    let folder = s.folder("lifecycle");
    let root = folder.to_str().unwrap();
    let plans = s.root.join("config/state/plans");
    let scan = || {
        let output = s.run(&["scan", root, "--json"]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let record = json::parse(&output.stdout).unwrap();
        let Value::String(id) = record.member("plan_id").unwrap() else {
            panic!("expected plan id");
        };
        id.clone()
    };
    let first = scan();
    let first_file = plans.join(format!("{first}.json"));
    let first_bytes = fs::read(&first_file).unwrap();
    let second = scan();
    let second_file = plans.join(format!("{second}.json"));
    let second_bytes = fs::read(&second_file).unwrap();
    let output = s.run(&["run", root, "--auto", "--plan", &second]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let bytes = fs::read(plans.join("log.jsonl")).unwrap();
    let events: Vec<_> = bytes
        .split(|&byte| byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| json::parse(line).unwrap())
        .collect();
    assert_eq!(events.len(), 2);
    assert_eq!(
        events[0].member("event").unwrap(),
        &Value::String("superseded".into())
    );
    assert_eq!(events[0].member("plan_id").unwrap(), &Value::String(first));
    assert_eq!(
        events[0].member("replaced_by").unwrap(),
        &Value::String(second.clone())
    );
    assert_eq!(
        events[1].member("event").unwrap(),
        &Value::String("used".into())
    );
    assert_eq!(events[1].member("plan_id").unwrap(), &Value::String(second));
    assert!(events[1].member("run_id").is_ok());
    assert_eq!(fs::read(first_file).unwrap(), first_bytes);
    assert_eq!(fs::read(second_file).unwrap(), second_bytes);
}

#[test]
fn apply_retains_selected_plan_and_prunes_only_expired_application_records() {
    use auto_tzim_core::json::{self, Value};
    use std::time::Duration;

    let s = Sandbox::new();
    s.configure_tzim();
    let folder = s.folder("retention");
    let user_file = folder.join("untouched.txt");
    fs::write(&user_file, b"user data").unwrap();
    let root = folder.to_str().unwrap();
    let state = s.root.join("config/state");
    let run = |args: &[&str]| {
        let output = s.run(args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        output
    };
    let id = |output: &Output, field: &str| {
        let record = json::parse(&output.stdout).unwrap();
        let Value::String(id) = record.member(field).unwrap() else {
            panic!("expected id");
        };
        id.clone()
    };
    let age = |file: &std::path::Path| {
        fs::File::options()
            .write(true)
            .open(file)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(91 * 24 * 60 * 60))
            .unwrap();
    };

    let plan = id(&run(&["scan", root, "--json"]), "plan_id");
    let plan_file = state.join("plans").join(format!("{plan}.json"));
    age(&plan_file);
    let used = id(
        &run(&["run", root, "--auto", "--plan", &plan, "--json"]),
        "run_id",
    );
    let old_run = state.join("runs").join(used);
    assert!(plan_file.is_file());
    age(&old_run.join("run.json"));

    let config = fs::read_to_string(s.config()).unwrap();
    let retention = |days| {
        fs::write(
            s.config(),
            format!("{config}\nstate_retention_days = {days}\n"),
        )
        .unwrap()
    };
    retention(-1);
    let invalid = s.run(&["config", "validate"]);
    assert_eq!(invalid.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("state_retention_days"));

    retention(0);
    run(&["run", root, "--auto", "--json"]);
    assert!(plan_file.is_file());
    assert!(old_run.is_dir());

    retention(1);
    let shortly_old = SystemTime::now() - Duration::from_secs(2 * 24 * 60 * 60);
    for path in [&plan_file, &old_run.join("run.json")] {
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(shortly_old)
            .unwrap();
    }
    let recent = run(&["run", root, "--auto", "--json"]);
    let kept = id(&recent, "run_id");
    let recent_plan = state
        .join("plans")
        .join(format!("{}.json", id(&recent, "plan_id")));
    let kept_run = state.join("runs").join(kept);
    assert!(!plan_file.exists());
    assert!(!old_run.exists());
    assert!(kept_run.is_dir());

    age(&kept_run.join("run.json"));
    age(&recent_plan);
    fs::write(kept_run.join("note.txt"), b"keep separately added data").unwrap();
    run(&[root, "--auto", "--json"]);
    assert_eq!(
        fs::read(kept_run.join("note.txt")).unwrap(),
        b"keep separately added data"
    );
    assert!(!recent_plan.exists());
    assert_eq!(fs::read(user_file).unwrap(), b"user data");
}

#[test]
fn color_applies_only_to_human_status_labels() {
    let s = Sandbox::new();
    s.configure_tzim();
    let folder = s.folder("color");
    let file = folder.join("image.png");
    fs::write(&file, b"fixture").unwrap();
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(SystemTime::now() - std::time::Duration::from_secs(120))
        .unwrap();
    let path = folder.to_str().unwrap();
    let with_color = |args: &[&str], vars: &[(&str, &str)]| {
        let output = s.run_scenario(args, vars);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout.contains(&0x1b)
    };
    assert!(with_color(&["--color", "always", "scan", path], &[]));
    assert!(!with_color(
        &["scan", path, "--color", "always", "--json"],
        &[]
    ));
    assert!(!with_color(
        &[path, "--dry-run", "--no-color"],
        &[("CLICOLOR_FORCE", "1")]
    ));
    assert!(with_color(
        &["scan", path],
        &[("NO_COLOR", ""), ("CLICOLOR_FORCE", "1")]
    ));
    assert!(!with_color(
        &["scan", path],
        &[("NO_COLOR", "1"), ("CLICOLOR_FORCE", "1")]
    ));
    assert!(!with_color(&["scan", path], &[("CLICOLOR_FORCE", "0")]));
}
