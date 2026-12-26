//! Signing in with a second code, from an app on the phone (RFC 6238).

use crate::{
    app::App,
    auth::{User, close_sessions},
    crypto,
    db::now,
    error::{Error, Result},
};
use hmac::{Hmac, KeyInit, Mac};
use qrcodegen::{QrCode, QrCodeEcc};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use sha1::Sha1;

const PERIOD: i64 = 30;
const RECOVERY_CODES: usize = 10;
const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

fn base32(data: &[u8]) -> String {
    let (mut out, mut buffer, mut bits) = (String::new(), 0_u32, 0);
    for byte in data {
        buffer = (buffer << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(BASE32[(buffer >> bits) as usize & 31] as char);
        }
    }
    if bits > 0 {
        out.push(BASE32[(buffer << (5 - bits)) as usize & 31] as char);
    }
    out
}

/// The six digits of one period.
fn digits(secret: &[u8], step: i64) -> Result<String> {
    let mut mac = Hmac::<Sha1>::new_from_slice(secret).map_err(|error| Error::internal(error.to_string()))?;
    mac.update(&step.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let at = usize::from(hash[19] & 15);
    let number = u32::from_be_bytes([hash[at] & 0x7f, hash[at + 1], hash[at + 2], hash[at + 3]]);
    Ok(format!("{:06}", number % 1_000_000))
}

/// The period a code belongs to, if it is right and later than the last one
/// used. Clocks may be one period apart.
fn matching(secret: &[u8], code: &str, after: i64, at: i64) -> Result<Option<i64>> {
    let current = at / PERIOD;
    for step in current - 1..=current + 1 {
        if step > after && digits(secret, step)? == code {
            return Ok(Some(step));
        }
    }
    Ok(None)
}

fn bad_code() -> Error {
    Error::invalid("bad_code", "Wrong code; each one works once")
}

/// As typed by a person: without spaces or dashes, in capitals.
fn plain(code: &str) -> String {
    code.chars().filter(char::is_ascii_alphanumeric).take(64).collect::<String>().to_uppercase()
}

struct Stored {
    secret: Option<String>,
    active: bool,
    step: i64,
    recovery: Vec<String>,
}

fn stored(app: &App, user: &str) -> Result<Stored> {
    app.db
        .with(|c| {
            c.query_row(
                "SELECT totp_secret, totp_active, totp_step, recovery FROM users WHERE id = ?1",
                [user],
                |row| {
                    let recovery: String = row.get(3)?;
                    Ok(Stored {
                        secret: row.get(0)?,
                        active: row.get(1)?,
                        step: row.get(2)?,
                        recovery: serde_json::from_str(&recovery).unwrap_or_default(),
                    })
                },
            )
            .optional()
        })?
        .ok_or_else(|| Error::not_found("User"))
}

fn secret(app: &App, stored: &Stored) -> Result<Vec<u8>> {
    let sealed = stored.secret.as_deref().ok_or_else(|| Error::conflict("no_two_factor", "Start again"))?;
    hex::decode(app.vault.unseal(sealed)?).map_err(|error| Error::internal(error.to_string()))
}

#[derive(Serialize)]
pub struct Status {
    pub active: bool,
    pub recovery_left: usize,
}

pub fn status(app: &App, user: &str) -> Result<Status> {
    let stored = stored(app, user)?;
    Ok(Status { active: stored.active, recovery_left: stored.recovery.len() })
}

#[derive(Serialize)]
pub struct Start {
    pub secret: String,
    /// Width of the picture, and the path that draws it.
    pub size: i32,
    pub path: String,
}

/// Choose a secret. It is not asked for until `confirm`.
pub fn start(app: &App, user: &User) -> Result<Start> {
    if stored(app, &user.id)?.active {
        return Err(Error::conflict("two_factor_active", "It is already on"));
    }
    let raw = crypto::random_bytes::<20>();
    let sealed = app.vault.seal(&hex::encode(raw))?;
    app.db.with(|c| c.execute("UPDATE users SET totp_secret = ?2 WHERE id = ?1", params![user.id, sealed]))?;
    let secret = base32(&raw);
    // User names only have characters that need no escaping.
    let address = format!("otpauth://totp/Arkel:{}?secret={secret}&issuer=Arkel", user.username);
    let code = QrCode::encode_text(&address, QrCodeEcc::Medium).map_err(|error| Error::internal(error.to_string()))?;
    let mut path = String::new();
    for y in 0..code.size() {
        for x in 0..code.size() {
            if code.get_module(x, y) {
                path.push_str(&format!("M{x} {y}h1v1h-1z"));
            }
        }
    }
    Ok(Start { secret, size: code.size(), path })
}

/// Turn it on once the app shows the right code. Returns the recovery codes,
/// which nobody can see again.
pub fn confirm(app: &App, user: &User, code: &str, session: Option<&str>) -> Result<Vec<String>> {
    let stored = stored(app, &user.id)?;
    if stored.active {
        return Err(Error::conflict("two_factor_active", "It is already on"));
    }
    let step = matching(&secret(app, &stored)?, &plain(code), stored.step, now())?.ok_or_else(bad_code)?;
    let codes: Vec<String> = (0..RECOVERY_CODES)
        .map(|_| {
            let text = base32(&crypto::random_bytes::<10>());
            format!("{}-{}-{}-{}", &text[..4], &text[4..8], &text[8..12], &text[12..])
        })
        .collect();
    let hashes: Vec<String> = codes.iter().map(|code| crypto::sha256_hex(plain(code))).collect();
    app.db.with(|c| {
        c.execute(
            "UPDATE users SET totp_active = 1, totp_step = ?2, recovery = ?3 WHERE id = ?1",
            params![user.id, step, serde_json::to_string(&hashes).unwrap_or_default()],
        )
    })?;
    close_sessions(&app.db, &user.id, session)?;
    Ok(codes)
}

pub fn is_active(app: &App, user: &str) -> Result<bool> {
    Ok(stored(app, user)?.active)
}

/// Accept a code from the app or a recovery code, only once.
pub fn check(app: &App, user: &str, code: &str) -> Result<()> {
    let stored = stored(app, user)?;
    let code = plain(code);
    let used = if let Some(step) = matching(&secret(app, &stored)?, &code, stored.step, now())? {
        // Two requests with the same code: only the first one moves it on.
        app.db.with(|c| {
            c.execute("UPDATE users SET totp_step = ?2 WHERE id = ?1 AND totp_step < ?2", params![user, step])
        })?
    } else {
        let hash = crypto::sha256_hex(&code);
        if !stored.recovery.contains(&hash) {
            return Err(bad_code());
        }
        let left: Vec<&String> = stored.recovery.iter().filter(|other| **other != hash).collect();
        let [before, after] = [serde_json::to_string(&stored.recovery)?, serde_json::to_string(&left)?];
        app.db.with(|c| {
            c.execute("UPDATE users SET recovery = ?3 WHERE id = ?1 AND recovery = ?2", params![user, before, after])
        })?
    };
    if used == 1 { Ok(()) } else { Err(bad_code()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_follow_the_standard() {
        // RFC 6238, appendix B, last six digits.
        let secret = b"12345678901234567890";
        for (at, expected) in [(59, "287082"), (1_111_111_109, "081804"), (20_000_000_000, "353130")] {
            assert_eq!(digits(secret, at / PERIOD).unwrap(), expected);
        }
        assert_eq!(matching(secret, "287082", 0, 59 + 30).unwrap(), Some(1), "a slow clock");
        assert_eq!(matching(secret, "287082", 0, 59 + 60).unwrap(), None);
        assert_eq!(matching(secret, "287082", 1, 59).unwrap(), None, "used already");
        // RFC 4648.
        assert_eq!(base32(b"foobar"), "MZXW6YTBOI");
        assert_eq!(plain(" abcd-efgh "), "ABCDEFGH");
    }
}
