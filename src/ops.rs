//! Long operations: what is running, how far it is and how it ended.

use crate::{
    app::App,
    crypto,
    db::now,
    error::{Error, Result},
    live::Event,
    notify,
};
use parking_lot::Mutex;
use serde::Serialize;
use std::{collections::VecDeque, future::Future, time::Duration};

/// Finished operations kept to show their result.
const KEEP: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Running,
    Done,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, Serialize)]
pub struct Operation {
    pub id: String,
    /// `start`, `stop`, `install`...; translated by the interface.
    pub kind: &'static str,
    /// The server it belongs to, or none when it is about the shared game.
    pub server: Option<String>,
    pub step: &'static str,
    /// Percentage of the step, when known.
    pub progress: Option<f64>,
    /// When a countdown ends. Until then it can be cancelled.
    pub until: Option<i64>,
    #[serde(skip)]
    cancelled: bool,
    pub status: Status,
    /// Code and text of the error.
    pub error: Option<(&'static str, String)>,
    pub started_at: i64,
    pub ended_at: Option<i64>,
}

#[derive(Default)]
pub struct Operations(Mutex<VecDeque<Operation>>);

/// Passed to the running operation to report its progress.
#[derive(Clone)]
pub struct Progress {
    app: App,
    id: String,
}

impl Progress {
    pub fn step(&self, step: &'static str) {
        self.update(|operation| (operation.step, operation.progress, operation.until) = (step, None, None));
    }
    /// Begin a wait that can be cancelled.
    pub fn countdown(&self, step: &'static str, until: i64) {
        self.update(|operation| (operation.step, operation.progress, operation.until) = (step, None, Some(until)));
    }
    pub fn cancelled(&self) -> bool {
        self.app.ops.0.lock().iter().any(|operation| operation.id == self.id && operation.cancelled)
    }
    pub fn percent(&self, value: f64) {
        self.update(|operation| operation.progress = Some(value));
    }
    fn update(&self, change: impl FnOnce(&mut Operation)) {
        let mut list = self.app.ops.0.lock();
        let Some(operation) = list.iter_mut().find(|operation| operation.id == self.id) else { return };
        change(operation);
        let copy = operation.clone();
        drop(list);
        self.app.live.send(Event::Operation(copy));
    }
}

impl Operations {
    pub fn list(&self) -> Vec<Operation> {
        self.0.lock().iter().cloned().collect()
    }
    pub fn get(&self, id: &str) -> Result<Operation> {
        self.list().into_iter().find(|operation| operation.id == id).ok_or_else(|| Error::not_found("Operation"))
    }
    /// Cancel an operation that is still counting down.
    pub fn cancel(&self, id: &str) -> Result<()> {
        let mut list = self.0.lock();
        match list.iter_mut().find(|operation| operation.id == id && operation.until.is_some()) {
            Some(operation) => operation.cancelled = true,
            None => return Err(Error::conflict("too_late", "It is too late to cancel this")),
        }
        Ok(())
    }
    /// Cancel the ones of a kind that have not finished their countdown.
    pub fn cancel_all(&self, kind: &str) {
        let mut list = self.0.lock();
        let running = |operation: &&mut Operation| operation.status == Status::Running && operation.kind == kind;
        list.iter_mut().filter(running).for_each(|operation| operation.cancelled = true);
    }
    /// Wait for an operation to end and say how it went.
    pub async fn wait(&self, id: &str) -> Result<()> {
        loop {
            let operation = self.get(id)?;
            match (operation.status, operation.error) {
                (Status::Running, _) => tokio::time::sleep(Duration::from_millis(250)).await,
                (_, Some((code, message))) => return Err(Error::conflict(code, message)),
                _ => return Ok(()),
            }
        }
    }
    /// Whether something is being done to this server (or to the game).
    pub fn busy(&self, server: Option<&str>) -> bool {
        self.0
            .lock()
            .iter()
            .any(|operation| operation.status == Status::Running && operation.server.as_deref() == server)
    }
}

/// Run `work` in the background. Only one operation at a time per server, and
/// one for the shared game.
pub fn start<F, Work>(app: &App, kind: &'static str, server: Option<&str>, work: Work) -> Result<Operation>
where
    Work: FnOnce(Progress) -> F,
    F: Future<Output = Result<()>> + Send + 'static,
{
    let (operation, task) = begin(app, kind, server, work)?;
    tokio::spawn(task);
    Ok(operation)
}

/// Same as `start`, but wait for the result.
pub async fn run<F, Work>(app: &App, kind: &'static str, server: Option<&str>, work: Work) -> Result<()>
where
    Work: FnOnce(Progress) -> F,
    F: Future<Output = Result<()>> + Send + 'static,
{
    let (_, task) = begin(app, kind, server, work)?;
    tokio::spawn(task).await?
}

fn begin<F, Work>(
    app: &App,
    kind: &'static str,
    server: Option<&str>,
    work: Work,
) -> Result<(Operation, impl Future<Output = Result<()>> + Send + 'static + use<F, Work>)>
where
    Work: FnOnce(Progress) -> F,
    F: Future<Output = Result<()>> + Send + 'static,
{
    let operation = Operation {
        id: crypto::new_id(),
        kind,
        server: server.map(str::to_owned),
        step: "prepare",
        progress: None,
        until: None,
        cancelled: false,
        status: Status::Running,
        error: None,
        started_at: now(),
        ended_at: None,
    };
    {
        let mut list = app.ops.0.lock();
        if list.iter().any(|other| other.status == Status::Running && other.server == operation.server) {
            return Err(Error::conflict("busy", "Another operation is running, wait for it to end"));
        }
        list.push_back(operation.clone());
        while list.len() > KEEP {
            let Some(oldest) = list.iter().position(|other| other.status != Status::Running) else { break };
            list.remove(oldest);
        }
    }
    app.live.send(Event::Operation(operation.clone()));
    let progress = Progress { app: app.clone(), id: operation.id.clone() };
    let handle = tokio::spawn(work(progress.clone()));
    let server = operation.server.clone();
    let task = async move {
        // A panic must also release the server.
        let result = handle.await.unwrap_or_else(|error| Err(error.into()));
        let cancelled = result.as_ref().is_err_and(|error| error.code == "cancelled");
        if let Err(error) = &result
            && !cancelled
        {
            tracing::error!(kind, server = server.as_deref(), "operation failed: {error}");
        }
        progress.update(|operation| {
            operation.ended_at = Some(now());
            operation.progress = None;
            operation.until = None;
            operation.status = match &result {
                Ok(()) => Status::Done,
                Err(_) if cancelled => Status::Cancelled,
                Err(_) => Status::Failed,
            };
            operation.error = result.as_ref().err().map(|error| (error.code, error.message.clone()));
        });
        if let Ok(operation) = progress.app.ops.get(&progress.id) {
            notify::operation(&progress.app, &operation);
        }
        progress.app.live.wake();
        result
    };
    Ok((operation, task))
}
