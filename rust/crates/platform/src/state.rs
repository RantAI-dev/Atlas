use crate::{Clock, Store};

/// What every handler can reach. A feature adds nothing here: its data is in the store.
#[derive(Clone)]
pub struct AppState {
    pub store: Store,
    pub clock: Clock,
}
