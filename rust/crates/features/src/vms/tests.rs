use std::time::Duration;

use agent_protocol::agents_server::Agents as _;
use agent_protocol::{DesiredState, ObservedState, ObservedVm, VmState, WatchRequest};
use chrono::TimeDelta;
use futures_util::StreamExt as _;
use platform::testing::{TestApp, TestUser};
use platform::{ProjectId, Role, transact};
use serde_json::{Value, json};
use tokio::time::timeout;
use tonic::Request;
use uuid::Uuid;

use super::agents::Desk;
use super::types::Vm;
use crate::images::Image;

struct Atlas {
    app: TestApp,
    user: TestUser,
    image: Uuid,
}

impl Atlas {
    /// With an image of 3 GiB in the project of the user.
    async fn new() -> Self {
        let app = TestApp::new(crate::router()).await;
        let user = app.admin().await;
        let image = Self::add_image(&app, user.project()).await;
        Self { app, user, image }
    }

    async fn add_image(app: &TestApp, project: ProjectId) -> Uuid {
        let image = Image {
            id: Uuid::now_v7(),
            project,
            name: "Debian 13".to_owned(),
            disk_gib: 3,
            created_at: app.state.clock.now(),
        };
        transact!(app.state.store, async |tx| { tx.insert(&image).await }).unwrap();
        image.id
    }

    /// A body that is right, with some fields changed.
    fn wish(&self, changes: Value) -> Value {
        let mut wish = json!({
            "name": "web-01", "imageId": self.image, "cpus": 2, "memoryMib": 4096, "diskGib": 20,
            "userName": "raka", "password": "correct horse",
        });
        for (field, value) in changes.as_object().unwrap() {
            wish[field] = value.clone();
        }
        wish
    }

    async fn create(&self, name: &str) -> String {
        let made = self.user.post("/v1/vms", self.wish(json!({"name": name})));
        let made = made.await;
        assert_eq!(
            (made.status.as_u16(), &made.body["state"]),
            (201, &json!("creating"))
        );
        made.id().to_owned()
    }

    async fn state(&self, id: &str) -> Value {
        let one = self.user.get(&format!("/v1/vms/{id}")).await.body["state"].clone();
        let all = self.user.get("/v1/vms").await;
        let rows = all.body["data"].as_array().unwrap().iter();
        let row = rows.clone().find(|row| row["id"] == id).unwrap();
        assert_eq!(
            row["state"], one,
            "the list and the page say something else"
        );
        one
    }

    fn desk(&self) -> Desk {
        Desk {
            state: self.app.state.clone(),
        }
    }

    async fn report(&self, vms: &[(&str, u64, VmState)]) {
        let vms = vms.iter().map(|(id, generation, state)| ObservedVm {
            id: (*id).to_owned(),
            generation: *generation,
            state: (*state).into(),
        });
        let report = ObservedState { vms: vms.collect() };
        self.desk().report(Request::new(report)).await.unwrap();
    }

    fn wait(&self, seconds: i64) {
        self.app.state.clock.advance(TimeDelta::seconds(seconds));
    }
}

#[tokio::test]
async fn a_vm_is_made_and_shown_without_what_is_secret() {
    let atlas = Atlas::new().await;
    let made = atlas.user.post("/v1/vms", atlas.wish(json!({}))).await;
    assert_eq!(made.status, 201);
    let expected = json!({
        "id": made.id(), "name": "web-01", "state": "creating", "imageName": "Debian 13", "cpus": 2,
        "memoryMib": 4096, "diskGib": 20, "userName": "raka", "createdBy": "test",
        "createdAt": made.body["createdAt"],
    });
    assert_eq!(made.body, expected);
    let at = format!("/v1/vms/{}", made.id());
    assert_eq!(atlas.user.get(&at).await.body, expected);
}

#[tokio::test]
async fn every_field_that_is_wrong_is_named() {
    let atlas = Atlas::new().await;
    let bad = json!({
        "name": "Web 01", "imageId": Uuid::now_v7(), "cpus": 0, "memoryMib": 511, "diskGib": 0,
        "userName": "root", "password": "kopi123",
    });
    let refused = atlas.user.post("/v1/vms", atlas.wish(bad)).await;
    assert_eq!(refused.error(), (400, "invalid_request"));
    assert_eq!(
        refused.bad_fields(),
        [
            "/name",
            "/cpus",
            "/memoryMib",
            "/diskGib",
            "/imageId",
            "/userName",
            "/password"
        ]
    );
}

