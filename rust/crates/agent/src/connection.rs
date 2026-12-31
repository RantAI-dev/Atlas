//! Talks to `atlasd` over gRPC on a Unix socket: the `Watch` stream of what should be on this
//! server, and `Report` of what is. When `atlasd` is away this reconnects after 1, 2, 4, … at
//! most 5 seconds, keeping the last report to send when it is back.

use std::path::PathBuf;
use std::time::Duration;

use agent_protocol::agents_client::AgentsClient;
use agent_protocol::{ObservedState, WatchRequest};
use futures_util::StreamExt;
use tokio::sync::{mpsc, watch};
use tonic::transport::{Channel, Endpoint};

use crate::vm;

const MAX_BACKOFF: Duration = Duration::from_secs(5);

/// Runs until the reports channel is closed (the agent is stopping). Desired states that pass
/// validation are sent on `desired`; reports are taken from `reports`.
pub(crate) async fn run(
    socket: PathBuf,
    desired: watch::Sender<Option<Vec<vm::VmSpec>>>,
    mut reports: mpsc::UnboundedReceiver<ObservedState>,
) {
    let mut pending: Option<ObservedState> = None;
    let mut backoff = Duration::from_secs(1);
    loop {
        let mut client = match connect(&socket).await {
            Ok(client) => {
                backoff = Duration::from_secs(1);
                client
            }
            Err(error) => {
                tracing::warn!(error, "atlasd is not there");
                match wait_backoff(&mut reports, &mut pending, backoff).await {
                    Ok(()) => {}
                    Err(()) => return,
                }
                backoff = next_backoff(backoff);
                continue;
            }
        };
        if let Some(report) = pending.take()
            && let Err(error) = send(&mut client, report.clone()).await
        {
            pending = Some(report);
            tracing::warn!(error = %error, "report was not sent");
            match wait_backoff(&mut reports, &mut pending, backoff).await {
                Ok(()) => {}
                Err(()) => return,
            }
            backoff = next_backoff(backoff);
            continue;
        }
        match serve(&mut client, &desired, &mut reports, &mut pending).await {
            Ok(()) => return,
            Err(()) => {
                match wait_backoff(&mut reports, &mut pending, backoff).await {
                    Ok(()) => {}
                    Err(()) => return,
                }
                backoff = next_backoff(backoff);
            }
        }
    }
}

async fn connect(socket: &std::path::Path) -> Result<AgentsClient<Channel>, String> {
    let long = format!("unix://{}", socket.display());
    let endpoint = Endpoint::from_shared(long)
        .map_err(|error| format!("bad agent socket {}: {error}", socket.display()))?
        .connect_timeout(Duration::from_secs(2));
    let channel = endpoint
        .connect()
        .await
        .map_err(|error| format!("connect {}: {error}", socket.display()))?;
    Ok(AgentsClient::new(channel))
}

/// An `atlasd` that takes the report and does not answer is as good as one that is away.
async fn send(client: &mut AgentsClient<Channel>, report: ObservedState) -> Result<(), String> {
    let answer = tokio::time::timeout(Duration::from_secs(5), client.report(report)).await;
    match answer {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(status)) => Err(status.to_string()),
        Err(late) => Err(late.to_string()),
    }
}

/// Waits out a backoff, keeping the newest report. `Err(())` means the reports channel closed.
async fn wait_backoff(
    reports: &mut mpsc::UnboundedReceiver<ObservedState>,
    pending: &mut Option<ObservedState>,
    delay: Duration,
) -> Result<(), ()> {
    let sleep = tokio::time::sleep(delay);
    tokio::pin!(sleep);
    loop {
        tokio::select! {
            _ = &mut sleep => return Ok(()),
            incoming = reports.recv() => match incoming {
                Some(report) => *pending = Some(report),
                None => return Err(()),
            },
        }
    }
}

fn next_backoff(current: Duration) -> Duration {
    (current * 2).min(MAX_BACKOFF)
}

