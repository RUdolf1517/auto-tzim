//! Local structured diagnostics for apply invocations.

use crate::{json, planner};
use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::{Duration, SystemTime};

const CURRENT: &str = "auto-tzim.log";
const PREVIOUS: &str = "auto-tzim.log.1";
const ROTATE_BYTES: u64 = 1024 * 1024;
const MAX_AGE: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// Append an event while the caller holds the run lock.
pub fn record(
    directory: &Path,
    folder: Option<&str>,
    event: &str,
    message: &str,
) -> io::Result<()> {
    use planner::json_string;

    crate::history::private_directory(directory)?;
    let timestamp = planner::format_timestamp(SystemTime::now())?;
    let folder = folder.map_or_else(|| "null".into(), json_string);
    let line = format!(
        "{{\"schema\":1,\"ts\":{},\"folder\":{folder},\"event\":{},\"message\":{}}}\n",
        json_string(&timestamp),
        json_string(event),
        json_string(message)
    );
    if line.len() as u64 > ROTATE_BYTES {
        return Err(io::Error::other("diagnostic event exceeds log limit"));
    }
    let path = directory.join(CURRENT);
    let previous = directory.join(PREVIOUS);
    if fs::symlink_metadata(&previous).is_ok_and(|metadata| {
        metadata
            .modified()
            .ok()
            .and_then(|time| time.elapsed().ok())
            .is_some_and(|age| age > MAX_AGE)
    }) {
        fs::remove_file(&previous)?;
    }
    let open = || {
        OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .mode(0o600)
            .custom_flags(crate::staging::SOURCE_FLAGS)
            .open(&path)
    };
    let mut file = open()?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(io::Error::other("expected regular diagnostic log"));
    }
    let len = metadata.len();
    let mut tail = *b"\n";
    if len != 0 {
        file.seek(SeekFrom::End(-1))?;
        file.read_exact(&mut tail)?;
    }
    if len.saturating_add(line.len() as u64) > ROTATE_BYTES || tail[0] != b'\n' {
        drop(file);
        fs::rename(&path, &previous)?;
        file = open()?;
    }
    file.write_all(line.as_bytes())?;
    file.sync_all()?;
    File::open(directory)?.sync_all()
}

/// Return up to the latest matching events in chronological order.
pub fn list(directory: &Path, folder: Option<&str>, limit: usize) -> io::Result<Vec<json::Value>> {
    let mut latest = VecDeque::new();
    if limit == 0 {
        return Ok(Vec::new());
    }
    let cutoff = planner::format_timestamp(SystemTime::now() - MAX_AGE)?;
    for name in [PREVIOUS, CURRENT] {
        let file = match OpenOptions::new()
            .read(true)
            .custom_flags(crate::staging::SOURCE_FLAGS)
            .open(directory.join(name))
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.len() > ROTATE_BYTES {
            return Err(io::Error::other("invalid diagnostic log"));
        }
        let mut reader = BufReader::new(file);
        let mut line = Vec::new();
        loop {
            line.clear();
            let count = reader
                .by_ref()
                .take(ROTATE_BYTES + 1)
                .read_until(b'\n', &mut line)?;
            if count as u64 > ROTATE_BYTES {
                return Err(io::Error::other("oversized diagnostic record"));
            }
            if !line.ends_with(b"\n") {
                break;
            }
            let value = json::parse(&line).map_err(io::Error::other)?;
            let timestamp = field(&value, "ts")?;
            if timestamp < cutoff.as_str()
                || folder.is_some_and(|name| {
                    !field(&value, "folder")
                        .is_ok_and(|stored| stored.to_lowercase() == name.to_lowercase())
                })
            {
                continue;
            }
            if latest.len() == limit {
                latest.pop_front();
            }
            latest.push_back(value);
        }
    }
    Ok(latest.into())
}

pub fn summary(value: &json::Value) -> io::Result<String> {
    Ok(format!(
        "{} {} {}",
        field(value, "ts")?,
        field(value, "event")?,
        planner::json_string(field(value, "message")?)
    ))
}

fn field<'a>(value: &'a json::Value, name: &str) -> io::Result<&'a str> {
    match value.member(name).map_err(io::Error::other)? {
        json::Value::String(value) => Ok(value),
        _ => Err(io::Error::other("expected diagnostic string")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn rotates_and_ignores_only_incomplete_tail() {
        struct Fixture(PathBuf);
        impl Drop for Fixture {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let fixture = Fixture(
            std::env::temp_dir().join(format!("auto-tzim-log-{}", planner::plan_id().unwrap())),
        );
        let message = "x".repeat(600_000);
        record(&fixture.0, Some("A"), "start", &message).unwrap();
        record(&fixture.0, Some("B"), "finish", &message).unwrap();
        assert!(fixture.0.join(PREVIOUS).is_file());
        assert_eq!(list(&fixture.0, None, 2).unwrap().len(), 2);
        let only = list(&fixture.0, Some("a"), 1).unwrap();
        assert_eq!(field(&only[0], "event").unwrap(), "start");

        OpenOptions::new()
            .append(true)
            .open(fixture.0.join(CURRENT))
            .unwrap()
            .write_all(b"{")
            .unwrap();
        assert_eq!(list(&fixture.0, None, 2).unwrap().len(), 2);
        record(&fixture.0, Some("B"), "recovery", "continued").unwrap();
        let latest = list(&fixture.0, None, 2).unwrap();
        assert_eq!(field(&latest[0], "event").unwrap(), "finish");
        assert_eq!(field(&latest[1], "event").unwrap(), "recovery");
    }
}
