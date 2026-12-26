//! Where copies can be kept outside the machine, and how to reach each one.

use crate::{
    app::App,
    error::{Error, Result},
};
use axum::http::StatusCode;
use bytes::Bytes;
use chrono::Utc;
use futures_util::StreamExt;
use hmac::{Hmac, KeyInit, Mac};
use reqwest::{Method, Request, Response, Url, header};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::io::AsyncWriteExt;

/// The most S3 takes in one request.
const S3_LIMIT: u64 = 5 << 30;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Place {
    /// The folder in `ARKEL_BACKUP_DIR`.
    Folder,
    S3 {
        endpoint: String,
        region: String,
        bucket: String,
        access_key: String,
        #[serde(default)]
        secret_key: String,
    },
    Webdav {
        url: String,
        username: String,
        #[serde(default)]
        password: String,
    },
}

fn bad_address() -> Error {
    Error::invalid("bad_address", "Write an address such as https://example.com")
}

fn parse(address: &str) -> Result<Url> {
    let url = Url::parse(address).map_err(|_| bad_address())?;
    let plain = url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && url.host_str().is_some();
    if plain && matches!(url.scheme(), "https" | "http") { Ok(url) } else { Err(bad_address()) }
}

/// Nothing else can go in a header or in the address.
fn check_text(text: &str, most: usize) -> Result<()> {
    if (1..=most).contains(&text.chars().count()) && !text.chars().any(char::is_control) {
        Ok(())
    } else {
        Err(Error::invalid("bad_place", "Fill in every field"))
    }
}

impl Place {
    /// Tidy up what somebody wrote and refuse what cannot work.
    pub fn check(&mut self, app: &App) -> Result<()> {
        match self {
            Self::Folder => folder(app).map(|_| ()),
            Self::S3 { endpoint, region, bucket, access_key, secret_key } => {
                for text in [&mut *endpoint, region, bucket, access_key, secret_key] {
                    *text = text.trim().to_owned();
                }
                if !endpoint.contains("://") {
                    *endpoint = format!("https://{endpoint}");
                }
                *endpoint = endpoint.trim_end_matches('/').to_owned();
                if parse(endpoint)?.path() != "/" {
                    return Err(bad_address());
                }
                if region.is_empty() {
                    *region = "us-east-1".into();
                }
                let clean = |text: &str| text.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
                check_text(bucket, 63)?;
                check_text(region, 40)?;
                if !clean(bucket) || !clean(region) || bucket.starts_with('.') {
                    return Err(Error::invalid("bad_bucket", "That bucket or region name is not valid"));
                }
                check_text(access_key, 200)?;
                check_text(secret_key, 200)
            }
            Self::Webdav { url, username, password } => {
                *url = format!("{}/", url.trim().trim_end_matches('/'));
                if !url.contains("://") {
                    *url = format!("https://{url}");
                }
                parse(url)?;
                check_text(username, 200)?;
                check_text(password, 200)
            }
        }
    }

    /// Fill in the secret the interface never receives. Only for the same
    /// address: it must not end up somewhere else.
    pub fn keep_secret(&mut self, old: &Self) {
        match (self, old) {
            (
                Self::S3 { endpoint, secret_key, .. },
                Self::S3 { endpoint: old_endpoint, secret_key: old_secret, .. },
            ) if secret_key.is_empty() && endpoint.trim_end_matches('/') == old_endpoint => {
                secret_key.clone_from(old_secret);
            }
            (Self::Webdav { url, password, .. }, Self::Webdav { url: old_url, password: old_password, .. })
                if password.is_empty() && url.trim_end_matches('/') == old_url.trim_end_matches('/') =>
            {
                password.clone_from(old_password);
            }
            _ => {}
        }
    }

    /// What can be shown.
    pub fn without_secret(mut self) -> Self {
        match &mut self {
            Self::Folder => {}
            Self::S3 { secret_key: secret, .. } | Self::Webdav { password: secret, .. } => secret.clear(),
        }
        self
    }

    /// Write a small file, read it and delete it.
    pub async fn test(&self, app: &App) -> Result<()> {
        let dir = tempfile::tempdir_in(&app.config.data_dir)?;
        let (sent, received) = (dir.path().join("sent"), dir.path().join("received"));
        let text = crate::crypto::new_token();
        std::fs::write(&sent, &text)?;
        let key = format!("arkel/test-{}.txt", crate::crypto::new_id());
        self.put(app, &key, &sent, &crate::crypto::sha256_hex(&text)).await?;
        let read = self.get(app, &key, &received).await;
        let deleted = self.delete(app, &key).await;
        read?;
        if std::fs::read_to_string(&received)? != text {
            return Err(Error::engine("the place did not return what was sent"));
        }
        deleted
    }

