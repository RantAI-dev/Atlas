use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize, Serializer};

/// A point in time as the API writes it and the store keeps it: UTC with exactly three decimals,
/// `2026-11-11T08:30:00.000Z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, utoipa::ToSchema)]
#[serde(transparent)]
#[schema(value_type = String, format = DateTime)]
pub struct Instant(pub DateTime<Utc>);

impl Serialize for Instant {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.to_rfc3339_opts(SecondsFormat::Millis, true))
    }
}

/// The only place that asks what time it is, so that a test can let 7 days pass.
#[derive(Debug, Clone, Default)]
pub struct Clock {
    #[cfg(feature = "testing")]
    ahead_ms: std::sync::Arc<std::sync::atomic::AtomicI64>,
}

impl Clock {
    #[must_use]
    #[allow(
        clippy::disallowed_methods,
        reason = "this is the one place that reads the clock"
    )]
    pub fn now(&self) -> Instant {
        let now = Utc::now();
        #[cfg(feature = "testing")]
        let now = now
            + chrono::TimeDelta::milliseconds(
                self.ahead_ms.load(std::sync::atomic::Ordering::Relaxed),
            );
        Instant(now)
    }

    /// Lets time pass in a test.
    #[cfg(feature = "testing")]
    pub fn advance(&self, by: chrono::TimeDelta) {
        self.ahead_ms
            .fetch_add(by.num_milliseconds(), std::sync::atomic::Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_instant_has_three_decimals_and_is_read_back() {
        let text = "\"2026-11-11T08:30:00.000Z\"";
        let instant: Instant = serde_json::from_str(text).unwrap();
        assert_eq!(serde_json::to_string(&instant).unwrap(), text);
    }
}
