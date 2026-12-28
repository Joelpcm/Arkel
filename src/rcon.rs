//! Source RCON client, as ARK implements it.

use crate::error::{Error, Result};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};

const AUTH: i32 = 3;
const AUTH_RESPONSE: i32 = 2;
const COMMAND: i32 = 2;
/// What ARK answers to commands that return nothing.
const NO_ANSWER: &str = "Server received, But no response!!";

pub fn failure(detail: impl std::fmt::Display) -> Error {
    Error::new(axum::http::StatusCode::BAD_GATEWAY, "rcon", format!("RCON: {detail}"))
}

async fn send(stream: &mut TcpStream, id: i32, kind: i32, body: &str) -> std::io::Result<()> {
    let mut packet = Vec::with_capacity(body.len() + 14);
    packet.extend_from_slice(&(body.len() as i32 + 10).to_le_bytes());
    packet.extend_from_slice(&id.to_le_bytes());
    packet.extend_from_slice(&kind.to_le_bytes());
    packet.extend_from_slice(body.as_bytes());
    packet.extend_from_slice(&[0, 0]);
    stream.write_all(&packet).await
}

async fn receive(stream: &mut TcpStream) -> std::io::Result<(i32, i32, String)> {
    let size = stream.read_i32_le().await?;
    if !(10..=1 << 20).contains(&size) {
        return Err(std::io::Error::other("invalid packet"));
    }
    let id = stream.read_i32_le().await?;
    let kind = stream.read_i32_le().await?;
    let mut body = vec![0; size as usize - 8];
    stream.read_exact(&mut body).await?;
    while body.last() == Some(&0) {
        body.pop();
    }
    Ok((id, kind, String::from_utf8_lossy(&body).into_owned()))
}

/// Run one command and return its answer, empty when there is none.
pub async fn run(address: &str, password: &str, command: &str, limit: Duration) -> Result<String> {
    let command = ready(command)?;
    let work = async {
        let mut stream = TcpStream::connect(address).await?;
        send(&mut stream, 1, AUTH, password).await?;
        // Some servers send an empty packet before the answer to the login.
        let id = loop {
            let (id, kind, _) = receive(&mut stream).await?;
            if kind == AUTH_RESPONSE {
                break id;
            }
        };
        if id == -1 {
            return Err(std::io::Error::other("wrong admin password"));
        }
        send(&mut stream, 2, COMMAND, &command).await?;
        let mut answer = receive(&mut stream).await?.2;
        // Long answers arrive in several packets, with no mark for the last.
        while let Ok(Ok((_, _, more))) = timeout(Duration::from_millis(100), receive(&mut stream)).await {
            answer.push_str(&more);
        }
        Ok(answer)
    };
    let text = timeout(limit, work).await.map_err(|_| failure("no answer in time"))?.map_err(failure)?;
    Ok(answer(&text))
}

/// The command as it can be sent.
pub fn ready(command: &str) -> Result<String> {
    if command.contains(['\n', '\r', '\0']) {
        return Err(Error::invalid("bad_command", "Commands take a single line"));
    }
    Ok(plain(command))
}

pub fn answer(text: &str) -> String {
    let text = text.trim();
    if text == NO_ANSWER { String::new() } else { text.to_owned() }
}

/// ARK reads commands as plain ASCII and turns anything else into garbage, so
/// "mañana" is sent as "manana".
pub fn plain(text: &str) -> String {
    text.chars()
        .filter_map(|c| {
            Some(match c {
                c if c.is_ascii() => c,
                'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
                'é' | 'è' | 'ë' | 'ê' => 'e',
                'í' | 'ì' | 'ï' | 'î' => 'i',
                'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
                'ú' | 'ù' | 'ü' | 'û' => 'u',
                'ñ' => 'n',
                'ç' => 'c',
                'Á' | 'À' | 'Ä' | 'Â' | 'Ã' | 'Å' => 'A',
                'É' | 'È' | 'Ë' | 'Ê' => 'E',
                'Í' | 'Ì' | 'Ï' | 'Î' => 'I',
                'Ó' | 'Ò' | 'Ö' | 'Ô' | 'Õ' => 'O',
                'Ú' | 'Ù' | 'Ü' | 'Û' => 'U',
                'Ñ' => 'N',
                'Ç' => 'C',
                '“' | '”' | '«' | '»' => '"',
                '‘' | '’' => '\'',
                '–' | '—' => '-',
                '¿' | '¡' => return None,
                _ => '?',
            })
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Player {
    pub name: String,
    /// EOS id.
    pub id: String,
}

/// Parse `ListPlayers`: one "0. Name, 0002a1b2..." per line.
pub fn parse_players(answer: &str) -> Vec<Player> {
    answer
        .lines()
        .filter_map(|line| {
            let (index, rest) = line.trim().split_once(". ")?;
            index.parse::<u32>().ok()?;
            // Names can contain commas; ids cannot.
            let (name, id) = rest.rsplit_once(',')?;
            Some(Player { name: name.trim().to_owned(), id: id.trim().to_owned() })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_are_dropped() {
        assert_eq!(plain("¡Mañana, avisaré! 日"), "Manana, avisare! ?");
    }

    #[test]
    fn players_with_strange_names() {
        let text = "\n0. Joel, 0002a1b2c3d4e5f60718293a4b5c6d7e\n1. A, B. C, 0002ffff\n";
        let players = parse_players(text);
        assert_eq!(players.len(), 2);
        assert_eq!(players[1], Player { name: "A, B. C".into(), id: "0002ffff".into() });
        assert!(parse_players("No Players Connected").is_empty());
    }
}
