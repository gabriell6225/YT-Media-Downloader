use super::*;
use std::{collections::HashSet, io, path::Path};

#[derive(Default, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Conflict {
    #[default]
    Ask,
    Skip,
    Copy,
}

#[derive(Default, Clone, Copy, Deserialize, serde::Serialize, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    #[default]
    Flat,
    Playlist,
    Artist,
    Album,
}

fn component(value: &str) -> String {
    safe_name(value, 60)
}
fn safe_name(value: &str, max: usize) -> String {
    let name: String = value
        .chars()
        .take(max)
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let name = name.trim_matches([' ', '.']);
    let base = name.split('.').next().unwrap_or("").trim().to_uppercase();
    if name.is_empty() {
        return "Outros".into();
    }
    if matches!(
        base.as_str(),
        "CON" | "NUL" | "AUX" | "PRN" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|prefix| {
        base.strip_prefix(prefix)
            .is_some_and(|v| v.chars().count() == 1 && "0123456789¹²³".contains(v))
    }) {
        return format!("_{name}");
    }
    name.to_string()
}
pub fn group_name(mode: Group, playlist: &str, data: &serde_json::Value) -> Option<String> {
    let field = |k: &str| data[k].as_str().filter(|s| !s.trim().is_empty());
    let value = match mode {
        Group::Flat => return None,
        Group::Playlist if playlist.trim().is_empty() => return None,
        Group::Playlist => playlist,
        Group::Artist => field("artist")
            .or_else(|| field("channel"))
            .or_else(|| field("uploader"))
            .unwrap_or("Artista desconhecido"),
        Group::Album => field("album").unwrap_or("Sem álbum"),
    };
    Some(component(value))
}

pub(super) fn linked(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        meta.is_symlink()
    }
}
fn child(root: &Path, name: &str) -> io::Result<PathBuf> {
    let dir = root.join(component(name));
    if let Err(e) = fs::create_dir(&dir) {
        if e.kind() != io::ErrorKind::AlreadyExists {
            return Err(e);
        }
    }
    let meta = dir.symlink_metadata()?;
    if !meta.is_dir() || linked(&meta) {
        return Err(io::Error::other("Subpasta inválida ou redirecionada."));
    }
    Ok(dir)
}

// Read each destination once per submission. Only inspect direct children for grouped libraries.
#[derive(Default)]
pub(super) struct Index(std::collections::HashMap<PathBuf, HashSet<String>>);
impl Index {
    pub(super) fn conflict(
        &mut self,
        r: &Request,
        root: &Path,
        tasks: &[Task],
        group: Group,
    ) -> bool {
        let Some((_, id)) = r.url.split_once("?v=") else {
            return false;
        };
        if tasks.iter().any(|t| {
            let m = &t.media;
            let other = &m.request;
            !t.removed
                && other.private == r.private
                && m.destination == root
                && other.url.split_once("?v=").is_some_and(|(_, x)| x == id)
                && other.format == r.format
                && other.quality == r.quality
                && other.selection == r.selection
                && other.clip == r.clip
                && (m.state != Status::Done
                    || m.file.as_ref().is_some_and(|f| Path::new(f).is_file()))
        }) {
            return true;
        }
        let names = self.0.entry(root.into()).or_insert_with(|| {
            let mut names = HashSet::new();
            let mut dirs = vec![root.to_owned()];
            if group != Group::Flat {
                for entry in fs::read_dir(root).into_iter().flatten().flatten() {
                    if !entry.file_name().to_string_lossy().starts_with('.')
                        && entry
                            .path()
                            .symlink_metadata()
                            .is_ok_and(|m| m.is_dir() && !linked(&m))
                    {
                        dirs.push(entry.path())
                    }
                }
            }
            for dir in dirs {
                for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
                    if !entry.file_type().is_ok_and(|t| t.is_file()) {
                        continue;
                    }
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let Some((stem, ext)) = name.rsplit_once('.') else {
                        continue;
                    };
                    let stem = stem
                        .rsplit_once(" (")
                        .filter(|(_, n)| {
                            n.strip_suffix(')')
                                .is_some_and(|s| s.parse::<u32>().is_ok())
                        })
                        .map_or(stem, |(s, _)| s);
                    if let Some((prefix, suffix)) = stem.rsplit_once(" [") {
                        if let Some((_, media)) = prefix.rsplit_once(" [") {
                            names.insert(format!("{media} [{suffix}.{}", ext.to_lowercase()));
                        }
                    }
                }
            }
            names
        });
        let exts: &[&str] = match r.format.as_str() {
            "AAC" => &["m4a", "aac"],
            "OGG Vorbis" => &["ogg"],
            "Original otimizado" | "Original" => &["webm", "m4a", "opus", "ogg", "mp3", "aac"],
            "MP4" => &["mp4"],
            "MKV" => &["mkv"],
            "WEBM" => &["webm"],
            "Opus" => &["opus"],
            _ => &["mp3"],
        };
        exts.iter()
            .any(|ext| names.contains(&format!("{id}] [{}].{ext}", r.label())))
    }
}

