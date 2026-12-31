use std::fs;
use std::path::{Path, PathBuf};

use platform::testing::TestApp;
use platform::{ProjectId, built_in_project};
use uuid::Uuid;

use super::qcow2::disk_size;
use super::{Image, add_image};

const CLUSTER: usize = 1 << 16;

/// An empty qcow2 of version 3 with a disk of `size` bytes, changed at some places: the header, the table that
/// counts references, the first table and one second table, each in a cluster of 64 KiB, and one of data.
fn qcow2(size: u64, changes: &[(usize, &[u8])]) -> Vec<u8> {
    let mut bytes = vec![0_u8; 5 * CLUSTER];
    let fixed: [(usize, &[u8]); 8] = [
        (0, b"QFI\xfb"),
        (4, &3_u32.to_be_bytes()),
        (20, &16_u32.to_be_bytes()),
        (24, &size.to_be_bytes()),
        (36, &8192_u32.to_be_bytes()),
        (40, &at_cluster(2)),
        (48, &at_cluster(1)),
        (56, &1_u32.to_be_bytes()),
    ];
    for (at, value) in fixed.iter().chain(changes) {
        bytes[*at..at + value.len()].copy_from_slice(value);
    }
    bytes
}

fn at_cluster(number: usize) -> [u8; 8] {
    ((number * CLUSTER) as u64).to_be_bytes()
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
    let source = folder.file(&qcow2((3 << 30) + 1, &[]));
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
        (qcow2(1 << 30, &[(4, &4_u32.to_be_bytes())]), "not a qcow2"),
        (qcow2(1 << 30, &[(8, one)]), "another file"),
        (
            qcow2(1 << 30, &[(72, &4_u64.to_be_bytes())]),
            "another file",
        ),
        (qcow2(1 << 30, &[(32, &2_u32.to_be_bytes())]), "encrypted"),
        (qcow2(0, &[]), "empty"),
        (qcow2((16 << 40) + 1, &[]), "larger than 16 TiB"),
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

/// What is wrong with a qcow2 of 1 GiB in which these places are changed and the end is cut off.
fn wrong_with(cut: usize, changes: &[(usize, &[u8])]) -> Option<&'static str> {
    let mut bytes = qcow2(1 << 30, changes);
    bytes.truncate(bytes.len() - cut);
    let folder = Folder::new();
    disk_size(&fs::File::open(folder.file(&bytes)).unwrap()).err()
}

#[test]
fn a_qcow2_with_a_part_missing_is_refused() {
    let (first, second) = (2 * CLUSTER, 3 * CLUSTER);
    let table = (first, &at_cluster(3)[..]);
    let compressed = |start: u64, more: u64| (1 << 62 | more << 54 | start).to_be_bytes();
    let near_the_end = (5 * CLUSTER - 700) as u64;
    for (cut, changes, is_whole) in [
        (0, vec![], true),
        // Only the header is there, or the first table ends too early.
        (5 * CLUSTER - 104, vec![], false),
        (3 * CLUSTER - 8, vec![], false),
        // A second table, and a cluster of data that it names.
        (0, vec![table], true),
        (CLUSTER + 512, vec![table], false),
        (0, vec![table, (second, &at_cluster(4))], true),
        (512, vec![table, (second, &at_cluster(4))], false),
        (0, vec![table, (second + 8, &at_cluster(5))], false),
        // Data that is compressed: the sector it starts in, and one more.
        (0, vec![table, (second, &compressed(near_the_end, 1))], true),
        (
            100,
            vec![table, (second, &compressed(near_the_end, 1))],
            true,
        ),
        (
            512,
            vec![table, (second, &compressed(near_the_end, 1))],
            false,
        ),
        (
            0,
            vec![table, (second, &compressed(near_the_end, 2))],
            false,
        ),
        // Places that no cluster starts at, or that are far too large.
        (0, vec![(first, &0x3_0200_u64.to_be_bytes())], false),
        (0, vec![(40, &u64::MAX.to_be_bytes())], false),
        (0, vec![(48, &[0xff; 12])], false),
        // Clusters of a size that qcow2 does not have, and a first table that is too short for the disk.
        (0, vec![(20, &8_u32.to_be_bytes())], false),
        (0, vec![(20, &u32::MAX.to_be_bytes())], false),
        (0, vec![(36, &1_u32.to_be_bytes())], false),
        // QEMU wrote down that it is damaged. Not closed properly is no problem.
        (0, vec![(72, &0b10_u64.to_be_bytes())], false),
        (0, vec![(72, &0b1001_u64.to_be_bytes())], true),
    ] {
        let wrong = wrong_with(cut, &changes);
        let expected = (!is_whole).then_some("it is damaged, or a part of it is missing");
        assert_eq!(wrong, expected, "{cut} {changes:?}");
    }
    let newer = wrong_with(0, &[(72, &0b1_0000_u64.to_be_bytes())]);
    assert!(newer.unwrap().contains("newer"), "{newer:?}");
}

#[tokio::test]
async fn a_name_that_is_taken_leaves_no_second_file() {
    let (app, folder) = (TestApp::new(super::router()).await, Folder::new());
    let project = built_in_project(&app.state).await.unwrap();
    let source = folder.file(&qcow2(1 << 30, &[]));
    for is_first in [true, false] {
        let added = add_image(&app.state, project, "Debian 13", &source, &folder.kept()).await;
        assert_eq!(added.is_ok(), is_first, "{added:?}");
        assert_eq!(files_in(&folder.kept()).len(), 1);
    }
}

#[tokio::test]
async fn a_copy_that_was_interrupted_is_removed_by_the_next_one() {
    let (app, folder) = (TestApp::new(super::router()).await, Folder::new());
    let project = built_in_project(&app.state).await.unwrap();
    let source = folder.file(&qcow2(1 << 30, &[]));
    let (left, busy) = (
        folder.kept().join("left.part"),
        folder.kept().join("busy.part"),
    );
    fs::write(&left, "half").unwrap();
    // Somebody else is copying this one right now.
    let other = fs::File::create(&busy).unwrap();
    other.lock().unwrap();
    let id = add_image(&app.state, project, "Debian 13", &source, &folder.kept()).await;
    let mut files = files_in(&folder.kept());
    files.sort();
    assert_eq!(files, [id.unwrap().to_string(), "busy.part".to_owned()]);
}
