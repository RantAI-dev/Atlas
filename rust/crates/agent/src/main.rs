//! Runs the VMs of one server. It has no root and cannot reach the store: it asks `atlasd`
//! what should be on this server, makes it so, and reports what is.

mod config;
mod connection;
mod converge;
mod disk;
mod qemu;
mod qmp;
mod seed;
mod systemd;
mod vm;

use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use agent_protocol::{ObservedState, ObservedVm};
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::{Semaphore, mpsc, oneshot, watch};
use uuid::Uuid;

use crate::config::Config;
use crate::converge::{Decision, Facts, Step};

/// The programs the agent runs. Real names in production; a test sets its own scripts. Not
/// settings of the user.
#[derive(Clone)]
pub(crate) struct Programs {
    pub(crate) systemctl: String,
    pub(crate) qemu_img: String,
    pub(crate) xorriso: String,
}

impl Default for Programs {
    fn default() -> Self {
        Self {
            systemctl: "systemctl".to_owned(),
            qemu_img: "qemu-img".to_owned(),
            xorriso: "xorriso".to_owned(),
        }
    }
}

#[derive(Default)]
struct Retry {
    failures: u32,
    next_at: Option<tokio::time::Instant>,
}

struct Agent {
    data: PathBuf,
    programs: Programs,
    disk_permits: Arc<Semaphore>,
    in_flight: HashMap<Uuid, (tokio::task::JoinHandle<()>, oneshot::Receiver<bool>)>,
    retries: HashMap<Uuid, Retry>,
    warned_orphans: HashSet<Uuid>,
    last_report: Option<Vec<ObservedVm>>,
    last_report_at: Option<tokio::time::Instant>,
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            use std::io::Write as _;
            writeln!(std::io::stderr().lock(), "atlas-agent: {error}").ok();
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn Error>> {
    let config = Config::from_env()?;
    logs::start(&config.log_level)?;
    let (desired_tx, desired_rx) = watch::channel(Vec::new());
    let (reports_tx, reports_rx) = mpsc::unbounded_channel::<ObservedState>();
    std::fs::create_dir_all(config.data.join("vms"))?;
    let connection = tokio::spawn(connection::run(
        config.socket.clone(),
        desired_tx,
        reports_rx,
    ));
    let mut agent = Agent {
        data: config.data.clone(),
        programs: Programs::default(),
        disk_permits: Arc::new(Semaphore::new(2)),
        in_flight: HashMap::new(),
        retries: HashMap::new(),
        warned_orphans: HashSet::new(),
        last_report: None,
        last_report_at: None,
    };
    let outcome = agent.serve(desired_rx, reports_tx).await;
    connection.abort();
    for (worker, _) in agent.in_flight.values() {
        worker.abort();
    }
    if outcome {
        tracing::info!("stopped");
        Ok(())
    } else {
        Err("the agent could not go on".into())
    }
}

impl Agent {
    async fn serve(
        &mut self,
        desired: watch::Receiver<Vec<vm::VmSpec>>,
        reports: mpsc::UnboundedSender<ObservedState>,
    ) -> bool {
        let (mut terminate, mut interrupt) = match (
            signal(SignalKind::terminate()),
            signal(SignalKind::interrupt()),
        ) {
            (Ok(terminate), Ok(interrupt)) => (terminate, interrupt),
            _ => return false,
        };
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        loop {
            tokio::select! {
                _ = tick.tick() => self.pass(desired.borrow().clone(), &reports).await,
                _ = terminate.recv() => return true,
                _ = interrupt.recv() => return true,
            }
        }
    }

