//! Makes `disk.raw` from the image `atlasd` put in the data folder: a raw file with holes,
//! resized to the VM's disk, made as `disk.raw.part` and renamed into place.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use crate::Programs;
use crate::systemd;
use crate::vm::{self, VmSpec};

pub(crate) async fn make(programs: &Programs, data: &Path, vm: &VmSpec) -> Result<(), String> {
    let image = vm::image_path(data, vm.image_id);
    let image_is_real = fs::symlink_metadata(&image)
        .is_ok_and(|metadata| metadata.is_file() && !metadata.file_type().is_symlink());
    if !image_is_real {
        return Err(format!("image {} is not a regular file", vm.image_id));
    }
    let dir = vm::ensure_folder(data, vm.id)?;
    let part = vm::part_path(&dir.join("disk.raw"));
    vm::remove_part(&part)?;
    let built = build(programs, vm, &image, &part).await;
    if let Err(error) = &built {
        crate::best_effort(vm::remove_part(&part));
        return Err(error.clone());
    }
    fs::set_permissions(&part, fs::Permissions::from_mode(0o660))
        .map_err(|error| format!("{}: {error}", part.display()))?;
    fs::rename(&part, dir.join("disk.raw"))
        .map_err(|error| format!("rename {}: {error}", part.display()))
}

async fn build(programs: &Programs, vm: &VmSpec, image: &Path, part: &Path) -> Result<(), String> {
    systemd::run(
        &programs.qemu_img,
        &[
            "convert",
            "-f",
            "qcow2",
            "-O",
            "raw",
            &image.to_string_lossy(),
            &part.to_string_lossy(),
        ],
    )
    .await?;
    let size = format!("{}G", vm.disk_gib);
    systemd::run(
        &programs.qemu_img,
        &["resize", "-q", "-f", "raw", &part.to_string_lossy(), &size],
    )
    .await
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{self, TempDir};
    use agent_protocol::DesiredVm;
    use std::os::unix::fs::MetadataExt as _;

    fn vm() -> VmSpec {
        vm::validate(&DesiredVm {
            id: "11111111-1111-1111-1111-111111111111".to_owned(),
            generation: 1,
            name: "vm-one".to_owned(),
            cpus: 1,
            memory_mib: 512,
            disk_gib: 3,
            image_id: "22222222-2222-2222-2222-222222222222".to_owned(),
            user_name: "raka".to_owned(),
            password_hash: "$6$salt$hash".to_owned(),
        })
        .unwrap()
    }

    fn data_with_image() -> (TempDir, VmSpec) {
        let data = TempDir::new("disk");
        let checked = vm();
        fs::create_dir_all(data.path().join("images")).unwrap();
        fs::write(vm::image_path(data.path(), checked.image_id), b"qcow2").unwrap();
        (data, checked)
    }

    fn fake_qemu_img(dir: &TempDir, fail_convert: bool) -> String {
        let fail = if fail_convert { "exit 2\n" } else { "" };
        let script = test_support::write_script(
            dir.path(),
            "qemu-img",
            &format!(
                "#!/bin/sh\nprintf '%s\\n' \"$@\" >> '{}'\n{fail}\n\
                 if [ \"$1\" = convert ]; then for last; do :; done; touch \"$last\"; fi\n",
                dir.path().join("calls.log").display()
            ),
        );
        script.to_string_lossy().into_owned()
    }

    #[tokio::test]
    async fn a_disk_is_converted_resized_and_renamed() {
        let (data, checked) = data_with_image();
        let tools = TempDir::new("disk-tools");
        let programs = Programs {
            qemu_img: fake_qemu_img(&tools, false),
            ..Programs::default()
        };
        make(&programs, data.path(), &checked).await.unwrap();
        let dir = vm::vm_dir(data.path(), checked.id);
        assert!(dir.join("disk.raw").exists());
        assert!(!vm::part_path(&dir.join("disk.raw")).exists());
        let calls = fs::read_to_string(tools.path().join("calls.log")).unwrap();
        assert!(calls.contains("convert\n-f\nqcow2\n-O\nraw\n"), "{calls}");
        assert!(calls.contains("resize\n-q\n-f\nraw\n"), "{calls}");
        assert!(calls.contains("3G"), "{calls}");
        assert_eq!(
            fs::metadata(dir.join("disk.raw")).unwrap().mode() & 0o777,
            0o660
        );
    }

    #[tokio::test]
    async fn a_part_from_before_is_made_again() {
        let (data, checked) = data_with_image();
        let tools = TempDir::new("disk-tools2");
        let programs = Programs {
            qemu_img: fake_qemu_img(&tools, false),
            ..Programs::default()
        };
        let dir = vm::ensure_folder(data.path(), checked.id).unwrap();
        fs::write(vm::part_path(&dir.join("disk.raw")), b"half made").unwrap();
        make(&programs, data.path(), &checked).await.unwrap();
        assert!(dir.join("disk.raw").exists());
    }

    #[tokio::test]
    async fn a_failed_convert_leaves_no_disk_and_no_part() {
        let (data, checked) = data_with_image();
        let tools = TempDir::new("disk-tools3");
        let programs = Programs {
            qemu_img: fake_qemu_img(&tools, true),
            ..Programs::default()
        };
        let error = make(&programs, data.path(), &checked).await.unwrap_err();
        assert!(error.contains("qemu-img"), "{error}");
        let dir = vm::vm_dir(data.path(), checked.id);
        assert!(!dir.join("disk.raw").exists());
        assert!(!vm::part_path(&dir.join("disk.raw")).exists());
    }

    #[tokio::test]
    async fn a_missing_image_is_an_error_before_qemu_img_runs() {
        let data = TempDir::new("disk-no-image");
        let checked = vm();
        let error = make(&Programs::default(), data.path(), &checked)
            .await
            .unwrap_err();
        assert!(error.contains("image"), "{error}");
    }
}
