//! The only module that talks to the container engine.
//!
//! Callers describe *what* to run with panel types; images, mounts and
//! security options are decided here, so nothing in the API can ask for an
//! arbitrary container.

use crate::{
    config::{Config, NetworkMode},
    error::{Error, Result},
    rcon, tls,
};
use async_trait::async_trait;
use bollard::{
    Docker,
    container::LogOutput,
    errors::Error as DockerError,
    exec::{StartExecOptions, StartExecResults},
    models::{
        ContainerCreateBody, EndpointSettings, ExecConfig, HostConfig, NetworkCreateRequest, NetworkingConfig,
        PortBinding,
    },
    query_parameters::{
        CreateContainerOptionsBuilder, CreateImageOptionsBuilder, InspectImageOptions, LogsOptionsBuilder,
        RemoveContainerOptionsBuilder, StatsOptionsBuilder, StopContainerOptionsBuilder, WaitContainerOptions,
    },
};
use futures_util::{Stream, StreamExt, stream::BoxStream};
use parking_lot::Mutex;
use std::{
    collections::HashMap,
    path::PathBuf,
    time::{Duration, Instant},
};

/// A folder of the panel's data directory made visible to a container.
/// `source` is relative to the data directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mount {
    pub source: PathBuf,
    pub target: &'static str,
    pub read_only: bool,
}

