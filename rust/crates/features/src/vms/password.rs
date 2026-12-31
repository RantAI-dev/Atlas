use platform::{ApiResult, AppError, Secret};
use rand::RngCore as _;
use sha_crypt::{Algorithm, Params, PasswordHasher as _, ShaCrypt};

/// SHA-512 crypt, which every Linux reads. The usual 5,000 rounds are from 2007; a sign-in to the VM takes
/// some hundredths of a second with this.
const ROUNDS: u32 = 100_000;

/// What Linux keeps of a password, `$6$rounds=…$<salt>$<hash>`.
pub(super) async fn hash(password: Secret) -> ApiResult<String> {
    let mut salt = [0_u8; 12];
    rand::rng().fill_bytes(&mut salt);
    // Not on the threads that answer requests.
    let hash = tokio::task::spawn_blocking(move || {
        let params = Params::new(ROUNDS).map_err(|error| error.to_string())?;
        let hasher = ShaCrypt::new(Algorithm::Sha512Crypt, params);
        let hash = hasher.hash_password_with_salt(password.reveal().as_bytes(), &salt);
        hash.map(|hash| hash.as_str().to_owned())
            .map_err(|error| error.to_string())
    });
    hash.await
        .map_err(AppError::internal)?
        .map_err(AppError::internal)
}
