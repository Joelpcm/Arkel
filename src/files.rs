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

/// Open a file the game can touch, for reading. Unlike `no_links` followed by
/// an `open`, every folder is opened from the one before without following
/// links, so nothing can be swapped in the middle.
pub fn open(root: &Path, relative: &Path) -> Result<fs::File> {
    use rustix::fs::{Mode, OFlags, openat};
    let safe = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW;
    let mut pieces = relative.components().peekable();
    let mut folder = fs::File::open(root)?;
    while let Some(piece) = pieces.next() {
        let std::path::Component::Normal(name) = piece else { return Err(bad_path()) };
        // Opening a pipe would wait for ever without NONBLOCK.
        let last = pieces.peek().is_none();
        let flags = safe | if last { OFlags::NONBLOCK } else { OFlags::DIRECTORY };
        let next = match openat(&folder, name, flags, Mode::empty()) {
            Ok(next) => fs::File::from(next),
            // Not a folder: that is also what a link to one gives.
            Err(rustix::io::Errno::LOOP | rustix::io::Errno::NOTDIR) => return Err(bad_path()),
            Err(error) => return Err(std::io::Error::from(error).into()),
        };
        if last {
            return if next.metadata()?.is_file() { Ok(next) } else { Err(bad_path()) };
        }
        folder = next;
    }
    Err(bad_path())
}

/// The content of a file the game can touch, unless it is too big.
pub fn read(root: &Path, relative: &Path, most: u64) -> Result<Vec<u8>> {
    use std::io::Read;
    let mut raw = Vec::new();
    open(root, relative)?.take(most + 1).read_to_end(&mut raw)?;
    if raw.len() as u64 > most { Err(Error::invalid("too_big", "That file is too big")) } else { Ok(raw) }
}

fn bad_path() -> Error {
    Error::invalid("bad_path", "That path is not allowed")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn reads_only_plain_files_inside() {
        let base = tempfile::tempdir().unwrap();
        let (root, secret) = (base.path().join("saved"), base.path().join("secret"));
        fs::create_dir_all(root.join("Config")).unwrap();
        fs::create_dir(&secret).unwrap();
        fs::write(secret.join("key"), "secret").unwrap();
        fs::write(root.join("Config/Game.ini"), "text").unwrap();
        symlink(&secret, root.join("folder")).unwrap();
        symlink(secret.join("key"), root.join("link")).unwrap();
        rustix::fs::mkfifoat(rustix::fs::CWD, root.join("pipe"), rustix::fs::Mode::RUSR).unwrap();

        let get = |path: &str, most| read(&root, Path::new(path), most);
        assert_eq!(get("Config/Game.ini", 4).unwrap(), b"text");
        assert_eq!(get("Config/Game.ini", 3).unwrap_err().code, "too_big");
        for path in ["folder/key", "link", "pipe", "Config", "../secret/key", "", "/etc/passwd"] {
            assert_eq!(get(path, 100).unwrap_err().code, "bad_path", "{path}");
        }
        assert!(get("missing", 100).is_err());
    }
}
