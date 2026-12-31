use std::net::SocketAddr;
use std::path::PathBuf;

/// Every setting, read once at the start. A missing or bad one stops the process with its name.
#[derive(Debug)]
pub(crate) struct Config {
    /// The etcd servers, separated by commas: `http://10.0.0.1:2379,http://10.0.0.2:2379`.
    pub(crate) etcd_endpoints: Vec<String>,
    pub(crate) listen: SocketAddr,
    /// The folder with the images.
    pub(crate) data: PathBuf,
    /// Where the agent of this server calls, and the account it has.
    pub(crate) agent_socket: PathBuf,
    pub(crate) agent_account: String,
    /// The folder with the built console. Without it there is only the API.
    pub(crate) console: Option<PathBuf>,
    /// `info`, or per module: `info,platform=debug`.
    pub(crate) log_level: String,
}

impl Config {
    pub(crate) fn from_env() -> Result<Self, String> {
        Self::from(from_environment)
    }

    fn from(setting: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let endpoints = setting("ATLAS_ETCD_ENDPOINTS").ok_or("ATLAS_ETCD_ENDPOINTS is not set")?;
        let or = |name: &str, usual: &str| setting(name).unwrap_or_else(|| usual.to_owned());
        Ok(Self {
            etcd_endpoints: endpoints
                .split(',')
                .map(|one| one.trim().to_owned())
                .collect(),
            listen: or("ATLAS_LISTEN", "127.0.0.1:8080")
                .parse()
                .map_err(|error| format!("ATLAS_LISTEN is not an address and port: {error}"))?,
            data: or("ATLAS_DATA", "/var/lib/atlas").into(),
            agent_socket: or("ATLAS_AGENT_SOCKET", "/run/atlas/agent.sock").into(),
            agent_account: or("ATLAS_AGENT_ACCOUNT", "atlas-agent"),
            console: setting("ATLAS_CONSOLE_DIR").map(PathBuf::from),
            log_level: or("LOG_LEVEL", "info"),
        })
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "this is the one place that reads settings"
)]
fn from_environment(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_or_bad_setting_is_named() {
        let missing = Config::from(|_| None).unwrap_err();
        assert!(missing.contains("ATLAS_ETCD_ENDPOINTS"), "{missing}");
        let bad = Config::from(|_| Some("nonsense".to_owned())).unwrap_err();
        assert!(bad.contains("ATLAS_LISTEN"), "{bad}");
    }
}
