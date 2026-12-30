use platform::{ApiResult, Check, Instant, ProjectId, Record};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A note as it is stored.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Note {
    pub(super) id: Uuid,
    pub(super) project: ProjectId,
    pub(super) name: String,
    pub(super) is_locked: bool,
    pub(super) created_at: Instant,
    pub(super) updated_at: Instant,
}

impl Record for Note {
    const KIND: &'static str = "notes";

    fn id(&self) -> Uuid {
        self.id
    }

    fn project(&self) -> ProjectId {
        self.project
    }

    fn unique(&self) -> Vec<(&'static str, String)> {
        vec![("name", self.name.clone())]
    }
}

/// A note as the API shows it.
#[derive(Debug, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct NoteView {
    id: Uuid,
    name: String,
    is_locked: bool,
    created_at: Instant,
    updated_at: Instant,
}

impl From<Note> for NoteView {
    fn from(note: Note) -> Self {
        Self {
            id: note.id,
            name: note.name,
            is_locked: note.is_locked,
            created_at: note.created_at,
            updated_at: note.updated_at,
        }
    }
}

/// The body of a create and of a change.
#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct NoteInput {
    #[schema(min_length = 1, max_length = 120)]
    pub(super) name: String,
}

impl NoteInput {
    /// The input with its values cleaned, or every field that is wrong.
    pub(super) fn check(self) -> ApiResult<Self> {
        let mut check = Check::new();
        let name = check.text("name", &self.name, 1..=120);
        check.finish()?;
        Ok(Self { name })
    }
}
