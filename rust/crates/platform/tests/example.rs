//! The example feature, and proof that the sweep finds what it is there to find.

mod careless;
mod notes;

use platform::testing::sweep;

#[tokio::test]
async fn the_example_withstands_the_sweep() {
    let problems = sweep::run(notes::router).await;
    assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
}

#[tokio::test]
async fn the_sweep_finds_every_mistake_of_a_careless_feature() {
    let problems = sweep::run(careless::router).await;
    for expected in [
        "GET /wrong/health is not under /v1/",
        "GET /wrong/health answers (200, \"no error code\") to a caller without a key",
        "POST /v1/careless answers (201, \"no error code\") to a viewer",
        "GET /v1/careless/{id} answers (200, \"no error code\") for another project's record",
        "GET /v1/careless shows a record of another project",
        "POST /v1/careless without note answers (201, \"no error code\")",
        "POST /v1/careless with a negative number in size answers 500",
        "GET /v1/careless asks the store",
        "GET /v1/careless is not paged",
        "GET /v1/careless returns the field owner_name",
        "POST /v1/careless with a field it does not know answers (201",
        "POST /v1/late writes to the store for a viewer",
        "GET /v1/late?limit=1 reads more of the store",
        "POST /v1/picky: the sweep cannot make a record",
    ] {
        let found = problems.iter().any(|problem| problem.contains(expected));
        assert!(found, "not found: {expected}\n{}\n", problems.join("\n"));
    }
}
