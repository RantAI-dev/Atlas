use platform::{Instant, ProjectId, Record};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// An image as it is stored. Its file is `images/<id>` in the data folder, a qcow2.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Image {
    pub(crate) id: Uuid,
    pub(crate) project: ProjectId,
    pub(crate) name: String,
    /// What it unpacks to, in whole GiB. The disk of a VM is at least as large.
    pub(crate) disk_gib: u64,
    pub(crate) created_at: Instant,
}

impl Record for Image {
    const KIND: &'static str = "images";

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

/// An image as the API shows it.
#[derive(Debug, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct ImageView {
    id: Uuid,
    name: String,
    /// The smallest disk of a VM that starts from it.
    disk_gib: u64,
    created_at: Instant,
}

impl From<Image> for ImageView {
    fn from(image: Image) -> Self {
        Self {
            id: image.id,
            name: image.name,
            disk_gib: image.disk_gib,
            created_at: image.created_at,
        }
    }
}
