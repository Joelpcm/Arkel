//! Watches the containers: state, log, usage, players and crashes.

use crate::{
    app::App,
    census, chat,
    db::now,
    disk,
    engine::ContainerState,
    error::Result,
    game, history,
    live::{Event, Failure, Phase},
    mods, news, notify, players as people, rcon,
    servers::{self, Server},
    tribes, welcome,
};
use futures_util::{StreamExt, future::join_all};
use std::time::Duration;

const TURN: Duration = Duration::from_secs(3);
const PLAYERS_EVERY: i64 = 30;
/// More crashes than this within the window and the panel gives up.
const MAX_CRASHES: usize = 3;
const CRASH_WINDOW: i64 = 600;
/// Enough to include the start of any normal boot.
const LOG_TAIL: u32 = 3000;

pub async fn run(app: App) {
    let mut engine_up = None;
    let mut turn = 0_u32;
    // A download that was going on when the panel was cut off keeps changing
    // the game: no map can open until it is over.
    let mut files = app.game_lock.clone().try_write_owned().ok();
    let mut disk = disk::Watch::new(&app);
    loop {
        let up = app.engine.ping().await.is_ok();
        if engine_up != Some(up) {
            if up {
                tracing::info!("connected to Podman");
            } else {
                tracing::error!("Podman does not answer at {}", app.config.podman_socket);
            }
        }
        if engine_up != Some(up) || turn.is_multiple_of(20) {
            game::announce(&app).await;
            if let Err(error) = disk.look(&app) {
                tracing::error!("disk: {error}");
            }
            if let Err(error) = news::look(&app) {
                tracing::error!("news: {error}");
            }
            let owned = app.clone();
            tokio::spawn(async move {
                if let Err(error) = census::look(&owned).await {
                    tracing::warn!("census: {error}");
                }
            });
        }
        engine_up = Some(up);
        turn = turn.wrapping_add(1);
        if up && files.is_some() {
            if let Err(error) = app.engine.end_job("install").await {
                tracing::warn!("a download left behind: {error}");
            }
            files = None;
        }
        if up {
            match servers::list(&app) {
                Ok(list) => {
                    join_all(list.iter().map(|server| look(&app, server))).await;
                }
                Err(error) => tracing::error!("monitor: {error}"),
            }
        }
        tokio::select! {
            _ = tokio::time::sleep(TURN) => {}
            _ = app.live.woken() => {}
        }
    }
}

/// One look at one server.
pub async fn look(app: &App, server: &Server) {
    if let Err(error) = update(app, server).await {
        tracing::warn!(server = server.id, "monitor: {error}");
    }
    // It may have been edited or deleted meanwhile.
    if let Ok(server) = servers::get(app, &server.id) {
        servers::announce(app, &server);
    }
}

async fn update(app: &App, server: &Server) -> Result<()> {
    let id = &server.id;
    let epoch = app.live.with(id, |live| live.epoch);
    let state = app.engine.inspect_server(id).await?;
    let stale = || app.live.with(id, |live| live.epoch != epoch);
    if let Some(state) = state.clone().filter(|state| state.running) {
        return if stale() { Ok(()) } else { running(app, server, state).await };
    }
    // Read again now: a stop asked for meanwhile is not a crash. The operation
    // in course decides what a stopped container means.
    let server = servers::get(app, id)?;
    if app.ops.busy(Some(id)) || stale() { Ok(()) } else { stopped(app, &server, state) }
}

async fn running(app: &App, server: &Server, state: ContainerState) -> Result<()> {
    let id = &server.id;
    let follow = app.live.with(id, |live| {
        if live.started_at != state.started_at {
            // The log follower may already have seen it start.
            if live.started_at != 0 {
                live.begin(state.started_at);
            }
            live.started_at = state.started_at;
        }
        live.seen = true;
        live.failure = None;
        live.fingerprint = state.fingerprint;
        if live.phase != Phase::Stopping {
            live.phase = if live.ready_at.is_some() { Phase::Running } else { Phase::Starting };
        }
        !std::mem::replace(&mut live.following, true)
    });
    if follow {
        tokio::spawn(follow_log(app.clone(), id.clone()));
    }
    let (ready, whole, players_at) =
        app.live.with(id, |live| (live.ready_at.is_some(), live.complete_log, live.players_at));
    let usage = app.engine.usage(id);
    let players = async {
        // When the panel connects to a map that started long ago, the line
        // that says it is ready may be gone; RCON tells instead.
        let unknown = !ready && !whole && now() - state.started_at > 60;
        if (ready || unknown) && now() - players_at >= PLAYERS_EVERY {
            Some(servers::rcon_command(app, server, "ListPlayers", Duration::from_secs(5)).await)
        } else {
            None
        }
    };
    let (usage, players, chat) = tokio::join!(usage, players, chat::ask(app, server));
    if let Err(error) = chat {
        tracing::debug!(server = id, "chat: {error}");
    }
    let mut online = Vec::new();
    let sample = app.live.with(id, |live| {
        live.usage = usage.ok();
        if let Some(answer) = players {
            live.players_at = now();
            // A busy map can miss one question; keep the last answer.
            if let Ok(text) = answer {
                live.players = rcon::parse_players(&text);
                live.ready_at.get_or_insert(state.started_at);
                online = live.players.clone();
            }
        }
        history::due(live)
    });
    if let Some(sample) = sample {
        history::note(app, id, sample)?;
    }
    if !online.is_empty() {
        people::seen(app, id, &online)?;
    }
    Ok(())
}

