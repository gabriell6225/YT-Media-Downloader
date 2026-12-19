use serde::Serialize;
use serde_json::Value;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone, Serialize)]
pub struct Preview {
    pub captions: Vec<crate::captions::Language>,
    #[serde(skip)]
    expiry: Option<u64>,
    pub title: String,
    pub channel: String,
    #[serde(skip)]
    pub seconds: Option<f64>,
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
            captions: crate::captions::languages(&v),
            expiry: expiry(&v),
            title: text("title"),
            channel: text("channel"),
            seconds: v["duration"].as_f64(),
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
#[derive(Clone, Copy, Default, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    #[default]
    Preview,
    Review,
    Interest,
    Sequence,
    Priority,
}
#[derive(Clone, Copy, Default, Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LookupTiming {
    pub origin: Origin,
    pub spawn_ms: Option<u64>,
    pub response_ms: Option<u64>,
    pub parse_ms: Option<u64>,
}
#[derive(Clone)]
pub struct Source {
    pub lookup: LookupTiming,
    pub produced: Instant,
    pub raw: Arc<Vec<u8>>,
    pub age_ms: u64,
    pub lookup_ms: u64,
    pub refresh: bool,
}

// Prefer an early refresh to handing expired signed URLs to the downloader.
// For sources without an explicit expiry keep the conservative two-minute TTL.
fn expiry(v: &Value) -> Option<u64> {
    v["formats"]
        .as_array()?
        .iter()
        .filter_map(|f| {
            let u = url::Url::parse(f["url"].as_str()?).ok()?;
            u.query_pairs()
                .find(|(k, _)| k == "expire")?
                .1
                .parse::<u64>()
                .ok()
        })
        .min()
}
fn lifetime(expiry: Option<u64>, now: u64) -> Duration {
    Duration::from_secs(expiry.map_or(120, |t| t.saturating_sub(now + 60).min(900)))
}

struct Recent {
    lookup: LookupTiming,
    ttl: Duration,
    lookup_ms: u64,
    url: String,
    when: Instant,
    raw: Arc<Vec<u8>>,
    preview: Preview,
}
#[derive(Default)]
pub struct Probe {
    #[cfg(windows)]
    stopped: std::sync::atomic::AtomicBool,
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
            .find(|r| r.url == url && r.when.elapsed() < r.ttl)
            .map(read)
    }
    pub fn cached(&self, url: &str) -> Option<Source> {
        if url.contains("/playlist?") {
            return None;
        }
        self.find(url, |r| Source {
            lookup: r.lookup,
            produced: r.when,
            raw: r.raw.clone(),
            age_ms: r.when.elapsed().as_millis() as u64,
            lookup_ms: r.lookup_ms,
            refresh: r.ttl.saturating_sub(r.when.elapsed()) <= Duration::from_secs(25),
        })
    }
    pub fn metadata(&self, url: &str) -> Option<Preview> {
        self.find(url, |r| r.preview.clone())
    }
    // Raw extractor JSON can contain temporary signed URLs. Keep it only in memory.
    fn remember(&self, entry: Recent) {
        self.insert(entry, 6);
    }
    fn insert(&self, entry: Recent, count: usize) {
        const MAX_BYTES: usize = 24 * 1024 * 1024;
        let mut recent = self.recent.lock().unwrap();
        recent.retain(|r| r.url != entry.url && r.when.elapsed() < r.ttl);
        if entry.raw.len() > MAX_BYTES || entry.ttl.is_zero() {
            return;
        }
        recent.push_front(entry);
        while recent.len() > count || recent.iter().map(|r| r.raw.len()).sum::<usize>() > MAX_BYTES
        {
            recent.pop_back();
        }
    }
    #[cfg(any(windows, test))]
    pub fn clear(&self) {
        self.recent.lock().unwrap().clear();
    }
    pub fn invalidate(&self, url: &str) {
        self.recent.lock().unwrap().retain(|r| r.url != url);
    }
    pub fn adopt(&self, worker: &Probe, origin: Origin) -> bool {
        let Some(mut entry) = worker.recent.lock().unwrap().pop_front() else {
            return false;
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        entry.lookup.origin = origin;
        entry.ttl = lifetime(entry.preview.expiry, now);
        if entry.ttl.is_zero() {
            return false;
        }
        self.insert(entry, 10);
        true
    }
    pub fn stop(&self) {
        #[cfg(windows)]
        {
            self.stopped
                .store(true, std::sync::atomic::Ordering::Release);
            self.cancel();
        }
    }
    #[cfg(test)]
    pub fn cache_fixture(&self, url: String, data: Vec<u8>) {
        let preview = Preview::parse(&data, false).unwrap();
        self.remember(Recent {
            url,
            ttl: Duration::from_secs(120),
            lookup: LookupTiming::default(),
            lookup_ms: 0,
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
        let started = Instant::now();
        let token = {
            let mut job = self.job.lock().unwrap();
            if self.stopped.load(Ordering::Acquire) {
                return Err("Análise cancelada.".into());
            }
            let token = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
            job.take();
            token
        };
        if let Some(hit) = self.metadata(&url) {
            return Ok(hit);
        }
        let playlist = url.contains("/playlist?");
        let _access = crate::engine::ANALYSIS
            .try_read()
            .map_err(|_| "Atualização em andamento. Tente novamente.")?;
        let mut cmd = Command::new(crate::extractor_path(tools));
        cmd.current_dir(tools)
            .env("DENO_NO_UPDATE_CHECK", "1")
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
        let spawned = Instant::now();
        let result = child.wait_with_output();
        let received = Instant::now();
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
            ttl: Duration::from_secs(120),
            lookup: LookupTiming {
                spawn_ms: Some(spawned.duration_since(started).as_millis() as u64),
                response_ms: Some(received.duration_since(spawned).as_millis() as u64),
                parse_ms: Some(received.elapsed().as_millis() as u64),
                ..Default::default()
            },
            lookup_ms: started.elapsed().as_millis() as u64,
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

#[cfg(test)]
mod expiry_tests {
    use super::*;
    #[test]
    fn signed_links_respect_earliest_expiry_and_refresh_margin() {
        let data=br#"{"formats":[{"url":"https://example.org/a?expire=7000"},{"url":"https://example.org/b?expire=1100"}]}"#;
        let data = expiry(&serde_json::from_slice(data).unwrap());
        assert_eq!(lifetime(data, 1000), Duration::from_secs(40));
        assert_eq!(lifetime(data, 1030), Duration::from_secs(10));
        assert!(lifetime(data, 1060).is_zero());
        assert_eq!(lifetime(data, 0), Duration::from_secs(900));
        assert_eq!(lifetime(None, 1000), Duration::from_secs(120));
        let p = Probe::default();
        p.cache_fixture("a".into(), b"{}".to_vec());
        p.recent.lock().unwrap().front_mut().unwrap().when -= Duration::from_secs(100);
        assert!(p.cached("a").unwrap().refresh);
        p.invalidate("a");
        assert!(p.cached("a").is_none());
    }
}
