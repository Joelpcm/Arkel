//! Answers to what players write in the chat: words chosen by the owner, such
//! as `!normas` or `!discord`, the time, what there is to ask, and votes to
//! make it day or night.

use crate::{
    app::App,
    db::now,
    error::{Error, Result},
    features,
    live::Vote,
    rcon,
    servers::{self, Server},
    status, welcome,
};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, time::Duration};

const NAME: &str = "replies";
const ANSWERS: usize = 20;
const LINES: usize = 6;
const LENGTH: usize = 200;
/// The same answer is not given twice within this time.
const AGAIN: i64 = 30;
/// A vote lasts this long, and the next one waits this long after it ends.
const VOTE_FOR: i64 = 120;
const VOTE_AGAIN: i64 = 600;
const DAY: &str = "08:00";
const NIGHT: &str = "22:00";
/// So that they arrive in order and can be read.
const PAUSE: Duration = Duration::from_millis(700);
/// What the panel answers on its own, in both languages.
const OWN: [&str; 8] = ["ayuda", "help", "hora", "time", "dia", "day", "noche", "night"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    /// Without the `!`.
    pub word: String,
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub answers: Vec<Answer>,
    /// `!dia` and `!noche`.
    pub votes: bool,
    /// Of the players online, the share that must vote, in percent.
    pub share: u8,
    /// To say the time.
    pub timezone: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self { enabled: false, answers: Vec::new(), votes: true, share: 50, timezone: "UTC".to_owned() }
    }
}

/// `!Normas` is `normas`, and `día` is `dia`.
fn word(text: &str) -> String {
    rcon::plain(text.trim().trim_start_matches('!')).to_lowercase()
}