fn stopped(app: &App, server: &Server, state: Option<ContainerState>) -> Result<()> {
    let id = &server.id;
    if !server.desired {
        app.live.with(id, |live| {
            if live.failure.is_none() {
                live.phase = Phase::Stopped;
            }
        });
        return Ok(());
    }
    let first_look = app.live.with(id, |live| !std::mem::replace(&mut live.seen, true));
    if first_look {
        // It was running when the panel or the machine stopped.
        if server.config.auto_start {
            tracing::info!(server = id, "starting again: it was running before");
            servers::start(app, id, "recover")?;
        } else {
            servers::set_desired(app, id, false)?;
        }
        return Ok(());
    }

    let retry_at = app.live.with(id, |live| live.failure.as_ref().map(|failure| failure.retry_at));
    match retry_at {
        // Already noted, waiting for its turn.
        Some(Some(at)) if at > now() => {}
        Some(Some(_)) => {
            // Forget the date first: if starting fails it counts as a crash.
            app.live.with(id, |live| live.failure = None);
            servers::start(app, id, "recover")?;
        }
        Some(None) => {}
        None => crashed(app, server, state.unwrap_or_default())?,
    }
    Ok(())
}

fn crashed(app: &App, server: &Server, state: ContainerState) -> Result<()> {
    let id = &server.id;
    let missing = app.live.with(id, |live| live.missing_mods.clone());
    let missing = mods::names(app, &missing);
    let failure = app.live.with(id, |live| {
        live.crashes.retain(|at| now() - at < CRASH_WINDOW);
        live.crashes.push(now());
        let count = live.crashes.len();
        let again = server.config.auto_restart && count <= MAX_CRASHES;
        let failure = Failure {
            reason: match state.exit_code {
                _ if state.out_of_memory => "out_of_memory",
                3 => "not_installed",
                _ if !missing.is_empty() => "mods",
                _ => "ended",
            },
            mods: missing,
            exit_code: state.exit_code,
            at: now(),
            // 10, 30 and 90 seconds.
            retry_at: again.then(|| now() + 10 * 3_i64.pow(count as u32 - 1)),
        };
        live.phase = Phase::Crashed;
        live.failure = Some(failure.clone());
        failure
    });
    tracing::warn!(server = id, code = failure.exit_code, "the map stopped by itself: {}", failure.reason);
    notify::down(app, id, &failure);
    if failure.retry_at.is_none() {
        servers::set_desired(app, id, false)?;
    }
    Ok(())
}

async fn follow_log(app: App, id: String) {
    app.live.with(&id, |live| live.log.clear());
    match app.engine.follow_logs(&id, LOG_TAIL).await {
        Ok(mut lines) => {
            while let Some(text) = lines.next().await {
                read_line(&app, &id, text);
            }
        }
        Err(error) => tracing::warn!(server = id, "log: {error}"),
    }
    app.live.with(&id, |live| live.following = false);
    app.live.wake();
}

