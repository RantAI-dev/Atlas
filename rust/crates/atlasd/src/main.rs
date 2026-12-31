//! The Atlas service.
//!
//! ```text
//! atlasd                        serve
//! atlasd openapi                print what the API offers
//! atlasd key <role> <name>      make an API key and print it; the role is viewer, developer or admin
//! atlasd account <role> <name>  make an account for the console; the password is read from the input
//! atlasd image <name> <file>    add a qcow2 that VMs start from, and print its id
//! ```

mod agent_socket;
mod app;
mod config;
mod console;

use std::error::Error;
use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use platform::{
    AppState, Clock, Role, Secret, Store, add_account, built_in_project, issue_api_key,
};
use serde::Deserialize as _;
use serde::de::IntoDeserializer as _;
use serde::de::value::Error as BadValue;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::oneshot;

use crate::agent_socket::Listener;
use crate::config::Config;
use crate::console::Console;

/// Requests have this long to end when atlasd stops. Without a limit, one that somebody never finishes sending
/// keeps Atlas away.
const LAST_REQUESTS: Duration = Duration::from_secs(5);

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let command = match args.as_slice() {
        [_] => Command::Serve,
        [_, command] if command == "openapi" => Command::OpenApi,
        [_, command, role, name] if command == "key" => Command::Key { role, name },
        [_, command, role, name] if command == "account" => Command::Account { role, name },
        [_, command, name, file] if command == "image" => Command::Image {
            name,
            file: Path::new(file),
        },
        _ => {
            writeln!(
                std::io::stderr(),
                "usage: atlasd [openapi | key <role> <name> | account <role> <name> | image <name> <file>]\n\
                 A role is viewer, developer or admin. The password of an account is read from the input."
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
    Account { role: &'a str, name: &'a str },
    Image { name: &'a str, file: &'a Path },
}

async fn run(command: Command<'_>) -> Result<(), Box<dyn Error>> {
    let text = match command {
        Command::Serve => return serve(Config::from_env()?).await,
        Command::OpenApi => app::description().to_pretty_json()?,
        Command::Key { role, name } => new_key(&Config::from_env()?, role, name).await?,
        Command::Account { role, name } => new_account(&Config::from_env()?, role, name).await?,
        Command::Image { name, file } => new_image(&Config::from_env()?, name, file).await?,
    };
    writeln!(std::io::stdout(), "{text}")?;
    Ok(())
}

async fn serve(config: Config) -> Result<(), Box<dyn Error>> {
    logs::start(&config.log_level)?;
    let console = Console::read(config.console.as_deref())?;
    let state = state(&config).await?;
    let listener = tokio::net::TcpListener::bind(config.listen).await?;
    let (mut terminate, mut interrupt) = (
        signal(SignalKind::terminate())?,
        signal(SignalKind::interrupt())?,
    );
    let agent = Listener::bind(&config.agent_socket, &config.agent_account)?;
    tracing::info!(listen = %listener.local_addr()?, "serving");
    let agent = agent_socket::serve(state.clone(), agent);
    let (stop, stopping) = oneshot::channel();
    let requests =
        axum::serve(listener, app::router(state, console)).with_graceful_shutdown(async move {
            tokio::select! {
                _ = terminate.recv() => {}
                _ = interrupt.recv() => {}
            }
            stop.send(()).ok();
        });
    let too_long = async {
        if stopping.await.is_err() {
            std::future::pending::<()>().await;
        }
        tokio::time::sleep(LAST_REQUESTS).await;
    };
    // The agent is always connected, so nobody waits for it at the end.
    tokio::select! {
        ended = requests => ended?,
        ended = agent => ended?,
        () = too_long => tracing::warn!("stopped before every request was answered"),
    }
    tracing::info!("stopped");
    Ok(())
}

async fn state(config: &Config) -> Result<AppState, Box<dyn Error>> {
    Ok(AppState {
        store: Store::connect(&config.etcd_endpoints, "atlas/").await?,
        clock: Clock::default(),
    })
}

fn role(role: &str) -> Result<Role, BadValue> {
    Role::deserialize(role.into_deserializer())
}

async fn new_key(
    config: &Config,
    name_of_role: &str,
    name: &str,
) -> Result<String, Box<dyn Error>> {
    let (role, state) = (role(name_of_role)?, state(config).await?);
    let made = async {
        let project = built_in_project(&state).await?;
        issue_api_key(&state, project, role, name).await
    };
    made.await
        .map_err(|error| format!("no key was made: {}", error.code().as_str()).into())
}

/// The password comes from the input: an argument is seen by everybody on the server, and kept by the shell.
async fn new_account(
    config: &Config,
    name_of_role: &str,
    name: &str,
) -> Result<String, Box<dyn Error>> {
    let role = role(name_of_role)?;
    let mut password = String::new();
    std::io::stdin().read_line(&mut password)?;
    let password = Secret::new(password.trim_end_matches(['\r', '\n']).to_owned());
    let state = state(config).await?;
    let made = async {
        let project = built_in_project(&state).await?;
        add_account(&state, project, role, name, password).await
    };
    // The details name each field that is wrong, and never its value.
    made.await
        .map_err(|error| format!("no account was made: {error}"))?;
    Ok(format!("{name} can sign in"))
}

async fn new_image(config: &Config, name: &str, file: &Path) -> Result<String, Box<dyn Error>> {
    let state = state(config).await?;
    let project = built_in_project(&state).await;
    let project = project.map_err(|error| error.code().as_str())?;
    let folder = config.data.join("images");
    let id = features::add_image(&state, project, name, file, &folder).await;
    Ok(id
        .map_err(|why| format!("the image was not added: {why}"))?
        .to_string())
}
