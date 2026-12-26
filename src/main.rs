use arkel::{api, app, config::Config, engine::Podman, monitor, notify, tasks, update};
use std::{net::SocketAddr, sync::Arc};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Used by the container health check: the image has no curl.
    if std::env::args().nth(1).as_deref() == Some("health") {
        let port = Config::from_env()?.listen.port();
        tokio::net::TcpStream::connect(("127.0.0.1", port)).await?;
        return Ok(());
    }
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_env("ARKEL_LOG").unwrap_or_else(|_| "info".into()))
        .init();

    let config = Config::from_env()?;
    let listen = config.listen;
    let app = app::build(config.clone(), Arc::new(Podman::connect(&config)?))?;
    tokio::spawn(monitor::run(app.clone()));
    tokio::spawn(tasks::run(app.clone()));
    tokio::spawn(update::run(app.clone()));
    tokio::spawn(notify::run(app.clone()));
    if let Some(code) = app.setup_code.lock().as_deref() {
        tracing::info!("first start: open the panel and use this setup code: {code}");
    }
    let listener = tokio::net::TcpListener::bind(listen).await?;
    tracing::info!("Arkel {} listening on http://{listen}", env!("CARGO_PKG_VERSION"));
    axum::serve(listener, api::router(app).into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(shutdown())
        .await?;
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
