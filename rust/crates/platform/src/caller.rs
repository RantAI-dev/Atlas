use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use rand::RngCore as _;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use uuid::Uuid;

use crate::store::decode;
use crate::{ApiResult, AppError, AppState, ErrorCode, Instant, ProjectId, keys, transact};

/// What somebody may do. Each one may also do what the ones before it may.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Looks.
    Viewer,
    /// Also makes, changes and removes, as long as it can be taken back.
    Developer,
    /// Also what cannot be taken back, and what everybody shares.
    Admin,
}

/// Who sent this request. A handler that takes a `Caller` answers 401 to everybody else, and reads and
/// writes only in `caller.project`.
#[derive(Debug, Clone)]
pub struct Caller {
    /// The name of the key or the account, for a person to read.
    pub name: String,
    pub project: ProjectId,
    pub role: Role,
}

impl Caller {
    /// 403 for somebody whose role is lower.
    pub fn require(&self, role: Role) -> ApiResult<()> {
        if self.role >= role {
            return Ok(());
        }
        Err(AppError::new(ErrorCode::PermissionDenied))
    }
}

/// An API key as it is stored. The key itself is shown once, when it is made.
#[derive(Debug, Serialize, Deserialize)]
struct ApiKey {
    id: Uuid,
    name: String,
    project: ProjectId,
    role: Role,
    created_at: Instant,
}

impl FromRequestParts<AppState> for Caller {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> ApiResult<Self> {
        let header = parts.headers.get(AUTHORIZATION);
        let (_, secret) = header
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split_once(' '))
            .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
            .ok_or(AppError::new(ErrorCode::Unauthenticated))?;
        let found = state
            .store
            .range(&keys::api_key(&hash(secret)), None)
            .await?;
        let stored = found.kvs.first();
        let key: ApiKey = decode(
            stored
                .ok_or(AppError::new(ErrorCode::Unauthenticated))?
                .value(),
        )?;
        Ok(Self {
            name: key.name,
            project: key.project,
            role: key.role,
        })
    }
}

/// The one project there is until projects can be made, made when it is first asked for.
pub async fn built_in_project(state: &AppState) -> ApiResult<ProjectId> {
    transact!(state.store, async |tx| {
        if let Some(found) = tx.value(keys::BUILT_IN_PROJECT).await? {
            return decode(&found);
        }
        let project = ProjectId::new();
        tx.put(keys::BUILT_IN_PROJECT.to_owned(), &project)?;
        Ok(project)
    })
}

/// Makes an API key and returns it. Only its hash is stored, so nobody can read it again.
pub async fn issue_api_key(
    state: &AppState,
    project: ProjectId,
    role: Role,
    name: &str,
) -> ApiResult<String> {
    let mut random = [0_u8; 32];
    rand::rng().fill_bytes(&mut random);
    let secret = format!("atlas_{}", hex::encode(random));
    let key = ApiKey {
        id: Uuid::now_v7(),
        name: name.to_owned(),
        project,
        role,
        created_at: state.clock.now(),
    };
    let place = keys::api_key(&hash(&secret));
    transact!(state.store, async |tx| { tx.put(place.clone(), &key) })?;
    Ok(secret)
}

/// The secret is 32 random bytes, so a plain hash is enough: there is nothing to guess.
fn hash(secret: &str) -> String {
    hex::encode(Sha256::digest(secret.as_bytes()))
}
