//! Scheduled tasks.

use crate::{
    app::App,
    backup::{self, Reason},
    crypto,
    db::now,
    error::{Error, Result},
    servers, users,
};
use chrono::{DateTime, Utc};
use croner::Cron;
use parking_lot::Mutex;
use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, str::FromStr, sync::Arc, time::Duration};

const TURN: Duration = Duration::from_secs(10);
/// A task the panel could not run in this time is left for the next one.
const LATE: i64 = 600;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    Backup,
    Start,
    Stop {
        minutes: u32,
    },
    Restart {
        minutes: u32,
    },
    /// Remove the wild dinos; the map fills up again with new ones.
    WipeDinos,
    /// Text for the chat.
    Message {
        text: String,
    },
    Command {
        command: String,
    },
}

impl Action {
    fn check(&self) -> Result<()> {
        match self {
            Self::Backup | Self::Start | Self::WipeDinos => Ok(()),
            Self::Stop { minutes } | Self::Restart { minutes } => servers::check_minutes(*minutes),
            Self::Message { text: command } | Self::Command { command } => servers::check_command(command),
        }
    }

    /// What somebody needs to be allowed to do to schedule it.
    pub fn permission(&self) -> &'static str {
        match self {
            Self::Backup => "backups.create",
            Self::Start | Self::Stop { .. } | Self::Restart { .. } => "servers.power",
            Self::WipeDinos | Self::Message { .. } | Self::Command { .. } => "console.command",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Task {
    pub id: String,
    pub server: String,
    pub action: Action,
    /// Five-field cron expression, in `timezone`.
    pub schedule: String,
    pub timezone: String,
    pub enabled: bool,
    pub next_at: Option<i64>,
    pub last_at: Option<i64>,
    /// `done`, `failed`, `skipped` (nothing to do), `cancelled` or
    /// `missed`.
    pub last_status: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Deserialize)]
pub struct NewTask {
    pub action: Action,
    pub schedule: String,
    pub timezone: String,
    #[serde(default = "yes")]
    pub enabled: bool,
}

fn yes() -> bool {
    true
}

fn read(row: &Row) -> rusqlite::Result<Task> {
    let json: String = row.get(2)?;
    let action = serde_json::from_str(&json)
        .map_err(|error| rusqlite::Error::FromSqlConversionFailure(2, rusqlite::types::Type::Text, Box::new(error)))?;
    Ok(Task {
        id: row.get(0)?,
        server: row.get(1)?,
        action,
        schedule: row.get(3)?,
        timezone: row.get(4)?,
        enabled: row.get(5)?,
        next_at: row.get(6)?,
        last_at: row.get(7)?,
        last_status: row.get(8)?,
        last_error: row.get(9)?,
    })
}

const COLUMNS: &str = "id, server_id, action, schedule, timezone, enabled, next_at, last_at, last_status, last_error";

fn select(app: &App, filter: &str, value: &str) -> Result<Vec<Task>> {
    app.db.with(|c| {
        let mut query = c.prepare(&format!("SELECT {COLUMNS} FROM tasks WHERE {filter} ORDER BY created_at, rowid"))?;
        query.query_map([value], read)?.collect()
    })
}

pub fn list(app: &App, server: &str) -> Result<Vec<Task>> {
    select(app, "server_id = ?1", server)
}

pub fn get(app: &App, server: &str, id: &str) -> Result<Task> {
    let sql = format!("SELECT {COLUMNS} FROM tasks WHERE server_id = ?1 AND id = ?2");
    app.db.with(|c| c.query_row(&sql, [server, id], read).optional())?.ok_or_else(|| Error::not_found("Task"))
}

/// When a schedule happens next, in Unix time.
fn next(schedule: &str, timezone: &str, after: i64) -> Result<i64> {
    let bad = || Error::invalid("bad_schedule", "The schedule is not valid");
    // Five fields only: seconds would allow a task every second.
    if schedule.split_whitespace().count() != 5 {
        return Err(bad());
    }
    let zone = chrono_tz::Tz::from_str(timezone).map_err(|_| bad())?;
    let cron = Cron::from_str(schedule).map_err(|_| bad())?;
    let after = DateTime::<Utc>::from_timestamp(after, 0).unwrap_or_default().with_timezone(&zone);
    Ok(cron.find_next_occurrence(&after, false).map_err(|_| bad())?.timestamp())
}

pub fn create(app: &App, server: &str, new: NewTask) -> Result<Task> {
    new.action.check()?;
    let at = next(&new.schedule, &new.timezone, now())?;
    let id = crypto::new_id();
    let action = serde_json::to_string(&new.action)?;
    app.db.with(|c| {
        c.execute(
            "INSERT INTO tasks (id, server_id, action, schedule, timezone, enabled, created_at, next_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![id, server, action, new.schedule, new.timezone, new.enabled, now(), at],
        )
    })?;
    get(app, server, &id)
}

pub fn update(app: &App, server: &str, id: &str, new: NewTask) -> Result<Task> {
    get(app, server, id)?;
    new.action.check()?;
    let at = next(&new.schedule, &new.timezone, now())?;
    let action = serde_json::to_string(&new.action)?;
    app.db.with(|c| {
        c.execute(
            "UPDATE tasks SET action = ?2, schedule = ?3, timezone = ?4, enabled = ?5, next_at = ?6 WHERE id = ?1",
            params![id, action, new.schedule, new.timezone, new.enabled, at],
        )
    })?;
    get(app, server, id)
}

/// Give a server the tasks of another one.
pub fn copy(app: &App, from: &str, to: &str) -> Result<()> {
    for Task { action, schedule, timezone, enabled, .. } in list(app, from)? {
        create(app, to, NewTask { action, schedule, timezone, enabled })?;
    }
    Ok(())
}

pub fn delete(app: &App, server: &str, id: &str) -> Result<()> {
    get(app, server, id)?;
    app.db.with(|c| c.execute("DELETE FROM tasks WHERE id = ?1", [id]))?;
    Ok(())
}

fn finish(app: &App, task: &Task, status: &str, error: Option<&str>) -> Result<()> {
    app.db.with(|c| {
        c.execute(
            "UPDATE tasks SET last_at = ?2, last_status = ?3, last_error = ?4 WHERE id = ?1",
            params![task.id, now(), status, error],
        )
    })?;
    Ok(())
}

/// Leave a task for its next time. Fails if somebody changed it meanwhile.
fn put_off(app: &App, task: &Task) -> Result<Option<i64>> {
    let at = next(&task.schedule, &task.timezone, now()).ok();
    set_next(app, task, task.next_at, at)?;
    Ok(at)
}

fn set_next(app: &App, task: &Task, from: Option<i64>, to: Option<i64>) -> Result<()> {
    let sql = "UPDATE tasks SET next_at = ?3 WHERE id = ?1 AND next_at IS ?2";
    match app.db.with(|c| c.execute(sql, params![task.id, from, to]))? {
        0 => Err(Error::not_found("Task")),
        _ => Ok(()),
    }
}

/// Do what a task says. Returns whether there was something to do.
async fn perform(app: &App, task: &Task) -> Result<bool> {
    let id = &task.server;
    let running = app.engine.inspect_server(id).await?.is_some_and(|state| state.running);
    let operation = match &task.action {
        Action::Backup if !running && !backup::is_stale(app, id, false)? => return Ok(false),
        Action::Backup => backup::start(app, id, Reason::Scheduled, String::new())?,
        Action::Start if running => return Ok(false),
        Action::Start => servers::start(app, id, "start")?,
        _ if !running => return Ok(false),
        Action::Stop { minutes } => servers::stop(app, id, *minutes)?,
        Action::Restart { minutes } => servers::restart(app, id, *minutes)?,
        Action::WipeDinos => {
            servers::wipe_dinos(app, id).await?;
            return Ok(true);
        }
        Action::Message { text } => {
            servers::command(app, id, &format!("ServerChat {text}")).await?;
            return Ok(true);
        }
        Action::Command { command } => {
            servers::command(app, id, command).await?;
            return Ok(true);
        }
    };
    app.ops.wait(&operation.id).await?;
    Ok(true)
}

pub async fn run_task(app: &App, task: &Task) -> Result<()> {
    // Before doing it: with a full disk nothing can be written down
    // afterwards, and the task would be done again and again.
    // One that somebody runs by hand keeps its time.
    let next_at = if task.next_at.is_some() { put_off(app, task)? } else { None };
    let result = perform(app, task).await;
    // Another operation was running: try again in the next turn.
    if result.as_ref().is_err_and(|error| error.code == "busy") && task.next_at.is_some_and(|at| now() - at < LATE) {
        return set_next(app, task, next_at, task.next_at);
    }
    let (status, error) = match &result {
        Ok(true) => ("done", None),
        Ok(false) => ("skipped", None),
        Err(error) if error.code == "cancelled" => ("cancelled", None),
        Err(error) => ("failed", Some(error.code)),
    };
    finish(app, task, status, error)
}

pub async fn run(app: App) {
    if let Err(error) = users::trim_audit_log(&app, now()) {
        tracing::error!("audit log: {error}");
    }
    // A restart with a long warning must not hold the other tasks.
    let active = Arc::new(Mutex::new(HashSet::new()));
    loop {
        backup::clean(&app, Duration::from_secs(24 * 3600));
        match select(&app, "enabled = 1 AND next_at <= CAST(?1 AS INTEGER)", &now().to_string()) {
            Ok(due) => {
                for task in due {
                    if !active.lock().insert(task.id.clone()) {
                        continue;
                    }
                    let (app, active) = (app.clone(), active.clone());
                    tokio::spawn(async move {
                        let result = if task.next_at.is_some_and(|at| now() - at > LATE) {
                            put_off(&app, &task).and_then(|_| finish(&app, &task, "missed", None))
                        } else {
                            run_task(&app, &task).await
                        };
                        if let Err(error) = result {
                            tracing::error!("task: {error}");
                        }
                        active.lock().remove(&task.id);
                    });
                }
            }
            Err(error) => tracing::error!("tasks: {error}"),
        }
        tokio::time::sleep(TURN).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedules_follow_the_clock_of_the_place() {
        // 2027-03-28 is the night Madrid changes to summer time.
        let start = DateTime::parse_from_rfc3339("2027-03-27T12:00:00Z").unwrap().timestamp();
        let first = next("30 5 * * *", "Europe/Madrid", start).unwrap();
        assert_eq!(DateTime::from_timestamp(first, 0).unwrap().to_rfc3339(), "2027-03-28T03:30:00+00:00");
        assert_eq!(next("0 */6 * * *", "UTC", 0).unwrap(), 6 * 3600);
        for (schedule, zone) in [("* * * * * *", "UTC"), ("nonsense", "UTC"), ("0 0 * * *", "Mars/Base")] {
            assert_eq!(next(schedule, zone, 0).unwrap_err().code, "bad_schedule");
        }
    }
}
