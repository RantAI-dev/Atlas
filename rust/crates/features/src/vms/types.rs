use chrono::TimeDelta;
use platform::{ClusterValue, Instant, ProjectId, Record, Secret};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A VM as it is stored: what was asked for, and what its server last said about it.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Vm {
    pub(super) id: Uuid,
    pub(super) project: ProjectId,
    pub(super) name: String,
    pub(super) image_id: Uuid,
    /// As it was called when the VM was made. The image may be gone since.
    pub(super) image_name: String,
    pub(super) cpus: u32,
    pub(super) memory_mib: u64,
    pub(super) disk_gib: u64,
    pub(super) user_name: String,
    /// Never in an answer, and there is no `Debug`, so also not in a log.
    pub(super) password_hash: String,
    /// The server starts the VM once for each generation.
    pub(super) generation: u64,
    /// None until its server has it.
    pub(super) observed: Option<Observed>,
    pub(super) created_by: String,
    pub(super) created_at: Instant,
}

/// What the server saw, for the generation that the VM has now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Observed {
    Preparing,
    Running,
    Stopped,
}

impl Record for Vm {
    const KIND: &'static str = "vms";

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

/// When the agent last reported. It is written with every report, so it is not in the records of the VMs.
#[derive(Serialize, Deserialize)]
pub(super) struct LastReport {
    pub(super) at: Instant,
}

impl ClusterValue for LastReport {
    const NAME: &'static str = "last-agent-report";
}

impl LastReport {
    /// The agent reports every 10 seconds. After three that did not come, nobody knows how the VMs are.
    pub(super) fn is_recent(&self, now: Instant) -> bool {
        now.0 - self.at.0 <= TimeDelta::seconds(30)
    }
}

/// What a VM is doing.
#[derive(Debug, Clone, Copy, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub(super) enum VmState {
    /// Its disk is being made.
    Creating,
    Running,
    Off,
    /// The part of Atlas that runs VMs does not answer. The VM may be on.
    Unknown,
}

/// A VM as the API shows it.
#[derive(Debug, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct VmView {
    id: Uuid,
    name: String,
    state: VmState,
    image_name: String,
    cpus: u32,
    memory_mib: u64,
    disk_gib: u64,
    user_name: String,
    /// The name of the account or the key that made it.
    created_by: String,
    created_at: Instant,
}

impl VmView {
    /// `is_known`: the agent reported recently.
    pub(super) fn of(vm: Vm, is_known: bool) -> Self {
        let state = match vm.observed {
            None => VmState::Creating,
            Some(_) if !is_known => VmState::Unknown,
            Some(Observed::Preparing) => VmState::Creating,
            Some(Observed::Running) => VmState::Running,
            Some(Observed::Stopped) => VmState::Off,
        };
        Self {
            id: vm.id,
            name: vm.name,
            state,
            image_name: vm.image_name,
            cpus: vm.cpus,
            memory_mib: vm.memory_mib,
            disk_gib: vm.disk_gib,
            user_name: vm.user_name,
            created_by: vm.created_by,
            created_at: vm.created_at,
        }
    }
}

/// The body of a create.
#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct VmInput {
    /// Also the host name inside: small letters, digits and hyphens.
    #[schema(min_length = 1, max_length = 63)]
    pub(super) name: String,
    pub(super) image_id: Uuid,
    #[schema(minimum = 1, maximum = 256)]
    pub(super) cpus: u32,
    #[schema(minimum = 512, maximum = 16_777_216)]
    pub(super) memory_mib: u64,
    /// Not less than the `diskGib` of the image.
    #[schema(minimum = 1, maximum = 16384)]
    pub(super) disk_gib: u64,
    /// The account inside the VM.
    #[schema(min_length = 1, max_length = 32)]
    pub(super) user_name: String,
    /// Atlas keeps only its hash.
    #[schema(value_type = String, format = Password, min_length = 8, max_length = 128)]
    pub(super) password: Secret,
}