/// One connected stretch: desires in, reports out, until either side breaks (`Err`) or the
/// reports channel closes (`Ok`).
async fn serve(
    client: &mut AgentsClient<Channel>,
    desired: &watch::Sender<Option<Vec<vm::VmSpec>>>,
    reports: &mut mpsc::UnboundedReceiver<ObservedState>,
    pending: &mut Option<ObservedState>,
) -> Result<(), ()> {
    let mut stream = match client.watch(WatchRequest {}).await {
        Ok(response) => response.into_inner(),
        Err(error) => {
            tracing::warn!(error = %error, "watch was not opened");
            return Err(());
        }
    };
    loop {
        tokio::select! {
            incoming = stream.next() => match incoming {
                Some(Ok(state)) => {
                    let _unused = desired.send(Some(vm::validate_all(&state.vms)));
                }
                Some(Err(error)) => {
                    tracing::warn!(error = %error, "watch broke");
                    return Err(());
                }
                None => {
                    tracing::warn!("watch ended");
                    return Err(());
                }
            },
            incoming = reports.recv() => match incoming {
                Some(report) => match send(client, report.clone()).await {
                    Ok(()) => *pending = None,
                    Err(error) => {
                        *pending = Some(report);
                        tracing::warn!(error = %error, "report was not sent");
                        return Err(());
                    }
                },
                None => return Ok(()),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{self, TempDir};
    use agent_protocol::agents_server::{Agents, AgentsServer};
    use agent_protocol::{DesiredState, DesiredVm, ObservedVm, VmState};
    use std::pin::Pin;
    use std::sync::{Arc, Mutex};
    use tokio::net::UnixListener;
    use tonic::{Request, Response, Status};

    type BoxStream = Pin<Box<dyn futures_util::Stream<Item = Result<DesiredState, Status>> + Send>>;

    #[derive(Clone)]
    struct Service {
        desired: Arc<tokio::sync::Mutex<mpsc::UnboundedReceiver<DesiredState>>>,
        reports: Arc<Mutex<Vec<ObservedState>>>,
        down: Arc<std::sync::atomic::AtomicBool>,
    }

    #[tonic::async_trait]
    impl Agents for Service {
        type WatchStream = BoxStream;

        async fn watch(
            &self,
            _request: Request<WatchRequest>,
        ) -> Result<Response<Self::WatchStream>, Status> {
            let state = (self.desired.clone(), self.down.clone());
            let stream = futures_util::stream::unfold(state, |(desired, down)| async move {
                loop {
                    if down.load(std::sync::atomic::Ordering::SeqCst) {
                        return None;
                    }
                    let next = tokio::time::timeout(
                        Duration::from_millis(50),
                        desired.lock().await.recv(),
                    )
                    .await;
                    match next {
                        Ok(Some(message)) => return Some((Ok(message), (desired, down))),
                        Ok(None) => return None,
                        Err(_) => continue,
                    }
                }
            });
            Ok(Response::new(Box::pin(stream)))
        }

        async fn report(
            &self,
            request: Request<ObservedState>,
        ) -> Result<Response<agent_protocol::ReportReply>, Status> {
            self.reports.lock().unwrap().push(request.into_inner());
            Ok(Response::new(agent_protocol::ReportReply {}))
        }
    }

    struct Server {
        task: tokio::task::JoinHandle<()>,
        send_desired: mpsc::UnboundedSender<DesiredState>,
        reports: Arc<Mutex<Vec<ObservedState>>>,
        down: Arc<std::sync::atomic::AtomicBool>,
        socket: PathBuf,
    }

    fn start(dir: &TempDir) -> Server {
        let socket = dir.path().join("agent.sock");
        std::fs::remove_file(&socket).ok();
        let listener = UnixListener::bind(&socket).unwrap();
        let (sender, receiver) = mpsc::unbounded_channel();
        let reports = Arc::new(Mutex::new(Vec::new()));
        let down = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let service = Service {
            desired: Arc::new(tokio::sync::Mutex::new(receiver)),
            reports: reports.clone(),
            down: down.clone(),
        };
        let incoming = futures_util::stream::unfold(listener, |listener| async move {
            match listener.accept().await {
                Ok((stream, _)) => Some((Ok(stream), listener)),
                Err(error) => Some((Err(error), listener)),
            }
        });
        let task = tokio::spawn(async move {
            tonic::transport::Server::builder()
                .serve_with_incoming(AgentsServer::new(service), incoming)
                .await
                .ok();
        });
        Server {
            task,
            send_desired: sender,
            reports,
            down,
            socket,
        }
    }

    fn desired_vm(generation: u64) -> DesiredVm {
        DesiredVm {
            generation,
            ..test_support::desired_vm()
        }
    }

    async fn wait_for_desired(
        rx: &mut watch::Receiver<Option<Vec<vm::VmSpec>>>,
        generation: u64,
    ) -> Vec<vm::VmSpec> {
        tokio::time::timeout(Duration::from_secs(15), async {
            loop {
                let current = rx.borrow().clone().unwrap_or_default();
                if current.iter().any(|one| one.generation == generation) {
                    return current;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap()
    }

    async fn wait_for_report(reports: &Arc<Mutex<Vec<ObservedState>>>, count: usize) {
        tokio::time::timeout(Duration::from_secs(15), async {
            loop {
                if reports.lock().unwrap().len() >= count {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();
    }

    #[test]
    fn backoff_doubles_to_at_most_five_seconds() {
        assert_eq!(next_backoff(Duration::from_secs(1)), Duration::from_secs(2));
        assert_eq!(next_backoff(Duration::from_secs(2)), Duration::from_secs(4));
        assert_eq!(next_backoff(Duration::from_secs(4)), Duration::from_secs(5));
        assert_eq!(next_backoff(Duration::from_secs(5)), Duration::from_secs(5));
    }

    #[tokio::test]
    async fn it_survives_atlasd_going_away_and_coming_back() {
        let dir = TempDir::new("connection");
        let mut server = start(&dir);
        let socket = server.socket.clone();
        let (desired_tx, mut desired_rx) = watch::channel(None);
        let (reports_tx, reports_rx) = mpsc::unbounded_channel();
        let run_task = tokio::spawn(run(socket.clone(), desired_tx, reports_rx));

        server
            .send_desired
            .send(DesiredState {
                vms: vec![desired_vm(1)],
            })
            .unwrap();
        let seen = wait_for_desired(&mut desired_rx, 1).await;
        assert_eq!(seen.len(), 1);

        reports_tx
            .send(ObservedState {
                vms: vec![ObservedVm {
                    id: "11111111-1111-1111-1111-111111111111".to_owned(),
                    generation: 1,
                    state: VmState::Running as i32,
                }],
            })
            .unwrap();
        wait_for_report(&server.reports, 1).await;

        // atlasd goes away: its streams end, the server task and its socket are gone.
        server.down.store(true, std::sync::atomic::Ordering::SeqCst);
        tokio::time::sleep(Duration::from_millis(200)).await;
        server.task.abort();
        std::fs::remove_file(&socket).ok();
        tokio::time::sleep(Duration::from_millis(300)).await;
        // A report made meanwhile is kept, not lost.
        reports_tx
            .send(ObservedState {
                vms: vec![ObservedVm {
                    id: "11111111-1111-1111-1111-111111111111".to_owned(),
                    generation: 1,
                    state: VmState::Stopped as i32,
                }],
            })
            .unwrap();

        // atlasd comes back on the same socket and tells the agent generation 2.
        server = start(&dir);
        server
            .send_desired
            .send(DesiredState {
                vms: vec![desired_vm(2)],
            })
            .unwrap();
        let seen = wait_for_desired(&mut desired_rx, 2).await;
        assert_eq!(seen[0].generation, 2);
        // The report from while it was away arrives at the new server.
        wait_for_report(&server.reports, 1).await;
        let first = server.reports.lock().unwrap()[0].clone();
        assert_eq!(first.vms[0].state, VmState::Stopped as i32);

        drop(reports_tx);
        tokio::time::timeout(Duration::from_secs(2), run_task)
            .await
            .ok();
        server.task.abort();
    }
}
