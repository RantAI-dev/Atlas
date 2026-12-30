use platform::Role;
use platform::testing::TestApp;
use serde_json::json;

#[tokio::test]
async fn a_note_is_made_read_changed_and_removed() {
    let app = TestApp::new(super::router()).await;
    let user = app.admin().await;
    let made = user.post("/v1/notes", json!({"name": "  First "})).await;
    assert_eq!(
        (made.status.as_u16(), &made.body["name"]),
        (201, &json!("First"))
    );
    let at = format!("/v1/notes/{}", made.id());

    app.state.clock.advance(chrono::TimeDelta::hours(1));
    let changed = user.patch(&at, json!({"name": "Second"})).await;
    assert_eq!(changed.body["name"], "Second");
    assert_eq!(changed.body["createdAt"], made.body["createdAt"]);
    assert_ne!(changed.body["updatedAt"], made.body["updatedAt"]);
    assert_eq!(user.get(&at).await.body, changed.body);

    assert_eq!(user.delete(&at).await.status, 204);
    assert_eq!(user.get(&at).await.error(), (404, "not_found"));
}

#[tokio::test]
async fn a_name_belongs_to_one_note_of_a_project() {
    let app = TestApp::new(super::router()).await;
    let (user, other) = (app.admin().await, app.admin().await);
    let first = user.post("/v1/notes", json!({"name": "a"})).await;
    let taken = user.post("/v1/notes", json!({"name": "a"})).await;
    assert_eq!(taken.error(), (409, "conflict"));
    assert_eq!(
        other.post("/v1/notes", json!({"name": "a"})).await.status,
        201
    );

    let second = user.post("/v1/notes", json!({"name": "b"})).await;
    let second = format!("/v1/notes/{}", second.id());
    let renamed = user.patch(&second, json!({"name": "a"})).await;
    assert_eq!(renamed.error(), (409, "conflict"));

    let first = format!("/v1/notes/{}", first.id());
    assert_eq!(user.patch(&first, json!({"name": "c"})).await.status, 200);
    assert_eq!(user.patch(&second, json!({"name": "a"})).await.status, 200);
    assert_eq!(user.delete(&first).await.status, 204);
    assert_eq!(
        user.post("/v1/notes", json!({"name": "c"})).await.status,
        201
    );
}

#[tokio::test]
async fn of_many_who_take_a_name_at_once_one_gets_it() {
    let app = TestApp::new(super::router()).await;
    let user = app.admin().await;
    let answers = user
        .post_at_once("/v1/notes", json!({"name": "a"}), 20)
        .await;
    let made = answers.iter().filter(|one| one.status == 201).count();
    let refused = answers
        .iter()
        .filter(|one| one.error() == (409, "conflict"));
    assert_eq!((made, refused.count()), (1, 19));
}

#[tokio::test]
async fn a_locked_note_stays_as_it_is() {
    let app = TestApp::new(super::router()).await;
    let admin = app.admin().await;
    let developer = app.with_role(Role::Developer, &admin).await;
    let note = developer.post("/v1/notes", json!({"name": "a"})).await;
    let at = format!("/v1/notes/{}", note.id());
    let lock = format!("{at}/lock");
    assert_eq!(
        developer.post(&lock, json!({})).await.error(),
        (403, "permission_denied")
    );
    assert_eq!(admin.post(&lock, json!({})).await.status, 200);
    let changed = developer.patch(&at, json!({"name": "b"})).await;
    assert_eq!(changed.error(), (409, "conflict"));
}

#[tokio::test]
async fn pages_show_every_note_once_with_the_newest_first() {
    let app = TestApp::new(super::router()).await;
    let user = app.admin().await;
    for name in ["1", "2", "3", "4", "5"] {
        user.post("/v1/notes", json!({ "name": name })).await;
    }
    let (mut seen, mut path) = (Vec::new(), "/v1/notes?limit=2".to_owned());
    loop {
        let page = user.get(&path).await;
        let notes = page.body["data"].as_array().unwrap();
        seen.extend(
            notes
                .iter()
                .map(|note| note["name"].as_str().unwrap().to_owned()),
        );
        let Some(cursor) = page.body["nextCursor"].as_str() else {
            break;
        };
        path = format!("/v1/notes?limit=2&cursor={cursor}");
    }
    assert_eq!(seen, ["5", "4", "3", "2", "1"]);

    let before = app.store_keys_read();
    user.get("/v1/notes?limit=2").await;
    // The API key, two notes, and the third that says there are more.
    assert_eq!(app.store_keys_read() - before, 4);
}

#[tokio::test]
async fn a_bad_request_names_what_is_wrong() {
    let app = TestApp::new(super::router()).await;
    let user = app.admin().await;
    let empty = user.post("/v1/notes", json!({"name": " "})).await;
    assert_eq!(
        (empty.error(), empty.bad_fields()),
        ((400, "invalid_request"), vec!["/name"])
    );
    for path in [
        "/v1/notes?limit=0",
        "/v1/notes?cursor=x",
        "/v1/notes?size=1",
        "/v1/notes/x",
    ] {
        assert_eq!(
            user.get(path).await.error(),
            (400, "invalid_request"),
            "{path}"
        );
    }
}
