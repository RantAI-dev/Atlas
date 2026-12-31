//! Accounts of the console. *Sign in and projects* adds the ones of a directory; these stay for recovery.

use argon2::password_hash::phc::PasswordHash;
use argon2::{Argon2, PasswordHasher as _, PasswordVerifier as _};
use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::{
    ApiResult, AppError, AppState, Check, Instant, ProjectId, Role, Secret, keys, transact,
};

#[derive(Serialize, Deserialize)]
pub(crate) struct Account {
    /// An account that is made again with the name of an old one is another one.
    pub(crate) id: Uuid,
    pub(crate) name: String,
    pub(crate) project: ProjectId,
    pub(crate) role: Role,
    password_hash: String,
    created_at: Instant,
}

/// Makes an account that can sign in to the console. Only a hash of the password is stored.
pub async fn add_account(
    state: &AppState,
    project: ProjectId,
    role: Role,
    name: &str,
    password: Secret,
) -> ApiResult<()> {
    let mut check = Check::new();
    let name = check.text("name", name, 1..=60);
    let can_be_typed = !name.chars().any(char::is_control);
    check.that(
        "name",
        can_be_typed,
        "Use only characters that can be typed.",
    );
    let length = password.reveal().chars().count();
    let is_long = (12..=128).contains(&length);
    check.that(
        "password",
        is_long,
        "Use a password of 12 to 128 characters.",
    );
    check.finish()?;

    let account = Account {
        id: Uuid::now_v7(),
        name: name.clone(),
        project,
        role,
        password_hash: hash(password).await?,
        created_at: state.clock.now(),
    };
    let key = key(&name);
    transact!(state.store, async |tx| {
        if tx.value(&key).await?.is_some() {
            return Err(AppError::conflict(
                "There is an account with this name already.",
            ));
        }
        tx.put(key.clone(), &account)
    })
}

/// The account with this name and password. Everything else is one and the same error, after the same time.
pub(crate) async fn with_password(
    state: &AppState,
    name: &str,
    password: Secret,
) -> ApiResult<Account> {
    let account: Option<Account> = state.store.value(&key(name)).await?;
    let known = account
        .as_ref()
        .map(|account| account.password_hash.clone());
    let is_right = is_password_of(password, known.unwrap_or_else(|| NOBODY.to_owned())).await?;
    account
        .filter(|_| is_right)
        .ok_or_else(AppError::wrong_sign_in)
}

/// Where the account is in the store: `Raka` and `raka` are one.
pub(crate) fn key(name: &str) -> String {
    keys::account(&name.trim().to_lowercase())
}

/// Checked when there is no such account, so that the time an answer takes does not say so.
const NOBODY: &str = "$argon2id$v=19$m=19456,t=2,p=1$bm9ib2R5IGF0IGFsbA$\
    AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

/// Each one takes 19 MiB and a processor for some hundredths of a second, also for a stranger.
static AT_ONCE: Semaphore = Semaphore::const_new(4);

/// Argon2id with the numbers that OWASP recommends, which are the defaults: 19 MiB, 2 passes, 1 lane.
/// <https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html>
async fn hash(password: Secret) -> ApiResult<String> {
    slowly(move || {
        let hash = Argon2::default().hash_password(password.reveal().as_bytes());
        hash.map(|hash| hash.to_string())
    })
    .await?
    .map_err(AppError::internal)
}

async fn is_password_of(password: Secret, hash: String) -> ApiResult<bool> {
    slowly(move || {
        let hash = PasswordHash::new(&hash)?;
        match Argon2::default().verify_password(password.reveal().as_bytes(), &hash) {
            Err(argon2::password_hash::Error::PasswordInvalid) => Ok(false),
            other => other.map(|()| true),
        }
    })
    .await?
    .map_err(|error: argon2::password_hash::Error| AppError::internal(error))
}

/// Not on the threads that answer requests, and not many at once.
async fn slowly<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> ApiResult<T> {
    let _slot = AT_ONCE.acquire().await.map_err(AppError::internal)?;
    let done = tokio::task::spawn_blocking(work).await;
    done.map_err(AppError::internal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_takes_as_long_as_somebody() {
        let somebody = Argon2::default().hash_password(b"a password").unwrap();
        let nobody = PasswordHash::new(NOBODY).unwrap();
        let somebody = PasswordHash::new(&somebody.to_string()).unwrap();
        assert_eq!(nobody.algorithm, somebody.algorithm);
        assert_eq!(nobody.version, somebody.version);
        assert_eq!(nobody.params.to_string(), somebody.params.to_string());
        assert_eq!(nobody.hash.unwrap().len(), somebody.hash.unwrap().len());
    }
}
