//! The Atlas service.
//!
//! ```text
//! atlasd                      serve
//! atlasd openapi              print what the API offers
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
    let args: Vec<String> = std::env::args().collect();
    let command = match args.as_slice() {
        [_] => Command::Serve,
        [_, command] if command == "openapi" => Command::OpenApi,
        [_, command, role, name] if command == "key" => Command::Key { role, name },
        _ => {
            writeln!(
                std::io::stderr(),
                "usage: atlasd [openapi | key <viewer|developer|admin> <name>]"
            )
            .ok();
            return ExitCode::from(2);
        }
    };
    let Err(error) = run(command).await else {
        return ExitCode::SUCCESS;
    };
    // There may be no log yet. Nothing is left to do when this fails too.
    writeln!(std::io::stderr(), "atlasd: {error}").ok();
    ExitCode::FAILURE
}

enum Command<'a> {
    Serve,
    OpenApi,
    Key { role: &'a str, name: &'a str },
}

async fn run(command: Command<'_>) -> Result<(), Box<dyn Error>> {
    let text = match command {
        Command::Serve => return serve(Config::from_env()?).await,
        Command::OpenApi => app::description().to_pretty_json()?,
        Command::Key { role, name } => new_key(&Config::from_env()?, role, name).await?,
    };
    writeln!(std::io::stdout(), "{text}")?;
    Ok(())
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
