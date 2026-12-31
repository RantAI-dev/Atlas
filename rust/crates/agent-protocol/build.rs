fn main() -> std::io::Result<()> {
    tonic_prost_build::configure()
        // It carries the hash of a password, so it cannot be put in a log with `{:?}`.
        .skip_debug(["atlas.agent.v1.DesiredVm", "atlas.agent.v1.DesiredState"])
        .compile_protos(&["proto/agent.proto"], &["proto"])
}
