use std::net::SocketAddr;

/// Every setting, read once at the start. A missing or bad one stops the process with its name.
#[derive(Debug)]
pub(crate) struct Config {
    /// The etcd servers, separated by commas: `http://10.0.0.1:2379,http://10.0.0.2:2379`.
    pub(crate) etcd_endpoints: Vec<String>,
    pub(crate) listen: SocketAddr,
    /// `info`, or per module: `info,platform=debug`.
    pub(crate) log_level: String,
}

impl Config {
    pub(crate) fn from_env() -> Result<Self, String> {
        Self::from(from_environment)
    }

    fn from(setting: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let endpoints = setting("ATLAS_ETCD_ENDPOINTS").ok_or("ATLAS_ETCD_ENDPOINTS is not set")?;
        let listen = setting("ATLAS_LISTEN").unwrap_or_else(|| "127.0.0.1:8080".to_owned());
        Ok(Self {
            etcd_endpoints: endpoints
                .split(',')
                .map(|one| one.trim().to_owned())
                .collect(),
            listen: listen
                .parse()
                .map_err(|error| format!("ATLAS_LISTEN is not an address and port: {error}"))?,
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
    fn a_missing_or_bad_setting_is_named() {
        let missing = Config::from(|_| None).unwrap_err();
        assert!(missing.contains("ATLAS_ETCD_ENDPOINTS"), "{missing}");
        let bad = Config::from(|_| Some("nonsense".to_owned())).unwrap_err();
        assert!(bad.contains("ATLAS_LISTEN"), "{bad}");
    }
}
