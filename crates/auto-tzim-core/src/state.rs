//! Version marker shared by state readers and writers.

use crate::{json, planner, staging::SOURCE_FLAGS};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::SystemTime;

const MARKER: &str = "schema.json";

/// A missing marker is accepted for state created by earlier development builds.
pub fn validate(directory: &Path) -> io::Result<bool> {
    let path = directory.join(MARKER);
    let file = match OpenOptions::new()
        .read(true)
        .custom_flags(SOURCE_FLAGS)
        .open(path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("expected regular state schema marker"));
    }
    let mut bytes = Vec::new();
    file.take(json::MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    let document = json::parse(&bytes).map_err(io::Error::other)?;
    let version = document.integer("schema").map_err(io::Error::other)?;
    if version != 1 {
        return Err(io::Error::other(format!(
            "unsupported state schema: {version}"
        )));
    }
    Ok(true)
}

/// Publish the marker once, including when several scans initialize state concurrently.
pub fn initialize(directory: &Path) -> io::Result<()> {
    if validate(directory)? {
        return Ok(());
    }
    crate::config::create_private_directory(directory)
        .map_err(|error| io::Error::other(error.to_string()))?;
    crate::history::private_directory(directory)?;
    let temp = directory.join(format!(".schema-{}.tmp", planner::plan_id()?));
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)?;
    let publish = (|| {
        let created = planner::json_string(&planner::format_timestamp(SystemTime::now())?);
        writeln!(output, "{{\"schema\":1,\"created\":{created}}}")?;
        output.sync_all()?;
        match fs::hard_link(&temp, directory.join(MARKER)) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                if validate(directory)? {
                    Ok(())
                } else {
                    Err(io::Error::other(
                        "state schema disappeared during initialization",
                    ))
                }
            }
            Err(error) => Err(error),
        }
    })();
    let cleanup = fs::remove_file(temp);
    publish?;
    cleanup?;
    File::open(directory)?.sync_all()?;
    if let Some(parent) = directory
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        File::open(parent)?.sync_all()?;
    }
    Ok(())
}