impl Settings {
    fn check(mut self) -> Result<Self> {
        if self.answers.len() > ANSWERS {
            return Err(Error::invalid("bad_replies", "Up to 20 answers"));
        }
        let mut seen = HashSet::new();
        for answer in &mut self.answers {
            answer.word = word(&answer.word);
            answer.lines.iter_mut().for_each(|line| *line = line.trim().to_owned());
            answer.lines.retain(|line| !line.is_empty());
            let good = (1..=20).contains(&answer.word.len()) && answer.word.bytes().all(|b| b.is_ascii_alphanumeric());
            if !good {
                return Err(Error::invalid("bad_word", "A word has 1 to 20 letters or digits"));
            }
            if OWN.contains(&answer.word.as_str()) || !seen.insert(answer.word.clone()) {
                return Err(Error::invalid("repeated_word", "Each word once, and none that the panel answers already"));
            }
            let long = answer.lines.iter().any(|line| line.chars().count() > LENGTH || line.contains(char::is_control));
            if answer.lines.is_empty() || answer.lines.len() > LINES || long {
                return Err(Error::invalid("bad_replies", "Each answer has 1 to 6 lines of 200 characters"));
            }
        }
        if !(1..=100).contains(&self.share) {
            return Err(Error::invalid("bad_replies", "The share is 1 to 100"));
        }
        if self.timezone.parse::<Tz>().is_err() {
            return Err(Error::invalid("bad_timezone", "Unknown time zone"));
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

/// A player wrote in the chat: what starts with `!` may need an answer.
pub fn heard(app: &App, server: &str, player: &str, text: &str) {
    let Some(rest) = text.trim().strip_prefix('!') else { return };
    let asked = word(rest.split_whitespace().next().unwrap_or_default());
    let Ok(runtime) = tokio::runtime::Handle::try_current() else { return };
    if asked.is_empty() {
        return;
    }
    let (app, server, player) = (app.clone(), server.to_owned(), player.to_owned());
    runtime.spawn(async move {
        if let Err(error) = answer(&app, &server, &player, &asked).await {
            tracing::warn!(server, "replies: {error}");
        }
    });
}

/// The text in the language of the server.
fn pick(server: &Server, es: String, en: String) -> String {
    if server.config.language == "en" { en } else { es }
}

/// Not given in the last seconds, so that nobody fills the chat with it.
fn fresh(app: &App, server: &str, key: &str) -> bool {
    app.live.with(server, |live| {
        live.replied.retain(|(at, _)| now() - at < AGAIN);
        let fresh = !live.replied.iter().any(|(_, said)| said == key);
        if fresh {
            live.replied.push((now(), key.to_owned()));
        }
        fresh
    })
}

async fn speak(app: &App, server: &str, lines: &[String]) -> Result<()> {
    // Not mixed with a welcome.
    let _turn = app.greeting.lock().await;
    for (place, line) in lines.iter().enumerate() {
        if place > 0 {
            tokio::time::sleep(PAUSE).await;
        }
        servers::command(app, server, &format!("ServerChat {line}")).await?;
    }
    Ok(())
}

async fn answer(app: &App, id: &str, player: &str, asked: &str) -> Result<()> {
    let settings = read(app, id)?;
    if !settings.enabled {
        return Ok(());
    }
    let server = servers::get(app, id)?;
    let lines = match asked {
        "ayuda" | "help" => {
            let mut words: Vec<String> = Vec::new();
            words.push(pick(&server, "!hora".into(), "!time".into()));
            if settings.votes {
                words.push(pick(&server, "!dia, !noche".into(), "!day, !night".into()));
            }
            words.extend(settings.answers.iter().map(|answer| format!("!{}", answer.word)));
            let list = words.join(", ");
            vec![pick(&server, format!("Puedes escribir: {list}"), format!("You can write: {list}"))]
        }
        "hora" | "time" => {
            let zone: Tz = settings.timezone.parse().unwrap_or(Tz::UTC);
            let clock = chrono::Utc::now().with_timezone(&zone).format("%H:%M").to_string();
            let mut line = pick(&server, format!("Son las {clock}."), format!("It is {clock}."));
            if let Some(at) = status::next_restart(app, id)? {
                let wait = welcome::wait(at - now());
                line += &pick(&server, format!(" Proximo reinicio en {wait}."), format!(" Next restart in {wait}."));
            }
            vec![line]
        }
        "dia" | "day" | "noche" | "night" if settings.votes => {
            return vote(app, &server, player, matches!(asked, "dia" | "day"), settings.share).await;
        }
        word => match settings.answers.iter().find(|answer| answer.word == word) {
            Some(answer) => welcome::fill(app, &server, &answer.lines, player)?,
            None => return Ok(()),
        },
    };
    let key = match asked {
        "help" => "ayuda",
        "time" => "hora",
        other => other,
    };
    if lines.is_empty() || !fresh(app, id, key) {
        return Ok(());
    }
    speak(app, id, &lines).await
}

enum Outcome {
    Started,
    More(usize),
    Won,
    Already,
    /// For the other one.
    Other,
    Wait(i64),
}

async fn vote(app: &App, server: &Server, player: &str, day: bool, share: u8) -> Result<()> {
    let id = &server.id;
    let online = app.live.with(id, |live| live.players.len()).max(1);
    let need = (online * usize::from(share)).div_ceil(100).max(1);
    let outcome = app.live.with(id, |live| {
        let mut current = live.vote.take();
        let outcome = match current.as_mut() {
            Some(vote) if vote.day != day => Outcome::Other,
            Some(vote) if vote.voters.iter().any(|voter| voter == player) => Outcome::Already,
            Some(vote) => {
                vote.voters.push(player.to_owned());
                if vote.voters.len() >= need { Outcome::Won } else { Outcome::More(vote.voters.len()) }
            }
            None if now() - live.vote_ended < VOTE_AGAIN => Outcome::Wait(VOTE_AGAIN - (now() - live.vote_ended)),
            None if need <= 1 => Outcome::Won,
            None => {
                current = Some(Vote { day, voters: vec![player.to_owned()], started: now() });
                Outcome::Started
            }
        };
        if matches!(outcome, Outcome::Won) {
            current = None;
            live.vote_ended = now();
        }
        live.vote = current;
        outcome
    });
    let (es, en) = if day { ("dia", "day") } else { ("noche", "night") };
    let word = pick(server, es.into(), en.into());
    let line = match outcome {
        Outcome::Already => return Ok(()),
        Outcome::Started => {
            let started = app.live.with(id, |live| live.vote.as_ref().map(|vote| vote.started));
            let (owned, from) = (app.clone(), server.clone());
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(VOTE_FOR as u64)).await;
                let ended = owned.live.with(&from.id, |live| {
                    let same = live.vote.as_ref().map(|vote| vote.started) == started;
                    if same {
                        live.vote = None;
                        live.vote_ended = now();
                    }
                    same
                });
                let line = pick(
                    &from,
                    format!("La votacion para que se haga de {es} no ha salido."),
                    format!("The vote for {en} did not pass."),
                );
                if ended && let Err(error) = speak(&owned, &from.id, &[line]).await {
                    tracing::warn!(server = from.id, "replies: {error}");
                }
            });
            let minutes = VOTE_FOR / 60;
            pick(
                server,
                format!("{player} quiere que se haga de {es}: escribid !{word} para votar (1/{need}, {minutes} min)."),
                format!("{player} wants it to be {en}: write !{word} to vote (1/{need}, {minutes} min)."),
            )
        }
        Outcome::More(count) => pick(
            server,
            format!("Votos para que se haga de {es}: {count}/{need}."),
            format!("Votes for {en}: {count}/{need}."),
        ),
        Outcome::Won => {
            let line =
                pick(server, format!("Votacion ganada: se hace de {es}."), format!("Vote passed: it is {en} now."));
            speak(app, id, &[line]).await?;
            servers::command(app, id, &format!("SetTimeOfDay {}", if day { DAY } else { NIGHT })).await?;
            return Ok(());
        }
        Outcome::Other => {
            if !fresh(app, id, "vote-other") {
                return Ok(());
            }
            let (es, en) = if day { ("noche", "night") } else { ("dia", "day") };
            let other = pick(server, es.into(), en.into());
            pick(
                server,
                format!("Ya hay una votacion para que se haga de {es}: escribid !{other}."),
                format!("There is a vote for {en} already: write !{other}."),
            )
        }
        Outcome::Wait(seconds) => {
            if !fresh(app, id, "vote-wait") {
                return Ok(());
            }
            let wait = welcome::wait(seconds);
            pick(
                server,
                format!("Hay que esperar {wait} para otra votacion."),
                format!("Wait {wait} for another vote."),
            )
        }
    };
    speak(app, id, &[line]).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(word: &str, lines: &[&str]) -> Answer {
        Answer { word: word.to_owned(), lines: lines.iter().map(|line| (*line).to_owned()).collect() }
    }

