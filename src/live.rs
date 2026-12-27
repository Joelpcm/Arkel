//! What is known right now about each server, and the events sent to browsers.

use crate::{changes::Loaded, engine::Usage, game::Game, ops::Operation, rcon::Player, servers::View};
use parking_lot::Mutex;
use serde::Serialize;
use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
};
use tokio::sync::{Notify, broadcast};

/// Lines of console kept per server.
pub const LOG_LINES: usize = 3000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    #[default]
    Stopped,
    /// The process runs but players cannot join yet.
    Starting,
    Running,
    Stopping,
    Crashed,
}

/// Why a map that should be running is not.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Failure {
    /// `out_of_memory`, `not_installed`, `mods`, `ended`; translated by the interface.
    pub reason: &'static str,
    /// Mods the game could not install, for `mods`.
    pub mods: Vec<String>,
    pub exit_code: i64,
    pub at: i64,
    /// When the panel will try again.
    pub retry_at: Option<i64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Line {
    pub seq: u64,
    pub text: String,
}

/// Players voting to make it day or night.
#[derive(Clone, Debug)]
pub struct Vote {
    pub day: bool,
    pub voters: Vec<String>,
    pub started: i64,
}

#[derive(Default)]
pub struct Runtime {
    pub phase: Phase,
    /// Changes when the panel starts or stops the container, so that the
    /// monitor discards what it saw just before.
    pub epoch: u64,
    pub started_at: i64,
    pub ready_at: Option<i64>,
    /// The log being read begins at the start of the container.
    pub complete_log: bool,
    pub following: bool,
    pub version: Option<String>,
    pub saved_at: Option<i64>,
    pub players: Vec<Player>,
    pub players_at: i64,
    pub usage: Option<Usage>,
    /// How many times a second the game moves the world; 30 at most, by default.
    pub fps: Option<u32>,
    /// When its use was last noted.
    pub sampled_at: i64,
    /// Configuration the running container was created with.
    pub fingerprint: String,
    pub failure: Option<Failure>,
    /// Mods the game said it could not install.
    pub missing_mods: Vec<u64>,
    /// Times of the latest crashes.
    pub crashes: Vec<i64>,
    /// Seen running since the panel started.
    pub seen: bool,
    pub log: VecDeque<Line>,
    pub next_seq: u64,
    /// When it was last asked for the chat.
    pub chat_at: i64,
    /// When, who and what somebody said from the panel, until the game repeats it.
    pub said: Vec<(i64, String, String)>,
    /// The world was copied before starting with this.
    pub copied: Option<Loaded>,
    /// When and what was answered in the chat, so as not to repeat it.
    pub replied: Vec<(i64, String)>,
    pub vote: Option<Vote>,
    pub vote_ended: i64,
    /// Last view sent, to send only changes.
    pub sent: String,
}

impl Runtime {
    /// Forget what belonged to the previous run.
    pub fn begin(&mut self, started_at: i64) {
        self.started_at = started_at;
        self.ready_at = None;
        self.complete_log = false;
        self.players.clear();
        self.players_at = 0;
        self.usage = None;
        self.fps = None;
        self.saved_at = None;
        self.missing_mods.clear();
        self.vote = None;
    }

    /// Stopped on purpose.
    pub fn end(&mut self) {
        self.epoch += 1;
        self.phase = Phase::Stopped;
        self.failure = None;
    }

    pub fn push_line(&mut self, text: String) -> Line {
        let line = Line { seq: self.next_seq, text };
        self.next_seq += 1;
        self.log.push_back(line.clone());
        if self.log.len() > LOG_LINES {
            self.log.pop_front();
        }
        line
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", content = "data", rename_all = "lowercase")]
pub enum Event {
    Server(Box<View>),
    Removed(String),
    Operation(Operation),
    Game(Game),
    Clusters(Vec<crate::clusters::Cluster>),
    Log {
        server: String,
        line: Line,
    },
    Chat {
        server: String,
        message: crate::chat::Message,
    },
    /// How busy each core of the machine was in the last seconds.
    Cores(crate::cores::Sample),
}

pub struct Live {
    servers: Mutex<HashMap<String, Runtime>>,
    cores: Mutex<VecDeque<crate::cores::Sample>>,
    events: broadcast::Sender<Arc<Event>>,
    wake: Notify,
}

impl Default for Live {
    fn default() -> Self {
        Self {
            servers: Mutex::default(),
            cores: Mutex::default(),
            events: broadcast::channel(2048).0,
            wake: Notify::new(),
        }
    }
}

impl Live {
    pub fn with<T>(&self, id: &str, run: impl FnOnce(&mut Runtime) -> T) -> T {
        run(self.servers.lock().entry(id.to_owned()).or_default())
    }
    pub fn forget(&self, id: &str) {
        self.servers.lock().remove(id);
        self.send(Event::Removed(id.to_owned()));
    }
    /// The last minutes of the cores of the machine.
    pub fn cores(&self) -> Vec<crate::cores::Sample> {
        self.cores.lock().iter().cloned().collect()
    }
    pub fn push_cores(&self, sample: crate::cores::Sample) {
        let mut cores = self.cores.lock();
        cores.push_back(sample);
        while cores.len() > crate::cores::KEEP {
            cores.pop_front();
        }
    }
    pub fn send(&self, event: Event) {
        // Fails only when no browser is connected.
        let _ = self.events.send(Arc::new(event));
    }
    pub fn subscribe(&self) -> broadcast::Receiver<Arc<Event>> {
        self.events.subscribe()
    }
    /// Look at the servers now instead of at the next turn.
    pub fn wake(&self) {
        self.wake.notify_one();
    }
    pub async fn woken(&self) {
        self.wake.notified().await;
    }
}
