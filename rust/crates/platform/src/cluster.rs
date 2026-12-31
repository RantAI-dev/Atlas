//! What Atlas needs for its own work: the records of all projects, when they change, and values that the
//! cluster has once. A handler never uses these: its caller has one project.

use etcd_client::{GetOptions, WatchOptions, WatchStream};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::store::decode;
use crate::{ApiResult, AppError, Record, Store, Transaction, keys};

/// A value that the cluster has once and that belongs to no project, kept as JSON.
pub trait ClusterValue: Serialize + DeserializeOwned + Send + Sync {
    /// In kebab-case. It is part of the key, so it never changes.
    const NAME: &'static str;
}

/// How many records one request takes. A record is at most 256 KiB and an answer at most 4 MiB by default,
/// but the usual record is under 1 KiB.
const AT_ONCE: i64 = 500;

impl Store {
    /// Every record of this kind in every project, as they were at one moment.
    pub async fn every<R: Record>(&self) -> ApiResult<Vec<R>> {
        let all = keys::kind(R::KIND);
        let end = format!("{}{}0", self.at(""), all.trim_end_matches('/'));
        let (mut records, mut start, mut moment) = (Vec::new(), all, 0);
        loop {
            let mut options = GetOptions::new()
                .with_range(end.clone())
                .with_limit(AT_ONCE);
            if moment > 0 {
                options = options.with_revision(moment);
            }
            let found = self.range(&start, Some(options)).await?;
            if moment == 0 {
                moment = found.revision;
            }
            for one in &found.kvs {
                records.push(decode(one.value())?);
            }
            let Some(last) = found.kvs.last().filter(|_| found.has_more) else {
                return Ok(records);
            };
            let last = last.key_str().map_err(AppError::internal)?;
            start = format!("{}\0", last.trim_start_matches(&self.at("")));
        }
    }

    /// Tells when a record of this kind is made, changed or removed, in any project. Ask for this first and
    /// read the records after it, so that no change falls between the two.
    pub async fn changes<R: Record>(&self) -> ApiResult<Changes> {
        let options = WatchOptions::new().with_prefix();
        let stream = self.watch(&keys::kind(R::KIND), options).await?;
        Ok(Changes { stream })
    }

    pub async fn cluster<V: ClusterValue>(&self) -> ApiResult<Option<V>> {
        let found = self.range(&keys::cluster(V::NAME), None).await?;
        found.kvs.first().map(|one| decode(one.value())).transpose()
    }
}

impl Transaction {
    pub fn put_cluster<V: ClusterValue>(&mut self, value: &V) -> ApiResult<()> {
        self.put(keys::cluster(V::NAME), value)
    }
}

pub struct Changes {
    stream: WatchStream,
}

impl Changes {
    /// Returns after the next change. After an error the changes since are lost: ask the store for new
    /// [`Changes`] and read everything again.
    pub async fn next(&mut self) -> ApiResult<()> {
        loop {
            let answer = self.stream.message().await;
            let answer = answer.map_err(AppError::unavailable)?;
            let answer = answer.ok_or_else(|| AppError::unavailable("the watch ended"))?;
            if answer.canceled() {
                return Err(AppError::unavailable(answer.cancel_reason()));
            }
            // The first answer only says that the watch has begun.
            if !answer.events().is_empty() {
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde::Deserialize;
    use tokio::time::{sleep, timeout};
    use uuid::Uuid;

    use super::*;
    use crate::testing::empty_store;
    use crate::{ProjectId, transact};

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    struct Thing {
        id: Uuid,
        project: ProjectId,
    }

    impl Record for Thing {
        const KIND: &'static str = "things";

        fn id(&self) -> Uuid {
            self.id
        }

        fn project(&self) -> ProjectId {
            self.project
        }
    }

    async fn add(store: &Store, project: ProjectId) -> Thing {
        let id = Uuid::now_v7();
        let thing = Thing { id, project };
        transact!(store, async |tx| { tx.insert(&thing).await }).unwrap();
        thing
    }

    #[tokio::test]
    async fn every_record_of_every_project_is_read_also_when_there_are_many() {
        let store = empty_store().await;
        assert_eq!(store.every::<Thing>().await.unwrap(), []);
        let mut made = Vec::new();
        let projects = [ProjectId::new(), ProjectId::new()];
        let more_than_one_request = usize::try_from(AT_ONCE).unwrap() + 1;
        for index in 0..more_than_one_request {
            made.push(add(&store, projects[index % 2]).await.id);
        }
        let mut found: Vec<Uuid> = store
            .every::<Thing>()
            .await
            .unwrap()
            .iter()
            .map(|one| one.id)
            .collect();
        made.sort_unstable();
        found.sort_unstable();
        assert_eq!(found, made);
    }

    /// Longer than the store may take for one answer, because a watch is one answer that goes on.
    #[tokio::test]
    async fn a_change_is_told_also_after_a_long_silence() {
        let store = empty_store().await;
        let mut changes = store.changes::<Thing>().await.unwrap();
        let silence = timeout(Duration::from_secs(6), changes.next()).await;
        assert!(silence.is_err(), "nothing changed, and it said so");
        let project = ProjectId::new();
        add(&store, project).await;
        let told = timeout(Duration::from_secs(2), changes.next()).await;
        told.expect("a change was made and not told").unwrap();
        sleep(Duration::from_millis(1)).await;
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Light(bool);

    impl ClusterValue for Light {
        const NAME: &'static str = "light";
    }

    #[tokio::test]
    async fn a_value_of_the_cluster_is_kept() {
        let store = empty_store().await;
        assert_eq!(store.cluster::<Light>().await.unwrap(), None);
        transact!(store, async |tx| { tx.put_cluster(&Light(true)) }).unwrap();
        assert_eq!(store.cluster().await.unwrap(), Some(Light(true)));
    }
}