    pub async fn put(&self, app: &App, key: &str, file: &Path, sha256: &str) -> Result<()> {
        let size = std::fs::metadata(file)?.len();
        match self {
            Self::Folder => {
                let (from, to) = (file.to_owned(), folder(app)?.join(key));
                tokio::task::spawn_blocking(move || copy(&from, &to)).await?
            }
            Self::S3 { .. } => {
                if size > S3_LIMIT {
                    return Err(Error::conflict("too_big_for_s3", "S3 takes files of up to 5 GB"));
                }
                let mut request = self.request(Method::PUT, key, sha256)?;
                attach(&mut request, file, size).await?;
                expect(send(request, size).await?).await.map(|_| ())
            }
            Self::Webdav { .. } => {
                let mut parent = String::new();
                for piece in key.split('/').rev().skip(1).collect::<Vec<_>>().into_iter().rev() {
                    parent = format!("{parent}{piece}/");
                    let method = Method::from_bytes(b"MKCOL").map_err(|error| Error::internal(error.to_string()))?;
                    let answer = send(self.request(method, &parent, "")?, 0).await?;
                    // 405 means that it was already there.
                    if answer.status().as_u16() != 405 {
                        expect(answer).await?;
                    }
                }
                let mut request = self.request(Method::PUT, key, "")?;
                attach(&mut request, file, size).await?;
                expect(send(request, size).await?).await?;
                let head = expect(send(self.request(Method::HEAD, key, "")?, 0).await?).await?;
                let kept = head.headers().get(header::CONTENT_LENGTH).and_then(|size| size.to_str().ok()?.parse().ok());
                if kept.is_some_and(|kept: u64| kept != size) {
                    return Err(Error::engine("the place kept only part of the file"));
                }
                Ok(())
            }
        }
    }

    pub async fn get(&self, app: &App, key: &str, target: &Path) -> Result<()> {
        if let Self::Folder = self {
            let (from, to) = (folder(app)?.join(key), target.to_owned());
            return tokio::task::spawn_blocking(move || copy(&from, &to)).await?;
        }
        // The size is not known yet: allow for the biggest.
        let answer = expect(send(self.request(Method::GET, key, EMPTY)?, S3_LIMIT).await?).await?;
        let room = crate::game::disk_free(app).saturating_sub(1 << 30);
        if answer.content_length().is_some_and(|size| size > room) {
            return Err(Error::conflict("disk_full", "There is not enough free disk space"));
        }
        let mut file = tokio::fs::File::create(target).await?;
        let (mut body, mut received) = (answer.bytes_stream(), 0);
        while let Some(chunk) = body.next().await {
            let chunk: Bytes = chunk.map_err(unreachable)?;
            received += chunk.len() as u64;
            if received > room {
                return Err(Error::conflict("disk_full", "There is not enough free disk space"));
            }
            file.write_all(&chunk).await?;
        }
        Ok(file.sync_all().await?)
    }

    /// Deleting what is not there is fine.
    pub async fn delete(&self, app: &App, key: &str) -> Result<()> {
        if let Self::Folder = self {
            return match std::fs::remove_file(folder(app)?.join(key)) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
                _ => Ok(()),
            };
        }
        let answer = send(self.request(Method::DELETE, key, EMPTY)?, 0).await?;
        if answer.status() == StatusCode::NOT_FOUND { Ok(()) } else { expect(answer).await.map(|_| ()) }
    }

    /// `key` only has characters that need no escaping.
    fn request(&self, method: Method, key: &str, sha256: &str) -> Result<Request> {
        match self {
            Self::Folder => Err(Error::internal("folders need no requests")),
            Self::S3 { endpoint, region, bucket, access_key, secret_key } => {
                let url = parse(&format!("{endpoint}/{bucket}/{key}"))?;
                let time = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
                let signature = sign(&method, &url, region, access_key, secret_key, &time, sha256)?;
                let mut request = Request::new(method, url);
                let headers = request.headers_mut();
                for (name, value) in
                    [("x-amz-date", time.as_str()), ("x-amz-content-sha256", sha256), ("authorization", &signature)]
                {
                    headers.insert(name, value.parse().map_err(|_| Error::invalid("bad_place", "Not a valid key"))?);
                }
                Ok(request)
            }
            Self::Webdav { url, username, password } => client()?
                .request(method, parse(&format!("{url}{key}"))?)
                .basic_auth(username, Some(password))
                .build()
                .map_err(unreachable),
        }
    }
}

/// The hash of nothing, for requests without a body.
const EMPTY: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

/// AWS Signature Version 4, with the whole address as path.
fn sign(
    method: &Method,
    url: &Url,
    region: &str,
    access_key: &str,
    secret_key: &str,
    time: &str,
    sha256: &str,
) -> Result<String> {
    let mac = |key: &[u8], text: &str| -> Result<Vec<u8>> {
        let mut mac = Hmac::<Sha256>::new_from_slice(key).map_err(|error| Error::internal(error.to_string()))?;
        mac.update(text.as_bytes());
        Ok(mac.finalize().into_bytes().to_vec())
    };
    let host = match (url.host_str().unwrap_or_default(), url.port()) {
        (host, Some(port)) => format!("{host}:{port}"),
        (host, None) => host.to_owned(),
    };
    const SIGNED: &str = "host;x-amz-content-sha256;x-amz-date";
    let canonical = format!(
        "{method}\n{}\n\nhost:{host}\nx-amz-content-sha256:{sha256}\nx-amz-date:{time}\n\n{SIGNED}\n{sha256}",
        url.path()
    );
    let day = &time[..8];
    let scope = format!("{day}/{region}/s3/aws4_request");
    let text = format!("AWS4-HMAC-SHA256\n{time}\n{scope}\n{}", hex::encode(Sha256::digest(canonical)));
    let mut key = mac(format!("AWS4{secret_key}").as_bytes(), day)?;
    for piece in [region, "s3", "aws4_request"] {
        key = mac(&key, piece)?;
    }
    let signature = hex::encode(mac(&key, &text)?);
    Ok(format!("AWS4-HMAC-SHA256 Credential={access_key}/{scope}, SignedHeaders={SIGNED}, Signature={signature}"))
}

