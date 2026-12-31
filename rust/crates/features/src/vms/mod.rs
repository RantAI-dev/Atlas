//! Virtual machines. `agents` is where the agent of a server is told what to run, and reports what it sees.

mod agents;
mod check;
mod password;
mod routes;
#[cfg(test)]
mod tests;
mod types;

pub use agents::agents;
pub(crate) use routes::router;
