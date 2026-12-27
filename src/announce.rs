//! Messages the panel says in the chat in turn, one every few minutes, while
//! somebody is playing: the rules, the Discord, the next restart...

use crate::{
    app::App,
    db::now,
    error::{Error, Result},
    features,
    live::Phase,
    servers::{self, Server},
    welcome,
};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, time::Duration};

const NAME: &str = "announcements";
const MOST: usize = 20;
const LENGTH: usize = 200;
const TURN: Duration = Duration::from_secs(20);
/// Nobody to say them to: whoever comes in gets the welcome first.
const PLAYER: [&str; 2] = ["{jugador}", "{player}"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    /// Minutes between two.
    pub every: u32,
    pub messages: Vec<String>,
    /// Also for a moment in the middle of the screen.
    pub big: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { enabled: false, every: 30, messages: Vec::new(), big: false }
    }
}

fn check_message(text: &str) -> Result<()> {
    if text.is_empty() || text.chars().count() > LENGTH || text.contains(char::is_control) {
        return Err(Error::invalid("bad_announcements", "Up to 20 messages of 200 characters each"));
    }
    if PLAYER.iter().any(|blank| text.contains(blank)) {
        return Err(Error::invalid("player_blank", "They are for everybody: no player name"));
    }
    Ok(())
}

impl Settings {
    fn check(mut self) -> Result<Self> {
        self.messages.iter_mut().for_each(|text| *text = text.trim().to_owned());
        self.messages.retain(|text| !text.is_empty());
        if self.messages.len() > MOST || !(5..=240).contains(&self.every) {
            return Err(Error::invalid("bad_announcements", "Up to 20 messages, every 5 to 240 minutes"));
        }
        self.messages.iter().try_for_each(|text| check_message(text))?;
        if self.enabled && self.messages.is_empty() {
            return Err(Error::invalid("empty_announcements", "Write something to say"));
        }
        Ok(self)
    }
}

pub fn read(app: &App, server: &str) -> Result<Settings> {
    features::read(app, server, NAME)
}

pub fn save(app: &App, server: &str, settings: Settings) -> Result<Settings> {
    let settings = settings.check()?;
    features::write(app, server, NAME, &settings)?;
    Ok(settings)
}

/// Say one in the game. False when it needs something there is not, such as
/// the next restart when none is scheduled.
async fn say(app: &App, server: &Server, text: &str, big: bool) -> Result<bool> {
    let Some(line) = welcome::fill(app, server, &[text.to_owned()], "")?.pop() else { return Ok(false) };
    // Not in the middle of a welcome.
    let _turn = app.greeting.lock().await;
    servers::command(app, &server.id, &format!("ServerChat {line}")).await?;
    if big {
        servers::command(app, &server.id, &format!("Broadcast {line}")).await?;
    }
    Ok(true)
}

/// See how one looks in the game, without saving it.
pub async fn test(app: &App, server: &Server, text: &str, big: bool) -> Result<()> {
    let text = text.trim();
    check_message(text)?;
    if say(app, server, text, big).await? {
        Ok(())
    } else {
        Err(Error::invalid("blank_unknown", "Nothing to put in yet, so it would not be said"))
    }
}

/// Where each server is in its turn.
#[derive(Debug, Default)]
pub struct Turn {
    next_at: Option<i64>,
    every: u32,
    index: usize,
}

/// Whether one is due now. The first comes a whole wait after somebody is in.
pub fn due(turn: &mut Turn, every: u32, playing: bool, at: i64) -> bool {
    if !playing || turn.every != every {
        (turn.next_at, turn.every) = (None, every);
    }
    if !playing {
        return false;
    }
    let gap = i64::from(every) * 60;
    let next = *turn.next_at.get_or_insert(at + gap);
    if at < next {
        return false;
    }
    turn.next_at = Some(at + gap);
    true
}

async fn tend(app: &App, server: &Server, turn: &mut Turn) -> Result<()> {
    let settings = read(app, &server.id)?;
    let playing = app
        .live
        .with(&server.id, |live| live.phase == Phase::Running && live.ready_at.is_some() && !live.players.is_empty());
    let on = settings.enabled && !settings.messages.is_empty();
    if !due(turn, settings.every, on && playing, now()) {
        return Ok(());
    }
    // One that cannot be said now gives its turn to the next.
    let count = settings.messages.len();
    for _ in 0..count {
        let text = &settings.messages[turn.index % count];
        turn.index = (turn.index + 1) % count;
        if say(app, server, text, settings.big).await? {
            break;
        }
    }
    Ok(())
}

pub async fn run(app: App) {
    let mut turns: HashMap<String, Turn> = HashMap::new();
    loop {
        tokio::time::sleep(TURN).await;
        let list = match servers::list(&app) {
            Ok(list) => list,
            Err(error) => {
                tracing::error!("announcements: {error}");
                continue;
            }
        };
        turns.retain(|id, _| list.iter().any(|server| &server.id == id));
        for server in &list {
            let turn = turns.entry(server.id.clone()).or_default();
            if let Err(error) = tend(&app, server, turn).await {
                tracing::warn!(server = server.id, "announcements: {error}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_come_in_turn_while_somebody_plays() {
        let mut turn = Turn::default();
        assert!(!due(&mut turn, 10, true, 0));
        assert!(!due(&mut turn, 10, true, 599));
        assert!(due(&mut turn, 10, true, 600));
        assert!(!due(&mut turn, 10, true, 620));
        assert!(due(&mut turn, 10, true, 1200));
        // Empty for a while: a whole wait again after somebody comes in.
        assert!(!due(&mut turn, 10, false, 5000));
        assert!(!due(&mut turn, 10, true, 6000));
        assert!(!due(&mut turn, 10, true, 6500));
        assert!(due(&mut turn, 10, true, 6600));
        // Another wait starts over.
        assert!(!due(&mut turn, 15, true, 6700));
        assert!(!due(&mut turn, 15, true, 7500));
        assert!(due(&mut turn, 15, true, 7600));
    }

    #[test]
    fn messages_are_checked() {
        let settings = |messages: &[&str]| Settings {
            enabled: true,
            messages: messages.iter().map(|text| (*text).to_owned()).collect(),
            ..Settings::default()
        };
        assert_eq!(settings(&[" Hola ", ""]).check().unwrap().messages, ["Hola"]);
        assert_eq!(settings(&[]).check().unwrap_err().code, "empty_announcements");
        assert_eq!(settings(&["Hola {jugador}"]).check().unwrap_err().code, "player_blank");
        assert_eq!(settings(&[&"a".repeat(201)]).check().unwrap_err().code, "bad_announcements");
        assert_eq!(settings(&["a"; 21]).check().unwrap_err().code, "bad_announcements");
        assert!(Settings { every: 4, ..settings(&["a"]) }.check().is_err());
    }
}
