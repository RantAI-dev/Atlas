//! The messages between `atlasd` and the agent of a server, made from `proto/agent.proto`.

#[allow(clippy::pedantic, clippy::nursery, reason = "generated code")]
mod generated {
    tonic::include_proto!("atlas.agent.v1");
}

pub use generated::*;
