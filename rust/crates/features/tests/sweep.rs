//! Attacks every endpoint of every feature. What it tries is in `platform::testing::sweep`.

use platform::testing::sweep;

#[tokio::test]
async fn every_endpoint_withstands_the_sweep() {
    let problems = sweep::run(features::router).await;
    assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
}
