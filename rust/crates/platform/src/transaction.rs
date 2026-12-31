use std::collections::BTreeMap;
use std::time::Duration;

use etcd_client::{Compare, CompareOp, GetOptions, Txn, TxnOp};
use rand::Rng as _;
use serde::Serialize;
use uuid::Uuid;

use crate::store::decode;
use crate::{ApiResult, AppError, ProjectId, Record, Store, Stored, keys};

/// The store takes requests up to 1.5 MiB. A record near that is a file that belongs on a disk.
const MAX_RECORD_BYTES: usize = 256 * 1024;

/// Reads, decides and writes as one step, and gives an [`ApiResult`]. All reads show the same moment. If
/// somebody changed one of them before the write, the block runs again on what is there now, so a rule it
/// checked still holds when its change is stored. The block does nothing but use its [`Transaction`].
///
/// ```ignore
/// let vm = transact!(state.store, async |tx| {
///     let mut vm = tx.get::<Vm>(caller.project, id).await?;
///     if vm.is_on {
///         return Err(AppError::conflict("Shut the VM down first."));
///     }
///     vm.name.clone_from(&input.name);
///     tx.update(&vm).await?;
///     Ok(vm.into_inner())
/// })?;
/// ```
// A macro, because of a function that takes an async closure the compiler cannot tell that its future is
// `Send`, and a handler's has to be.
#[macro_export]
macro_rules! transact {
    ($store:expr, async |$tx:ident| $work:block) => {
        async {
            let mut attempts = $crate::Attempts::new(&$store);
            loop {
                let mut transaction = attempts.next().await?;
                let $tx = &mut transaction;
                let result: $crate::ApiResult<_> = async { $work }.await;
                let result = result?;
                if transaction.commit().await? {
                    break $crate::ApiResult::Ok(result);
                }
            }
        }
        .await
    };
}

/// The tries of one [`transact!`], with a longer pause before each.
#[doc(hidden)]
pub struct Attempts {
    store: Store,
    made: u32,
}

impl Attempts {
    const MAX: u32 = 10;

    #[must_use]
    pub fn new(store: &Store) -> Self {
        Self {
            store: store.clone(),
            made: 0,
        }
    }

    pub async fn next(&mut self) -> ApiResult<Transaction> {
        if self.made == Self::MAX {
            return Err(AppError::unavailable(
                "others kept changing the same records",
            ));
        }
        if self.made > 0 {
            let wait = rand::rng().random_range(0..=(1_u64 << self.made));
            tokio::time::sleep(Duration::from_millis(wait)).await;
        }
        self.made += 1;
        Ok(Transaction::new(self.store.clone()))
    }
}

/// Reads and writes that happen as one step, or not at all. Made by [`transact!`].
///
/// It has no list on purpose: a record that is added meanwhile would go unnoticed. A rule about many
/// records (how many, how much together) needs one record that holds the sum.
pub struct Transaction {
    store: Store,
    /// The moment that all reads show; 0 before the first one.
    moment: i64,
    /// Every key that was read, with its revision. 0: it was not there.
    read: BTreeMap<String, i64>,
    /// What to write; `None` deletes.
    writes: BTreeMap<String, Option<Vec<u8>>>,
}

impl Transaction {
    const fn new(store: Store) -> Self {
        Self {
            store,
            moment: 0,
            read: BTreeMap::new(),
            writes: BTreeMap::new(),
        }
    }

    /// One record, or 404 when the project has none with this id.
    pub async fn get<R: Record>(&mut self, project: ProjectId, id: Uuid) -> ApiResult<Stored<R>> {
        let key = keys::record(R::KIND, project, id);
        let found = self.value(&key).await?;
        let record: R = decode(&found.ok_or(AppError::not_found())?)?;
        let claims = claims(&record);
        Ok(Stored {
            record,
            key,
            claims,
        })
    }

    /// Stores a new record. A value that must be unique and is taken is a 409.
    pub async fn insert<R: Record>(&mut self, record: &R) -> ApiResult<()> {
        let key = keys::record(R::KIND, record.project(), record.id());
        if self.value(&key).await?.is_some() {
            return Err(AppError::internal("a new record has the id of another"));
        }
        self.claim(record, &[]).await?;
        self.put(key, record)
    }

    /// Stores a record that was read here and then changed.
    pub async fn update<R: Record>(&mut self, stored: &Stored<R>) -> ApiResult<()> {
        let record = &stored.record;
        let key = keys::record(R::KIND, record.project(), record.id());
        if key != stored.key {
            return Err(AppError::internal(
                "the id or the project of a record was changed",
            ));
        }
        self.claim(record, &stored.claims).await?;
        self.put(key, record)
    }

