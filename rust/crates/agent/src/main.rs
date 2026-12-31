//! Runs the VMs of one server. It has no root and cannot reach the store: it asks `atlasd`
//! what should be on this server, makes it so, and reports what is.

mod config;
mod connection;
mod converge;
mod disk;
mod qemu;
mod qmp;
mod seed;
mod short_id;
mod systemd;
mod vm;

use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use agent_protocol::{ObservedState, ObservedVm, VmState};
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
    let (desired_tx, desired_rx) = watch::channel(None);
    let (reports_tx, reports_rx) = mpsc::unbounded_channel::<ObservedState>();
    std::fs::create_dir_all(config.data.join("vms"))?;
    let connection = tokio::spawn(connection::run(config.socket, desired_tx, reports_rx));
    let mut agent = Agent::new(config.data, Programs::default());
    let (mut terminate, mut interrupt) = (
        signal(SignalKind::terminate())?,
        signal(SignalKind::interrupt())?,
    );
    let ended = tokio::select! {
        () = agent.serve(desired_rx, reports_tx) => Err("the connection to atlasd is gone".into()),
        _ = terminate.recv() => Ok(()),
        _ = interrupt.recv() => Ok(()),
    };
    connection.abort();
    for (worker, _) in agent.in_flight.values() {
        worker.abort();
    }
    tracing::info!("stopped");
    ended
}

/// How often everything is looked at. The console shows a change within 2 seconds, and asks once a second.
const LOOK_EVERY: Duration = Duration::from_millis(500);

impl Agent {
    fn new(data: PathBuf, programs: Programs) -> Self {
        Self {
            data,
            programs,
            disk_permits: Arc::new(Semaphore::new(2)),
            in_flight: HashMap::new(),
            retries: HashMap::new(),
            warned_orphans: HashSet::new(),
            last_report: None,
            last_report_at: None,
        }
    }

