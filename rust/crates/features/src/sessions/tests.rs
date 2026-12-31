use chrono::TimeDelta;
use platform::testing::{TestApp, TestResponse};
use platform::{Role, SESSION_SECONDS, Secret, add_account, built_in_project};
use serde_json::{Value, json};

const PASSWORD: &str = "kopi susu gula aren";
const FROM_ATLAS: (&str, &str) = ("sec-fetch-site", "same-origin");

/// With the account "Raka", a developer.
async fn atlas() -> TestApp {
    let app = TestApp::new(crate::router()).await;
    add(&app, "Raka", PASSWORD).await.unwrap();
    app
}

async fn add(app: &TestApp, name: &str, password: &str) -> platform::ApiResult<()> {
    let project = built_in_project(&app.state).await.unwrap();
    let password = Secret::new(password.to_owned());
    add_account(&app.state, project, Role::Developer, name, password).await
}

async fn sign_in(app: &TestApp, name: &str, password: &str) -> TestResponse {
    let body = json!({"name": name, "password": password});
    app.stranger().post("/v1/session", body).await
}

fn set_cookie(answer: &TestResponse) -> &str {
    answer.headers["set-cookie"].to_str().unwrap()
}

/// What the browser sends from then on.
async fn cookie(app: &TestApp) -> String {
    let answer = sign_in(app, "raka", PASSWORD).await;
    set_cookie(&answer).split(';').next().unwrap().to_owned()
}

async fn who(app: &TestApp, cookie: &str) -> TestResponse {
    let headers = [("cookie", cookie)];
    app.stranger()
        .send_with("GET", "/v1/session", None, &headers)
        .await
}

#[tokio::test]
async fn signing_in_gives_a_cookie_that_the_page_cannot_read() {
    let app = atlas().await;
    let answer = sign_in(&app, " RAKA ", PASSWORD).await;
    assert_eq!(answer.status, 201);
    assert_eq!(answer.body, json!({"name": "Raka", "role": "developer"}));
    let (cookie, rest) = set_cookie(&answer).split_once(';').unwrap();
    assert_eq!(
        rest,
        " Path=/; Max-Age=43200; HttpOnly; Secure; SameSite=Strict"
    );
    let secret = cookie.strip_prefix("__Host-atlas_session=").unwrap();
    assert_eq!(secret.len(), 64);
    // Among the cookies of others.
    let among = format!("theme=dark; {cookie}; x=y");
    assert_eq!(who(&app, &among).await.body, answer.body);
}

#[tokio::test]
async fn a_wrong_account_and_a_wrong_password_get_the_same_answer() {
    let app = atlas().await;
    let no_account = sign_in(&app, "nobody", PASSWORD).await;
    let no_password = sign_in(&app, "raka", "kopi susu gula arem").await;
    for answer in [&no_account, &no_password] {
        assert_eq!(answer.error(), (401, "unauthenticated"));
        assert!(!answer.headers.contains_key("set-cookie"));
    }
    let message = |answer: &TestResponse| answer.body["error"]["message"].clone();
    assert_eq!(message(&no_account), message(&no_password));
    let too_long = sign_in(&app, "raka", &"x".repeat(129)).await;
    assert_eq!(too_long.bad_fields(), ["/password"]);
}

#[tokio::test]
async fn a_session_ends_after_12_hours() {
    let app = atlas().await;
    let cookie = cookie(&app).await;
    app.state
        .clock
        .advance(TimeDelta::seconds(SESSION_SECONDS - 60));
    assert_eq!(who(&app, &cookie).await.status, 200);
    app.state.clock.advance(TimeDelta::seconds(60));
    assert_eq!(who(&app, &cookie).await.error(), (401, "unauthenticated"));
}

#[tokio::test]
async fn after_signing_out_a_copy_of_the_cookie_is_worth_nothing() {
    let app = atlas().await;
    let (cookie, other) = (cookie(&app).await, cookie(&app).await);
    let headers = [("cookie", cookie.as_str()), FROM_ATLAS];
    let out = app.stranger();
    let out = out.send_with("DELETE", "/v1/session", None, &headers).await;
    assert_eq!(out.status, 204);
    assert!(set_cookie(&out).starts_with("__Host-atlas_session=; Path=/; Max-Age=0;"));
    assert_eq!(who(&app, &cookie).await.error(), (401, "unauthenticated"));
    // Somewhere else the same person stays signed in.
    assert_eq!(who(&app, &other).await.status, 200);
}

#[tokio::test]
async fn a_page_of_somebody_else_changes_nothing_with_the_cookie() {
    let app = atlas().await;
    let cookie = cookie(&app).await;
    let create = async |from: Option<&str>| {
        let mut headers = vec![("cookie", cookie.as_str())];
        headers.extend(from.map(|from| ("sec-fetch-site", from)));
        let stranger = app.stranger();
        let answer = stranger.send_with("POST", "/v1/vms", Some(Value::Null), &headers);
        answer.await.error().0
    };
    for from in [None, Some("cross-site"), Some("same-site"), Some("none")] {
        assert_eq!(create(from).await, 403, "{from:?}");
    }
    // Past that check, the body is what is wrong.
    assert_eq!(create(Some("same-origin")).await, 400);
}

#[tokio::test]
async fn an_account_has_one_name_and_a_long_password() {
    let app = atlas().await;
    let code = |result: platform::ApiResult<()>| result.unwrap_err().code().as_str();
    assert_eq!(code(add(&app, "raka", PASSWORD).await), "conflict");
    for (name, password) in [("", PASSWORD), ("a\nb", PASSWORD), ("Sari", "elevenchars")] {
        assert_eq!(code(add(&app, name, password).await), "invalid_request");
    }
    // The refused one did not change the password of the first.
    assert_eq!(sign_in(&app, "raka", PASSWORD).await.status, 201);
}