    #[test]
    fn settings_are_checked() {
        let good = Settings {
            enabled: true,
            answers: vec![answer("!Normás", &["1. Respeto", "  "]), answer("discord", &["discord.gg/x"])],
            timezone: "Europe/Madrid".into(),
            ..Settings::default()
        };
        let checked = good.clone().check().unwrap();
        assert_eq!(checked.answers[0], answer("normas", &["1. Respeto"]));
        let with = |answers: Vec<Answer>| Settings { answers, ..good.clone() }.check().map_err(|error| error.code);
        assert_eq!(with(vec![answer("hora", &["x"])]), Err("repeated_word"));
        assert_eq!(with(vec![answer("a", &["x"]), answer("A", &["y"])]), Err("repeated_word"));
        assert_eq!(with(vec![answer("dos palabras", &["x"])]), Err("bad_word"));
        assert_eq!(with(vec![answer("x", &[])]), Err("bad_replies"));
        assert_eq!(with(vec![answer("x", &["y"; 7])]), Err("bad_replies"));
        let zone = Settings { timezone: "Marte/Olympus".into(), ..good.clone() };
        assert_eq!(zone.check().map_err(|error| error.code), Err("bad_timezone"));
        assert_eq!(Settings { share: 0, ..good }.check().map_err(|error| error.code), Err("bad_replies"));
    }
}
