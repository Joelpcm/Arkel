//! Container engine in memory. Each "container" writes the lines the real
//! game writes and answers RCON on a local port.

use arkel::{
    engine::{ContainerState, Engine, Lines, Mount, ServerSpec, Usage},
    error::{Error, Result},
};
use async_trait::async_trait;
use futures_util::StreamExt;
use parking_lot::Mutex;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    sync::watch,
};

pub struct Container {
    pub state: ContainerState,
    pub spec: ServerSpec,
    log: watch::Sender<(Vec<String>, bool)>,
}

pub struct FakeEngine {
    data: PathBuf,
    pub containers: Mutex<HashMap<String, Container>>,
    pub players: std::sync::Arc<Mutex<String>>,
    /// Commands received by RCON.
    pub commands: std::sync::Arc<Mutex<Vec<String>>>,
    /// What `GetChat` answers, once.
    pub chat: std::sync::Arc<Mutex<String>>,
    /// Make the next saves fail.
    pub save_fails: Mutex<bool>,
    /// Do not finish loading.
    pub hangs: Mutex<bool>,
    pub job_log: Mutex<Vec<&'static str>>,
    /// Build "Steam" offers.
    pub build: Mutex<u32>,
    pub jobs: Mutex<Vec<String>>,
    clock: Mutex<i64>,
    rcon: String,
}

pub const STEAMCMD: &[&str] = &[
    "Update state (0x61) downloading, progress: 13.58 (1 / 9)",
    "Update state (0x61) downloading, progress: 77.10 (7 / 9)",
    "Update state (0x5) verifying install, progress: 50.00 (4 / 9)",
    "Success! App '2430930' fully installed.",
];

impl FakeEngine {
    pub async fn new(data: &Path) -> Self {
        let players = std::sync::Arc::new(Mutex::new("No Players Connected".to_owned()));
        let commands = std::sync::Arc::new(Mutex::new(Vec::new()));
        let chat = std::sync::Arc::new(Mutex::new(String::new()));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let rcon = listener.local_addr().unwrap().to_string();
        tokio::spawn(serve_rcon(listener, players.clone(), commands.clone(), chat.clone()));
        Self {
            data: data.to_owned(),
            containers: Mutex::default(),
            players,
            commands,
            chat,
            save_fails: Mutex::new(false),
            hangs: Mutex::new(false),
            job_log: Mutex::new(STEAMCMD.to_vec()),
            build: Mutex::new(100),
            jobs: Mutex::default(),
            clock: Mutex::new(1000),
            rcon,
        }
    }

    pub fn print(&self, id: &str, line: &str) {
        self.containers.lock()[id].log.send_modify(|(lines, _)| lines.push(line.to_owned()));
    }

    /// End a container as if the game had stopped by itself.
    pub fn end(&self, id: &str, code: i64) {
        if let Some(container) = self.containers.lock().get_mut(id) {
            container.state.running = false;
            container.state.exit_code = code;
            container.log.send_modify(|(_, ended)| *ended = true);
        }
    }

    pub fn running(&self, id: &str) -> bool {
        self.containers.lock().get(id).is_some_and(|container| container.state.running)
    }
}

/// Every password is right except an empty one.
async fn serve_rcon(
    listener: TcpListener,
    players: std::sync::Arc<Mutex<String>>,
    commands: std::sync::Arc<Mutex<Vec<String>>>,
    chat: std::sync::Arc<Mutex<String>>,
) {
    while let Ok((mut stream, _)) = listener.accept().await {
        let (players, commands, chat) = (players.clone(), commands.clone(), chat.clone());
        tokio::spawn(async move {
            while let Ok(size) = stream.read_i32_le().await {
                let mut body = vec![0; size as usize];
                stream.read_exact(&mut body).await.unwrap();
                let id = i32::from_le_bytes(body[..4].try_into().unwrap());
                let login = i32::from_le_bytes(body[4..8].try_into().unwrap()) == 3;
                let text = String::from_utf8(body[8..body.len() - 2].to_vec()).unwrap();
                let (id, answer) = match text.as_str() {
                    "" if login => (-1, String::new()),
                    _ if login => (id, String::new()),
                    "ListPlayers" => (id, players.lock().clone()),
                    "GetChat" => (id, std::mem::take(&mut *chat.lock())),
                    _ => {
                        commands.lock().push(text);
                        (id, "Server received, But no response!!".into())
                    }
                };
                let mut packet = (answer.len() as i32 + 10).to_le_bytes().to_vec();
                packet.extend(id.to_le_bytes());
                packet.extend(if login { 2_i32 } else { 0 }.to_le_bytes());
                packet.extend(answer.as_bytes());
                packet.extend([0, 0]);
                stream.write_all(&packet).await.unwrap();
            }
        });
    }
}