    /// Removes a record and frees its unique values.
    pub fn remove<R: Record>(&mut self, stored: Stored<R>) {
        for gone in stored.claims.into_iter().chain([stored.key]) {
            self.writes.insert(gone, None);
        }
    }

    /// Takes the unique values that the record has now, and frees those of `before` that it no longer has.
    async fn claim<R: Record>(&mut self, record: &R, before: &[String]) -> ApiResult<()> {
        let now = claims(record);
        for freed in before.iter().filter(|one| !now.contains(one)) {
            self.writes.insert(freed.clone(), None);
        }
        for taken in now.into_iter().filter(|one| !before.contains(one)) {
            if self.value(&taken).await?.is_some() {
                return Err(AppError::conflict(
                    "Another one has this name or value already.",
                ));
            }
            self.writes
                .insert(taken, Some(record.id().to_string().into()));
        }
        Ok(())
    }

    /// The value of a key at the moment of this transaction, with its own writes.
    pub(crate) async fn value(&mut self, key: &str) -> ApiResult<Option<Vec<u8>>> {
        if let Some(written) = self.writes.get(key) {
            return Ok(written.clone());
        }
        let options = (self.moment > 0).then(|| GetOptions::new().with_revision(self.moment));
        let found = self.store.range(key, options).await?;
        if self.moment == 0 {
            self.moment = found.revision;
        }
        let one = found.kvs.first();
        let revision = one.map_or(0, etcd_client::KeyValue::mod_revision);
        self.read.insert(key.to_owned(), revision);
        Ok(one.map(|one| one.value().to_vec()))
    }

    pub(crate) fn put(&mut self, key: String, value: &impl Serialize) -> ApiResult<()> {
        let value = serde_json::to_vec(value).map_err(AppError::internal)?;
        if value.len() > MAX_RECORD_BYTES {
            return Err(AppError::internal(format!(
                "a record of {} bytes is larger than {MAX_RECORD_BYTES}",
                value.len()
            )));
        }
        self.writes.insert(key, Some(value));
        Ok(())
    }

    pub(crate) fn delete(&mut self, key: String) {
        self.writes.insert(key, None);
    }

    /// Writes, unless something that was read has changed since. Then it writes nothing and says false.
    #[doc(hidden)]
    pub async fn commit(self) -> ApiResult<bool> {
        if self.writes.is_empty() {
            return Ok(true);
        }
        let store = self.store;
        let unchanged = self
            .read
            .iter()
            .map(|(key, revision)| {
                Compare::mod_revision(store.at(key), CompareOp::Equal, *revision)
            })
            .collect::<Vec<_>>();
        let writes = self
            .writes
            .into_iter()
            .map(|(key, value)| match value {
                Some(value) => TxnOp::put(store.at(&key), value, None),
                None => TxnOp::delete(store.at(&key), None),
            })
            .collect::<Vec<_>>();
        store
            .commit(Txn::new().when(unchanged).and_then(writes))
            .await
    }
}

fn claims<R: Record>(record: &R) -> Vec<String> {
    let values = record.unique();
    values
        .iter()
        .map(|(field, value)| keys::claim(R::KIND, record.project(), field, value))
        .collect()
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;
    use crate::ErrorCode;
    use crate::testing::empty_store;

    #[derive(Debug, Clone, Serialize, Deserialize)]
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

    fn thing(project: ProjectId) -> Thing {
        let id = Uuid::now_v7();
        Thing { id, project }
    }

    #[tokio::test]
    async fn a_record_is_changed_and_removed_only_where_it_was_read() {
        let store = empty_store().await;
        let (mine, theirs) = (thing(ProjectId::new()), thing(ProjectId::new()));
        for one in [&mine, &theirs] {
            transact!(store, async |tx| { tx.insert(one).await }).unwrap();
        }
        let moved = transact!(store, async |tx| {
            let mut stored = tx.get::<Thing>(mine.project, mine.id).await?;
            stored.project = theirs.project;
            tx.update(&stored).await
        });
        assert_eq!(moved.unwrap_err().code(), ErrorCode::Internal);

        transact!(store, async |tx| {
            let mut stored = tx.get::<Thing>(mine.project, mine.id).await?;
            (stored.project, stored.id) = (theirs.project, theirs.id);
            tx.remove(stored);
            Ok(())
        })
        .unwrap();
        assert!(store.get::<Thing>(theirs.project, theirs.id).await.is_ok());
        assert!(store.get::<Thing>(mine.project, mine.id).await.is_err());
    }

    #[tokio::test]
    async fn a_new_record_does_not_replace_another() {
        let store = empty_store().await;
        let one = thing(ProjectId::new());
        transact!(store, async |tx| { tx.insert(&one).await }).unwrap();
        let again = transact!(store, async |tx| { tx.insert(&one).await });
        assert_eq!(again.unwrap_err().code(), ErrorCode::Internal);
    }
}
