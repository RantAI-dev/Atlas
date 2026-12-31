//! The state of the cluster, in etcd. Features store and read [`Record`]s and never see a key.

use std::ops::{Deref, DerefMut};
use std::time::Duration;

use etcd_client::{
    Client, ConnectOptions, GetOptions, KeyValue, PutOptions, Txn, TxnOp, WatchOptions, WatchStream,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use uuid::Uuid;

use crate::{ApiResult, AppError, Page, PageRequest, ProjectId, keys};

/// Something a project has, kept as JSON. A new field needs `#[serde(default)]`: records written before it
/// are still there.
pub trait Record: Serialize + DeserializeOwned + Send + Sync {
    /// The plural in kebab-case, as in the address: `vms`. It is part of the key, so it never changes.
    const KIND: &'static str;

    fn id(&self) -> Uuid;
    fn project(&self) -> ProjectId;

    /// Values that no other record of this kind in the project may have: `vec![("name", self.name.clone())]`.
    fn unique(&self) -> Vec<(&'static str, String)> {
        Vec::new()
    }
}

/// A record as it was read. Change it in place, then give it to [`crate::Transaction::update`].
#[derive(Debug)]
pub struct Stored<R> {
    pub(crate) record: R,
    /// Where it was read, so that it is not written or removed anywhere else.
    pub(crate) key: String,
    /// What it claimed when it was read, to release what it no longer has.
    pub(crate) claims: Vec<String>,
}

impl<R> Stored<R> {
    #[must_use]
    pub fn into_inner(self) -> R {
        self.record
    }
}

impl<R> Deref for Stored<R> {
    type Target = R;

    fn deref(&self) -> &R {
        &self.record
    }
}

impl<R> DerefMut for Stored<R> {
    fn deref_mut(&mut self) -> &mut R {
        &mut self.record
    }
}

#[derive(Clone)]
pub struct Store {
    client: Client,
    /// In front of every key. A test has its own, so tests do not see each other's records.
    root: String,
    #[cfg(feature = "testing")]
    pub(crate) requests: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    #[cfg(feature = "testing")]
    pub(crate) keys_read: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    #[cfg(feature = "testing")]
    pub(crate) writes: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

impl Store {
    pub async fn connect(endpoints: &[String], root: &str) -> Result<Self, etcd_client::Error> {
        let options = ConnectOptions::new()
            .with_connect_timeout(Duration::from_secs(5))
            .with_timeout(Duration::from_secs(5))
            .with_keep_alive(Duration::from_secs(10), Duration::from_secs(5));
        Ok(Self {
            client: Client::connect(endpoints, Some(options)).await?,
            root: root.to_owned(),
            #[cfg(feature = "testing")]
            requests: std::sync::Arc::default(),
            #[cfg(feature = "testing")]
            keys_read: std::sync::Arc::default(),
            #[cfg(feature = "testing")]
            writes: std::sync::Arc::default(),
        })
    }

    /// Whether the store answers.
    pub async fn ping(&self) -> ApiResult<()> {
        self.range(keys::BUILT_IN_PROJECT, None).await.map(drop)
    }

    /// One record, or 404 when the project has none with this id.
    pub async fn get<R: Record>(&self, project: ProjectId, id: Uuid) -> ApiResult<R> {
        let found = self.value(&keys::record(R::KIND, project, id)).await?;
        found.ok_or(AppError::not_found())
    }

    /// One page of the project's records, the newest first.
    pub async fn list<R: Record>(
        &self,
        project: ProjectId,
        page: PageRequest,
    ) -> ApiResult<Page<R>> {
        let all = keys::records(R::KIND, project);
        let start = page.after.map_or_else(
            || all.clone(),
            // The first key behind the last one of the page before.
            |id| keys::record(R::KIND, project, id) + "\0",
        );
        // "0" is the character after "/", so this is the end of what starts with `all`.
        let end = format!("{}{}0", self.root, all.trim_end_matches('/'));
        let options = GetOptions::new().with_range(end).with_limit(page.fetch);
        let found = self.range(&start, Some(options)).await?;
        let records: ApiResult<Vec<R>> = found.kvs.iter().map(|one| decode(one.value())).collect();
        Ok(Page::new(records?, page, Record::id))
    }

    /// What is at one key, if there is something.
    pub(crate) async fn value<T: DeserializeOwned>(&self, key: &str) -> ApiResult<Option<T>> {
        let found = self.range(key, None).await?;
        found.kvs.first().map(|one| decode(one.value())).transpose()
    }

    /// The keys from `key` on, or only that one without options.
    pub(crate) async fn range(&self, key: &str, options: Option<GetOptions>) -> ApiResult<Found> {
        let answer = self
            .client
            .kv_client()
            .get(self.at(key), options)
            .await
            .map_err(no_answer)?;
        self.count(answer.kvs().len());
        let revision = answer
            .header()
            .map_or(0, etcd_client::ResponseHeader::revision);
        Ok(Found {
            revision,
            has_more: answer.more(),
            kvs: answer.kvs().to_vec(),
        })
    }

    /// Writes a value that the store removes by itself after this many seconds.
    pub(crate) async fn put_for(&self, seconds: i64, key: &str, value: Vec<u8>) -> ApiResult<()> {
        let lease = self.client.lease_client().grant(seconds, None).await;
        let options = PutOptions::new().with_lease(lease.map_err(no_answer)?.id());
        let put = TxnOp::put(self.at(key), value, Some(options));
        self.commit(Txn::new().and_then([put])).await.map(drop)
    }

    pub(crate) async fn watch(&self, key: &str, options: WatchOptions) -> ApiResult<WatchStream> {
        let watch = self
            .client
            .watch_client()
            .watch(self.at(key), Some(options))
            .await;
        watch.map_err(no_answer)
    }

    pub(crate) async fn commit(&self, transaction: Txn) -> ApiResult<bool> {
        self.count(0);
        #[cfg(feature = "testing")]
        self.writes
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let answer = self.client.kv_client().txn(transaction).await;
        Ok(answer.map_err(no_answer)?.succeeded())
    }

    pub(crate) fn at(&self, key: &str) -> String {
        format!("{}{key}", self.root)
    }

    /// Counts what a list costs, which a test compares with the number of records there are.
    #[cfg(feature = "testing")]
    fn count(&self, keys_read: usize) {
        use std::sync::atomic::Ordering::Relaxed;
        self.requests.fetch_add(1, Relaxed);
        self.keys_read.fetch_add(keys_read, Relaxed);
    }

    #[cfg(not(feature = "testing"))]
    const fn count(&self, _: usize) {}
}

/// A 504 when the store took too long: a write may still have happened. A 503 for everything else.
fn no_answer(error: etcd_client::Error) -> AppError {
    // The gRPC codes for "cancelled", which is what the client's own time limit gives, and for
    // "deadline exceeded".
    let is_late = matches!(&error, etcd_client::Error::GRpcStatus(status)
        if [1, 4].contains(&i32::from(status.code())));
    if is_late {
        return AppError::timeout(error);
    }
    AppError::unavailable(error)
}

pub(crate) struct Found {
    /// The moment this read shows.
    pub(crate) revision: i64,
    /// Whether the limit cut something off.
    pub(crate) has_more: bool,
    pub(crate) kvs: Vec<KeyValue>,
}

pub(crate) fn decode<T: DeserializeOwned>(value: &[u8]) -> ApiResult<T> {
    serde_json::from_slice(value).map_err(AppError::internal)
}
