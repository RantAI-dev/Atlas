//! Serves the example feature, so that the console's example is tried against a real server.
//!
//! ```text
//! notes <address> <key file>    serve, and write an API key for an admin to the file
//! notes openapi                 print what it offers
//! ```

#[path = "../tests/notes/mod.rs"]
mod notes;

use std::error::Error;
use std::io::Write as _;

use axum::middleware::from_fn;
use platform::testing::empty_store;
use platform::{AppState, Clock, Role, around_request, built_in_project, issue_api_key};
use utoipa::OpenApi as _;
use utoipa_axum::router::OpenApiRouter;

#[derive(utoipa::OpenApi)]
#[openapi(info(title = "Example"), components(schemas(platform::ErrorBody)))]
struct Description;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().collect();
    let (router, description) = OpenApiRouter::with_openapi(Description::openapi())
        .merge(notes::router())
        .split_for_parts();
    match args.as_slice() {
        [_, command] if command == "openapi" => {
            writeln!(std::io::stdout(), "{}", description.to_pretty_json()?)?;
            Ok(())
        }
        [_, address, key_file] => {
            let state = AppState {
                store: empty_store().await,
                clock: Clock::default(),
            };
            let key = async {
                let project = built_in_project(&state).await?;
                issue_api_key(&state, project, Role::Admin, "example").await
            };
            let key = key.await.map_err(|error| error.code().as_str())?;
            let listener = tokio::net::TcpListener::bind(address).await?;
            // After the bind: whoever waits for this file may then send requests.
            std::fs::write(key_file, key)?;
            let router = router.layer(from_fn(around_request)).with_state(state);
            Ok(axum::serve(listener, router).await?)
        }
        _ => Err("usage: notes [openapi | <address> <key file>]".into()),
    }
}
