use std::fs::{self, File};
use std::io;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;

use platform::{AppState, ErrorCode, ProjectId, transact};
use uuid::Uuid;

use super::Image;
use super::qcow2::disk_size;

/// Copies a qcow2 file to the folder of the images and adds it to the project, or says why not. After a
/// failure nothing is left of it.
pub async fn add_image(
    state: &AppState,
    project: ProjectId,
    name: &str,
    file: &Path,
    folder: &Path,
) -> Result<Uuid, String> {
    if !(1..=60).contains(&name.trim().chars().count()) {
        return Err("use a name of 1 to 60 characters".to_owned());
    }
    let id = Uuid::now_v7();
    let (kept, copy) = (
        folder.join(id.to_string()),
        folder.join(format!("{id}.part")),
    );
    remove_interrupted(folder);
    let (from, to) = (file.to_owned(), copy.clone());
    let copied = tokio::task::spawn_blocking(move || copy_and_check(&from, &to)).await;
    let (bytes, _lock) = match copied.map_err(|error| error.to_string()).flatten() {
        Ok(copied) => copied,
        Err(why) => return Err(without(&copy, why)),
    };
    if let Err(error) = fs::rename(&copy, &kept) {
        return Err(without(&copy, error.to_string()));
    }
    let image = Image {
        id,
        project,
        name: name.trim().to_owned(),
        disk_gib: bytes.div_ceil(1 << 30),
        created_at: state.clock.now(),
    };
    let Err(error) = transact!(state.store, async |tx| { tx.insert(&image).await }) else {
        return Ok(id);
    };
    let why = match error.code() {
        // It may have been stored, and an image without its file is worse than a file too many.
        ErrorCode::Timeout => {
            let file = kept.display();
            return Err(format!(
                "the store took too long. If the image is not in the list, remove {file}"
            ));
        }
        ErrorCode::Conflict => format!("there is an image with the name {} already", image.name),
        code => format!("the store does not take it: {}", code.as_str()),
    };
    Err(without(&kept, why))
}

/// Removes the file, and gives the reason with what went wrong at that.
fn without(file: &Path, why: String) -> String {
    match fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            format!("{why}. {} could not be removed: {error}", file.display())
        }
        _ => why,
    }
}

/// Removes the copies that were not finished: Ctrl-C, a crash, a power cut. One that is being made is locked.
fn remove_interrupted(folder: &Path) {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    for file in files.map(|file| file.path()) {
        let is_part = file
            .extension()
            .is_some_and(|extension| extension == "part");
        let Some(part) = is_part.then(|| File::open(&file).ok()).flatten() else {
            continue;
        };
        // Locked until it is gone, or somebody could begin with it in between.
        if part.try_lock().is_ok() {
            // What cannot be removed now is tried again by the next image.
            fs::remove_file(&file).ok();
        }
    }
}

fn new_locked(path: &Path) -> io::Result<File> {
    loop {
        let mut options = File::options();
        let file = options.create_new(true).read(true).write(true).open(path)?;
        file.lock()?;
        // Before the lock, somebody else may have taken it for one that was interrupted, and removed it.
        if file.metadata()?.nlink() > 0 {
            return Ok(file);
        }
    }
}

/// The copy is what is checked, so that nobody changes the file in between. It stays locked as long as the file
/// that is given back is open.
fn copy_and_check(from: &Path, to: &Path) -> Result<(u64, File), String> {
    let explain = |path: &Path, error: io::Error| format!("{}: {error}", path.display());
    let mut source = File::open(from).map_err(|error| explain(from, error))?;
    let mut copy = new_locked(to).map_err(|error| explain(to, error))?;
    io::copy(&mut source, &mut copy).map_err(|error| explain(to, error))?;
    copy.sync_all().map_err(|error| explain(to, error))?;
    let size = disk_size(&copy).map_err(|why| format!("{}: {why}", from.display()))?;
    Ok((size, copy))
}
