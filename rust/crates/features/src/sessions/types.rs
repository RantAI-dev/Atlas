use platform::{ApiResult, Caller, Check, Role, Secret};
use serde::{Deserialize, Serialize};

/// Who is signed in.
#[derive(Debug, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct SessionView {
    name: String,
    role: Role,
}

impl From<Caller> for SessionView {
    fn from(caller: Caller) -> Self {
        Self {
            name: caller.name,
            role: caller.role,
        }
    }
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct SignInInput {
    /// The account.
    #[schema(min_length = 1, max_length = 60)]
    pub(super) name: String,
    #[schema(value_type = String, format = Password, min_length = 1, max_length = 128)]
    pub(super) password: Secret,
}

impl SignInInput {
    pub(super) fn check(self) -> ApiResult<Self> {
        let mut check = Check::new();
        let name = check.text("name", &self.name, 1..=60);
        let length = self.password.reveal().chars().count();
        check.range("password", length, 1..=128);
        check.finish()?;
        Ok(Self { name, ..self })
    }
}