    async fn serve(
        &mut self,
        mut desired: watch::Receiver<Option<Vec<vm::VmSpec>>>,
        reports: mpsc::UnboundedSender<ObservedState>,
    ) {
        let mut look = tokio::time::interval(LOOK_EVERY);
        look.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = look.tick() => {}
                changed = desired.changed() => if changed.is_err() {
                    return;
                },
            }
            // Until atlasd has said what should be here, there is nothing to do and nobody to tell.
            let vms = desired.borrow_and_update().clone();
            if let Some(vms) = vms {
                self.pass(&vms, &reports).await;
            }
        }
    }

    async fn pass(
        &mut self,
        desired: &[vm::VmSpec],
        reports: &mpsc::UnboundedSender<ObservedState>,
    ) {
        self.collect_workers();
        let active = match systemd::active(&self.programs).await {
            Ok(active) => active,
            Err(error) => {
                // Not a report without them: that would say that every VM is off.
                tracing::warn!(error, "systemd did not answer");
                return;
            }
        };
        let folders: HashSet<Uuid> = vm::vm_folders(&self.data).into_iter().collect();
        let running = self.running(&folders, &active).await;
        let mut observed = Vec::new();
        for spec in desired {
            let decision = self.look_at(spec, &active, &running);
            observed.push(observation(spec.id, &decision));
        }
        for id in &folders {
            if desired.iter().any(|spec| spec.id == *id) {
                continue;
            }
            if self.warned_orphans.insert(*id) {
                tracing::warn!(vm_id = %id, "VM folder is not in the desired state; left alone");
            }
            let facts = Facts {
                started: vm::read_started(&self.data, *id),
                unit_active: active.contains(id),
                qmp_running: running.contains(id),
                ..Facts::default()
            };
            observed.extend(converge::orphan(&facts).map(|decision| observation(*id, &decision)));
        }
        observed.sort_by(|a, b| a.id.cmp(&b.id));
        self.report(observed, reports);
    }

    fn look_at(
        &mut self,
        spec: &vm::VmSpec,
        active: &HashSet<Uuid>,
        running: &HashSet<Uuid>,
    ) -> Decision {
        // Its worker may have started it after systemd was asked. Without this it would look ended.
        if self.in_flight.contains_key(&spec.id) {
            return converge::in_the_making(spec);
        }
        let (is_active, is_running) = (active.contains(&spec.id), running.contains(&spec.id));
        let facts = vm::observe(&self.data, spec, is_active, is_running);
        let decision = converge::decide(spec, &facts);
        self.carry_out(spec, &decision);
        decision
    }

    /// The VMs that run. One that does not answer, for example because its server is busy, still runs when it
    /// did at the last look.
    async fn running(&self, folders: &HashSet<Uuid>, active: &HashSet<Uuid>) -> HashSet<Uuid> {
        let queries = active.intersection(folders).map(|id| async {
            let path = vm::vm_dir(&self.data, *id).join("qmp.sock");
            let is_running = qmp::query_running(&path).await;
            is_running
                .unwrap_or_else(|| self.was_running(*id))
                .then_some(*id)
        });
        let answers = futures_util::future::join_all(queries).await;
        answers.into_iter().flatten().collect()
    }

    fn was_running(&self, id: Uuid) -> bool {
        let id = id.to_string();
        let mut last = self.last_report.iter().flatten();
        last.any(|vm| vm.id == id && vm.state() == VmState::Running)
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
        if work.is_empty() {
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

fn observation(id: Uuid, decision: &Decision) -> ObservedVm {
    ObservedVm {
        id: id.to_string(),
        generation: decision.generation,
        state: decision.state as i32,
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
        Step::MakeArgs => vm::write_args(data, spec),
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

    use agent_protocol::DesiredVm;
    use std::sync::atomic::{AtomicU64, Ordering};

    pub(crate) fn desired_vm() -> DesiredVm {
        DesiredVm {
            id: "11111111-1111-1111-1111-111111111111".to_owned(),
            generation: 1,
            name: "vm-one".to_owned(),
            cpus: 1,
            memory_mib: 512,
            disk_gib: 1,
            image_id: "22222222-2222-2222-2222-222222222222".to_owned(),
            user_name: "raka".to_owned(),
            password_hash: "$6$salt$hash".to_owned(),
        }
    }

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
    use super::*;
    use crate::test_support::{TempDir, desired_vm, write_script};

    /// An agent on programs that are scripts. `systemctl` has the units that are on in a file, `on`.
    struct Server {
        folder: TempDir,
        agent: Agent,
        vm: vm::VmSpec,
        reports: mpsc::UnboundedReceiver<ObservedState>,
        to_atlasd: mpsc::UnboundedSender<ObservedState>,
    }

    const SYSTEMCTL: &str = "#!/bin/sh\n[ -e HERE/broken ] && exit 1\n\
        if [ \"$1\" = start ]; then sleep 0.1; echo \"$3\" >> HERE/started; echo \"$3\" > HERE/on; exit; fi\n\
        while read -r unit; do printf 'Id=%s\\nActiveState=active\\n\\n' \"$unit\"; done < HERE/on\n";
    /// An image with the content `slow` takes long, and `no-disk` makes every disk fail.
    const MAKE_LAST: &str = "#!/bin/sh\nfor last; do from=$image; image=$last; done\n\
        [ \"$1\" = convert ] && echo \"$last\" >> HERE/tried\n[ -e HERE/no-disk ] && exit 1\n\
        [ \"$1\" = resize ] && exit\ngrep -q slow \"$from\" && sleep 600\necho disk > \"$last\"\n";
    const MAKE_OUTPUT: &str = "#!/bin/sh\necho seed > \"$9\"\n";

    fn server() -> Server {
        let folder = TempDir::new("agent");
        let here = folder.path();
        let script = |name: &str, body: &str| {
            let body = body.replace("HERE", &here.display().to_string());
            let path = write_script(here, name, &body);
            path.to_string_lossy().into_owned()
        };
        let programs = Programs {
            systemctl: script("systemctl", SYSTEMCTL),
            qemu_img: script("qemu-img", MAKE_LAST),
            xorriso: script("xorriso", MAKE_OUTPUT),
        };
        let vm = vm::validate(&desired_vm()).unwrap();
        std::fs::write(here.join("on"), "").unwrap();
        std::fs::create_dir(here.join("images")).unwrap();
        std::fs::write(vm::image_path(here, vm.image_id), "image").unwrap();
        let (to_atlasd, reports) = mpsc::unbounded_channel();
        let agent = Agent::new(here.to_owned(), programs);
        Server {
            folder,
            agent,
            vm,
            reports,
            to_atlasd,
        }
    }

    impl Server {
        async fn look(&mut self) {
            let vms = [self.vm.clone()];
            self.agent.pass(&vms, &self.to_atlasd).await;
        }

        /// Looks until the VM was started, and one more time.
        async fn until_started(&mut self) {
            while vm::read_started(self.folder.path(), self.vm.id).is_none() {
                self.look().await;
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            self.look().await;
        }

        fn states(&mut self) -> Vec<VmState> {
            let reports = std::iter::from_fn(|| self.reports.try_recv().ok());
            reports
                .flat_map(|report| report.vms)
                .map(|vm| vm.state())
                .collect()
        }

        fn write(&self, name: &str, content: &str) {
            std::fs::write(self.folder.path().join(name), content).unwrap();
        }
    }

    #[tokio::test]
    async fn a_new_vm_is_started_once_and_stays_off_after_it_ended() {
        let mut server = server();
        server.until_started().await;
        // Nobody answers in place of QEMU. In no report on the way was it off.
        assert_eq!(server.states(), [VmState::Preparing]);
        server.write("on", "");
        for _ in 0..3 {
            server.look().await;
        }
        assert_eq!(server.states(), [VmState::Stopped]);
        let started = std::fs::read_to_string(server.folder.path().join("started")).unwrap();
        assert_eq!(started, format!("{}\n", systemd::unit_name(server.vm.id)));
    }

    #[tokio::test]
    async fn when_systemd_does_not_answer_no_vm_is_said_to_be_off() {
        let mut server = server();
        server.until_started().await;
        server.states();
        server.write("broken", "");
        server.agent.last_report_at = None;
        server.look().await;
        assert_eq!(server.states(), []);
    }

    #[tokio::test]
    async fn another_agent_finds_the_vm_that_this_one_started() {
        let mut server = server();
        server.until_started().await;
        server.states();
        server.agent = Agent::new(
            server.folder.path().to_owned(),
            server.agent.programs.clone(),
        );
        server.look().await;
        assert_eq!(server.states(), [VmState::Preparing]);
        assert!(server.agent.in_flight.is_empty());
    }

    #[tokio::test]
    async fn a_disk_that_takes_long_does_not_hold_up_another_vm() {
        let mut server = server();
        let mut slow = server.vm.clone();
        (slow.id, slow.image_id) = (Uuid::from_u128(5), Uuid::from_u128(6));
        let image = vm::image_path(server.folder.path(), slow.image_id);
        std::fs::write(image, "slow").unwrap();
        let vms = [slow.clone(), server.vm.clone()];
        while vm::read_started(server.folder.path(), server.vm.id).is_none() {
            server.agent.pass(&vms, &server.to_atlasd).await;
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert!(server.agent.in_flight.contains_key(&slow.id));
    }

    #[tokio::test]
    async fn a_step_that_fails_waits_and_is_then_done() {
        let mut server = server();
        server.write("no-disk", "");
        while server.agent.retries.is_empty() {
            server.look().await;
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        for _ in 0..5 {
            server.look().await;
        }
        let tried = std::fs::read_to_string(server.folder.path().join("tried")).unwrap();
        assert_eq!(tried.lines().count(), 1, "it did not wait: {tried}");
        assert_eq!(server.states(), [VmState::Preparing]);

        std::fs::remove_file(server.folder.path().join("no-disk")).unwrap();
        let waited = tokio::time::Instant::now();
        server.until_started().await;
        assert!(waited.elapsed() < Duration::from_secs(10));
        assert!(
            server
                .agent
                .retries
                .values()
                .all(|retry| retry.failures == 0)
        );
    }

    #[test]
    fn retries_wait_1_2_4_up_to_60_seconds() {
        let waits = [0, 1, 2, 10, 100].map(|failures| retry_delay(failures).as_secs());
        assert_eq!(waits, [1, 2, 4, 60, 60]);
    }
}
