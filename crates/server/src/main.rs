//! Démarrage et arrêt du serveur.

use std::{
    future::pending, io::IsTerminal, net::SocketAddr, process::ExitCode, sync::Arc, time::Duration,
};

use messagerie_server::{Config, Https, SystemClock, app};
use tokio::{
    net::TcpListener,
    signal::unix::{SignalKind, signal},
    sync::oneshot,
    time::{MissedTickBehavior, interval, sleep},
};

const BETWEEN_CLEANUPS: Duration = Duration::from_secs(3_600);
const BETWEEN_RELEASES: Duration = Duration::from_secs(1);
/// Le temps de finir ce qui est en cours. Les apps qui attendent des nouveautés,
/// elles, recommenceront ailleurs.
const LONGEST_STOP: Duration = Duration::from_secs(5);

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt().with_ansi(std::io::stdout().is_terminal()).init();
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "arrêt");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let config = Config::from_env()?;
    let app = app(&config, Arc::new(SystemClock), Arc::new(Https::default()))?;
    let service = app.router.clone();
    let listener = TcpListener::bind(config.listen).await?;
    tracing::info!("prêt sur http://{}", listener.local_addr()?);

    tokio::spawn(async move {
        let (mut cleanups, mut releases) = (interval(BETWEEN_CLEANUPS), interval(BETWEEN_RELEASES));
        // Un retard ne se rattrape pas : un seul passage fait tout partir.
        releases.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = releases.tick() => {
                    app.release().await;
                    tokio::spawn(app.push());
                }
                _ = cleanups.tick() => app.cleanup().await,
            }
        }
    });

    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let (stopping, stopped) = oneshot::channel();
    let stop = async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = interrupt.recv() => {}
        }
        tracing::info!("arrêt demandé");
        let _ = stopping.send(());
    };
    let too_long = async {
        match stopped.await {
            Ok(()) => sleep(LONGEST_STOP).await,
            Err(_) => pending().await,
        }
    };
    let served = axum::serve(listener, service.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(stop);
    tokio::select! {
        served = served => served?,
        () = too_long => {}
    }
    Ok(())
}