/// By field: values that are taken, and values that are not.
fn limits() -> Value {
    let long = |length: usize| "a".repeat(length);
    let accents = |length: usize| "é".repeat(length);
    json!({
        "name": [[long(63), "0", "a-1"], ["", long(64), "-a", "a-", "a_b", "é", "a\nb"]],
        "cpus": [[1, 256], [0, 257]],
        "memoryMib": [[512, 16_777_216], [511, 16_777_217]],
        // The image unpacks to 3 GiB.
        "diskGib": [[3, 16_384], [2, 16_385]],
        "userName": [["a", long(32), "a_1-"], ["", long(33), "1a", "-a", "Raka", "a:b", "sudo"]],
        "password": [["12345678", accents(128)], ["1234567", accents(129), "1234\n5678"]],
    })
}

#[tokio::test]
async fn the_limits_of_a_field_are_included() {
    let atlas = Atlas::new().await;
    let mut number = 0;
    for (field, values) in limits().as_object().unwrap() {
        for good in values[0].as_array().unwrap() {
            number += 1;
            let wish = atlas.wish(json!({"name": format!("vm-{number}"), field: good}));
            let answer = atlas.user.post("/v1/vms", wish).await;
            assert_eq!(answer.status, 201, "{field} {good}: {}", answer.body);
        }
        for bad in values[1].as_array().unwrap() {
            let answer = atlas.user.post("/v1/vms", atlas.wish(json!({field: bad})));
            assert_eq!(answer.await.bad_fields(), [format!("/{field}")], "{bad}");
        }
    }
}

#[tokio::test]
async fn a_name_is_free_or_a_conflict_and_a_viewer_makes_nothing() {
    let atlas = Atlas::new().await;
    atlas.create("web-01").await;
    let again = atlas.user.post("/v1/vms", atlas.wish(json!({}))).await;
    assert_eq!(again.error(), (409, "conflict"));
    let viewer = atlas.app.with_role(Role::Viewer, &atlas.user).await;
    let refused = viewer
        .post("/v1/vms", atlas.wish(json!({"name": "b"})))
        .await;
    assert_eq!(refused.error(), (403, "permission_denied"));
}

#[tokio::test]
async fn an_image_of_another_project_is_no_image() {
    let atlas = Atlas::new().await;
    let other = atlas.app.admin().await;
    let theirs = Atlas::add_image(&atlas.app, other.project()).await;
    let refused = atlas
        .user
        .post("/v1/vms", atlas.wish(json!({"imageId": theirs})))
        .await;
    assert_eq!(refused.bad_fields(), ["/imageId"]);
}

#[tokio::test]
async fn every_vm_of_a_large_report_is_kept() {
    let atlas = Atlas::new().await;
    let mut ids = Vec::new();
    for number in 0..40 {
        ids.push(atlas.create(&format!("web-{number}")).await);
    }
    let vms: Vec<_> = ids.iter().map(|id| (&**id, 1, VmState::Running)).collect();
    atlas.report(&vms).await;
    for id in &ids {
        assert_eq!(atlas.state(id).await, "running");
    }
}

