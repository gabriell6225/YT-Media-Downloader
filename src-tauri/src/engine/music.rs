use super::*;
use base64::prelude::*;
use serde_json::Value;
use std::{io, path::Path, process::Command};

#[derive(Clone, Deserialize, serde::Serialize)]
pub struct Album {
    pub name: String,
    pub artist: String,
    pub total: usize,
}

fn field<'a>(data: &'a Value, key: &str) -> Option<&'a str> {
    data[key].as_str().map(str::trim).filter(|s| !s.is_empty())
}
fn number(data: &Value, key: &str) -> Option<usize> {
    let n = data[key]
        .as_u64()
        .or_else(|| field(data, key)?.parse().ok())?;
    (1..=9999).contains(&n).then_some(n as usize)
}
fn year(data: &Value) -> Option<usize> {
    for key in ["release_date", "release_year", "upload_date"] {
        if key == "release_year" {
            if let Some(y) = number(data, key).filter(|y| *y >= 1000) {
                return Some(y);
            }
            continue;
        }
        let Some(date) = field(data, key) else {
            continue;
        };
        if date.len() != 8 || !date.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let y = date[..4].parse::<usize>().ok()?;
        let days = match &date[4..6] {
            "02" => 28 + usize::from(y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)),
            "04" | "06" | "09" | "11" => 30,
            "01" | "03" | "05" | "07" | "08" | "10" | "12" => 31,
            _ => continue,
        };
        if y >= 1000 && (1..=days).contains(&date[6..].parse::<usize>().ok()?) {
            return Some(y);
        }
    }
    None
}

pub(super) fn name(m: &Media, data: &mut Value) -> Option<String> {
    if !data.is_object() {
        return None;
    }
    let mut pattern = m.pattern.as_str();
    if m.request.audio() {
        if let Some(title) = field(data, "track") {
            data["title"] = title.into()
        }
        if field(data, "artist").is_none() {
            let artists = data["artists"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            if !artists.is_empty() {
                data["artist"] = artists.into()
            }
        }
        if let Some(album) = &m.album {
            if !album.name.is_empty() {
                data["album"] = album.name.clone().into()
            }
            if field(data, "album_artist").is_none() && !album.artist.is_empty() {
                data["album_artist"] = album.artist.clone().into()
            }
            if number(data, "track_number").is_none() {
                data["track_number"] = m.position.into()
            }
            if number(data, "disc_number").is_none() && number(data, "track_count").is_none() {
                data["track_count"] = album.total.into()
            }
        }
        if m.request.quality != "Original" {
            data["rate"] = m.request.quality.clone().into()
        } else if let Some(rate) = data["abr"].as_f64() {
            data["rate"] = format!("{rate:.0} kbps").into()
        }
        if pattern.is_empty() {
            pattern = if m.album.is_some() {
                "{posicao} - {titulo}"
            } else if ["artist", "channel", "uploader"]
                .iter()
                .any(|k| field(data, k).is_some())
            {
                "{artista} - {titulo}"
            } else {
                "{titulo}"
            };
        }
    } else {
        data["resolution"] = m.request.quality.clone().into()
    }
    library::filename(pattern, m.position, data)
}

fn tags(data: &Value) -> String {
    let mut out = String::from(";FFMETADATA1\n");
    let mut set = |key: &str, v: &str| {
        out.push_str(key);
        out.push('=');
        for c in v.chars().filter(|c| !c.is_control()).take(1024) {
            if matches!(c, '=' | '#' | ';' | '\\') {
                out.push('\\')
            }
            out.push(c);
        }
        out.push('\n');
    };
    for key in ["title", "artist", "album", "album_artist", "genre"] {
        if let Some(v) = field(data, key).or_else(|| match key {
            "artist" => field(data, "channel").or_else(|| field(data, "uploader")),
            "genre" => data["genres"][0].as_str(),
            "album_artist" => data["album_artists"][0].as_str(),
            _ => None,
        }) {
            set(key, v)
        }
    }
    if let Some(y) = year(data) {
        set("date", &y.to_string())
    }
    for key in ["track", "disc"] {
        if let Some(n) = number(data, &format!("{key}_number")) {
            let pair = number(data, &format!("{key}_count"))
                .filter(|total| *total >= n)
                .map_or_else(|| n.to_string(), |total| format!("{n}/{total}"));
            set(key, &pair);
        }
    }
    out
}

// FLAC picture block inside an Ogg comment. Keep large artwork off the command line.
fn picture(jpg: &[u8]) -> String {
    let mut block = Vec::new();
    block.extend_from_slice(&3u32.to_be_bytes());
    block.extend_from_slice(&10u32.to_be_bytes());
    block.extend_from_slice(b"image/jpeg");
    block.extend_from_slice(&[0; 20]);
    block.extend_from_slice(&(jpg.len() as u32).to_be_bytes());
    block.extend_from_slice(jpg);
    BASE64_STANDARD.encode(block)
}

pub(super) fn finish(
    tools: &Path,
    m: &Media,
    file: &Path,
    data: &Value,
    cancel: &AtomicBool,
) -> io::Result<PathBuf> {
    let opt = m.request.format == "Original otimizado";
    if !m.request.audio() || m.request.format == "Original" || (!opt && !m.metadata) {
        return Ok(file.into());
    }
    let work = file.parent().ok_or(io::ErrorKind::InvalidData)?;
    let ext = match file.extension().and_then(|v| v.to_str()) {
        Some("webm") if opt && field(data, "acodec") == Some("opus") => "opus",
        Some(ext @ ("m4a" | "opus" | "mp3" | "ogg")) => ext,
        _ => return Err(io::ErrorKind::Unsupported.into()),
    };
    let output = work.join(format!("tagged.{ext}"));
    let mut cmd = Command::new(tools.join("ffmpeg.exe"));
    cmd.args(["-nostdin", "-v", "error", "-y", "-i"]).arg(file);
    let mut attached = false;
    if m.metadata {
        let mut text = tags(data);
        let cover = work.join("cover.jpg");
        if cover
            .metadata()
            .is_ok_and(|v| v.len() > 0 && v.len() <= 8_000_000)
        {
            if matches!(ext, "opus" | "ogg") {
                text.push_str("METADATA_BLOCK_PICTURE=");
                text.push_str(&picture(&fs::read(&cover)?));
                text.push('\n');
            } else {
                attached = true;
            }
        }
        let meta = work.join("tags.ffmeta");
        fs::write(&meta, text)?;
        cmd.args(["-f", "ffmetadata", "-i"]).arg(meta);
        if attached {
            cmd.arg("-i").arg(cover);
        }
    }
    cmd.args([
        "-map",
        "0:a:0",
        "-map_metadata",
        "-1",
        "-map_metadata:s:a",
        "-1",
    ]);
    if m.metadata {
        cmd.args(["-map_metadata", "1"]);
    }
    if attached {
        cmd.args(["-map", "2:v:0", "-disposition:v:0", "attached_pic"]);
    }
    cmd.args(["-c", "copy"]).arg(&output);
    run(cmd, cancel)?;
    if output.metadata()?.len() == 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(output)
}
pub(super) fn run(mut cmd: Command, cancel: &AtomicBool) -> io::Result<()> {
    if cancel.load(Ordering::Acquire) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED};
        cmd.creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED);
    }
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    #[cfg(windows)]
    let _job = crate::job::attach_and_resume(&child).map_err(|e| {
        let _ = child.kill();
        let _ = child.wait();
        io::Error::other(e)
    })?;
    loop {
        if cancel.load(Ordering::Acquire) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::ErrorKind::Interrupted.into());
        }
        if let Some(status) = child.try_wait()? {
            return if status.success() {
                Ok(())
            } else {
                Err(io::ErrorKind::InvalidData.into())
            };
        }
        thread::park_timeout(Duration::from_millis(60));
    }
}