#[derive(Clone, Debug)]
pub struct ServerSpec {
    pub id: String,
    pub args: Vec<String>,
    pub mounts: Vec<Mount>,
    pub game_port: u16,
    pub rcon_port: u16,
    pub memory_mb: u32,
    /// Hundredths of a core; 0 means no limit.
    pub cpu_limit: u32,
    /// Identifies the configuration, to know when a restart is needed.
    pub fingerprint: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ContainerState {
    pub running: bool,
    pub exit_code: i64,
    pub out_of_memory: bool,
    /// Unix time.
    pub started_at: i64,
    pub fingerprint: String,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Usage {
    /// 100 is one full core.
    pub cpu_percent: f64,
    pub memory: u64,
}

pub type Lines = BoxStream<'static, String>;

#[async_trait]
pub trait Engine: Send + Sync {
    /// Version of the engine, when it answers.
    async fn ping(&self) -> Result<String>;
    async fn has_image(&self) -> Result<bool>;
    /// Download the runtime image, reporting progress as text.
    async fn pull_image(&self, progress: &(dyn Fn(String) + Send + Sync)) -> Result<()>;
    /// Replace any previous container of this server with a new, started one.
    async fn run_server(&self, spec: &ServerSpec) -> Result<()>;
    async fn inspect_server(&self, id: &str) -> Result<Option<ContainerState>>;
    /// Ask for a clean stop; after `grace` the engine kills the container.
    async fn stop_server(&self, id: &str, grace: Duration) -> Result<()>;
    async fn kill_server(&self, id: &str) -> Result<()>;
    async fn remove_server(&self, id: &str) -> Result<()>;
    /// Run one of the entry script's commands inside a running server.
    async fn command(&self, id: &str, args: &[&str]) -> Result<(i64, String)>;
    async fn follow_logs(&self, id: &str, tail: u32) -> Result<Lines>;
    async fn usage(&self, id: &str) -> Result<Usage>;
    /// Run a one-off container with an entry script command, passing on each
    /// line it prints. Returns its exit code.
    async fn job(
        &self,
        name: &str,
        args: &[&str],
        mounts: &[Mount],
        line: &mut (dyn for<'a> FnMut(&'a str) + Send),
    ) -> Result<i64>;
    /// End a job that was left running when the panel was cut off.
    async fn end_job(&self, name: &str) -> Result<()>;
    /// Send a command to the game of a server and return its answer.
    async fn rcon(&self, id: &str, port: u16, password: &str, text: &str, limit: Duration) -> Result<String>;
}

pub struct Podman {
    docker: Docker,
    config: Config,
    /// Last CPU reading of each server: nanoseconds used, and when.
    samples: Mutex<HashMap<String, (u64, Instant)>>,
}

const SCRIPT: [&str; 2] = ["bash", "/opt/arkel/arkel-server.sh"];
const LOCAL: &str = "127.0.0.1";
const CONFIG_LABEL: &str = "arkel.config";
const OWNER_LABEL: &str = "arkel.managed";

fn container_name(id: &str) -> String {
    format!("arkel-{id}")
}

fn job_name(name: &str) -> String {
    format!("arkel-job-{name}")
}

impl From<DockerError> for Error {
    fn from(error: DockerError) -> Self {
        match error {
            DockerError::DockerResponseServerError { message, .. } => Error::engine(message),
            other => Error::engine(format!("Podman does not answer: {other}")),
        }
    }
}

/// Turn "there is no such container" into `None`.
fn existing<T>(result: std::result::Result<T, DockerError>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(DockerError::DockerResponseServerError { status_code: 404, .. }) => Ok(None),
        // 304: it was already in that state.
        Err(DockerError::DockerResponseServerError { status_code: 304, .. }) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

impl Podman {
    pub fn connect(config: &Config) -> Result<Self> {
        let docker = Docker::connect_with_unix(&config.podman_socket, 120, bollard::API_DEFAULT_VERSION)?;
        Ok(Self { docker, config: config.clone(), samples: Mutex::default() })
    }

    /// The port of this machine that leads to one of a container.
    async fn published(&self, id: &str, port: u16) -> Result<Option<String>> {
        let info = existing(self.docker.inspect_container(&container_name(id), None).await)?;
        let ports = info.and_then(|info| info.network_settings).and_then(|network| network.ports).unwrap_or_default();
        let bindings = ports.get(&format!("{port}/tcp")).cloned().flatten().unwrap_or_default();
        Ok(bindings.into_iter().find_map(|binding| binding.host_port).filter(|port| !port.is_empty()))
    }

    async fn rcon_inside(&self, id: &str, text: &str, limit: Duration) -> Result<String> {
        let text = rcon::ready(text)?;
        let (code, output) = tokio::time::timeout(limit, self.command(id, &["rcon", &text]))
            .await
            .map_err(|_| rcon::failure("no answer in time"))??;
        if code == 0 { Ok(rcon::answer(&output)) } else { Err(rcon::failure(output)) }
    }

    fn host_config(&self, mounts: &[Mount]) -> HostConfig {
        let binds = mounts
            .iter()
            .map(|mount| {
                let source = self.config.host_data_dir.join(&mount.source);
                format!("{}:{}:{}", source.display(), mount.target, if mount.read_only { "ro" } else { "rw" })
            })
            .collect();
        HostConfig {
            binds: Some(binds),
            cap_drop: Some(vec!["ALL".into()]),
            security_opt: Some(vec!["no-new-privileges".into(), "label=disable".into()]),
            network_mode: Some(match &self.config.network {
                NetworkMode::Host => "host".into(),
                NetworkMode::Bridge(name) => name.clone(),
            }),
            pids_limit: Some(4096),
            ..Default::default()
        }
    }

    async fn ensure_network(&self) -> Result<()> {
        let NetworkMode::Bridge(name) = &self.config.network else { return Ok(()) };
        if existing(self.docker.inspect_network(name, None).await)?.is_none() {
            let request = NetworkCreateRequest { name: name.clone(), ..Default::default() };
            self.docker.create_network(request).await?;
        }
        Ok(())
    }

    async fn create(&self, name: &str, body: ContainerCreateBody) -> Result<()> {
        self.ensure_network().await?;
        self.remove(name).await?;
        let options = CreateContainerOptionsBuilder::default().name(name).build();
        self.docker.create_container(Some(options), body).await?;
        self.docker.start_container(name, None).await?;
        Ok(())
    }

    async fn remove(&self, name: &str) -> Result<()> {
        let options = RemoveContainerOptionsBuilder::default().force(true).build();
        existing(self.docker.remove_container(name, Some(options)).await)?;
        Ok(())
    }

    fn lines(&self, name: &str, tail: &str) -> Lines {
        let options = LogsOptionsBuilder::default().stdout(true).stderr(true).follow(true).tail(tail).build();
        let chunks = self.docker.logs(name, Some(options)).filter_map(|item| async move {
            match item {
                Ok(LogOutput::StdOut { message } | LogOutput::StdErr { message } | LogOutput::Console { message }) => {
                    Some(message)
                }
                _ => None,
            }
        });
        split_lines(chunks).boxed()
    }
}

/// Chunks of output can end in the middle of a line.
fn split_lines(chunks: impl Stream<Item = bytes::Bytes> + Send + 'static) -> impl Stream<Item = String> + Send {
    async fn next(
        mut state: (std::pin::Pin<Box<dyn Stream<Item = bytes::Bytes> + Send>>, Vec<u8>, bool),
    ) -> Option<(Vec<String>, (std::pin::Pin<Box<dyn Stream<Item = bytes::Bytes> + Send>>, Vec<u8>, bool))> {
        if state.2 {
            return None;
        }
        match state.0.next().await {
            Some(chunk) => {
                state.1.extend_from_slice(&chunk);
                let mut lines = Vec::new();
                // SteamCMD redraws its progress with carriage returns.
                while let Some(end) = state.1.iter().position(|byte| matches!(byte, b'\n' | b'\r')) {
                    let line: Vec<u8> = state.1.drain(..=end).collect();
                    lines.push(clean(&line));
                }
                Some((lines, state))
            }
            None => {
                state.2 = true;
                let rest = clean(&state.1);
                state.1.clear();
                Some((vec![rest], state))
            }
        }
    }
    futures_util::stream::unfold((chunks.boxed() as _, Vec::new(), false), next)
        .flat_map(futures_util::stream::iter)
        .filter(|line| std::future::ready(!line.is_empty()))
}

/// Text without colour codes, byte order marks or trailing blanks.
fn clean(raw: &[u8]) -> String {
    let text = String::from_utf8_lossy(raw);
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => {
                if chars.next() == Some('[') {
                    for c in chars.by_ref() {
                        if c.is_ascii_alphabetic() {
                            break;
                        }
                    }
                }
            }
            '\t' => out.push(' '),
            '\u{feff}' => {}
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.trim_end().to_owned()
}

#[async_trait]
impl Engine for Podman {
    async fn ping(&self) -> Result<String> {
        Ok(self.docker.version().await?.version.unwrap_or_default())
    }

    async fn has_image(&self) -> Result<bool> {
        Ok(existing(self.docker.inspect_image(&self.config.image, None::<InspectImageOptions>).await)?.is_some())
    }

    async fn pull_image(&self, progress: &(dyn Fn(String) + Send + Sync)) -> Result<()> {
        let options = CreateImageOptionsBuilder::default().from_image(&self.config.image).build();
        let mut stream = self.docker.create_image(Some(options), None, None);
        while let Some(info) = stream.next().await {
            if let Some(status) = info?.status {
                progress(status);
            }
        }
        if self.has_image().await? { Ok(()) } else { Err(Error::engine("the runtime image could not be downloaded")) }
    }

    async fn run_server(&self, spec: &ServerSpec) -> Result<()> {
        let mut host = self.host_config(&spec.mounts);
        if spec.memory_mb > 0 {
            let bytes = i64::from(spec.memory_mb) * 1024 * 1024;
            host.memory = Some(bytes);
            // Swapping makes a map unplayable; better to fail clearly.
            host.memory_swap = Some(bytes);
        }
        if spec.cpu_limit > 0 {
            host.nano_cpus = Some(i64::from(spec.cpu_limit) * 10_000_000);
        }
        let mut body = ContainerCreateBody {
            image: Some(self.config.image.clone()),
            cmd: Some(std::iter::once("run".to_owned()).chain(spec.args.iter().cloned()).collect()),
            labels: Some(HashMap::from([
                (OWNER_LABEL.into(), "server".into()),
                (CONFIG_LABEL.into(), spec.fingerprint.clone()),
            ])),
            hostname: Some(container_name(&spec.id)),
            ..Default::default()
        };
        if let NetworkMode::Bridge(network) = &self.config.network {
            let game = PortBinding { host_ip: None, host_port: Some(spec.game_port.to_string()) };
            let mut ports = HashMap::from([(format!("{}/udp", spec.game_port), Some(vec![game]))]);
            // Only the game port can be reached from outside. RCON is for the
            // panel: from its container over the private network, and else on
            // a port of this machine alone, which Podman picks among the free.
            if !tls::contained() {
                let own = PortBinding { host_ip: Some(LOCAL.into()), host_port: None };
                ports.insert(format!("{}/tcp", spec.rcon_port), Some(vec![own]));
            }
            body.exposed_ports = Some(ports.keys().cloned().collect());
            host.port_bindings = Some(ports);
            let endpoint = EndpointSettings { aliases: Some(vec![container_name(&spec.id)]), ..Default::default() };
            body.networking_config =
                Some(NetworkingConfig { endpoints_config: Some(HashMap::from([(network.clone(), endpoint)])) });
        } else {
            body.hostname = None;
        }
        body.host_config = Some(host);
        self.create(&container_name(&spec.id), body).await
    }

    async fn inspect_server(&self, id: &str) -> Result<Option<ContainerState>> {
        let Some(info) = existing(self.docker.inspect_container(&container_name(id), None).await)? else {
            return Ok(None);
        };
        let state = info.state.unwrap_or_default();
        let labels = info.config.and_then(|config| config.labels).unwrap_or_default();
        Ok(Some(ContainerState {
            running: state.running.unwrap_or(false),
            exit_code: state.exit_code.unwrap_or(0),
            out_of_memory: state.oom_killed.unwrap_or(false),
            started_at: state
                .started_at
                .and_then(|at| chrono::DateTime::parse_from_rfc3339(&at.to_string()).ok())
                .map_or(0, |at| at.timestamp()),
            fingerprint: labels.get(CONFIG_LABEL).cloned().unwrap_or_default(),
        }))
    }

    async fn stop_server(&self, id: &str, grace: Duration) -> Result<()> {
        let name = container_name(id);
        let options = StopContainerOptionsBuilder::default().t(grace.as_secs() as i32).build();
        // The call lasts as long as the stop, longer than the client's timeout.
        let docker = self.docker.clone().with_timeout(grace + Duration::from_secs(60));
        existing(docker.stop_container(&name, Some(options)).await)?;
        Ok(())
    }

    async fn kill_server(&self, id: &str) -> Result<()> {
        match self.docker.kill_container(&container_name(id), None).await {
            // 409: it was not running.
            Err(DockerError::DockerResponseServerError { status_code: 409, .. }) => Ok(()),
            other => existing(other).map(|_| ()),
        }
    }

    async fn remove_server(&self, id: &str) -> Result<()> {
        self.remove(&container_name(id)).await
    }

    async fn command(&self, id: &str, args: &[&str]) -> Result<(i64, String)> {
        let config = ExecConfig {
            cmd: Some(SCRIPT.iter().chain(args).map(|arg| (*arg).to_owned()).collect()),
            attach_stdout: Some(true),
            attach_stderr: Some(true),
            ..Default::default()
        };
        let docker = self.docker.clone().with_timeout(Duration::from_secs(300));
        let exec = docker.create_exec(&container_name(id), config).await?;
        let mut text = String::new();
        if let StartExecResults::Attached { mut output, .. } =
            docker.start_exec(&exec.id, None::<StartExecOptions>).await?
        {
            while let Some(chunk) = output.next().await {
                text.push_str(&chunk?.to_string());
            }
        }
        let code = docker.inspect_exec(&exec.id).await?.exit_code.unwrap_or(-1);
        Ok((code, text.trim().to_owned()))
    }

    async fn follow_logs(&self, id: &str, tail: u32) -> Result<Lines> {
        Ok(self.lines(&container_name(id), &tail.to_string()))
    }

    async fn usage(&self, id: &str) -> Result<Usage> {
        let options = StatsOptionsBuilder::default().stream(false).one_shot(true).build();
        let stats = self
            .docker
            .stats(&container_name(id), Some(options))
            .next()
            .await
            .ok_or_else(|| Error::engine("no usage data"))??;
        let memory = stats.memory_stats.unwrap_or_default();
        // Like `podman stats`: file cache the kernel can drop is not usage.
        let cache = memory.stats.as_ref().and_then(|stats| stats.get("inactive_file").copied()).unwrap_or(0);
        let used = stats.cpu_stats.and_then(|cpu| cpu.cpu_usage).and_then(|usage| usage.total_usage).unwrap_or(0);
        // Podman leaves the previous sample empty, so the panel keeps it.
        let sample = (used, Instant::now());
        let cpu_percent = match self.samples.lock().insert(id.to_owned(), sample) {
            Some((before, at)) if before <= used && at.elapsed().as_millis() > 100 => {
                (used - before) as f64 / at.elapsed().as_nanos() as f64 * 100.0
            }
            _ => 0.0,
        };
        Ok(Usage { cpu_percent, memory: memory.usage.unwrap_or(0).saturating_sub(cache) })
    }

    async fn job(
        &self,
        name: &str,
        args: &[&str],
        mounts: &[Mount],
        line: &mut (dyn for<'a> FnMut(&'a str) + Send),
    ) -> Result<i64> {
        let name = job_name(name);
        let body = ContainerCreateBody {
            image: Some(self.config.image.clone()),
            cmd: Some(args.iter().map(|arg| (*arg).to_owned()).collect()),
            labels: Some(HashMap::from([(OWNER_LABEL.into(), "job".into())])),
            host_config: Some(self.host_config(mounts)),
            ..Default::default()
        };
        self.create(&name, body).await?;
        let mut lines = self.lines(&name, "all");
        while let Some(text) = lines.next().await {
            line(&text);
        }
        let docker = self.docker.clone().with_timeout(Duration::from_secs(60));
        let code = match docker.wait_container(&name, None::<WaitContainerOptions>).next().await {
            Some(Ok(end)) => end.status_code,
            // Bollard reports a non-zero exit code as an error.
            Some(Err(DockerError::DockerContainerWaitError { code, .. })) => code,
            Some(Err(error)) => return Err(error.into()),
            None => -1,
        };
        self.remove(&name).await?;
        Ok(code)
    }

    async fn end_job(&self, name: &str) -> Result<()> {
        self.remove(&job_name(name)).await
    }

    async fn rcon(&self, id: &str, port: u16, password: &str, text: &str, limit: Duration) -> Result<String> {
        let address = match self.config.network {
            NetworkMode::Host => format!("{LOCAL}:{port}"),
            NetworkMode::Bridge(_) if tls::contained() => format!("{}:{port}", container_name(id)),
            NetworkMode::Bridge(_) => match self.published(id, port).await? {
                Some(own) => format!("{LOCAL}:{own}"),
                // Started by a panel that was in a container: until the map
                // starts again, its own tool gives the commands from inside.
                None => return self.rcon_inside(id, text, limit).await,
            },
        };
        rcon::run(&address, password, text, limit).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn lines_are_rebuilt_from_chunks_and_cleaned() {
        let chunks = ["\u{feff}uno\r\nd", "os\u{1b}[0m\n", "\u{1b}[1mprogress: 1\rprogress: 2\r", "fin"];
        let stream = futures_util::stream::iter(chunks.map(|c| bytes::Bytes::from(c.as_bytes().to_vec())));
        let lines: Vec<String> = split_lines(stream).collect().await;
        assert_eq!(lines, ["uno", "dos", "progress: 1", "progress: 2", "fin"]);
    }
}