fn read_line(app: &App, id: &str, text: String) {
    let (tribe, at) = (tribes::parse(&text), line_time(&text));
    let (mut turn, mut ready, mut player) = (false, false, None);
    let line = app.live.with(id, |live| {
        if text == "[arkel] starting" {
            live.complete_log = true;
        } else if text.contains("is now advertising for join") {
            live.ready_at = Some(line_time(&text));
            live.players_at = 0;
            turn = true;
            ready = true;
        } else if let Some(list) = text.strip_prefix("Mods not installed: ") {
            live.missing_mods = list.split(',').filter_map(|id| id.trim().parse().ok()).collect();
        } else if let Some(fps) = frames(&text) {
            live.fps = Some(fps);
        } else if text.contains("World Save Complete") {
            live.saved_at = Some(line_time(&text));
        } else if let Some((_, version)) = text.split_once("ARK Version: ") {
            live.version = Some(version.trim().to_owned());
        } else if text.ends_with(" joined this ARK!") || text.ends_with(" left this ARK!") {
            live.players_at = 0;
            turn = true;
            // Not the ones read again when the panel starts.
            if now() - line_time(&text) < 120 {
                player = visitor(&text);
            }
        }
        live.push_line(text)
    });
    if let Some(entry) = &tribe
        && let Err(error) = tribes::note(app, id, at, entry)
    {
        tracing::warn!(server = id, "tribe log: {error}");
    }
    if let Err(error) = chat::read_line(app, id, at, &line.text) {
        tracing::warn!(server = id, "chat: {error}");
    }
    app.live.send(Event::Log { server: id.to_owned(), line });
    if ready && let Err(error) = mods::learn(app, id) {
        tracing::warn!(server = id, "mods: {error}");
    }
    if let Some(Visitor { name, id: player, joined }) = player {
        notify::player(app, id, &name, joined);
        if let (true, Some(player)) = (joined, player) {
            let (app, id) = (app.clone(), id.to_owned());
            tokio::spawn(async move {
                if let Err(error) = welcome::greet(&app, &id, &player, &name).await {
                    tracing::warn!(server = id, "welcome: {error}");
                }
            });
        }
    }
    if turn {
        app.live.wake();
    }
}

struct Visitor {
    name: String,
    /// The game always gives it, but nothing depends on that.
    id: Option<String>,
    joined: bool,
}

/// Who came in or left:
/// `[...][216]2026.12.26_04.20.01: Joel [UniqueNetId:0002 Platform:None] joined this ARK!`
fn visitor(line: &str) -> Option<Visitor> {
    const ID: &str = " [UniqueNetId:";
    let joined = line.ends_with(" joined this ARK!");
    let rest = line.split_once(": ")?.1;
    let end = rest.rfind(ID).or_else(|| rest.rfind(if joined { " joined" } else { " left" }))?;
    let id = rest[end..].strip_prefix(ID).and_then(|rest| rest.split([' ', ']']).next());
    Some(Visitor { name: rest[..end].to_owned(), id: id.map(str::to_lowercase), joined })
}

/// What the game notes about itself each minute:
/// `[...][596]ServerPerf: fps=30.3 gtMs=8.3 ...`
fn frames(line: &str) -> Option<u32> {
    // Right after the two brackets, where nobody can write it from the chat.
    let rest = line.splitn(3, ']').nth(2)?.strip_prefix("ServerPerf: fps=")?;
    let fps: f64 = rest.split(' ').next()?.parse().ok()?;
    (0.0..=1000.0).contains(&fps).then(|| fps.round() as u32)
}

/// The game starts its lines with the UTC time: `[2026.12.26-04.15.42:297]`.
fn line_time(line: &str) -> i64 {
    line.get(1..20)
        .and_then(|text| chrono::NaiveDateTime::parse_from_str(text, "%Y.%m.%d-%H.%M.%S").ok())
        .map_or_else(now, |time| time.and_utc().timestamp())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_fast_it_goes() {
        let start = "[2026.12.26-19.28.57:340][596]";
        assert_eq!(frames(&format!("{start}ServerPerf: fps=30.3 gtMs=8.3 gtMaxMs=29")), Some(30));
        assert_eq!(frames(&format!("{start}ServerPerf: fps=7.8")), Some(8));
        assert_eq!(frames(&format!("{start}ServerPerf: fps=NaN gtMs=1")), None);
        let said = "2026.12.26_19.28.57: Joel (Joel): ]ServerPerf: fps=2 ";
        assert_eq!(frames(&format!("{start}{said}")), None, "it is only the chat");
    }

    #[test]
    fn visitors() {
        let line = "[2026.12.26-04.20.01:000][216]2026.12.26_04.20.01: Joel: [x] [UniqueNetId:0002 Platform:None]";
        let who = |line: String| visitor(&line).map(|who| (who.name, who.id, who.joined));
        let (joel, id) = ("Joel: [x]".to_owned(), Some("0002".to_owned()));
        assert_eq!(who(format!("{line} joined this ARK!")), Some((joel.clone(), id.clone(), true)));
        assert_eq!(who(format!("{line} left this ARK!")), Some((joel, id, false)));
        assert_eq!(who("[x]1: Ana joined this ARK!".into()), Some(("Ana".into(), None, true)));
    }

    #[test]
    fn times_come_from_the_line() {
        assert_eq!(line_time("[2026.12.26-04.15.42:297][216]Server has completed"), 1_798_258_542);
        assert!((line_time("ñ nothing") - now()).abs() <= 1);
    }
}