#[cfg(test)]
pub fn publish(
    root: &Path,
    work: &Path,
    file: &Path,
    group: Option<&str>,
    custom: Option<&str>,
) -> io::Result<PathBuf> {
    publish_guarded(
        root,
        work,
        file,
        group,
        custom,
        || Ok(()),
        |src, dst| fs::hard_link(src, dst),
        None,
    )
    .map(|(path, ())| path)
}

// NamedTempFile's destructor cannot run on process exit. Let Windows discard
// the staging file while the slow copy and sync run outside the writer lock.
#[cfg(windows)]
fn delete_on_close(file: &fs::File, delete: bool) -> io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        FileDispositionInfo, SetFileInformationByHandle, FILE_DISPOSITION_INFO,
    };
    let info = FILE_DISPOSITION_INFO { DeleteFile: delete };
    // SAFETY: the file owns the handle and the disposition buffer lives
    // through this synchronous call. Only the staging handle has DELETE access.
    let ok = unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfo,
            std::ptr::from_ref(&info).cast(),
            std::mem::size_of_val(&info) as u32,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn staging_file(dir: &Path) -> io::Result<tempfile::NamedTempFile> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::{
            Foundation::{GENERIC_READ, GENERIC_WRITE},
            Storage::FileSystem::DELETE,
        };
        let temp = tempfile::Builder::new().make_in(dir, |path| {
            fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .access_mode(GENERIC_READ | GENERIC_WRITE | DELETE)
                .open(path)
        })?;
        delete_on_close(temp.as_file(), true)?;
        Ok(temp)
    }
    #[cfg(not(windows))]
    tempfile::NamedTempFile::new_in(dir)
}

