//! Recovery for a process that exited between publishing and worker cleanup.
//! Never discover candidates by scanning a destination. The queue and a
//! locked, per-publication marker must agree on the work directory.
use super::*;
use std::{
    io::{self, Read, Seek, Write},
    path::Path,
};

const PREFIX: &str = ".ytmd-clean-v1-";
const LIMIT: u64 = 256 * 1024;

// Only present between committing the primary output and the terminal save.
// A legacy Active row, a filename alone or a work marker is not a receipt.
#[derive(Clone, serde::Serialize, Deserialize)]
pub(super) struct Receipt {
    size: u64,
    modified: SystemTime,
    at: u64,
}

impl Receipt {
    pub(super) fn capture(path: &Path) -> Option<Self> {
        let meta = path.symlink_metadata().ok()?;
        if !meta.is_file() || library::linked(&meta) || meta.len() == 0 {
            return None;
        }
        Some(Self {
            size: meta.len(),
            modified: meta.modified().ok()?,
            at: statistics::now(),
        })
    }
}

pub(super) fn reconcile(task: &mut Task) {
    let receipt = task.publication.take();
    if task.media.state != Status::Active {
        return;
    }
    task.media.state = Status::Paused;
    let Some(receipt) = receipt else { return };
    let media = &task.media;
    if media.completed == 1
        && media.file.as_ref().is_some_and(|p| media.files.contains(p))
        && output_metadata(task).is_some_and(|meta| {
            meta.len() == receipt.size && meta.modified().ok() == Some(receipt.modified)
        })
    {
        task.media.priority = false;
        task.finish_interrupted_publication(receipt.at);
    } else {
        // A replaced file must not be claimed by a subsequent attempt.
        task.media.completed = 0;
        task.media.file = None;
        task.media.files.clear();
        task.cleanup_marker = None;
    }
}

#[derive(serde::Serialize, Deserialize)]
struct Inventory {
    directory: String,
    files: Vec<(String, u64, SystemTime)>,
}

fn plain_dir(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|m| m.is_dir() && !library::linked(&m))
}

fn name(path: &Path) -> io::Result<String> {
    path.file_name()
        .and_then(|s| s.to_str())
        .map(str::to_owned)
        .ok_or_else(|| io::Error::other("Invalid work path"))
}

// The worker keeps the lease until cleanup. The OS releases it on exit.
pub(super) fn prepare(work: &Path) -> io::Result<tempfile::NamedTempFile> {
    if !plain_dir(work) {
        return Err(io::Error::other("Invalid work directory"));
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(work)? {
        let entry = entry?;
        let meta = entry.path().symlink_metadata()?;
        if meta.is_file() && !library::linked(&meta) {
            files.push((name(&entry.path())?, meta.len(), meta.modified()?));
        }
    }
    let data = serde_json::to_vec(&Inventory {
        directory: name(work)?,
        files,
    })?;
    let mut marker = tempfile::Builder::new()
        .prefix(PREFIX)
        .rand_bytes(20)
        .tempfile_in(work)?;
    marker.as_file().try_lock()?;
    marker.write_all(&data)?;
    Ok(marker)
}

// Use the locked inventory in both paths. Newly arrived files and replacements
// do not belong to this publication, even if the worker is still alive.
pub(super) fn finish(marker: tempfile::NamedTempFile) -> io::Result<()> {
    let (lease, path) = marker.keep()?;
    let work = path
        .parent()
        .ok_or_else(|| io::Error::other("Missing work directory"))?;
    if !plain_dir(work) {
        return Err(io::Error::other("Invalid work directory"));
    }
    remove_owned(work, &path, lease)
}

fn output_metadata(task: &Task) -> Option<fs::Metadata> {
    let work = &task.work;
    let media = &task.media;
    let output = Path::new(media.file.as_ref()?);
    let parent = output.parent()?;
    if !plain_dir(&media.destination)
        || parent == work
        || (parent != media.destination
            && (parent.parent() != Some(media.destination.as_path()) || !plain_dir(parent)))
    {
        return None;
    }
    let meta = output.symlink_metadata().ok()?;
    (meta.is_file() && !library::linked(&meta) && meta.len() > 0).then_some(meta)
}

fn clean(task: &Task, token: &str) -> io::Result<()> {
    let work = &task.work;
    let media = &task.media;
    if !token
        .strip_prefix(PREFIX)
        .is_some_and(|s| s.len() == 20 && s.bytes().all(|c| c.is_ascii_alphanumeric()))
        || !plain_dir(work)
        || output_metadata(task).is_none()
    {
        return Ok(());
    }
    let Some(output) = media.file.as_deref().map(Path::new) else {
        return Ok(());
    };
    let canonical = work.canonicalize()?;
    if output.canonicalize()?.starts_with(&canonical)
        || media.files.iter().any(|file| {
            Path::new(file)
                .canonicalize()
                .is_ok_and(|p| p.starts_with(&canonical))
        })
    {
        return Ok(());
    }
    let marker = work.join(token);
    let meta = marker.symlink_metadata()?;
    if !meta.is_file() || library::linked(&meta) || meta.len() > LIMIT {
        return Ok(());
    }
    let lease = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&marker)?;
    lease.try_lock()?;
    remove_owned(work, &marker, lease)
}

fn remove_owned(work: &Path, marker: &Path, mut lease: fs::File) -> io::Result<()> {
    lease.rewind()?;
    let mut data = Vec::new();
    (&mut lease).take(LIMIT + 1).read_to_end(&mut data)?;
    if data.len() > LIMIT as usize {
        return Err(io::Error::other("Oversized inventory"));
    }
    let inventory: Inventory = serde_json::from_slice(&data)?;
    if inventory.directory != name(work)? {
        return Err(io::Error::other("Different work directory"));
    }
    // Only use paths obtained from read_dir, never join names from JSON.
    // Leave new, modified, linked and nested entries alone.
    for entry in fs::read_dir(work)? {
        let path = entry?.path();
        if path == marker {
            continue;
        }
        let meta = path.symlink_metadata()?;
        if !meta.is_file() || library::linked(&meta) {
            continue;
        }
        if inventory
            .files
            .contains(&(name(&path)?, meta.len(), meta.modified()?))
        {
            fs::remove_file(path)?;
        }
    }
    drop(lease);
    fs::remove_file(marker)?;
    let _ = fs::remove_dir(work);
    Ok(())
}

pub(super) fn recover(tasks: &[Task]) {
    for task in tasks {
        let Some(token) = &task.cleanup_marker else {
            continue;
        };
        if task.media.state != Status::Done
            || task.media.completed == 0
            || task.media.request.private
            || task.running.is_some()
            || tasks.iter().any(|other| {
                !std::ptr::eq(task, other)
                    && (other.work.starts_with(&task.work)
                        || other.media.destination.starts_with(&task.work))
            })
        {
            continue;
        }
        // A busy file or another live instance leaves the marker for retry.
        let _ = clean(task, token);
    }
}
