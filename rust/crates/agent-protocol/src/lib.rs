//! The messages between `atlasd` and the agent of a server, made from `proto/agent.proto`.

#[allow(
    clippy::pedantic,
    clippy::nursery,
    clippy::allow_attributes_without_reason,
    clippy::excessive_nesting,
    unreachable_pub,
    reason = "generated code"
)]
mod generated {
    tonic::include_proto!("atlas.agent.v1");
}

pub use generated::*;