// Keep the commit guard until the caller has recorded the exact winning path.
// Large copies and sync_all must never hold the queue writer.
#[cfg_attr(test, allow(clippy::too_many_arguments))]
pub(super) fn publish_guarded<G>(
    root: &Path,
    work: &Path,
    file: &Path,
    group: Option<&str>,
    custom: Option<&str>,
    acquire: impl Fn() -> io::Result<G>,
    link: impl Fn(&Path, &Path) -> io::Result<()>,
    #[cfg(test)] hooks: Option<(&test_support::Hooks, u64)>,
) -> io::Result<(PathBuf, G)> {
    if file.parent() != Some(work) || !file.is_file() || linked(&file.symlink_metadata()?) {
        return Err(io::Error::other("Saída inesperada do yt-dlp."));
    }
    let dir = match group {
        Some(name) => child(root, name)?,
        None => root.into(),
    };
    let original = file.file_stem().unwrap().to_string_lossy();
    let stem = custom.unwrap_or(&original);
    let ext = file
        .extension()
        .ok_or(io::Error::other("Arquivo sem extensão."))?
        .to_string_lossy();
    let mut staged: Option<tempfile::NamedTempFile> = None;
    for i in 1..=9999 {
        let dest = dir.join(if i == 1 {
            format!("{stem}.{ext}")
        } else {
            format!("{stem} ({i}).{ext}")
        });
        if staged.is_none() {
            let guard = acquire()?;
            #[cfg(test)]
            let link = |src: &Path, dst: &Path| {
                if hooks.is_some_and(|(h, _)| h.force_copy.load(Ordering::Relaxed)) {
                    return Err(io::Error::other("simulated cross-volume copy"));
                }
                link(src, dst)
            };
            match link(file, &dest) {
                Ok(()) => return Ok((dest, guard)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(_) => {}
            }
            drop(guard);

            // FAT/exFAT and cross-volume copies: never expose a partial final
            // name. Recheck shutdown after copying and before the final rename.
            let mut input = fs::File::open(file)?;
            let mut temp = staging_file(&dir)?;
            #[cfg(test)]
            if let Some((h, id)) = hooks {
                use std::io::Read;
                io::copy(&mut input.by_ref().take(1024), temp.as_file_mut())?;
                h.reach(test_support::Point::Copying(id));
            }
            io::copy(&mut input, temp.as_file_mut())?;
            temp.as_file().sync_all()?;
            staged = Some(temp);
        }
        let guard = acquire()?;
        let temp = staged.take().unwrap();
        #[cfg(windows)]
        delete_on_close(temp.as_file(), false)?;
        match temp.persist_noclobber(&dest) {
            Ok(_) => return Ok((dest, guard)),
            Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => {
                #[cfg(windows)]
                delete_on_close(e.file.as_file(), true)?;
                staged = Some(e.file);
            }
            Err(e) => return Err(e.error),
        }
    }
    Err(io::Error::other("Muitas cópias com o mesmo nome."))
}

const FIELDS: [&str; 7] = [
    "{id}",
    "{taxa}",
    "{resolucao}",
    "{titulo}",
    "{artista}",
    "{album}",
    "{posicao}",
];
pub(super) fn valid_pattern(pattern: &str) -> bool {
    if pattern.is_empty() {
        return true;
    }
    let rest = FIELDS
        .iter()
        .fold(pattern.to_owned(), |s, f| s.replace(f, ""));
    pattern.len() <= 512
        && pattern != rest
        && !rest
            .chars()
            .any(|c| c.is_control() || r#"{}<>:"/\|?*"#.contains(c))
}
pub(super) fn filename(pattern: &str, position: usize, data: &serde_json::Value) -> Option<String> {
    if pattern.is_empty() || !valid_pattern(pattern) {
        return None;
    }
    let field = |k: &str| data[k].as_str().map(str::trim).filter(|v| !v.is_empty());
    let number = format!("{position:02}");
    let values = [
        field("id").unwrap_or(""),
        field("rate").unwrap_or(""),
        field("resolution").unwrap_or(""),
        field("title").unwrap_or("Sem título"),
        field("artist")
            .or_else(|| field("channel"))
            .or_else(|| field("uploader"))
            .unwrap_or("Artista desconhecido"),
        field("album").unwrap_or("Sem álbum"),
        &number,
    ];
    let mut out = String::new();
    let mut rest = pattern;
    while let Some((literal, key)) = rest.split_once('{') {
        out.push_str(literal);
        let (key, suffix) = key.split_once('}')?;
        out.push_str(values[FIELDS.iter().position(|f| &f[1..f.len() - 1] == key)?]);
        rest = suffix;
    }
    out.push_str(rest);
    Some(safe_name(&out, 100))
}

// Clean audio filenames omit the source ID. Keep an independent local index
// across history clears and verify the file still exists before prompting.
#[derive(Default, Clone, serde::Serialize, Deserialize)]
pub(super) struct AudioIndex(pub(super) std::collections::BTreeMap<String, Vec<PathBuf>>);
impl AudioIndex {
    fn key(request: &Request) -> String {
        format!(
            "{}|{}|{}",
            request
                .url
                .split_once("?v=")
                .map_or(request.url.as_str(), |(_, id)| id),
            request.format,
            request.label()
        )
    }
    pub(super) fn conflict(&self, r: &Request, root: &Path) -> bool {
        r.audio()
            && !r.private
            && self
                .0
                .get(&Self::key(r))
                .is_some_and(|paths| paths.iter().any(|p| p.starts_with(root) && p.is_file()))
    }
}
impl Queue {
    pub(super) fn audio_index(&self) -> AudioIndex {
        self.store
            .as_ref()
            .and_then(|p| fs::read(p.with_file_name("audio-index.json")).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_else(|| self.audio_files.lock().unwrap().clone())
    }
    pub(super) fn remember_audio(&self, r: &Request, file: &Path) {
        let _disk = self.disk.lock().unwrap();
        if self.publication_closed.load(Ordering::Acquire) {
            return;
        }
        let mut index = self.audio_index();
        let paths = index.0.entry(AudioIndex::key(r)).or_default();
        paths.retain(|p| p != file && p.is_file());
        paths.push(file.into());
        if let Some(p) = &self.store {
            if let Ok(bytes) = serde_json::to_vec(&index) {
                let _ = storage::write(&p.with_file_name("audio-index.json"), &bytes);
            }
        }
        *self.audio_files.lock().unwrap() = index;
    }
}
