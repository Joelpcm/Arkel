//! Memory, processor and players of each server over time.

use crate::{app::App, db::now, error::Result, live::Runtime};
use rusqlite::params;
use serde::Serialize;

const EVERY: i64 = 60;
const KEEP: i64 = 30 * 86400;
/// Points a chart can show.
const POINTS: i64 = 240;

/// The sample due now, if any. A map that is still loading has no players.
pub fn due(live: &mut Runtime) -> Option<(f64, u64, usize)> {
    let usage = live.usage.as_ref()?;
    if now() - live.sampled_at < EVERY {
        return None;
    }
    live.sampled_at = now();
    Some((usage.cpu_percent, usage.memory, live.players.len()))
}

pub fn note(app: &App, id: &str, (cpu, memory, players): (f64, u64, usize)) -> Result<()> {
    app.db.with(|c| {
        let at = now() / EVERY * EVERY;
        c.prepare_cached("INSERT OR REPLACE INTO usage VALUES (?1, ?2, ?3, ?4, ?5)")?.execute(params![
            id,
            at,
            cpu,
            memory as i64,
            players as i64
        ])?;
        c.prepare_cached("DELETE FROM usage WHERE server_id = ?1 AND at < ?2")?.execute(params![id, at - KEEP])
    })?;
    Ok(())
}

#[derive(Serialize)]
pub struct Point {
    pub at: i64,
    /// Averages of the interval.
    pub cpu: f64,
    pub memory: f64,
    /// The most there were at once.
    pub players: i64,
}

#[derive(Serialize)]
pub struct History {
    pub from: i64,
    pub to: i64,
    /// Seconds between points. A longer gap means the map was stopped.
    pub step: i64,
    pub points: Vec<Point>,
}

pub fn read(app: &App, id: &str, hours: i64) -> Result<History> {
    let span = hours.clamp(1, KEEP / 3600) * 3600;
    let step = (span / POINTS / EVERY).max(1) * EVERY;
    let to = now();
    let from = (to - span) / step * step;
    let points = app.db.with(|c| {
        c.prepare(
            "SELECT at / ?3 * ?3, avg(cpu), avg(memory), max(players) FROM usage
             WHERE server_id = ?1 AND at >= ?2 GROUP BY 1 ORDER BY 1",
        )?
        .query_map(params![id, from, step], |r| {
            Ok(Point { at: r.get(0)?, cpu: r.get(1)?, memory: r.get(2)?, players: r.get(3)? })
        })?
        .collect()
    })?;
    Ok(History { from, to, step, points })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Usage;

    #[test]
    fn one_sample_each_minute() {
        let mut live = Runtime::default();
        assert!(due(&mut live).is_none(), "nothing to note while stopped");
        live.usage = Some(Usage { cpu_percent: 1.0, memory: 2 });
        assert!(due(&mut live).is_some());
        assert!(due(&mut live).is_none());
    }
}
