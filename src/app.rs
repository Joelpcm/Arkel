//! State shared by every request and background task.

use crate::{
    auth::{self, LoginLimiter},
    census, classes,
    config::Config,
    crypto::{self, Vault},
    db::Db,
    engine::Engine,
    error::Result,
    live::Live,
    notify,
    ops::Operations,
    people, way,
};
use parking_lot::Mutex;
use std::sync::Arc;
use tokio::sync::RwLock;

pub struct Inner {
    pub config: Config,
    pub db: Db,
    pub vault: Vault,
    pub limiter: LoginLimiter,
    /// Needed to create the first administrator; `None` once it exists.
    pub setup_code: Mutex<Option<String>>,
    pub engine: Arc<dyn Engine>,
    pub live: Live,
    pub ops: Operations,
    /// Held for writing while the game's files change.
    pub game_lock: Arc<RwLock<()>>,
    /// Only one question to Steam at a time.
    pub checking: tokio::sync::Mutex<()>,
    /// Same with the check-up.
    pub diagnosing: tokio::sync::Mutex<()>,
    pub backing_up: tokio::sync::Mutex<()>,
    /// Wakes up the sending of copies to other places.
    pub copying: tokio::sync::Notify,
    pub notices: notify::Queue,
    pub classes: classes::Cache,
    pub roster: people::Cache,
    pub census: census::Cache,
    /// Only one welcome at a time in the chat.
    pub greeting: tokio::sync::Mutex<()>,
    pub address: way::Known,
}

pub type App = Arc<Inner>;

pub fn build(config: Config, engine: Arc<dyn Engine>) -> Result<App> {
    std::fs::create_dir_all(&config.data_dir)?;
    let db = Db::open(&config.data_dir.join("arkel.db"))?;
    auth::seed_roles(&db)?;
    let vault = Vault::open(&config.data_dir.join("secret.key"))?;
    let setup_code = if auth::has_users(&db)? { None } else { Some(crypto::new_id()) };
    Ok(Arc::new(Inner {
        config,
        db,
        vault,
        limiter: LoginLimiter::default(),
        setup_code: Mutex::new(setup_code),
        engine,
        live: Live::default(),
        ops: Operations::default(),
        game_lock: Arc::default(),
        checking: Default::default(),
        diagnosing: Default::default(),
        backing_up: Default::default(),
        copying: Default::default(),
        notices: Default::default(),
        classes: Default::default(),
        roster: Default::default(),
        census: Default::default(),
        greeting: Default::default(),
        address: Default::default(),
    }))
}
