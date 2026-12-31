use std::fs;
use std::path::{Path, PathBuf};

use platform::testing::TestApp;
use platform::{ProjectId, built_in_project};
use uuid::Uuid;

use super::{Image, add_image};

/// The first 104 bytes of a qcow2 of version 3 with a disk of `size` bytes, changed at some places.
fn header(size: u64, changes: &[(usize, &[u8])]) -> Vec<u8> {
    let mut bytes = vec![0_u8; 104];
    let fixed: [(usize, &[u8]); 3] = [
        (0, b"QFI\xfb"),
        (4, &3_u32.to_be_bytes()),
        (24, &size.to_be_bytes()),
    ];
    for (at, value) in fixed.iter().chain(changes) {
        bytes[*at..at + value.len()].copy_from_slice(value);
    }
    bytes
}

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("atlas-images-{}", Uuid::now_v7()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn file(&self, bytes: &[u8]) -> PathBuf {
        let file = self.0.join("source");
        fs::write(&file, bytes).unwrap();
        file
    }

    fn kept(&self) -> PathBuf {
        let kept = self.0.join("kept");
        fs::create_dir_all(&kept).unwrap();
        kept
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn files_in(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).unwrap();
    entries
        .map(|one| one.unwrap().file_name().into_string().unwrap())
        .collect()
}

async fn images(app: &TestApp, project: ProjectId) -> Vec<String> {
    let all = app.state.store.every::<Image>().await.unwrap();
    all.iter()
        .filter(|one| one.project == project)
        .map(|one| format!("{} {}", one.name, one.disk_gib))
        .collect()
}

#[tokio::test]
async fn an_image_is_copied_and_its_disk_is_rounded_up_to_whole_gib() {
    let (app, folder) = (TestApp::new(super::router()).await, Folder::new());
    let project = built_in_project(&app.state).await.unwrap();
    let source = folder.file(&header((3 << 30) + 1, &[]));
    let id = add_image(&app.state, project, " Debian 13 ", &source, &folder.kept()).await;
    let id = id.unwrap().to_string();
    assert_eq!(files_in(&folder.kept()), [id.as_str()]);
    let copy = fs::read(folder.kept().join(id)).unwrap();
    assert_eq!(copy, fs::read(source).unwrap());
    assert_eq!(images(&app, project).await, ["Debian 13 4"]);
}

#[tokio::test]
async fn a_file_that_a_vm_may_not_start_from_leaves_nothing() {
    let (app, folder) = (TestApp::new(super::router()).await, Folder::new());
    let project = built_in_project(&app.state).await.unwrap();
    let one: &[u8] = &1_u64.to_be_bytes();
    for (bytes, why) in [
        (b"QFI\xfb".to_vec(), "not a qcow2"),
        (vec![0; 4096], "not a qcow2"),
        (header(1 << 30, &[(4, &4_u32.to_be_bytes())]), "not a qcow2"),
        (header(1 << 30, &[(8, one)]), "another file"),
        (
            header(1 << 30, &[(72, &4_u64.to_be_bytes())]),
            "another file",
        ),
        (header(1 << 30, &[(32, &2_u32.to_be_bytes())]), "encrypted"),
        (header(0, &[]), "empty"),
        (header((16 << 40) + 1, &[]), "larger than 16 TiB"),
    ] {
        let source = folder.file(&bytes);
        let refused = add_image(&app.state, project, "bad", &source, &folder.kept()).await;
        let said = refused.unwrap_err();
        assert!(said.contains(why), "{said}, and not {why}");
        assert_eq!(files_in(&folder.kept()), [""; 0], "{why}");
    }
    let missing = folder.0.join("missing");
    let refused = add_image(&app.state, project, "bad", &missing, &folder.kept()).await;
    assert!(refused.unwrap_err().contains("missing"));
    assert_eq!(images(&app, project).await, [""; 0]);
}

#[tokio::test]
async fn a_name_that_is_taken_leaves_no_second_file() {
    let (app, folder) = (TestApp::new(super::router()).await, Folder::new());
    let project = built_in_project(&app.state).await.unwrap();
    let source = folder.file(&header(1 << 30, &[]));
    for is_first in [true, false] {
        let added = add_image(&app.state, project, "Debian 13", &source, &folder.kept()).await;
        assert_eq!(added.is_ok(), is_first, "{added:?}");
        assert_eq!(files_in(&folder.kept()).len(), 1);
    }
}
