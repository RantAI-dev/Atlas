//! What only a whole server shows: `atlasd`, the agent, systemd and QEMU together. `scripts/check.sh --part server`
//! starts one with `scripts/dev-server.sh` and gives its address in `ATLAS_SERVER`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::disallowed_methods,
    reason = "test code outside a #[test] function; a test has no Config"
)]

use std::process::{Command, Output};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

struct Server {
    address: String,
    key: String,
}

/// `scripts/dev-server.sh <args>`, on the server that is there.
fn dev_server(args: &[&str]) -> Output {
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../scripts/dev-server.sh"
    );
    Command::new(script).args(args).output().unwrap()
}

/// What a command on the server prints. It must succeed.
fn run(args: &[&str]) -> String {
    let output = dev_server(&[&["run"], args].concat());
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{args:?}: {said}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

impl Server {
    fn new() -> Self {
        let address =
            std::env::var("ATLAS_SERVER").expect("run this with scripts/check.sh --part server");
        let made = dev_server(&["atlasd", "key", "developer", "test"]);
        assert!(made.status.success(), "{made:?}");
        let key = String::from_utf8(made.stdout).unwrap().trim().to_owned();
        Self { address, key }
    }

    /// The status and the text of an answer.
    fn send(&self, method: &str, path: &str, body: Option<&Value>) -> (u16, String) {
        let url = format!("{}{path}", self.address);
        let key = format!("Authorization: Bearer {}", self.key);
        let mut curl = Command::new("curl");
        curl.args([
            "--silent",
            "--max-time",
            "10",
            "--write-out",
            "\n%{http_code}",
        ]);
        curl.args(["--request", method, "--header", &key, &url]);
        if let Some(body) = body {
            curl.args(["--header", "Content-Type: application/json"]);
            curl.args(["--data", &body.to_string()]);
        }
        let text = String::from_utf8(curl.output().unwrap().stdout).unwrap();
        let (body, status) = text.rsplit_once('\n').unwrap();
        (status.parse().unwrap(), body.to_owned())
    }

    fn get(&self, path: &str) -> Value {
        let (status, body) = self.send("GET", path, None);
        assert_eq!(status, 200, "{path}: {body}");
        serde_json::from_str(&body).unwrap()
    }

    /// The body of a create that is right.
    fn wish(&self, name: &str, password: &str) -> Value {
        let images = self.get("/v1/images");
        let image = images["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|image| image["name"] == "Debian 13")
            .expect("the server has the image Debian 13");
        json!({
            "name": name, "imageId": image["id"], "cpus": 1, "memoryMib": 512, "diskGib": 3,
            "userName": "raka", "password": password,
        })
    }

    /// Makes a VM and gives its id. It may still be Creating.
    fn create(&self, name: &str, password: &str) -> String {
        let (status, body) = self.send("POST", "/v1/vms", Some(&self.wish(name, password)));
        assert_eq!(status, 201, "{body}");
        let vm: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(vm["state"], "creating", "{body}");
        vm["id"].as_str().unwrap().to_owned()
    }

    fn state(&self, id: &str) -> String {
        let vm = self.get(&format!("/v1/vms/{id}"));
        vm["state"].as_str().unwrap().to_owned()
    }

    fn wait_for(&self, id: &str, state: &str, at_most: Duration) {
        let start = Instant::now();
        while self.state(id) != state {
            let waited = start.elapsed();
            assert!(
                waited < at_most,
                "{id} is {} and not {state} after {waited:?}",
                self.state(id)
            );
            sleep(Duration::from_millis(200));
        }
    }
}

fn unit(id: &str) -> String {
    format!("atlas-vm@{id}.service")
}

/// The process of a VM, or "0" when it has none.
fn process(id: &str) -> String {
    run(&[
        "systemctl",
        "show",
        "--property=MainPID",
        "--value",
        &unit(id),
    ])
}

/// The files on the server that contain this text, also the ones of running programs.
fn files_with(text: &str) -> String {
    let places = "/var/lib/atlas /var/lib/etcd /var/lib/private /var/log /var/tmp /etc /run /tmp";
    let search = format!(
        "grep --recursive --files-with-matches --text --fixed-strings --devices=skip \
           --regexp='{text}' {places} 2>/dev/null; \
         grep --files-with-matches --text --fixed-strings --regexp='{text}' /proc/[0-9]*/environ \
           /proc/[0-9]*/cmdline 2>/dev/null | grep --invert-match \"/$$/\"; \
         journalctl --no-pager --all --output=export | grep --text --fixed-strings --quiet --regexp='{text}' \
           && echo journal; true"
    );
    // The shell and this grep have the text in their own command lines, so it goes in through a file.
    let found = run(&["sh", "-c", &search]);
    let own = |line: &&str| !line.starts_with("/proc/") || !is_search(line);
    found.lines().filter(own).collect::<Vec<_>>().join("\n")
}

/// Whether this `/proc/<pid>/cmdline` was the search itself, which has ended by now.
fn is_search(file: &str) -> bool {
    let here = dev_server(&["run", "test", "-e", file]);
    !here.status.success()
}

#[test]
fn run_a_vm_e21_the_password_is_nowhere_and_its_hash_is_stored() {
    let server = Server::new();
    let password = "Kuda-Baterai-Staples-7431";
    let id = server.create("secret-01", password);
    // Also in a request that is refused, and in one that is not JSON.
    let (status, refused) = server.send(
        "POST",
        "/v1/vms",
        Some(&server.wish("Not A Name", password)),
    );
    assert_eq!(status, 400, "{refused}");
    let (status, not_an_object) = server.send("POST", "/v1/vms", Some(&json!(password)));
    assert_eq!(status, 400, "{not_an_object}");
    server.wait_for(&id, "running", Duration::from_secs(60));

    for answer in [
        refused,
        not_an_object,
        server.send("GET", "/v1/vms", None).1,
        server.send("GET", &format!("/v1/vms/{id}"), None).1,
    ] {
        assert!(!answer.contains(password), "{answer}");
        assert!(!answer.contains("$6$"), "an answer has the hash: {answer}");
    }
    assert_eq!(files_with(password), "", "these files have the password");
    // The same search finds the hash, so it would have found the password.
    let with_hash = files_with("$6$");
    assert!(with_hash.contains(&id), "{with_hash}");
    assert!(with_hash.contains("/etcd/"), "{with_hash}");
}

#[test]
fn run_a_vm_e39_vms_run_on_while_atlas_is_away_and_their_state_is_right_after() {
    let server = Server::new();
    let (stays, ends) = (
        server.create("stays-on", "a password 1"),
        server.create("ends-meanwhile", "a password 2"),
    );
    server.wait_for(&stays, "running", Duration::from_secs(60));
    server.wait_for(&ends, "running", Duration::from_secs(60));
    let before = process(&stays);
    assert_ne!(before, "0");

    // Killed first, as in a crash, and kept away.
    run(&[
        "systemctl",
        "kill",
        "--signal=KILL",
        "atlasd",
        "atlas-agent",
    ]);
    run(&["systemctl", "stop", "atlasd", "atlas-agent"]);
    run(&["systemctl", "kill", "--signal=KILL", &unit(&ends)]);
    sleep(Duration::from_secs(2));
    assert_eq!(process(&stays), before, "the VM ended with Atlas");

    run(&["systemctl", "start", "atlasd", "atlas-agent"]);
    let back = Instant::now();
    while server.send("GET", "/ready", None).0 != 200 {
        assert!(
            back.elapsed() < Duration::from_secs(15),
            "Atlas is not back"
        );
        sleep(Duration::from_millis(100));
    }
    let left = || Duration::from_secs(30).saturating_sub(back.elapsed());
    server.wait_for(&ends, "off", left());
    server.wait_for(&stays, "running", left());
    assert_eq!(process(&stays), before, "the VM was started again");
    // A VM that ended by itself stays off.
    sleep(Duration::from_secs(12));
    assert_eq!(server.state(&ends), "off");
    assert_eq!(process(&ends), "0");
}