    async fn pass(
        &mut self,
        desired: Vec<vm::VmSpec>,
        reports: &mpsc::UnboundedSender<ObservedState>,
    ) {
        self.collect_workers();
        let active = match systemd::active(&self.programs).await {
            Ok(active) => active,
            Err(error) => {
                tracing::warn!(error, "systemd did not answer");
                HashSet::new()
            }
        };
        let folders: HashSet<Uuid> = vm::vm_folders(&self.data).into_iter().collect();
        let desired_ids: HashSet<Uuid> = desired.iter().map(|one| one.id).collect();
        for id in &folders {
            if !desired_ids.contains(id) && self.warned_orphans.insert(*id) {
                tracing::warn!(vm_id = %id, "VM folder is not in the desired state; left alone");
            }
        }
        let qmp = self.query_all(&desired_ids, &folders, &active).await;
        let mut observed = Vec::new();
        for spec in &desired {
            let facts = vm::observe(
                &self.data,
                spec,
                active.contains(&spec.id),
                qmp.get(&spec.id).copied().unwrap_or(false),
            );
            let decision = converge::decide(spec, &facts);
            self.carry_out(spec, &decision);
            observed.push(ObservedVm {
                id: spec.id.to_string(),
                generation: decision.generation,
                state: decision.state as i32,
            });
        }
        for id in &folders {
            if desired_ids.contains(id) {
                continue;
            }
            let facts = Facts {
                started: vm::read_started(&self.data, *id),
                unit_active: active.contains(id),
                qmp_running: qmp.get(id).copied().unwrap_or(false),
                ..Facts::default()
            };
            if let Some(decision) = converge::orphan(&facts) {
                observed.push(ObservedVm {
                    id: id.to_string(),
                    generation: decision.generation,
                    state: decision.state as i32,
                });
            }
        }
        observed.sort_by(|a, b| a.id.cmp(&b.id));
        self.report(observed, reports);
    }

    async fn query_all(
        &self,
        desired_ids: &HashSet<Uuid>,
        folders: &HashSet<Uuid>,
        active: &HashSet<Uuid>,
    ) -> HashMap<Uuid, bool> {
        let mut queries = Vec::new();
        for id in active {
            if desired_ids.contains(id) || folders.contains(id) {
                let path = vm::vm_dir(&self.data, *id).join("qmp.sock");
                queries.push(async move { (*id, qmp::query_running(&path).await) });
            }
        }
        futures_util::future::join_all(queries)
            .await
            .into_iter()
            .collect()
    }

    fn carry_out(&mut self, spec: &vm::VmSpec, decision: &Decision) {
        for step in &decision.steps {
            if *step == Step::RecordStarted
                && let Err(error) = vm::write_started(&self.data, spec.id, spec.generation)
            {
                log_step_failure(spec.id, *step, &error);
            }
        }
        let work: Vec<Step> = decision
            .steps
            .iter()
            .copied()
            .filter(|step| *step != Step::RecordStarted)
            .collect();
        if work.is_empty() || self.in_flight.contains_key(&spec.id) {
            return;
        }
        if let Some(retry) = self.retries.get(&spec.id)
            && retry
                .next_at
                .is_some_and(|next| next > tokio::time::Instant::now())
        {
            return;
        }
        let programs = self.programs.clone();
        let data = self.data.clone();
        let permits = self.disk_permits.clone();
        let spec = spec.clone();
        let id = spec.id;
        let (done_tx, done_rx) = oneshot::channel();
        let worker = tokio::spawn(async move {
            let outcome = run_steps(&programs, &data, &spec, work, &permits).await;
            done_tx.send(outcome).ok();
        });
        self.in_flight.insert(id, (worker, done_rx));
    }

    fn collect_workers(&mut self) {
        let mut finished = Vec::new();
        for (id, (_, done_rx)) in &mut self.in_flight {
            match done_rx.try_recv() {
                Ok(outcome) => finished.push((*id, outcome)),
                Err(oneshot::error::TryRecvError::Closed) => finished.push((*id, false)),
                Err(oneshot::error::TryRecvError::Empty) => {}
            }
        }
        for (id, outcome) in finished {
            self.in_flight.remove(&id);
            self.record_outcome(id, outcome);
        }
    }

