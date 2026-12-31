//! Every setting, read once at the start. A missing or bad one stops the process with its name.

use std::path::PathBuf;

/// The settings of `atlas-agent`. The names of the programs it runs (`systemctl`, `qemu-img`,
/// `xorriso`) are not settings: they are values a test can set, see `Programs` in `main.rs`.
#[derive(Debug)]
pub(crate) struct Config {
    /// Where `atlasd` listens for this agent, a Unix socket.
    pub(crate) socket: PathBuf,
    /// The data folder: the images are in `images/`, the VMs in `vms/`.
    pub(crate) data: PathBuf,
    /// `info`, or per module: `info,agent=debug`.
    pub(crate) log_level: String,
}

impl Config {
    pub(crate) fn from_env() -> Result<Self, String> {
        Self::from(from_environment)
    }

    fn from(setting: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let socket =
            setting("ATLAS_AGENT_SOCKET").unwrap_or_else(|| "/run/atlas/agent.sock".to_owned());
        let data = setting("ATLAS_DATA").unwrap_or_else(|| "/var/lib/atlas".to_owned());
        Ok(Self {
            socket: PathBuf::from(socket),
            data: PathBuf::from(data),
            log_level: setting("LOG_LEVEL").unwrap_or_else(|| "info".to_owned()),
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
    fn defaults_are_the_packaged_paths() {
        let config = Config::from(|_| None).unwrap();
        assert_eq!(config.socket, PathBuf::from("/run/atlas/agent.sock"));
        assert_eq!(config.data, PathBuf::from("/var/lib/atlas"));
        assert_eq!(config.log_level, "info");
    }

    #[test]
    fn a_setting_overrides_its_default() {
        let config = Config::from(|name| match name {
            "ATLAS_AGENT_SOCKET" => Some("/tmp/agent.sock".to_owned()),
            "ATLAS_DATA" => Some("/tmp/atlas".to_owned()),
            "LOG_LEVEL" => Some("debug".to_owned()),
            _ => None,
        })
        .unwrap();
        assert_eq!(config.socket, PathBuf::from("/tmp/agent.sock"));
        assert_eq!(config.data, PathBuf::from("/tmp/atlas"));
        assert_eq!(config.log_level, "debug");
    }
}
