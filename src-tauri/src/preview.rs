use serde::Serialize;
use serde_json::Value;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone, Serialize)]
pub struct Preview {
    pub title: String,
    pub channel: String,
    pub duration: String,
    pub thumbnail: Option<String>,
    pub mp4: Vec<u64>,
    pub webm: Vec<u64>,
    pub playlist: bool,
    pub entries: Vec<crate::batch::Entry>,
    pub tracks: Vec<crate::tracks::Track>,
}

impl Preview {
    fn parse(data: &[u8], playlist: bool) -> Result<Self, String> {
        let v: Value = serde_json::from_slice(data).map_err(|_| "Metadados inválidos.")?;
        let item = if playlist { &v["entries"][0] } else { &v };
        let text = |key: &str| v[key].as_str().unwrap_or_default().to_string();
        let thumbnail = item["id"]
            .as_str()
            .filter(|s| {
                s.len() == 11
                    && s.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
            })
            .map(|id| format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"));
        let heights = |ext: &str, audio: &str| {
            let formats = v["formats"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default();
            let separate = formats.iter().any(|f| {
                f["ext"] == audio
                    && f["vcodec"] == "none"
                    && f["acodec"] != "none"
                    && f["has_drm"] != true
            });
            let mut hs: Vec<_> = formats
                .iter()
                .filter(|f| {
                    f["ext"] == ext
                        && f["vcodec"] != "none"
                        && f["has_drm"] != true
                        && (separate || f["acodec"] != "none")
                })
                .filter_map(|f| f["height"].as_u64())
                .filter(|h| *h > 0 && *h <= 16384)
                .collect();
            hs.sort_unstable_by(|a, b| b.cmp(a));
            hs.dedup();
            hs
        };
        Ok(Self {
            title: text("title"),
            channel: text("channel"),
            duration: text("duration_string"),
            thumbnail,
            mp4: heights("mp4", "m4a"),
            webm: heights("webm", "webm"),
            tracks: v["formats"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|f| crate::tracks::Track::parse(f, v["duration"].as_f64()))
                .collect(),
            entries: crate::batch::entries(&v),
            playlist,
        })
    }
}
struct Recent {
    url: String,
    when: Instant,
    raw: Arc<Vec<u8>>,
    preview: Preview,
}
#[derive(Default)]
pub struct Probe {
    recent: Mutex<std::collections::VecDeque<Recent>>,
    #[cfg(windows)]
    generation: std::sync::atomic::AtomicU64,
    #[cfg(windows)]
    job: Mutex<Option<(u64, std::os::windows::io::OwnedHandle)>>,
}
impl Probe {
    fn find<T>(&self, url: &str, read: impl FnOnce(&Recent) -> T) -> Option<T> {
        self.recent
            .lock()
            .unwrap()
            .iter()
            .find(|r| r.url == url && r.when.elapsed() < Duration::from_secs(120))
            .map(read)
    }
    pub fn cached(&self, url: &str) -> Option<Arc<Vec<u8>>> {
        if url.contains("/playlist?") {
            return None;
        }
        self.find(url, |r| r.raw.clone())
    }
    pub fn metadata(&self, url: &str) -> Option<Preview> {
        self.find(url, |r| r.preview.clone())
    }
    // Raw extractor JSON can contain temporary signed URLs. Keep it only in memory.
    fn remember(&self, entry: Recent) {
        const MAX_BYTES: usize = 24 * 1024 * 1024;
        let mut recent = self.recent.lock().unwrap();
        recent.retain(|r| r.url != entry.url && r.when.elapsed() < Duration::from_secs(120));
        recent.push_front(entry);
        while recent.len() > 6 || recent.iter().map(|r| r.raw.len()).sum::<usize>() > MAX_BYTES {
            recent.pop_back();
        }
    }
    #[cfg(test)]
    pub fn cache_fixture(&self, url: String, data: Vec<u8>) {
        let preview = Preview::parse(&data, false).unwrap();
        self.remember(Recent {
            url,
            when: Instant::now(),
            raw: Arc::new(data),
            preview,
        });
    }
    #[cfg(windows)]
    pub fn cancel(&self) {
        self.generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        self.job.lock().unwrap().take();
    }
    #[cfg(windows)]
    pub fn inspect(&self, tools: &std::path::Path, link: &str) -> Result<Preview, String> {
        use std::{
            os::windows::process::CommandExt,
            process::{Command, Stdio},
            sync::atomic::Ordering,
        };
        use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED};

        let url = crate::media::youtube(link).ok_or("Informe um link válido do YouTube.")?;
        let token = {
            let mut job = self.job.lock().unwrap();
            let token = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
            job.take();
            token
        };
        if let Some(hit) = self.metadata(&url) {
            return Ok(hit);
        }
        let playlist = url.contains("/playlist?");
        let mut cmd = Command::new(tools.join("yt-dlp.exe"));
        cmd.current_dir(tools)
            .creation_flags(CREATE_SUSPENDED | CREATE_NO_WINDOW)
            .args([
                "--ignore-config",
                "--no-plugin-dirs",
                "--no-warnings",
                "--no-cache-dir",
                "--no-color",
                "--encoding",
                "utf-8",
                "--socket-timeout",
                "12",
                "--extractor-retries",
                "1",
                "-J",
                "--skip-download",
                "--no-js-runtimes",
                "--js-runtimes",
            ])
            .arg(format!("deno:{}", tools.join("deno.exe").display()))
            .arg("--ffmpeg-location")
            .arg(tools);
        if playlist {
            cmd.args(["--flat-playlist", "--yes-playlist"]);
        } else {
            cmd.arg("--no-playlist");
        }
        let mut child = cmd
            .arg("--")
            .arg(&url)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let handle = crate::job::attach_and_resume(&child).map_err(|e| {
            let _ = child.kill();
            let _ = child.wait();
            e.to_string()
        })?;
        {
            let mut job = self.job.lock().unwrap();
            if self.generation.load(Ordering::Acquire) != token {
                drop(handle);
                drop(job);
                let _ = child.wait();
                return Err("Análise cancelada.".into());
            }
            *job = Some((token, handle));
        }
        let result = child.wait_with_output();
        let mut job = self.job.lock().unwrap();
        if job.as_ref().map(|j| j.0) != Some(token) {
            return Err("Análise cancelada.".into());
        }
        job.take();
        drop(job);
        let output = result.map_err(|e| e.to_string())?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(if err.contains("Sign in") {
                "O YouTube solicitou autenticação."
            } else {
                "Não foi possível consultar os formatos. Verifique o link ou a conexão."
            }
            .into());
        }
        let preview = Preview::parse(&output.stdout, playlist)?;
        self.remember(Recent {
            url,
            when: Instant::now(),
            raw: Arc::new(output.stdout),
            preview: preview.clone(),
        });
        Ok(preview)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters_available_formats() {
        let preview=Preview::parse(br#"{"formats":[{"ext":"mp4","height":1080,"acodec":"none"},{"ext":"m4a","vcodec":"none","acodec":"aac"},{"ext":"webm","height":720,"acodec":"none"},{"ext":"mp4","height":1080,"acodec":"aac"}]}"#,false).unwrap();
        assert_eq!(preview.mp4, [1080]);
        assert!(preview.webm.is_empty());
    }
}

#[cfg(test)]
mod cache_tests {
    use super::*;
    #[test]
    fn recent_cache_is_bounded_and_expires() {
        let p = Probe::default();
        for i in 0..7 {
            p.cache_fixture(i.to_string(), b"{}".to_vec());
        }
        assert!(p.cached("0").is_none());
        assert!(p.cached("1").is_some() && p.cached("6").is_some());
        p.recent.lock().unwrap().front_mut().unwrap().when -= Duration::from_secs(121);
        assert!(p.cached("6").is_none());
        assert!(p.cached("5").is_some());
    }
}