#[derive(Default)]
pub(super) struct Artwork(std::collections::VecDeque<(u64, String, Arc<Vec<u8>>)>);
pub(super) fn share_artwork(cache: &Mutex<Artwork>, m: &Media, path: &Path) {
    if m.request.private {
        return;
    }
    let image = path
        .symlink_metadata()
        .ok()
        .filter(|v| v.is_file() && !library::linked(v) && v.len() > 0 && v.len() < 4_000_000)
        .and_then(|_| fs::read(path).ok());
    let mut art = cache.lock().unwrap();
    if let Some((_, _, shared)) = art
        .0
        .iter()
        .find(|(id, name, _)| *id == m.batch_id && name == &m.playlist)
    {
        let copy = shared.clone();
        drop(art);
        if image.as_ref() != Some(copy.as_ref()) && (!path.exists() || image.is_some()) {
            let _ = fs::write(path, copy.as_slice());
        }
    } else if let Some(bytes) = image {
        if art.0.len() >= 4 {
            art.0.pop_front();
        }
        art.0
            .push_back((m.batch_id, m.playlist.clone(), Arc::new(bytes)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_year_and_multi_disc() {
        let data = serde_json::json!({"release_date":"20250229","upload_date":"20250527","track_number":2,"track_count":12,"disc_number":1,"disc_count":2,"title":"1984"});
        assert_eq!(year(&data), Some(2025));
        assert_eq!(
            year(&serde_json::json!({"release_date":"20240229","upload_date":"20250527"})),
            Some(2024)
        );
        let s = tags(&data);
        assert!(s.contains("disc=1/2") && s.contains("track=2/12") && s.contains("title=1984"));
        assert_eq!(year(&Value::Null), None);
    }
}