fn client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent("arkel")
        .connect_timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|error| Error::internal(error.to_string()))
}

async fn attach(request: &mut Request, file: &Path, size: u64) -> Result<()> {
    request.headers_mut().insert(header::CONTENT_LENGTH, size.into());
    *request.body_mut() = Some(tokio::fs::File::open(file).await?.into());
    Ok(())
}

async fn send(mut request: Request, size: u64) -> Result<Response> {
    // Enough for a connection of 100 KB per second.
    *request.timeout_mut() = Some(Duration::from_secs(60 + size / 100_000));
    client()?.execute(request).await.map_err(unreachable)
}

fn unreachable(error: reqwest::Error) -> Error {
    // Without the address, which could end up in a notice.
    let error = error.without_url();
    let mut text = error.to_string();
    let mut source = std::error::Error::source(&error);
    while let Some(cause) = source {
        text = format!("{text}: {cause}");
        source = cause.source();
    }
    Error::new(StatusCode::BAD_GATEWAY, "place_unreachable", text)
}

async fn expect(mut answer: Response) -> Result<Response> {
    let status = answer.status();
    if status.is_success() {
        return Ok(answer);
    }
    // S3 explains itself with a short code.
    let mut body = Vec::new();
    while let Ok(Some(chunk)) = answer.chunk().await {
        body.extend_from_slice(&chunk);
        if body.len() > 4096 {
            break;
        }
    }
    let body = String::from_utf8_lossy(&body);
    let why = body
        .split_once("<Code>")
        .and_then(|(_, rest)| rest.split_once("</Code>"))
        .map(|(code, _)| code)
        .filter(|code| code.len() <= 60 && code.bytes().all(|b| b.is_ascii_alphanumeric()));
    let text =
        format!("The place answered {}{}", status.as_u16(), why.map(|why| format!(": {why}")).unwrap_or_default());
    let code = match status.as_u16() {
        401 | 403 => "place_denied",
        404 | 409 => "place_missing",
        507 => "place_full",
        _ => "place_failed",
    };
    Err(Error::new(StatusCode::BAD_GATEWAY, code, text))
}

/// The folder for copies, if whoever runs the machine set one.
pub fn folder(app: &App) -> Result<PathBuf> {
    match &app.config.backup_dir {
        Some(path) if path.is_dir() => Ok(path.clone()),
        Some(_) => Err(Error::conflict("folder_missing", "The folder for copies is not there")),
        None => Err(Error::conflict("no_folder", "ARKEL_BACKUP_DIR is not set")),
    }
}

/// Whether the folder is on the same disk as the panel, so it protects little.
pub fn same_disk(app: &App) -> bool {
    use std::os::unix::fs::MetadataExt;
    let device = |path: &Path| std::fs::metadata(path).map(|meta| meta.dev()).ok();
    folder(app).is_ok_and(|path| device(&path) == device(&app.config.data_dir))
}

fn copy(from: &Path, to: &Path) -> Result<()> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let partial = to.with_extension("partial");
    let result = (|| {
        std::fs::copy(from, &partial)?;
        std::fs::File::open(&partial)?.sync_all()?;
        std::fs::rename(&partial, to)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    Ok(result?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures_are_the_ones_amazon_expects() {
        // Same key and day as the examples of AWS; worked out apart in Python.
        let url = Url::parse("https://examplebucket.s3.amazonaws.com/test.txt").unwrap();
        let (key, secret) = ("AKIAIOSFODNN7EXAMPLE", "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY");
        let signed = sign(&Method::GET, &url, "us-east-1", key, secret, "20130524T000000Z", EMPTY).unwrap();
        assert!(signed.starts_with("AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/"));
        let signature = "df548e2ce037944d03f3e68682813b093763996d597cf890ca3d9037fd231eb4";
        assert_eq!(signed.rsplit('=').next(), Some(signature));
    }

    #[test]
    fn a_secret_never_follows_to_another_address() {
        let place = |url: &str, password: &str| Place::Webdav {
            url: url.into(),
            username: "joel".into(),
            password: password.into(),
        };
        let old = place("https://nas.example/dav/", "secret");
        let mut same = place("https://nas.example/dav", "");
        same.keep_secret(&old);
        assert!(matches!(same, Place::Webdav { password, .. } if password == "secret"));
        let mut other = place("https://evil.example/dav", "");
        other.keep_secret(&old);
        assert!(matches!(other, Place::Webdav { password, .. } if password.is_empty()));
    }
}
