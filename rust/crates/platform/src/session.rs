//! Who is signed in to the console: a cookie that the page cannot read, and what the store knows about it.

use axum::http::header::COOKIE;
use axum::http::request::Parts;
use axum::http::{HeaderMap, Method};
use chrono::TimeDelta;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::account::{self, Account};
use crate::caller::{hash, random_secret};
use crate::{ApiResult, AppError, AppState, Caller, ErrorCode, Instant, Secret, keys, transact};

/// How long a session lasts.
pub const SESSION_SECONDS: i64 = 12 * 60 * 60;

/// `__Host-`: the browser takes it only with `Secure` and `Path=/`, and no other host can set it.
const COOKIE_NAME: &str = "__Host-atlas_session";

#[derive(Serialize, Deserialize)]
struct Session {
    account: Uuid,
    account_name: String,
    ends_at: Instant,
}

/// Checks the password and starts a session. Gives who it is, and the `Set-Cookie` for the browser.
pub async fn sign_in(
    state: &AppState,
    name: &str,
    password: Secret,
) -> ApiResult<(Caller, String)> {
    let account = account::with_password(state, name, password).await?;
    let secret = random_secret();
    let key = keys::session(&hash(&secret));
    let session = Session {
        account: account.id,
        account_name: account.name.clone(),
        ends_at: Instant(state.clock.now().0 + TimeDelta::seconds(SESSION_SECONDS)),
    };
    let value = serde_json::to_vec(&session).map_err(AppError::internal)?;
    state.store.put_for(SESSION_SECONDS, &key, value).await?;
    Ok((caller_of(account, key), cookie(&secret, SESSION_SECONDS)))
}

/// Ends the session of this caller, and gives the `Set-Cookie` that removes it from the browser.
pub async fn sign_out(state: &AppState, caller: Caller) -> ApiResult<String> {
    if let Some(key) = caller.session {
        transact!(state.store, async |tx| {
            tx.delete(key.clone());
            Ok(())
        })?;
    }
    Ok(cookie("", 0))
}

fn cookie(value: &str, seconds: i64) -> String {
    format!("{COOKIE_NAME}={value}; Path=/; Max-Age={seconds}; HttpOnly; Secure; SameSite=Strict")
}

/// Who sent a request with a cookie. The account is read each time, so a role that is taken away is gone
/// at once.
pub(crate) async fn caller(parts: &Parts, state: &AppState) -> ApiResult<Caller> {
    let nobody = || AppError::new(ErrorCode::Unauthenticated);
    let secret = sent_cookie(&parts.headers).ok_or_else(nobody)?;
    let key = keys::session(&hash(secret));
    let session: Option<Session> = state.store.value(&key).await?;
    let session = session
        .filter(|session| state.clock.now() < session.ends_at)
        .ok_or_else(nobody)?;
    let account = account::key(&session.account_name);
    let account: Option<Account> = state.store.value(&account).await?;
    let account = account
        .filter(|account| account.id == session.account)
        .ok_or_else(nobody)?;
    // A browser sends the cookie by itself, so a change must come from a page of Atlas. `SameSite` says that
    // too, but another service on the same host name would pass it.
    let is_change = !matches!(parts.method, Method::GET | Method::HEAD);
    let from = parts.headers.get("sec-fetch-site");
    if is_change && from.is_none_or(|from| from != "same-origin") {
        return Err(AppError::new(ErrorCode::PermissionDenied));
    }
    Ok(caller_of(account, key))
}

fn caller_of(account: Account, session: String) -> Caller {
    Caller {
        name: account.name,
        project: account.project,
        role: account.role,
        session: Some(session),
    }
}

fn sent_cookie(headers: &HeaderMap) -> Option<&str> {
    let all = headers.get_all(COOKIE).iter();
    let mut pairs = all
        .filter_map(|header| header.to_str().ok())
        .flat_map(|header| header.split(';'))
        .filter_map(|pair| pair.trim().split_once('='));
    pairs.find_map(|(name, value)| (name == COOKIE_NAME).then_some(value))
}
