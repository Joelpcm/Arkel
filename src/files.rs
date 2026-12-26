//! Files shared with the game containers.

use crate::{
    app::App,
    error::{Error, Result},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Create a folder of the data directory that the game can write to.
pub fn shared_dir(app: &App, relative: impl AsRef<Path>) -> Result<PathBuf> {
    let path = app.config.data_dir.join(relative);
    fs::create_dir_all(&path)?;
    own(app, &path)?;
    Ok(path)
}

/// Hand a file or folder over to the game's user.
pub fn own(app: &App, path: &Path) -> Result<()> {
    if let Some(user) = app.config.game_user {
        std::os::unix::fs::lchown(path, Some(user), Some(user))?;
    }
    Ok(())
}

/// Same, for everything under a folder. Links are never followed.
pub fn own_tree(app: &App, path: &Path) -> Result<()> {
    own(app, path)?;
    if fs::symlink_metadata(path)?.is_dir() {
        for entry in fs::read_dir(path)? {
            own_tree(app, &entry?.path())?;
        }
    }
    Ok(())
}

/// Replace a file in one step, readable only by its owner.
pub fn write(path: &Path, content: &[u8]) -> Result<()> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    let temporary = path.with_extension("arkel-tmp");
    // Never write through something the game left there.
    let _ = fs::remove_file(&temporary);
    let mut file = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&temporary)?;
    file.write_all(content)?;
    file.sync_all()?;
    fs::rename(&temporary, path)?;
    Ok(())
}

pub fn exists(path: &Path) -> bool {
    path.try_exists().unwrap_or(false)
}

/// Bytes under a folder.
pub fn size(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else { return 0 };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(meta) if meta.is_dir() => size(&entry.path()),
            Ok(meta) if meta.is_file() => meta.len(),
            _ => 0,
        })
        .sum()
}

/// Refuse paths the game could have redirected with a link: `relative` is
/// checked piece by piece from `root`, which the panel controls.
pub fn no_links(root: &Path, relative: &Path) -> Result<PathBuf> {
    let mut path = root.to_owned();
    for piece in relative.components() {
        let std::path::Component::Normal(piece) = piece else { return Err(bad_path()) };
        path.push(piece);
        if fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_symlink()) {
            return Err(bad_path());
        }
    }
    Ok(path)
}

fn bad_path() -> Error {
    Error::invalid("bad_path", "That path is not allowed")
}