#[tokio::test]
async fn the_state_is_what_the_agent_reports_for_as_long_as_it_reports() {
    let atlas = Atlas::new().await;
    let id = atlas.create("web-01").await;
    // Never reported is not the same as gone: nobody has begun with it.
    atlas.wait(3600);
    assert_eq!(atlas.state(&id).await, "creating");

    atlas.report(&[(&id, 1, VmState::Preparing)]).await;
    assert_eq!(atlas.state(&id).await, "creating");
    atlas.report(&[(&id, 1, VmState::Running)]).await;
    assert_eq!(atlas.state(&id).await, "running");
    // Another VM is reported and this one is not: that says nothing about this one.
    atlas
        .report(&[(&Uuid::now_v7().to_string(), 1, VmState::Stopped)])
        .await;
    assert_eq!(atlas.state(&id).await, "running");
    // About a generation that is not the one of now, or not a state.
    atlas.report(&[(&id, 2, VmState::Stopped)]).await;
    atlas
        .report(&[
            (&id, 1, VmState::Unspecified),
            ("no id", 1, VmState::Stopped),
        ])
        .await;
    assert_eq!(atlas.state(&id).await, "running");

    atlas.wait(30);
    // A test does not run in no time at all, so 30 seconds and a little have passed.
    assert_eq!(atlas.state(&id).await, "unknown");
    atlas.report(&[]).await;
    assert_eq!(atlas.state(&id).await, "running");
    atlas.wait(29);
    assert_eq!(atlas.state(&id).await, "running");
    atlas.report(&[(&id, 1, VmState::Stopped)]).await;
    assert_eq!(atlas.state(&id).await, "off");
}

#[tokio::test]
async fn the_agent_is_told_what_should_be_and_only_when_that_changes() {
    let atlas = Atlas::new().await;
    let first = atlas.create("first").await;
    let desk = atlas.desk();
    let mut states = desk
        .watch(Request::new(WatchRequest {}))
        .await
        .unwrap()
        .into_inner();
    let mut told = async |within: u64| {
        let next = timeout(Duration::from_secs(within), states.next()).await;
        next.ok().map(|state| state.unwrap().unwrap())
    };
    let ids = |state: Option<DesiredState>| -> Vec<String> {
        let mut ids: Vec<_> = state.unwrap().vms.into_iter().map(|vm| vm.id).collect();
        ids.sort_unstable();
        ids
    };
    let at_first = told(2).await.unwrap();
    let vm = &at_first.vms[0];
    assert_eq!(
        (&vm.id, vm.generation, vm.name.as_str()),
        (&first, 1, "first")
    );
    assert_eq!((vm.cpus, vm.memory_mib, vm.disk_gib), (2, 4096, 20));
    assert_eq!(
        (&vm.image_id, vm.user_name.as_str()),
        (&atlas.image.to_string(), "raka")
    );
    assert!(
        vm.password_hash.starts_with("$6$rounds=100000$"),
        "not a hash"
    );

    // What the agent itself reports is no news.
    atlas.report(&[(&first, 1, VmState::Running)]).await;
    assert!(told(1).await.is_none());
    // Of every project.
    let other = atlas.app.admin().await;
    let image = Atlas::add_image(&atlas.app, other.project()).await;
    let second = other
        .post("/v1/vms", atlas.wish(json!({"imageId": image})))
        .await;
    let mut both = [first, second.id().to_owned()];
    both.sort_unstable();
    assert_eq!(ids(told(2).await), both);
}

/// The same password twice gives two hashes, or one look at the store shows who has the same.
#[tokio::test]
async fn a_hash_is_one_that_linux_reads_and_has_its_own_salt() {
    let secret = || platform::Secret::new("correct horse".to_owned());
    let one = super::password::hash(secret()).await.unwrap();
    let two = super::password::hash(secret()).await.unwrap();
    assert_ne!(one, two);
    let parts: Vec<&str> = one.split('$').collect();
    assert_eq!((parts.len(), parts[1], parts[2]), (5, "6", "rounds=100000"));
    assert_eq!((parts[3].len(), parts[4].len()), (16, 86), "{one}");
}

/// Records that are stored stay there when Atlas is updated. A new field needs `#[serde(default)]`; do not
/// change this text to make the test pass.
#[test]
fn a_vm_that_was_stored_by_the_first_version_can_be_read() {
    let stored = r#"{"id":"01a2c9cf-1bda-7458-824b-777f174c31d7","project":"01a2c9cf-0000-7458-824b-777f174c31d7",
        "name":"web-01","image_id":"01a2c9cf-1111-7458-824b-777f174c31d7","image_name":"Debian 13","cpus":2,
        "memory_mib":4096,"disk_gib":20,"user_name":"raka","password_hash":"$6$a$b","generation":1,
        "observed":"running","created_by":"Raka","created_at":"2026-12-31T08:30:00.000Z"}"#;
    assert!(serde_json::from_str::<Vm>(stored).is_ok());
}
