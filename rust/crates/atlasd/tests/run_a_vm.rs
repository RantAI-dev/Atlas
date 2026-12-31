//! What only a whole server shows: `atlasd`, the agent, systemd and QEMU together. `scripts/check.sh --part server`
//! starts one with `scripts/dev-server.sh` and gives its address in `ATLAS_SERVER`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::disallowed_methods,
    reason = "test code outside a #[test] function; a test has no Config"
)]

use std::io::Write as _;
use std::net::TcpStream;
use std::process::{Command, Output};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// One test at a time has the server: E39 takes Atlas away for a while.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

struct Server {
    address: String,
    key: String,
    _turn: MutexGuard<'static, ()>,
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
        let turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let address =
            std::env::var("ATLAS_SERVER").expect("run this with scripts/check.sh --part server");
        let made = dev_server(&["atlasd", "key", "developer", "test"]);
        assert!(made.status.success(), "{made:?}");
        let key = String::from_utf8(made.stdout).unwrap().trim().to_owned();
        Self {
            address,
            key,
            _turn: turn,
        }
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

    fn wait_until_ready(&self) {
        let start = Instant::now();
        while self.send("GET", "/ready", None).0 != 200 {
            let waited = start.elapsed();
            assert!(waited < Duration::from_secs(15), "Atlas is not back");
            sleep(Duration::from_millis(100));
        }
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

/// What the unit and the folder of a VM are called on the server: its id with the digits 0-9a-v.
fn short(id: &str) -> String {
    let number = u128::from_str_radix(&id.replace('-', ""), 16).unwrap();
    let digit = |place| u32::try_from(number >> (5 * place) & 31_u128).unwrap();
    let digits = (0..26).rev().map(digit);
    digits
        .map(|digit| char::from_digit(digit, 32).unwrap())
        .collect()
}

fn unit(id: &str) -> String {
    format!("atlas-vm@{}.service", short(id))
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

/// Runs this as somebody who broke out of QEMU: with the account of that process, and seeing what it sees.
fn succeeds_as(process: &str, command: &str) -> bool {
    let id = |kind| run(&["ps", "-o", kind, "-p", process]);
    let user = format!("--reuid={}", id("uid="));
    let groups = format!("--groups={}", id("supgid="));
    let group = format!("--regid={}", id("gid="));
    let enter = ["run", "nsenter", "--mount", "--ipc", "--target", process];
    let become_it = [
        "setpriv",
        &user,
        &group,
        &groups,
        "--inh-caps=-all",
        "--bounding-set=-all",
        "--no-new-privs",
    ];
    let args = [&enter[..], &become_it, &["sh", "-c", command]].concat();
    dev_server(&args).status.success()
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
    assert!(with_hash.contains(&short(&id)), "{with_hash}");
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
    server.wait_until_ready();
    let left = || Duration::from_secs(30).saturating_sub(back.elapsed());
    server.wait_for(&ends, "off", left());
    server.wait_for(&stays, "running", left());
    assert_eq!(process(&stays), before, "the VM was started again");
    // A VM that ended by itself stays off.
    sleep(Duration::from_secs(12));
    assert_eq!(server.state(&ends), "off");
    assert_eq!(process(&ends), "0");
}

#[test]
fn a_vm_that_was_broken_out_of_reaches_no_other_vm() {
    let server = Server::new();
    let (bad, other) = (
        server.create("broken-out", "a password 1"),
        server.create("next-to-it", "a password 2"),
    );
    server.wait_for(&bad, "running", Duration::from_secs(60));
    server.wait_for(&other, "running", Duration::from_secs(60));
    let (from, to) = (process(&bad), process(&other));

    let folder =
        |process: &str, id: &str| format!("/proc/{process}/root/var/lib/atlas/vms/{}", short(id));
    let (own, others) = (folder(&from, &bad), folder(&to, &other));
    // The first ones show that the same commands work where they may.
    for (command, may) in [
        (format!("head -c 1 {own}/disk.raw"), true),
        (format!("head -c 1 {others}/disk.raw"), false),
        (format!("head -c 1 {others}/seed.iso"), false),
        (format!(": >> {others}/disk.raw"), false),
        (format!("ls /var/lib/atlas/vms/{}", short(&bad)), true),
        (format!("ls /var/lib/atlas/vms/{}", short(&other)), false),
        (format!("kill -0 {from}"), true),
        (format!("kill -0 {to}"), false),
        (": > /tmp/a-file".to_owned(), true),
        (": > /dev/shm/a-file".to_owned(), false),
        ("ls /dev/mqueue".to_owned(), false),
    ] {
        assert_eq!(succeeds_as(&from, &command), may, "{command}");
    }
}

#[test]
fn a_request_that_never_ends_does_not_keep_atlas_from_stopping() {
    let server = Server::new();
    let address = server.address.strip_prefix("http://").unwrap();
    let mut half = TcpStream::connect(address).unwrap();
    let head = "POST /v1/session HTTP/1.1\r\nHost: atlas\r\nContent-Type: application/json\r\n";
    write!(half, "{head}Content-Length: 100\r\n\r\n{{").unwrap();
    let start = Instant::now();
    run(&["systemctl", "stop", "atlasd"]);
    let took = start.elapsed();
    let ended = run(&[
        "systemctl",
        "show",
        "--property=Result",
        "--value",
        "atlasd",
    ]);
    run(&["systemctl", "start", "atlasd"]);
    server.wait_until_ready();
    assert_eq!(ended, "success", "systemd had to kill it");
    // Less would mean that it was answered already, and nothing was tried.
    let expected = Duration::from_secs(4)..Duration::from_secs(8);
    assert!(expected.contains(&took), "{took:?}");
}