#[async_trait]
impl Engine for FakeEngine {
    async fn ping(&self) -> Result<String> {
        Ok("fake".into())
    }
    async fn has_image(&self) -> Result<bool> {
        Ok(true)
    }
    async fn pull_image(&self, _: &(dyn Fn(String) + Send + Sync)) -> Result<()> {
        Ok(())
    }

    async fn run_server(&self, spec: &ServerSpec) -> Result<()> {
        let started_at = {
            let mut clock = self.clock.lock();
            *clock += 1;
            *clock
        };
        let mut lines = vec!["[arkel] starting".to_owned(), "[2026.12.26-04.14.23:995][  0]ARK Version: 104.13".into()];
        if !*self.hangs.lock() {
            lines.push(
                "[2026.12.26-04.15.42:297][216]Server has completed startup and is now advertising for join.".into(),
            );
        }
        let container = Container {
            state: ContainerState {
                running: true,
                started_at,
                fingerprint: spec.fingerprint.clone(),
                ..Default::default()
            },
            spec: spec.clone(),
            log: watch::channel((lines, false)).0,
        };
        self.containers.lock().insert(spec.id.clone(), container);
        Ok(())
    }

    async fn inspect_server(&self, id: &str) -> Result<Option<ContainerState>> {
        Ok(self.containers.lock().get(id).map(|container| container.state.clone()))
    }

    async fn stop_server(&self, id: &str, _: Duration) -> Result<()> {
        self.end(id, 0);
        Ok(())
    }
    async fn kill_server(&self, id: &str) -> Result<()> {
        self.end(id, 137);
        Ok(())
    }
    async fn remove_server(&self, id: &str) -> Result<()> {
        self.containers.lock().remove(id);
        Ok(())
    }

    async fn command(&self, id: &str, args: &[&str]) -> Result<(i64, String)> {
        if !self.running(id) {
            return Err(Error::engine("not running"));
        }
        if args == ["save"] && !*self.save_fails.lock() {
            self.print(id, "[2026.12.26-04.16.20:393][244]World Save Complete. Took: 0.5");
            return Ok((0, "[arkel] save verified".into()));
        }
        Ok((1, "[arkel] ERROR".into()))
    }

    async fn follow_logs(&self, id: &str, _: u32) -> Result<Lines> {
        let receiver = self.containers.lock()[id].log.subscribe();
        let stream = futures_util::stream::unfold((receiver, 0), |(mut receiver, sent)| async move {
            loop {
                let (lines, ended) = receiver.borrow_and_update().clone();
                if sent < lines.len() {
                    return Some((lines[sent].clone(), (receiver, sent + 1)));
                }
                if ended || receiver.changed().await.is_err() {
                    return None;
                }
            }
        });
        Ok(stream.boxed())
    }

    async fn usage(&self, _: &str) -> Result<Usage> {
        Ok(Usage { cpu_percent: 42.0, memory: 11 << 30 })
    }

    async fn end_job(&self, _: &str) -> Result<()> {
        Ok(())
    }
    async fn job(
        &self,
        name: &str,
        args: &[&str],
        _: &[Mount],
        line: &mut (dyn for<'a> FnMut(&'a str) + Send),
    ) -> Result<i64> {
        self.jobs.lock().push(format!("{name} {}", args.join(" ")));
        let build = *self.build.lock();
        if args == ["latest-build"] {
            line(&format!("build={build}"));
            return Ok(0);
        }
        let log = self.job_log.lock().clone();
        log.iter().for_each(|text| line(text));
        if !log.iter().any(|text| text.starts_with("Success!")) {
            return Ok(1);
        }
        let server = self.data.join("server");
        std::fs::create_dir_all(server.join("steamapps"))?;
        std::fs::create_dir_all(server.join("ShooterGame/Binaries/Win64"))?;
        std::fs::write(server.join("ShooterGame/Binaries/Win64/ArkAscendedServer.exe"), "")?;
        let manifest = format!("\"AppState\" {{ \"StateFlags\" \"4\" \"buildid\" \"{build}\" }}");
        std::fs::write(server.join("steamapps/appmanifest_2430930.acf"), manifest)?;
        Ok(0)
    }

    async fn rcon(&self, _: &str, _: u16, password: &str, text: &str, limit: Duration) -> Result<String> {
        arkel::rcon::run(&self.rcon, password, text, limit).await
    }
}
