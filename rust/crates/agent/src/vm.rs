//! What a `DesiredVm` from `atlasd` becomes after it is checked again, and the files of a VM.
//!
//! The guest is hostile and QEMU may be taken over. QEMU's process can write in the VM's folder
//! (it has this agent's group), so nothing here follows a symbolic link in that folder, and the
//! what is only the agent's is kept next to it, where the VM's unit cannot see it
//! (`atlas-vm@.service` shows QEMU only its own folder): `vms/<id>.started`, the generation that
//! was started, and `vms/<id>.<file>.part`, a file that is still being made.

use std::collections::BTreeMap;
use std::fs;
use std::io::Read as _;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};

use agent_protocol::DesiredVm;
use uuid::Uuid;

use crate::converge::Facts;
use crate::qemu;

/// A desired VM whose every field passed the checks of [`validate`].
#[derive(Clone)]
pub(crate) struct VmSpec {
    pub(crate) id: Uuid,
    pub(crate) generation: u64,
    pub(crate) name: String,
    pub(crate) cpus: u32,
    pub(crate) memory_mib: u64,
    pub(crate) disk_gib: u64,
    pub(crate) image_id: Uuid,
    pub(crate) user_name: String,
    pub(crate) password_hash: String,
}

/// Checks every value of a `DesiredVm` again before it is used. On failure the name of the field
/// is returned; the hash is never part of a log line or an error.
pub(crate) fn validate(vm: &DesiredVm) -> Result<VmSpec, &'static str> {
    let id = match Uuid::parse_str(&vm.id) {
        Ok(id) => id,
        Err(_) => return Err("id"),
    };
    let image_id = match Uuid::parse_str(&vm.image_id) {
        Ok(image_id) => image_id,
        Err(_) => return Err("image_id"),
    };
    if !valid_name(&vm.name) {
        return Err("name");
    }
    if !valid_user_name(&vm.user_name) {
        return Err("user_name");
    }
    if !valid_password_hash(&vm.password_hash) {
        return Err("password_hash");
    }
    if !(1..=256).contains(&vm.cpus) {
        return Err("cpus");
    }
    if !(512..=16_777_216).contains(&vm.memory_mib) {
        return Err("memory_mib");
    }
    if !(1..=16_384).contains(&vm.disk_gib) {
        return Err("disk_gib");
    }
    Ok(VmSpec {
        id,
        generation: vm.generation,
        name: vm.name.clone(),
        cpus: vm.cpus,
        memory_mib: vm.memory_mib,
        disk_gib: vm.disk_gib,
        image_id,
        user_name: vm.user_name.clone(),
        password_hash: vm.password_hash.clone(),
    })
}

/// The VMs of one desired state that pass. One that does not is logged with its id and the name
/// of the field, and skipped; the others go on. An id sent twice keeps the larger generation.
pub(crate) fn validate_all(vms: &[DesiredVm]) -> Vec<VmSpec> {
    let mut by_id: BTreeMap<Uuid, VmSpec> = BTreeMap::new();
    for vm in vms {
        match validate(vm) {
            Ok(spec) => {
                let keep = by_id
                    .get(&spec.id)
                    .is_none_or(|existing| spec.generation >= existing.generation);
                if keep {
                    by_id.insert(spec.id, spec);
                }
            }
            Err(field) => {
                tracing::warn!(vm_id = %vm.id, field, "desired VM rejected");
            }
        }
    }
    by_id.into_values().collect()
}

fn valid_name(name: &str) -> bool {
    let len = name.len();
    (1..=63).contains(&len)
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !name.starts_with('-')
        && !name.ends_with('-')
}

fn valid_user_name(user_name: &str) -> bool {
    let len = user_name.len();
    (1..=32).contains(&len)
        && user_name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_lowercase())
        && user_name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

fn valid_password_hash(hash: &str) -> bool {
    hash.starts_with("$6$")
        && hash
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '$' | '.' | '/' | '='))
}

pub(crate) fn vm_dir(data: &Path, id: Uuid) -> PathBuf {
    data.join("vms").join(id.to_string())
}

pub(crate) fn image_path(data: &Path, image_id: Uuid) -> PathBuf {
    data.join("images").join(image_id.to_string())
}

/// Outside the VM's folder, so QEMU cannot change it: see the module comment.
pub(crate) fn started_path(data: &Path, id: Uuid) -> PathBuf {
    data.join("vms").join(format!("{id}.started"))
}

fn is_regular_file(path: &Path) -> bool {
    match fs::symlink_metadata(path) {
        Ok(metadata) => metadata.file_type().is_file() && metadata.len() > 0,
        Err(_) => false,
    }
}

