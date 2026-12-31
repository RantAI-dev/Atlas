//! Where everything is in the store. The project is part of every record's key, so a read cannot forget
//! to ask whose record it wants.

use uuid::Uuid;

use crate::ProjectId;

/// The records of one kind in all projects.
pub(crate) fn kind(kind: &str) -> String {
    format!("res/{kind}/")
}

/// The records of one kind in one project. The range of a list.
pub(crate) fn records(kind: &str, project: ProjectId) -> String {
    format!("{}{project}/", self::kind(kind))
}

/// One record. The id is written inverted: ids of version 7 grow with time and the store lists its keys
/// upwards, so this puts the newest first without reading the rest.
pub(crate) fn record(kind: &str, project: ProjectId, id: Uuid) -> String {
    format!("{}{:032x}", records(kind, project), !id.as_u128())
}

/// Says which record of the project has this value, for a value that only one may have.
pub(crate) fn claim(kind: &str, project: ProjectId, field: &str, value: &str) -> String {
    format!("claim/{kind}/{project}/{field}/{value}")
}

/// An API key, found by the hash of its secret.
pub(crate) fn api_key(hash: &str) -> String {
    format!("api-key/{hash}")
}

/// An account. Its name is the one it signs in with, in small letters.
pub(crate) fn account(name: &str) -> String {
    format!("account/{name}")
}

/// A session, found by the hash of its cookie.
pub(crate) fn session(hash: &str) -> String {
    format!("session/{hash}")
}

/// A value that the cluster has once.
pub(crate) fn cluster(name: &str) -> String {
    format!("cluster/{name}")
}

pub(crate) const BUILT_IN_PROJECT: &str = "cluster/built-in-project";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_record_comes_first() {
        let project = ProjectId::new();
        let (older, newer) = (Uuid::from_u128(1 << 80), Uuid::from_u128(2 << 80));
        assert!(record("vms", project, newer) < record("vms", project, older));
    }

    #[test]
    fn no_kind_is_inside_the_range_of_another() {
        let project = ProjectId::new();
        let other = record("vms-old", project, Uuid::now_v7());
        assert!(!other.starts_with(&records("vms", project)));
        assert!(!other.starts_with(&kind("vms")));
    }
}