    fn record_outcome(&mut self, id: Uuid, outcome: bool) {
        let retry = self.retries.entry(id).or_default();
        if outcome {
            *retry = Retry::default();
        } else {
            let delay = retry_delay(retry.failures);
            retry.failures = retry.failures.saturating_add(1);
            retry.next_at = Some(tokio::time::Instant::now() + delay);
        }
    }

    fn report(
        &mut self,
        observed: Vec<ObservedVm>,
        reports: &mpsc::UnboundedSender<ObservedState>,
    ) {
        let now = tokio::time::Instant::now();
        let due = self
            .last_report_at
            .is_none_or(|at| at.elapsed() >= Duration::from_secs(10));
        if self.last_report.as_ref() == Some(&observed) && !due {
            return;
        }
        if reports
            .send(ObservedState {
                vms: observed.clone(),
            })
            .is_ok()
        {
            self.last_report = Some(observed);
            self.last_report_at = Some(now);
        }
    }
}

fn retry_delay(failures: u32) -> Duration {
    let seconds = 1u64.checked_shl(failures).unwrap_or(60).min(60);
    Duration::from_secs(seconds.max(1))
}

async fn run_steps(
    programs: &Programs,
    data: &std::path::Path,
    spec: &vm::VmSpec,
    steps: Vec<Step>,
    permits: &Arc<Semaphore>,
) -> bool {
    for step in &steps {
        let result = step_result(programs, data, spec, *step, permits).await;
        if let Err(error) = result {
            log_step_failure(spec.id, *step, &error);
            return false;
        }
    }
    true
}

async fn step_result(
    programs: &Programs,
    data: &std::path::Path,
    spec: &vm::VmSpec,
    step: Step,
    permits: &Arc<Semaphore>,
) -> Result<(), String> {
    match step {
        Step::MakeDisk => {
            let _permit = permits.acquire().await.map_err(|error| error.to_string())?;
            disk::make(programs, data, spec).await
        }
        Step::MakeSeed => seed::make(programs, data, spec).await,
        Step::MakeArgs => {
            let dir = vm::ensure_folder(data, spec.id)?;
            vm::write_atomic(&dir.join("qemu.args"), qemu::args(spec).as_bytes(), 0o660)
        }
        Step::Start => {
            systemd::start(programs, spec.id).await?;
            if let Err(error) = vm::write_started(data, spec.id, spec.generation) {
                tracing::warn!(vm_id = %spec.id, error, "started was not recorded; it will be written on the next pass");
            }
            Ok(())
        }
        Step::RecordStarted => Ok(()),
    }
}

fn log_step_failure(id: Uuid, step: Step, error: &str) {
    tracing::warn!(vm_id = %id, step = step.name(), error, "step failed");
}

/// A cleanup that may fail without changing the outcome; the next pass redoes it.
pub(crate) fn best_effort(result: Result<(), String>) {
    if let Err(error) = result {
        tracing::debug!(error, "cleanup failed");
    }
}

#[cfg(test)]
mod test_support {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    pub(crate) struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        pub(crate) fn new(name: &str) -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let unique = NEXT.fetch_add(1, Ordering::SeqCst);
            let path = std::env::temp_dir().join(format!(
                "atlas-agent-test-{}-{unique}-{name}",
                std::process::id()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self { path }
        }

        pub(crate) fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.path).ok();
        }
    }

    pub(crate) fn write_script(dir: &Path, name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn retries_wait_1_2_4_up_to_60_seconds() {
        assert_eq!(super::retry_delay(0), std::time::Duration::from_secs(1));
        assert_eq!(super::retry_delay(1), std::time::Duration::from_secs(2));
        assert_eq!(super::retry_delay(2), std::time::Duration::from_secs(4));
        assert_eq!(super::retry_delay(10), std::time::Duration::from_secs(60));
    }
}
