//! Where the agent of this server calls: a unix socket that lets one account in.

use std::io;
use std::path::Path;

use futures_util::{Stream, stream};
use platform::AppState;
use tokio::net::{UnixListener, UnixStream};

/// Serves the agent until the program ends.
pub(crate) async fn serve(
    state: AppState,
    listener: Listener,
) -> Result<(), tonic::transport::Error> {
    tonic::transport::Server::builder()
        .add_service(features::agents(state))
        .serve_with_incoming(listener.connections())
        .await
}

pub(crate) struct Listener {
    socket: UnixListener,
    /// The only account that may call.
    uid: u32,
}

impl Listener {
    pub(crate) fn bind(path: &Path, account: &str) -> Result<Self, String> {
        let accounts = std::fs::read_to_string("/etc/passwd")
            .map_err(|error| format!("/etc/passwd: {error}"))?;
        let uid = uid_of(&accounts, account)
            .ok_or_else(|| format!("ATLAS_AGENT_ACCOUNT: there is no account {account}"))?;
        // The one of before, when this program was killed.
        match std::fs::remove_file(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(format!("{}: {error}", path.display()));
            }
            _ => {}
        }
        let explain = |error| format!("ATLAS_AGENT_SOCKET, {}: {error}", path.display());
        let socket = UnixListener::bind(path).map_err(explain)?;
        // Everybody may connect, and the kernel says who it is. The group would not do: QEMU has the agent's.
        let everybody = std::os::unix::fs::PermissionsExt::from_mode(0o666);
        std::fs::set_permissions(path, everybody).map_err(explain)?;
        Ok(Self { socket, uid })
    }

    /// The connections of the agent. One of somebody else is closed before a byte of it is read.
    fn connections(self) -> impl Stream<Item = io::Result<UnixStream>> {
        stream::unfold(self, async |listener| {
            loop {
                let connection = match listener.socket.accept().await {
                    Ok((connection, _)) => connection,
                    // tonic logs it and asks for the next one.
                    Err(error) => return Some((Err(error), listener)),
                };
                match connection.peer_cred() {
                    Ok(peer) if peer.uid() == listener.uid => {
                        return Some((Ok(connection), listener));
                    }
                    Ok(peer) => tracing::warn!(
                        uid = peer.uid(),
                        "another account called the agent's socket"
                    ),
                    Err(error) => {
                        tracing::warn!(%error, "nobody knows who called the agent's socket")
                    }
                }
            }
        })
    }
}

/// The number of a local account, `name:x:uid:gid:…`. The package makes the agent's, so it is in this file.
fn uid_of(accounts: &str, name: &str) -> Option<u32> {
    let mut lines = accounts.lines().map(|line| line.split(':'));
    let mut account = lines.find_map(|mut parts| (parts.next() == Some(name)).then_some(parts))?;
    account.nth(1)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use agent_protocol::WatchRequest;
    use agent_protocol::agents_client::AgentsClient;
    use platform::testing::TestApp;

    use super::*;

    #[test]
    fn an_account_is_found_by_its_whole_name() {
        let accounts =
            "root:x:0:0::/:/bin/sh\natlas-agent-2:x:7:7::/:\natlas-agent:x:995:994::/:\nbad\n";
        assert_eq!(uid_of(accounts, "atlas-agent"), Some(995));
        assert_eq!(uid_of(accounts, "atlas"), None);
        assert_eq!(uid_of(accounts, "bad"), None);
    }

    async fn call(uid_that_may: impl Fn(u32) -> u32) -> Result<(), tonic::Status> {
        let app = TestApp::with(crate::app::router).await;
        let folder = std::env::temp_dir().join(format!(
            "atlas-{}",
            app.state.clock.now().0.timestamp_nanos_opt().unwrap()
        ));
        std::fs::create_dir(&folder).unwrap();
        let path = folder.join("agent.sock");
        // A socket that was left behind is no obstacle.
        drop(UnixListener::bind(&path).unwrap());
        let me = std::os::unix::fs::MetadataExt::uid(&std::fs::metadata(&folder).unwrap());
        let mut listener = Listener::bind(&path, "root").unwrap();
        listener.uid = uid_that_may(me);
        let server = tokio::spawn(serve(app.state.clone(), listener));
        let address = format!("unix://{}", path.display());
        let answer = async {
            let mut agent = AgentsClient::connect(address).await.unwrap();
            let mut states = agent.watch(WatchRequest {}).await?.into_inner();
            states.message().await.map(|state| assert!(state.is_some()))
        };
        let answer = tokio::time::timeout(Duration::from_secs(5), answer)
            .await
            .unwrap();
        server.abort();
        std::fs::remove_dir_all(&folder).unwrap();
        answer
    }

    #[tokio::test]
    async fn the_agent_is_served_and_nobody_else() {
        assert!(call(|me| me).await.is_ok());
        assert!(call(|me| me + 1).await.is_err());
    }
}
