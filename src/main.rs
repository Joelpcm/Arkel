use arkel::{
    announce, api, app, auth, backup, care,
    config::Config,
    copies, cores, crypto,
    db::Db,
    engine::Podman,
    events, lock, mods, monitor, news, notify, panel_backup, panel_update, summary, support, tasks,
    tls::{self, Tls},
    update,
};
use std::sync::Arc;
use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("Arkel {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if std::env::args().nth(1).as_deref() == Some("reset-password") {
        return reset_password(std::env::args().nth(2)).await;
    }
    if std::env::args().nth(1).as_deref() == Some("restore-panel") {
        return restore_panel(std::env::args().nth(2));
    }
    // Used by the installer and by the health check of the container.
    if std::env::args().nth(1).as_deref() == Some("health") {
        let port = Config::from_env()?.listen.port();
        tokio::net::TcpStream::connect(("127.0.0.1", port)).await?;
        return Ok(());
    }
    // From scripts/news.sh.
    if std::env::args().nth(1).as_deref() == Some("news") {
        news::receive(&Config::from_env()?, std::io::stdin()).map_err(|error| error.to_string())?;
        return Ok(());
    }
    tracing_subscriber::registry()
        .with(EnvFilter::try_from_env("ARKEL_LOG").unwrap_or_else(|_| "info".into()))
        .with(fmt::layer())
        .with(fmt::layer().with_ansi(false).with_writer(|| support::Log))
        .init();

    let config = Config::from_env()?;
    let listen = config.listen;
    // Before anything else touches the folder.
    let _lock = lock::take(&config.data_dir, &listen.to_string()).map_err(|error| error.message)?;
    let app = app::build(config.clone(), Arc::new(Podman::connect(&config)?))?;
    backup::recover(&app);
    panel_update::started(&app).map_err(|error| error.to_string())?;
    tokio::spawn(monitor::run(app.clone()));
    tokio::spawn(tasks::run(app.clone()));
    tokio::spawn(update::run(app.clone()));
    tokio::spawn(mods::run(app.clone()));
    tokio::spawn(copies::run(app.clone()));
    tokio::spawn(events::run(app.clone()));
    tokio::spawn(notify::run(app.clone()));
    tokio::spawn(summary::run(app.clone()));
    tokio::spawn(care::run(app.clone()));
    tokio::spawn(announce::run(app.clone()));
    tokio::spawn(cores::run(app.clone()));
    if let Some(code) = app.setup_code.lock().as_deref() {
        tracing::info!("first start: open the panel and use this setup code: {code}");
    }
    let listener = tokio::net::TcpListener::bind(listen).await?;
    let tls = config.https.then(|| Tls::open(&config.data_dir)).transpose()?;
    let scheme = if tls.is_some() { "https" } else { "http" };
    tracing::info!("Arkel {} listening on {scheme}://{listen}", env!("CARGO_PKG_VERSION"));
    let router = api::router(app).merge(tls::routes(tls.clone()));
    tls::serve(listener, router, tls, config.trust_proxy, shutdown()).await?;
    Ok(())
}

/// The way back in for whoever forgot their password: only from the machine.
async fn reset_password(username: Option<String>) -> Result<(), Box<dyn std::error::Error>> {
    let username = username.ok_or("usage: arkel reset-password USER")?;
    let path = Config::from_env()?.data_dir.join("arkel.db");
    if !path.exists() {
        return Err(format!("{} does not exist", path.display()).into());
    }
    let password = crypto::new_password();
    auth::reset_password(&Db::open(&path)?, &username, &password).await.map_err(|error| error.to_string())?;
    println!(
        "New password for {username}: {password}\nIts open sessions were closed, and signing in needs no second step."
    );
    Ok(())
}

/// Bring back accounts and settings on a new machine, with the panel stopped.
fn restore_panel(file: Option<String>) -> Result<(), Box<dyn std::error::Error>> {
    let raw = std::fs::read(file.ok_or("usage: arkel restore-panel FILE")?)?;
    let config = Config::from_env()?;
    if std::net::TcpStream::connect(("127.0.0.1", config.listen.port())).is_ok() {
        return Err("stop the panel first".into());
    }
    let mut password = String::new();
    if panel_backup::is_sealed(&raw) {
        eprint!("Recovery password: ");
        std::io::stdin().read_line(&mut password)?;
    }
    let aside = panel_backup::restore(&config, &raw, password.trim_end_matches(['\r', '\n']))
        .map_err(|error| error.to_string())?;
    println!("Done. Start the panel and sign in with the same accounts.");
    if let Some(aside) = aside {
        println!("What was there before is in {}", aside.display());
    }
    Ok(())
}

async fn shutdown() {
    use tokio::signal::unix::{SignalKind, signal};
    match signal(SignalKind::terminate()) {
        Ok(mut term) => tokio::select! {
            _ = term.recv() => {}
            _ = tokio::signal::ctrl_c() => {}
        },
        Err(_) => {
            let _ = tokio::signal::ctrl_c().await;
        }
    }
    tracing::info!("stopping the panel; game servers keep running");
}
