//! Makes `seed.iso`, the disc that sets the VM up. `meta-data` and `user-data` are written with
//! JSON (which cloud-init reads as YAML) and never with string formatting, so a value cannot
//! add a line of its own. The folder that holds them is removed afterwards; only the ISO is
//! left, with mode 0660.

use std::fs;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::Path;

use serde_json::json;

use crate::Programs;
use crate::systemd;
use crate::vm::{self, VmSpec};

pub(crate) fn meta_data(vm: &VmSpec) -> String {
    let value = json!({
        "instance-id": vm.id.to_string(),
        "local-hostname": vm.name,
    });
    serde_json::to_string(&value).unwrap_or_else(|_| "{}".to_owned())
}

pub(crate) fn user_data(vm: &VmSpec) -> String {
    let value = json!({
        "hostname": vm.name,
        "ssh_pwauth": false,
        "users": [{
            "name": vm.user_name,
            "hashed_passwd": vm.password_hash,
            "lock_passwd": false,
            "shell": "/bin/bash",
            "groups": ["sudo"],
        }],
    });
    let json = serde_json::to_string(&value).unwrap_or_else(|_| "{}".to_owned());
    format!("#cloud-config\n{json}\n")
}

pub(crate) async fn make(programs: &Programs, data: &Path, vm: &VmSpec) -> Result<(), String> {
    let dir = vm::ensure_folder(data, vm.id)?;
    let folder = dir.join("seed.part");
    let part = vm::part_path(&dir.join("seed.iso"));
    vm::remove_part(&folder)?;
    vm::remove_part(&part)?;
    let built = build(programs, vm, &folder, &part).await;
    crate::best_effort(vm::remove_part(&folder));
    if let Err(error) = built {
        crate::best_effort(vm::remove_part(&part));
        return Err(error);
    }
    fs::set_permissions(&part, fs::Permissions::from_mode(0o660))
        .map_err(|error| format!("{}: {error}", part.display()))?;
    fs::rename(&part, dir.join("seed.iso"))
        .map_err(|error| format!("rename {}: {error}", part.display()))
}

async fn build(programs: &Programs, vm: &VmSpec, folder: &Path, part: &Path) -> Result<(), String> {
    let mut builder = fs::DirBuilder::new();
    builder.mode(0o770);
    builder
        .create(folder)
        .map_err(|error| format!("seed folder {}: {error}", folder.display()))?;
    write(&folder.join("meta-data"), &meta_data(vm))?;
    write(&folder.join("user-data"), &user_data(vm))?;
    systemd::run(
        &programs.xorriso,
        &[
            "-as",
            "mkisofs",
            "-quiet",
            "-V",
            "CIDATA",
            "-J",
            "-r",
            "-o",
            &part.to_string_lossy(),
            &folder.to_string_lossy(),
        ],
    )
    .await?;
    Ok(())
}

fn write(path: &Path, content: &str) -> Result<(), String> {
    fs::write(path, content).map_err(|error| format!("write {}: {error}", path.display()))?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o660))
        .map_err(|error| format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{self, TempDir};
    use serde_json::Value;
    use std::os::unix::fs::MetadataExt as _;

    fn vm_with(name: &str, user_name: &str, hash: &str) -> VmSpec {
        VmSpec {
            id: uuid::Uuid::parse_str("11111111-1111-1111-1111-111111111111").unwrap(),
            generation: 1,
            name: name.to_owned(),
            cpus: 1,
            memory_mib: 512,
            disk_gib: 1,
            image_id: uuid::Uuid::parse_str("22222222-2222-2222-2222-222222222222").unwrap(),
            user_name: user_name.to_owned(),
            password_hash: hash.to_owned(),
        }
    }

    fn plain() -> VmSpec {
        vm_with("vm-one", "raka", "$6$salt$hash")
    }

    #[test]
    fn meta_data_parses_back() {
        let parsed: Value = serde_json::from_str(&meta_data(&plain())).unwrap();
        assert_eq!(
            parsed["instance-id"],
            "11111111-1111-1111-1111-111111111111"
        );
        assert_eq!(parsed["local-hostname"], "vm-one");
    }

    #[test]
    fn user_data_parses_back() {
        let text = user_data(&plain());
        let (first, rest) = text.split_once('\n').unwrap();
        assert_eq!(first, "#cloud-config");
        let parsed: Value = serde_json::from_str(rest).unwrap();
        assert_eq!(parsed["hostname"], "vm-one");
        assert_eq!(parsed["ssh_pwauth"], false);
        let users = parsed["users"].as_array().unwrap();
        assert_eq!(users.len(), 1);
        assert_eq!(users[0]["name"], "raka");
        assert_eq!(users[0]["hashed_passwd"], "$6$salt$hash");
        assert_eq!(users[0]["lock_passwd"], false);
        assert_eq!(users[0]["shell"], "/bin/bash");
        assert_eq!(users[0]["groups"], json!(["sudo"]));
    }

    #[test]
    fn values_that_try_to_break_out_stay_one_json_string() {
        let hostile = vm_with(
            "a\\\"b\ninjected: yes",
            "root\" \nadmin: true",
            "$6$x$y\"\nhash: broken",
        );
        for text in [meta_data(&hostile), user_data(&hostile)] {
            let (_, rest) = text.split_once('\n').unwrap_or(("", &text));
            let parsed: Value = serde_json::from_str(rest).unwrap();
            assert!(parsed.is_object(), "{text}");
        }
        let parsed: Value = serde_json::from_str(meta_data(&hostile).as_str()).unwrap();
        assert_eq!(parsed["local-hostname"], "a\\\"b\ninjected: yes");
        let text = user_data(&hostile);
        let (_, rest) = text.split_once('\n').unwrap();
        let parsed: Value = serde_json::from_str(rest).unwrap();
        assert_eq!(parsed["users"][0]["name"], "root\" \nadmin: true");
        assert_eq!(
            parsed["users"][0]["hashed_passwd"],
            "$6$x$y\"\nhash: broken"
        );
    }

    #[tokio::test]
    async fn the_seed_is_made_through_a_part_and_the_folder_is_removed() {
        let data = TempDir::new("seed");
        let tools = TempDir::new("seed-tools");
        let script = test_support::write_script(
            tools.path(),
            "xorriso",
            &format!(
                "#!/bin/sh\nfor last; do :; done\nprev=\"\"\n\
                 for a in \"$@\"; do if [ \"$prev\" = -o ]; then out=\"$a\"; fi; prev=\"$a\"; done\n\
                 cp \"$last/user-data\" '{}'\ntouch \"$out\"\n",
                tools.path().join("user-data.seen").display()
            ),
        );
        let programs = Programs {
            xorriso: script.to_string_lossy().into_owned(),
            ..Programs::default()
        };
        make(&programs, data.path(), &plain()).await.unwrap();
        let dir = vm::vm_dir(data.path(), plain().id);
        assert!(dir.join("seed.iso").exists());
        assert!(!dir.join("seed.part").exists());
        assert!(!vm::part_path(&dir.join("seed.iso")).exists());
        let seen = fs::read_to_string(tools.path().join("user-data.seen")).unwrap();
        assert!(seen.starts_with("#cloud-config\n"), "{seen}");
        assert_eq!(
            fs::metadata(dir.join("seed.iso")).unwrap().mode() & 0o777,
            0o660
        );
    }
}
