//! The Atlas service.
//!
//! ```text
//! atlasd                      serve
//! atlasd key <role> <name>    make an API key and print it; the role is viewer, developer or admin
//! ```

mod app;
mod config;
mod log;

use std::error::Error;
use std::io::Write as _;
use std::process::ExitCode;

use platform::{AppState, Clock, Role, Store, built_in_project, issue_api_key};
use serde::Deserialize as _;
use serde::de::IntoDeserializer as _;
use serde::de::value::Error as BadValue;
use tokio::signal::unix::{SignalKind, signal};

use crate::config::Config;

#[tokio::main]
async fn main() -> ExitCode {
    let Err(error) = run().await else {
        return ExitCode::SUCCESS;
    };
    // There may be no log yet. Nothing is left to do when this fails too.
    writeln!(std::io::stderr(), "atlasd: {error}").ok();
    ExitCode::FAILURE
}

async fn run() -> Result<(), Box<dyn Error>> {
    let config = Config::from_env()?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [] => serve(config).await,
        [command, role, name] if command == "key" => {
            let key = new_key(&config, role, name).await?;
            writeln!(std::io::stdout(), "{key}")?;
            Ok(())
        }
        _ => Err("usage: atlasd [key <viewer|developer|admin> <name>]".into()),
    }
}

async fn serve(config: Config) -> Result<(), Box<dyn Error>> {
    log::start(&config.log_level)?;
    let state = state(&config).await?;
    let listener = tokio::net::TcpListener::bind(config.listen).await?;
    let (mut terminate, mut interrupt) = (
        signal(SignalKind::terminate())?,
        signal(SignalKind::interrupt())?,
    );
    tracing::info!(listen = %listener.local_addr()?, "serving");
    axum::serve(listener, app::router(state))
        .with_graceful_shutdown(async move {
            tokio::select! {
                _ = terminate.recv() => {}
                _ = interrupt.recv() => {}
            }
        })
        .await?;
    tracing::info!("stopped");
    Ok(())
}

async fn state(config: &Config) -> Result<AppState, Box<dyn Error>> {
    Ok(AppState {
        store: Store::connect(&config.etcd_endpoints, "atlas/").await?,
        clock: Clock::default(),
    })
}

async fn new_key(config: &Config, role: &str, name: &str) -> Result<String, Box<dyn Error>> {
    let role: Result<Role, BadValue> = Role::deserialize(role.into_deserializer());
    let (role, state) = (role?, state(config).await?);
    let made = async {
        let project = built_in_project(&state).await?;
        issue_api_key(&state, project, role, name).await
    };
    made.await
        .map_err(|error| format!("no key was made: {}", error.code().as_str()).into())
}
