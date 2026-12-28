//! Installing a new version of the panel itself.
//!
//! The panel does not do it by itself: it is what gets replaced. It leaves one word in
//! `update/request`, and `scripts/update.sh`, that systemd runs in the machine,
//! does the rest and writes down how it goes in `update/state` and `update/log`.

use crate::{
    app::App,
    auth::audit,
    db::now,
    error::{Error, Result},
    files, news, panel_backup,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

/// systemd takes a request at once.
const ANSWER: i64 = 60;
/// `update.sh` touches the state every 30 seconds.
const SILENCE: i64 = 180;
const LOG: i64 = 8 * 1024;
/// The version that ran last.
const RAN: &str = "panel.version";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Want {
    /// Look for a new version now.
    Check,
    Install,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Running,
    Done,
    Failed,
}

/// How the last request goes, or went.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct State {
    pub want: Want,
    pub status: Status,
    /// `download`, `build` or `start`; nothing until somebody takes it.
    pub step: Option<String>,
    pub error: Option<String>,
    pub started_at: i64,
    /// When it was last heard of.
    pub at: i64,
}

fn folder(app: &App) -> PathBuf {
    app.config.data_dir.join("update")
}

fn modified(path: &Path) -> Option<i64> {
    let at = fs::metadata(path).ok()?.modified().ok()?;
    Some(at.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64)
}

fn wanted(word: &str) -> Option<Want> {
    match word {
        "check" => Some(Want::Check),
        "install" => Some(Want::Install),
        _ => None,
    }
}

/// `install 1798322795`, and then a line for each thing that happens:
/// `step build`, `failed start`, `done`.
fn parse(text: &str, at: i64, now: i64) -> Option<State> {
    let mut lines = text.lines();
    let (want, started_at) = lines.next()?.split_once(' ')?;
    let mut state = State {
        want: wanted(want)?,
        status: Status::Running,
        step: None,
        error: None,
        started_at: started_at.parse().ok()?,
        at,
    };
    for line in lines {
        match line.split_once(' ').unwrap_or((line, "")) {
            ("step", step) => state.step = Some(step.to_owned()),
            ("failed", why) => (state.status, state.error) = (Status::Failed, Some(why.to_owned())),
            ("done", _) => state.status = Status::Done,
            _ => {}
        }
    }
    if state.status == Status::Running && now - at > SILENCE {
        (state.status, state.error) = (Status::Failed, Some("interrupted".into()));
    }
    Some(state)
}

pub fn state(app: &App) -> Option<State> {
    let (request, state) = (folder(app).join("request"), folder(app).join("state"));
    if let (Some(at), Ok(word)) = (modified(&request), fs::read_to_string(&request)) {
        let lost = now() - at > ANSWER;
        return Some(State {
            want: wanted(word.trim())?,
            status: if lost { Status::Failed } else { Status::Running },
            step: None,
            error: lost.then(|| "no_answer".into()),
            started_at: at,
            at,
        });
    }
    parse(&fs::read_to_string(&state).ok()?, modified(&state)?, now())
}

/// The end of what the machine wrote while doing it.
pub fn log(app: &App) -> Result<String> {
    let Ok(mut file) = fs::File::open(folder(app).join("log")) else { return Ok(String::new()) };
    let start = file.metadata()?.len().saturating_sub(LOG as u64);
    file.seek(SeekFrom::Start(start))?;
    let mut raw = Vec::new();
    file.take(LOG as u64).read_to_end(&mut raw)?;
    let text = String::from_utf8_lossy(&raw);
    // Not half a line.
    Ok(if start > 0 { text.split_once('\n').map_or("", |(_, rest)| rest).into() } else { text.into() })
}

/// Leave a request for the machine.
pub async fn ask(app: &App, want: Want) -> Result<()> {
    if !app.config.updates {
        return Err(Error::conflict("no_updater", "This installation cannot update itself"));
    }
    if state(app).is_some_and(|state| state.status == Status::Running) {
        return Err(Error::conflict("already_updating", "It is already being done"));
    }
    if want == Want::Install {
        if news::latest(app).is_none() {
            return Err(Error::conflict("panel_up_to_date", "There is no newer version"));
        }
        if app.ops.busy(None) {
            return Err(Error::conflict("busy", "Another operation is running"));
        }
        panel_backup::make(app).await?;
    }
    let word = match want {
        Want::Check => "check",
        Want::Install => "install",
    };
    fs::create_dir_all(folder(app))?;
    files::write(&folder(app).join("request"), word.as_bytes())
}

/// Write down that this is another version than last time.
pub fn started(app: &App) -> Result<()> {
    let version = env!("CARGO_PKG_VERSION");
    let before = app.db.setting(RAN)?;
    if before.as_deref() == Some(version) {
        return Ok(());
    }
    if let Some(before) = before {
        tracing::info!("updated from {before} to {version}");
        audit(&app.db, None, "settings.panel_updated", None, &format!("{before} → {version}"));
    }
    app.db.set_setting(RAN, Some(version))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_machine_writes() {
        let read = |text: &str| parse(text, 1000, 1100);
        let state = read("install 900\nstep download\nstep build\n").unwrap();
        assert_eq!((state.want, state.status, state.started_at), (Want::Install, Status::Running, 900));
        assert_eq!(state.step.as_deref(), Some("build"));
        let state = read("install 900\nstep start\nfailed start\n").unwrap();
        assert_eq!((state.status, state.error.as_deref()), (Status::Failed, Some("start")));
        assert_eq!(read("check 900\ndone\n").unwrap().status, Status::Done);
        assert!(read("").is_none() && read("rm 900\n").is_none() && read("install\n").is_none());

        // The machine was switched off in the middle.
        let state = parse("install 900\nstep build\n", 1000, 1000 + SILENCE + 1).unwrap();
        assert_eq!((state.status, state.error.as_deref()), (Status::Failed, Some("interrupted")));
        assert_eq!(parse("install 900\ndone\n", 1000, 99_999).unwrap().status, Status::Done);
    }
}