/// What is there for one VM, without trusting the folder's contents: a symbolic link is not a
/// result, and `qemu.args` counts only when it is exactly what this agent would write. While the
/// VM is on, QEMU could swap a file between two looks at it, so its folder is not looked at.
pub(crate) fn observe(data: &Path, vm: &VmSpec, unit_active: bool, qmp_running: bool) -> Facts {
    let dir = vm_dir(data, vm.id);
    let can_look = !unit_active && fs::symlink_metadata(&dir).is_ok_and(|found| found.is_dir());
    Facts {
        has_disk: can_look && is_regular_file(&dir.join("disk.raw")),
        has_seed: can_look && is_regular_file(&dir.join("seed.iso")),
        has_args: can_look && args_are_current(&dir.join("qemu.args"), vm),
        started: read_started(data, vm.id),
        unit_active,
        qmp_running,
    }
}

fn args_are_current(path: &Path, vm: &VmSpec) -> bool {
    if !is_regular_file(path) {
        return false;
    }
    let Ok(file) = fs::File::open(path) else {
        return false;
    };
    let mut content = Vec::new();
    let expected = qemu::args(vm);
    let read = file
        .take(u64::try_from(expected.len()).unwrap_or(0) + 1)
        .read_to_end(&mut content);
    read.is_ok() && content == expected.as_bytes()
}

pub(crate) fn read_started(data: &Path, id: Uuid) -> Option<u64> {
    let path = started_path(data, id);
    if !is_regular_file(&path) {
        return None;
    }
    let text = fs::read_to_string(&path).ok()?;
    text.trim().parse().ok()
}

pub(crate) fn write_started(data: &Path, id: Uuid, generation: u64) -> Result<(), String> {
    let content = format!("{generation}\n");
    let part = part_path(data, id, "started");
    write_atomic(&part, &started_path(data, id), content.as_bytes())
}

/// The ids of the VM folders that are there, in canonical form. Files (the `.started` records)
/// and anything that is not a real folder are not VMs.
pub(crate) fn vm_folders(data: &Path) -> Vec<Uuid> {
    let Ok(entries) = fs::read_dir(data.join("vms")) else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    for entry in entries.flatten() {
        let is_dir = entry
            .path()
            .symlink_metadata()
            .is_ok_and(|metadata| metadata.is_dir());
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_dir
            && let Ok(id) = Uuid::parse_str(&name)
            && id.to_string() == name
        {
            ids.push(id);
        }
    }
    ids
}

/// Makes the VM's folder (mode 0770) if it is not there, and puts the mode right if it is. A
/// symbolic link in its place is an error: it would point the agent's writes outside the folder.
pub(crate) fn ensure_folder(data: &Path, id: Uuid) -> Result<PathBuf, String> {
    fs::create_dir_all(data.join("vms")).map_err(|error| format!("vms folder: {error}"))?;
    let dir = vm_dir(data, id);
    let mode = fs::Permissions::from_mode(0o770);
    match fs::symlink_metadata(&dir) {
        Ok(metadata) if metadata.is_dir() => {
            fs::set_permissions(&dir, mode).map_err(|error| format!("vm folder {id}: {error}"))?;
            Ok(dir)
        }
        Ok(_) => Err(format!("vm folder {id} is not a folder")),
        Err(_) => {
            let mut builder = fs::DirBuilder::new();
            builder.mode(0o770);
            builder
                .create(&dir)
                .map_err(|error| format!("vm folder {id}: {error}"))?;
            fs::set_permissions(&dir, mode).map_err(|error| format!("vm folder {id}: {error}"))?;
            Ok(dir)
        }
    }
}

/// Removes a `<name>.part` of an earlier pass, whatever it is: a symbolic link is unlinked
/// itself, never followed.
pub(crate) fn remove_part(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            fs::remove_file(path).map_err(|error| format!("remove {}: {error}", path.display()))
        }
        Ok(_) => {
            fs::remove_dir_all(path).map_err(|error| format!("remove {}: {error}", path.display()))
        }
        Err(_) => Ok(()),
    }
}

/// Where a file of a VM is made before it is moved to its place, complete.
pub(crate) fn part_path(data: &Path, id: Uuid, file: &str) -> PathBuf {
    data.join("vms").join(format!("{id}.{file}.part"))
}

pub(crate) fn write_args(data: &Path, vm: &VmSpec) -> Result<(), String> {
    let part = part_path(data, vm.id, "qemu.args");
    let path = ensure_folder(data, vm.id)?.join("qemu.args");
    write_atomic(&part, &path, qemu::args(vm).as_bytes())
}

