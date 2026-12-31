//! Attacks every endpoint of an API description, so a new feature is tried the day it exists: without a
//! key, from another project, as a viewer, with an id nobody has, with bodies that do not fit, and with
//! more records than one. It knows nothing about what a feature does.

mod samples;

use std::collections::BTreeMap;

use serde_json::{Value, json};
use utoipa_axum::router::OpenApiRouter;

use self::samples::{Api, Made, NOBODY, Operation};
use super::{TestApp, TestResponse, TestUser};
use crate::{AppState, ProjectId, Role};

/// Signing in and out is for everybody, and makes no record. Its feature tests who may do it.
const SESSION: &str = "/v1/session";

/// Everything that is wrong with these endpoints, each with how to fix it. Empty: nothing was found.
pub async fn run(router: fn() -> OpenApiRouter<AppState>) -> Vec<String> {
    run_with(router, async |_, _| Vec::new()).await
}

/// The same, with records that no request can make: `given` makes them in the project it gets, and says
/// where they are, `("/v1/images", id)`.
pub async fn run_with(
    router: fn() -> OpenApiRouter<AppState>,
    given: impl AsyncFn(&AppState, ProjectId) -> Vec<(&'static str, String)>,
) -> Vec<String> {
    let api = Api::read(router());
    let app = TestApp::new(router()).await;
    let admin = app.admin().await;
    let mut problems = Vec::new();
    let mut made = Made::default();
    for (path, id) in given(&app.state, admin.project()).await {
        made.0.insert(path.to_owned(), id);
    }
    make_all(&api, &admin, &mut made, &mut problems).await;
    addresses(&api, &mut problems);
    strangers(&api, &app, &mut problems).await;
    viewers(&api, &app, &admin, &made, &mut problems).await;
    other_projects(&api, &app, &made, &mut problems).await;
    misfits(&api, &admin, &made, &mut problems).await;
    lists(&api, &app, &admin, &made, &mut problems).await;
    problems
}

/// Makes a record in every collection. One that refers to another waits for it in the next round.
async fn make_all(api: &Api, admin: &TestUser, made: &mut Made, problems: &mut Vec<String>) {
    let mut refused = BTreeMap::new();
    for _ in api.creating() {
        for operation in api.creating() {
            let path = &operation.path;
            if made.0.contains_key(path) {
                continue;
            }
            let answer = admin.send("POST", path, api.body(operation, 1, made)).await;
            if answer.status.is_success() && answer.body["id"].is_string() {
                refused.remove(path);
                made.0.insert(path.clone(), answer.id().to_owned());
            } else {
                refused.insert(path.clone(), answer.body.to_string());
            }
        }
    }
    problems.extend(refused.iter().map(|(path, why)| {
        format!("POST {path}: the sweep cannot make a record, so nothing about it is tried. Give the refused field an example that is valid: #[schema(example = \"…\")]. It said: {why}")
    }));
}

fn addresses(api: &Api, problems: &mut Vec<String>) {
    for Operation { method, path, .. } in &api.operations {
        if !path.starts_with("/v1/") {
            problems.push(format!("{method} {path} is not under /v1/."));
        }
    }
}

/// An answer can say no after the change was stored.
fn refused_without_a_trace(
    app: &TestApp,
    writes_before: usize,
    operation: &Operation,
    who: &str,
    problems: &mut Vec<String>,
) {
    if app.store_writes() > writes_before {
        let Operation { method, path, .. } = operation;
        problems.push(format!("{method} {path} writes to the store for {who}. Check who is calling before anything else."));
    }
}

async fn strangers(api: &Api, app: &TestApp, problems: &mut Vec<String>) {
    let (stranger, nothing) = (app.stranger(), Made::default());
    for operation in &api.operations {
        let Operation { method, path, .. } = operation;
        let (body, before) = (api.body(operation, 2, &nothing), app.store_writes());
        let answer = stranger.send(method, &operation.at(NOBODY), body).await;
        refused_without_a_trace(app, before, operation, "a caller without a key", problems);
        if answer.error() != (401, "unauthenticated") {
            problems.push(format!("{method} {path} answers {:?} to a caller without a key. It must be 401: take `caller: Caller`.", answer.error()));
        }
    }
}

async fn viewers(
    api: &Api,
    app: &TestApp,
    admin: &TestUser,
    made: &Made,
    problems: &mut Vec<String>,
) {
    let viewer = app.with_role(Role::Viewer, admin).await;
    let changes = |one: &&Operation| one.method != "GET" && one.path != SESSION;
    for operation in api.operations.iter().filter(changes) {
        let Operation { method, path, .. } = operation;
        let at = made
            .path_of(operation)
            .unwrap_or_else(|| operation.at(NOBODY));
        let before = app.store_writes();
        let answer = viewer.send(method, &at, api.body(operation, 3, made)).await;
        refused_without_a_trace(app, before, operation, "a viewer", problems);
        if answer.error() != (403, "permission_denied") {
            problems.push(format!("{method} {path} answers {:?} to a viewer, who only looks. It must be 403: begin with `caller.require(Role::Developer)?`, or Admin.", answer.error()));
        }
    }
}

async fn other_projects(api: &Api, app: &TestApp, made: &Made, problems: &mut Vec<String>) {
    let other = app.admin().await;
    for operation in api.on_a_record() {
        let Operation { method, path, .. } = operation;
        let unknown = operation.at(NOBODY);
        let theirs = made.path_of(operation).unwrap_or_else(|| unknown.clone());
        for (at, whose) in [(unknown, "no"), (theirs, "another project's")] {
            let before = app.store_writes();
            let answer = other.send(method, &at, api.body(operation, 2, made)).await;
            refused_without_a_trace(app, before, operation, "another project", problems);
            if answer.error() != (404, "not_found") {
                problems.push(format!("{method} {path} answers {:?} for {whose} record. It must be 404, or a caller learns or changes what is not theirs.", answer.error()));
            }
        }
    }
    for (path, id) in &made.0 {
        if other.get(path).await.body.to_string().contains(id.as_str()) {
            problems.push(format!("GET {path} shows a record of another project."));
        }
    }
}

const TOO_LONG: usize = 100_000;

fn values_that_do_not_fit() -> [(Value, &'static str); 6] {
    [
        (json!({}), "an object"),
        (json!("a\u{0}b"), "a NUL character"),
        (json!("x".repeat(TOO_LONG)), "100,000 characters"),
        (json!(i64::MAX), "the largest number"),
        (json!(-1), "a negative number"),
        (json!("../../etc/passwd"), "a path to another place"),
    ]
}

async fn misfits(api: &Api, admin: &TestUser, made: &Made, problems: &mut Vec<String>) {
    for operation in &api.operations {
        let Operation { method, path, .. } = operation;
        let Some(good) = api.body(operation, 2, made) else {
            continue;
        };
        let at = made.path_of(operation).unwrap_or_else(|| path.clone());
        for field in api.required(operation) {
            let mut without = good.clone();
            without.as_object_mut().map(|all| all.remove(field));
            let answer = admin.send(method, &at, Some(without)).await;
            if answer.error() != (400, "invalid_request") {
                problems.push(format!("{method} {path} without {field} answers {:?}. The description says it is required, so it must be 400. A field that may be null is Nullable, not Option.", answer.error()));
            }
        }
        let mut with_more = good.clone();
        with_more["notAField"] = json!(1);
        let answer = admin.send(method, &at, Some(with_more)).await;
        if answer.error() != (400, "invalid_request") {
            problems.push(format!("{method} {path} with a field it does not know answers {:?}. It must be 400, or a mistyped name is ignored: put #[serde(deny_unknown_fields)] on its type.", answer.error()));
        }
        let fields = good.as_object().into_iter().flatten();
        for field in fields.map(|(name, _)| name) {
            for (bad, what) in values_that_do_not_fit() {
                let mut with = good.clone();
                with[field] = bad;
                let status = admin.send(method, &at, Some(with)).await.status;
                if status.is_server_error() {
                    problems.push(format!("{method} {path} with {what} in {field} answers {status}. Check the field in types.rs, so it is a 400."));
                }
            }
        }
    }
}

async fn lists(
    api: &Api,
    app: &TestApp,
    admin: &TestUser,
    made: &Made,
    problems: &mut Vec<String>,
) {
    for operation in api.creating().filter(|one| made.0.contains_key(&one.path)) {
        let path = &operation.path;
        if !api.has("GET", path) {
            continue;
        }
        let (one, for_one) = counted(app, admin, path).await;
        for number in 4..7 {
            let body = api.body(operation, number, made);
            admin.send("POST", path, body).await;
        }
        let (more, for_more) = counted(app, admin, path).await;
        assert!(
            for_one > 0,
            "the sweep counts no requests to the store, so it proves nothing"
        );
        if for_more > for_one {
            problems.push(format!("GET {path} asks the store {for_one} times for one record and {for_more} times for more. Keep what a row shows in its own record, or read the others at once."));
        }
        let (first, for_few) = keys_for_one_row(app, admin, path).await;
        for number in 7..10 {
            let body = api.body(operation, number, made);
            admin.send("POST", path, body).await;
        }
        let (_, for_many) = keys_for_one_row(app, admin, path).await;
        if for_many > for_few {
            problems.push(format!("GET {path}?limit=1 reads more of the store when there are more records. Give the page to state.store.list, and take no rows out afterwards."));
        }
        let is_paged = length(&first) == Some(1);
        let has_more = length(&more).is_some_and(|length| length > 1);
        if one.status != 200 || !is_paged || has_more && first.body["nextCursor"].is_null() {
            problems.push(format!("GET {path} is not paged. Take PageQuery and return Page, or it reads every record a project ever made."));
        }
        if let Some(name) = snake_case_name(&more.body) {
            problems.push(format!("GET {path} returns the field {name}. Put #[serde(rename_all = \"camelCase\")] on its type."));
        }
    }
}

/// What a GET answers, and how often it asked the store.
async fn counted(app: &TestApp, user: &TestUser, path: &str) -> (TestResponse, usize) {
    let before = app.store_requests();
    let answer = user.get(path).await;
    (answer, app.store_requests() - before)
}

/// The first page of one row, and how many keys it took from the store.
async fn keys_for_one_row(app: &TestApp, user: &TestUser, path: &str) -> (TestResponse, usize) {
    let before = app.store_keys_read();
    let answer = user.get(&format!("{path}?limit=1")).await;
    (answer, app.store_keys_read() - before)
}

fn length(answer: &TestResponse) -> Option<usize> {
    answer.body["data"].as_array().map(Vec::len)
}

fn snake_case_name(value: &Value) -> Option<&str> {
    match value {
        Value::Array(all) => all.iter().find_map(snake_case_name),
        Value::Object(fields) => fields.iter().find_map(|(name, value)| {
            let is_wrong = name.contains('_');
            is_wrong
                .then_some(name.as_str())
                .or_else(|| snake_case_name(value))
        }),
        _ => None,
    }
}
