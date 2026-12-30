use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The project that a record belongs to and a caller works in. A feature gets one from its [`crate::Caller`]
/// or from a record it has read, and never makes one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProjectId(Uuid);

impl ProjectId {
    pub(crate) fn new() -> Self {
        Self(Uuid::now_v7())
    }
}

impl fmt::Display for ProjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
