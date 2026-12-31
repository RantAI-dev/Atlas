//! What the agent of a server asks and tells. See `crates/agent-protocol/proto/agent.proto`.

use std::collections::HashMap;
use std::pin::Pin;
use std::time::Duration;

use agent_protocol::agents_server::{Agents, AgentsServer};
use agent_protocol::{
    DesiredState, DesiredVm, ObservedState, ObservedVm, ReportReply, VmState, WatchRequest,
};
use futures_util::{Stream, StreamExt as _, TryStreamExt as _, stream};
use platform::{ApiResult, AppError, AppState, Changes, transact};
use tonic::{Request, Response, Status};
use uuid::Uuid;

use super::types::{LastReport, Observed, Vm};

/// The service that the agent calls. Whoever serves it lets nobody else in: it gives out hashes of passwords
/// and has no other check of who is calling.
pub fn agents(state: AppState) -> AgentsServer<impl Agents> {
    AgentsServer::new(Desk { state })
}

pub(super) struct Desk {
    pub(super) state: AppState,
}

/// The agent gets everything again after this time, also when nothing changed.
const AT_LATEST: Duration = Duration::from_secs(30);

/// So many VMs are written to the store at the same time.
const AT_ONCE: usize = 16;

#[tonic::async_trait]
impl Agents for Desk {
    type WatchStream = Pin<Box<dyn Stream<Item = Result<DesiredState, Status>> + Send>>;

    async fn watch(&self, _: Request<WatchRequest>) -> Result<Response<Self::WatchStream>, Status> {
        let watch = Watch {
            state: self.state.clone(),
            changes: self.state.store.changes::<Vm>().await.map_err(status)?,
            sent: None,
        };
        tracing::info!("the agent is connected");
        let states = stream::try_unfold(watch, async |mut watch| {
            let state = watch.next().await.map_err(status)?;
            Ok(Some((state, watch)))
        });
        Ok(Response::new(Box::pin(states)))
    }

    async fn report(
        &self,
        report: Request<ObservedState>,
    ) -> Result<Response<ReportReply>, Status> {
        let seen = report.into_inner().vms;
        keep(&self.state, &seen).await.map_err(status)?;
        Ok(Response::new(ReportReply {}))
    }
}

/// The agent tries again after any of these. Why is in the log.
fn status(error: AppError) -> Status {
    Status::unavailable(error.code().as_str())
}

struct Watch {
    state: AppState,
    changes: Changes,
    sent: Option<Vec<DesiredVm>>,
}

impl Watch {
    /// Waits until something else should be there than what was sent, or until it is time to say it again.
    async fn next(&mut self) -> ApiResult<DesiredState> {
        if self.sent.is_none() {
            return self.read().await;
        }
        let latest = tokio::time::Instant::now() + AT_LATEST;
        loop {
            let Ok(changed) = tokio::time::timeout_at(latest, self.changes.next()).await else {
                return self.read().await;
            };
            changed?;
            // What the agent reports is kept in the same records, and is no news to it.
            let before = self.sent.take();
            let now = self.read().await?;
            if before.as_ref() != Some(&now.vms) {
                return Ok(now);
            }
        }
    }

    async fn read(&mut self) -> ApiResult<DesiredState> {
        let vms = self.state.store.every::<Vm>().await?;
        let vms: Vec<DesiredVm> = vms.into_iter().map(desired).collect();
        self.sent = Some(vms.clone());
        Ok(DesiredState { vms })
    }
}

fn desired(vm: Vm) -> DesiredVm {
    DesiredVm {
        id: vm.id.to_string(),
        generation: vm.generation,
        name: vm.name,
        cpus: vm.cpus,
        memory_mib: vm.memory_mib,
        disk_gib: vm.disk_gib,
        image_id: vm.image_id.to_string(),
        user_name: vm.user_name,
        password_hash: vm.password_hash,
    }
}

/// Stores what the agent saw where it differs from what is known, and that it reported.
async fn keep(state: &AppState, seen: &[ObservedVm]) -> ApiResult<()> {
    let seen: HashMap<Uuid, (u64, Observed)> = seen.iter().filter_map(observed).collect();
    let vms = state.store.every::<Vm>().await?;
    let changed = vms.into_iter().filter_map(|vm| {
        // About an earlier generation it says nothing that still matters.
        let (_, now) = seen.get(&vm.id).filter(|(of, _)| *of == vm.generation)?;
        (vm.observed != Some(*now)).then(|| keep_one(state, vm, *now))
    });
    // After a restart of the server all of them change at once, and the agent does not wait long.
    stream::iter(changed)
        .buffer_unordered(AT_ONCE)
        .try_collect::<()>()
        .await?;
    let last = LastReport {
        at: state.clock.now(),
    };
    transact!(state.store, async |tx| { tx.put_cluster(&last) })
}

async fn keep_one(state: &AppState, of: Vm, now: Observed) -> ApiResult<()> {
    transact!(state.store, async |tx| {
        let mut vm = tx.get::<Vm>(of.project, of.id).await?;
        if vm.generation == of.generation {
            vm.observed = Some(now);
            tx.update(&vm).await?;
        }
        Ok(())
    })?;
    tracing::info!(vm = %of.id, state = ?now, "a VM changed");
    Ok(())
}

/// Whether what is stored about the VMs is still what is there.
pub(super) async fn is_reporting(state: &AppState) -> ApiResult<bool> {
    let last = state.store.cluster::<LastReport>().await?;
    Ok(last.is_some_and(|last| last.is_recent(state.clock.now())))
}

fn observed(vm: &ObservedVm) -> Option<(Uuid, (u64, Observed))> {
    let state = match vm.state() {
        VmState::Preparing => Observed::Preparing,
        VmState::Running => Observed::Running,
        VmState::Stopped => Observed::Stopped,
        VmState::Unspecified => return None,
    };
    Some((Uuid::parse_str(&vm.id).ok()?, (vm.generation, state)))
}
