//! Only one panel for each data folder. Two of them would both run the
//! scheduled tasks, and each would take what the other one does to a map for
//! a crash.

use crate::error::{Error, Result};
use rustix::fs::{FlockOperation, flock};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Seek, Write},
    path::Path,
};

const FILE: &str = "arkel.lock";

/// Held while the panel runs: the system lets it go when the process ends,
/// even if it is killed.
#[derive(Debug)]
pub struct Lock(#[allow(dead_code)] File);

/// Take the folder, or say who has it.
pub fn take(data_dir: &Path, listen: &str) -> Result<Lock> {
    std::fs::create_dir_all(data_dir)?;
    let mut file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(data_dir.join(FILE))?;
    if flock(&file, FlockOperation::NonBlockingLockExclusive).is_err() {
        let mut other = String::new();
        let _ = file.read_to_string(&mut other);
        let other = other.trim();
        return Err(Error::conflict(
            "folder_in_use",
            format!(
                "Another Arkel is already using {} ({}). Stop it first: two panels on the same folder would both run the tasks",
                data_dir.display(),
                if other.is_empty() { "unknown" } else { other }
            ),
        ));
    }
    file.set_len(0)?;
    file.rewind()?;
    write!(file, "process {}, listening on {listen}", std::process::id())?;
    file.flush()?;
    Ok(Lock(file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_panel_is_refused_until_the_first_ends() {
        let dir = tempfile::tempdir().unwrap();
        let first = take(dir.path(), "0.0.0.0:8080").unwrap();
        let error = take(dir.path(), "0.0.0.0:8081").unwrap_err();
        assert_eq!(error.code, "folder_in_use");
        assert!(error.message.contains("0.0.0.0:8080"), "{}", error.message);
        drop(first);
        take(dir.path(), "0.0.0.0:8081").unwrap();
    }
}