fn write_atomic(part: &Path, path: &Path, content: &[u8]) -> Result<(), String> {
    remove_part(part)?;
    fs::write(part, content).map_err(|error| format!("write {}: {error}", part.display()))?;
    finish_part(part, path)
}

/// Moves a finished part to its place, once it is really on the disk: after a power cut the file
/// is either not there or complete. A symbolic link in its place is replaced and not followed.
pub(crate) fn finish_part(part: &Path, path: &Path) -> Result<(), String> {
    let finish = || {
        fs::set_permissions(part, fs::Permissions::from_mode(0o660))?;
        fs::File::open(part)?.sync_all()?;
        fs::rename(part, path)?;
        path.parent()
            .map_or(Ok(()), |folder| fs::File::open(folder)?.sync_all())
    };
    finish().map_err(|error| format!("finish {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{self, TempDir};
    use std::os::unix::fs::MetadataExt as _;

    const ID: &str = "11111111-1111-1111-1111-111111111111";

    fn desired() -> DesiredVm {
        DesiredVm {
            cpus: 2,
            memory_mib: 1024,
            disk_gib: 3,
            ..test_support::desired_vm()
        }
    }

    fn spec() -> VmSpec {
        validate(&desired()).unwrap()
    }

    #[test]
    fn a_good_vm_passes_and_an_uppercase_id_is_canonicalised() {
        let mut vm = desired();
        vm.id = ID.to_uppercase();
        let checked = validate(&vm).unwrap();
        assert_eq!(checked.id.to_string(), ID);
    }

    #[test]
    fn each_bad_field_is_named() {
        let cases: Vec<(DesiredVm, &str)> = {
            let mut bad_id = desired();
            bad_id.id = "not-a-uuid".to_owned();
            let mut bad_image = desired();
            bad_image.image_id = "../etc/passwd".to_owned();
            let mut bad_name = desired();
            bad_name.name = "-bad name".to_owned();
            let mut bad_user = desired();
            bad_user.user_name = "1root".to_owned();
            let mut bad_hash = desired();
            bad_hash.password_hash = "$1$salt$hash".to_owned();
            let mut bad_cpus = desired();
            bad_cpus.cpus = 0;
            let mut bad_memory = desired();
            bad_memory.memory_mib = 511;
            let mut bad_disk = desired();
            bad_disk.disk_gib = 16_385;
            vec![
                (bad_id, "id"),
                (bad_image, "image_id"),
                (bad_name, "name"),
                (bad_user, "user_name"),
                (bad_hash, "password_hash"),
                (bad_cpus, "cpus"),
                (bad_memory, "memory_mib"),
                (bad_disk, "disk_gib"),
            ]
        };
        for (vm, field) in cases {
            assert_eq!(validate(&vm).err(), Some(field));
        }
    }

    #[test]
    fn names_and_users_at_the_edges() {
        let mut vm = desired();
        vm.name = "a".repeat(63);
        assert!(validate(&vm).is_ok());
        vm.name = "a".repeat(64);
        assert_eq!(validate(&vm).err(), Some("name"));
        vm.name = "trailing-".to_owned();
        assert_eq!(validate(&vm).err(), Some("name"));
        vm.name = "has_underscore".to_owned();
        assert_eq!(validate(&vm).err(), Some("name"));
        let mut vm = desired();
        vm.user_name = "a".repeat(32);
        assert!(validate(&vm).is_ok());
        vm.user_name = "a".repeat(33);
        assert_eq!(validate(&vm).err(), Some("user_name"));
        vm.user_name = "_raka".to_owned();
        assert_eq!(validate(&vm).err(), Some("user_name"));
    }

    #[test]
    fn the_hash_must_be_sha512_crypt_alphabet() {
        let mut vm = desired();
        vm.password_hash = "$6$rounds=5000$salt.Ab/c$hash".to_owned();
        assert!(validate(&vm).is_ok());
        for bad in [
            "$6$salt$ha\"sh",
            "$6$salt$ha sh",
            "$6$salt$ha\nsh",
            "6$salt$hash",
        ] {
            vm.password_hash = bad.to_owned();
            assert_eq!(validate(&vm).err(), Some("password_hash"), "{bad:?}");
        }
    }

    #[test]
    fn limits_are_inclusive() {
        let mut vm = desired();
        vm.cpus = 256;
        vm.memory_mib = 16_777_216;
        vm.disk_gib = 16_384;
        assert!(validate(&vm).is_ok());
        vm.cpus = 257;
        assert_eq!(validate(&vm).err(), Some("cpus"));
        let mut vm = desired();
        vm.memory_mib = 512;
        assert!(validate(&vm).is_ok());
    }

    #[test]
    fn a_bad_vm_does_not_stop_the_others_and_generation_wins() {
        let mut bad = desired();
        bad.id = "33333333-3333-3333-3333-333333333333".to_owned();
        bad.name = "Bad".to_owned();
        let mut newer = desired();
        newer.generation = 5;
        let checked = validate_all(&[bad, desired(), newer]);
        assert_eq!(checked.len(), 1);
        assert_eq!(checked[0].generation, 5);
    }

    #[test]
    fn started_lives_outside_the_folder_and_survives_a_link_there() {
        let data = TempDir::new("vm");
        let checked = spec();
        let dir = ensure_folder(data.path(), checked.id).unwrap();
        write_started(data.path(), checked.id, 7).unwrap();
        assert_eq!(read_started(data.path(), checked.id), Some(7));
        // A `started` file inside the folder, where QEMU could write it, is never read.
        fs::write(dir.join("started"), "99\n").unwrap();
        assert_eq!(read_started(data.path(), checked.id), Some(7));
        // A symbolic link where the record belongs is not followed and is replaced on write.
        let outside = data.path().join("outside");
        fs::write(&outside, "42\n").unwrap();
        let record = started_path(data.path(), checked.id);
        fs::remove_file(&record).unwrap();
        std::os::unix::fs::symlink(&outside, &record).unwrap();
        assert_eq!(read_started(data.path(), checked.id), None);
        write_started(data.path(), checked.id, 8).unwrap();
        assert_eq!(fs::read_to_string(&outside).unwrap(), "42\n");
        assert_eq!(read_started(data.path(), checked.id), Some(8));
    }

    #[test]
    fn a_symlinked_disk_is_not_a_result_and_a_link_is_replaced_not_followed() {
        let data = TempDir::new("vm-link");
        let checked = spec();
        let dir = ensure_folder(data.path(), checked.id).unwrap();
        let outside = data.path().join("outside");
        fs::write(&outside, b"keep me").unwrap();
        std::os::unix::fs::symlink(&outside, dir.join("disk.raw")).unwrap();
        let facts = observe(data.path(), &checked, false, false);
        assert!(!facts.has_disk);
        let part = part_path(data.path(), checked.id, "disk.raw");
        write_atomic(&part, &dir.join("disk.raw"), b"real disk").unwrap();
        assert_eq!(fs::read(&outside).unwrap(), b"keep me");
        assert!(observe(data.path(), &checked, false, false).has_disk);
    }

    #[test]
    fn tampered_args_do_not_count_as_current() {
        let data = TempDir::new("vm-args");
        let checked = spec();
        let dir = ensure_folder(data.path(), checked.id).unwrap();
        write_args(data.path(), &checked).unwrap();
        assert!(observe(data.path(), &checked, false, false).has_args);
        fs::write(dir.join("qemu.args"), "-drive if=none\n").unwrap();
        assert!(!observe(data.path(), &checked, false, false).has_args);
        // A pipe that nobody writes into would hold up the agent for ever.
        assert!(!observe(data.path(), &checked, true, true).has_args);
    }

    #[test]
    fn nothing_is_made_where_qemu_could_reach_it() {
        let data = TempDir::new("vm-part");
        let id = spec().id;
        let part = part_path(data.path(), id, "disk.raw");
        assert!(!part.starts_with(vm_dir(data.path(), id)));
        assert!(part.starts_with(data.path().join("vms")));
    }

    #[test]
    fn folders_are_found_by_canonical_id_only() {
        let data = TempDir::new("vm-folders");
        let checked = spec();
        ensure_folder(data.path(), checked.id).unwrap();
        write_started(data.path(), checked.id, 1).unwrap();
        fs::create_dir(data.path().join("vms/not-a-vm")).unwrap();
        let other = data.path().join("vms/44444444-4444-4444-4444-444444444444");
        fs::create_dir(&other).unwrap();
        let mut found = vm_folders(data.path());
        found.sort();
        // The `.started` file next to it is not a folder.
        assert_eq!(
            found,
            vec![
                checked.id,
                Uuid::parse_str("44444444-4444-4444-4444-444444444444").unwrap()
            ]
        );
    }

    #[test]
    fn folder_modes_are_0770_and_files_0660() {
        let data = TempDir::new("vm-mode");
        let checked = spec();
        let dir = ensure_folder(data.path(), checked.id).unwrap();
        assert_eq!(fs::metadata(&dir).unwrap().mode() & 0o777, 0o770);
        let file = dir.join("disk.raw");
        write_atomic(&part_path(data.path(), checked.id, "disk.raw"), &file, b"x").unwrap();
        assert_eq!(fs::metadata(&file).unwrap().mode() & 0o777, 0o660);
    }
}
