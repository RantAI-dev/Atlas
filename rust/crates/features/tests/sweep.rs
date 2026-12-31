//! Attacks every endpoint of every feature. What it tries is in `platform::testing::sweep`.

#![allow(clippy::unwrap_used, reason = "test code outside a #[test] function")]

use platform::testing::sweep;
use platform::{AppState, ProjectId};
use uuid::Uuid;

#[tokio::test]
async fn every_endpoint_withstands_the_sweep() {
    let problems = sweep::run_with(features::router, given).await;
    assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
}

/// What a command on the server makes, and no request.
async fn given(state: &AppState, project: ProjectId) -> Vec<(&'static str, String)> {
    let folder = std::env::temp_dir().join(format!("atlas-sweep-{}", Uuid::now_v7()));
    std::fs::create_dir(&folder).unwrap();
    // The header of a qcow2 of version 2 with a disk of 1 GiB.
    let parts: [&[u8]; 5] = [
        b"QFI\xfb",
        &2_u32.to_be_bytes(),
        &[0; 16],
        &(1_u64 << 30).to_be_bytes(),
        &[0; 72],
    ];
    let file = folder.join("disk");
    std::fs::write(&file, parts.concat()).unwrap();
    let image = features::add_image(state, project, "given", &file, &folder).await;
    std::fs::remove_dir_all(&folder).unwrap();
    vec![("/v1/images", image.unwrap().to_string())]
}
