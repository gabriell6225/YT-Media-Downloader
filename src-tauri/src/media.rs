use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{path::Path, process::Command};
use url::Url;

#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Request {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<crate::engine::Clip>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub captions: Option<crate::captions::Choice>,
    pub url: String,
    pub format: String,
    pub quality: String,
    #[serde(default)]
    pub limit: u32,
    #[serde(default)]
    pub private: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection: Option<crate::tracks::Selection>,
}

pub(crate) fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

// Only pass canonical, public YouTube URLs to the extractor. Never accept CLI options over IPC.
pub fn youtube(raw: &str) -> Option<String> {
    if raw.len() > 4096 {
        return None;
    }
    let url = Url::parse(raw.trim()).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return None;
    }
    let host = if url.host_str()? == "music.youtube.com" {
        "music.youtube.com"
    } else {
        "www.youtube.com"
    };
    let path = url.path().trim_end_matches('/');
    let query = |key: &str| {
        url.query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    };
    let id = match url.host_str()? {
        "youtu.be" => path.strip_prefix('/')?.to_owned(),
        "www.youtube.com" | "youtube.com" | "music.youtube.com" | "m.youtube.com" => match path {
            "/watch" => query("v")?,
            "/playlist" => {
                let list = query("list")?;
                return valid_id(&list).then(|| format!("https://{host}/playlist?list={list}"));
            }
            _ => path
                .strip_prefix("/shorts/")
                .or_else(|| path.strip_prefix("/live/"))
                .or_else(|| path.strip_prefix("/embed/"))?
                .to_owned(),
        },
        _ => return None,
    };
    (valid_id(&id) && id.len() == 11).then(|| format!("https://{host}/watch?v={id}"))
}

impl Request {
    pub fn validate(mut self) -> Result<Self, String> {
        self.url =
            youtube(&self.url).ok_or("Informe o link de um vídeo ou playlist do YouTube.")?;
        if self
            .captions
            .as_ref()
            .is_some_and(|c| self.audio() || !c.valid())
        {
            return Err("Confira o formato e os idiomas das legendas.".into());
        }
        if let Some(clip) = self.clip {
            clip.validate(&self)?;
        }
        if self.limit > 1_048_576 {
            return Err("Limite de banda inválido.".into());
        }
        if self.url.starts_with("https://music.youtube.com/") && !self.audio() {
            return Err("O YouTube Music permite apenas áudio.".into());
        }
        if self
            .selection
            .as_ref()
            .is_some_and(|s| self.url.contains("/playlist?") || !s.valid(self.audio()))
        {
            return Err("Seleção de faixas inválida.".into());
        }
        if matches!(self.format.as_str(), "Original" | "Original otimizado") {
            return if self.quality == "Original" {
                Ok(self)
            } else {
                Err("Use a qualidade original.".into())
            };
        }
        if self.audio()
            && matches!(
                self.quality.as_str(),
                "128 kbps" | "192 kbps" | "256 kbps" | "320 kbps"
            )
        {
            return Ok(self);
        }
        if matches!(self.format.as_str(), "MP4" | "WEBM" | "MKV") && self.height().is_some() {
            return Ok(self);
        }
        Err("Formato ou qualidade inválidos.".into())
    }
    pub fn audio(&self) -> bool {
        matches!(
            self.format.as_str(),
            "Original otimizado" | "Original" | "MP3" | "AAC" | "Opus" | "OGG Vorbis"
        )
    }
    pub fn height(&self) -> Option<u32> {
        if self.quality == "4K" {
            return Some(2160);
        }
        self.quality
            .strip_suffix('p')?
            .parse::<u32>()
            .ok()
            .filter(|h| (1..=16384).contains(h) && self.quality == format!("{h}p"))
    }
    pub fn label(&self) -> String {
        let mut label = match &self.selection {
            Some(s) => format!("{} {} {}", self.quality, self.format, s.selector()),
            None => self.quality.clone(),
        };
        if let Some(clip) = self.clip {
            label.push_str(&clip.suffix());
        }
        label
    }
    pub fn command(
        &self,
        tools: &Path,
        folder: &Path,
        work: &Path,
        cached: bool,
        metadata: bool,
        proxy: &str,
    ) -> Command {
        let mut cmd = Command::new(crate::extractor_path(tools));
        let exact = self.selection.as_ref().map(|s| s.selector());
        let label = self.label();
        #[cfg(not(test))]
        let _ = folder;
        cmd.current_dir(tools)
            .env("DENO_NO_UPDATE_CHECK","1")
            .args(["--ignore-config","--no-plugin-dirs","--no-simulate","--newline","--no-color","--encoding","utf-8",
                "--continue","--no-overwrites","--windows-filenames","--no-js-runtimes","--js-runtimes"])
            .arg(format!("deno:{}",tools.join("deno.exe").display()))
            .arg("--ffmpeg-location").arg(tools)
            .arg("-P").arg(work).arg("-P").arg(format!("temp:{}",work.display()))
            .arg("-o").arg(format!("%(title).100s [%(id)s] [{label}].%(ext)s"))
            .args(["--print","before_dl:YTM|M%(.{title,track,artists,channel,uploader,artist,album,album_artist,album_artists,track_number,track_count,disc_number,disc_count,release_date,release_year,upload_date,genre,genres,acodec,abr,id,duration_string,playlist_index,playlist_count})j",
                   "--print","post_process:YTM|P%(id)j","--print","after_move:YTM|F%(filepath)j",
                   "--progress","--progress-delta","0.4","--progress-template",
                   "download:YTM|D%(progress.{downloaded_bytes,total_bytes,total_bytes_estimate,speed,eta})j"]);
        cmd.args(["--proxy", proxy, "--downloader", "native"]);
        if self.private {
            cmd.arg("--no-cache-dir");
        } else {
            // --print implies quiet. Keep site-requested sleep notices on stdout.
            cmd.arg("--no-quiet");
        }
        if metadata && self.audio() && self.format != "Original" {
            cmd.args([
                "--write-thumbnail",
                "--convert-thumbnails",
                "jpg",
                "-o",
                "thumbnail:cover.%(ext)s",
            ]);
        } else if metadata && self.format != "Original" {
            cmd.arg("--embed-metadata");
            if self.format != "WEBM" {
                cmd.args(["--embed-thumbnail", "--convert-thumbnails", "jpg"]);
            }
        } else {
            cmd.args(["--no-embed-metadata", "--no-embed-thumbnail"]);
        }
        if self.audio() && self.clip.is_some_and(|c| c.precise) {
            cmd.args(["-f", exact.as_deref().unwrap_or("ba/b")]);
        } else if matches!(self.format.as_str(), "Original" | "Original otimizado") {
            cmd.args(["-f", exact.as_deref().unwrap_or("ba")]);
        } else if self.audio() {
            let codec = match self.format.as_str() {
                "Opus" => "opus",
                "AAC" => "m4a",
                "OGG Vorbis" => "vorbis",
                _ => "mp3",
            };
            cmd.args([
                "-f",
                exact.as_deref().unwrap_or("ba/b"),
                "-x",
                "--audio-format",
                codec,
                "--audio-quality",
            ])
            .arg(self.quality.replace(" kbps", "K"));
        } else {
            let height = self.height().expect("validated height");
            if exact.is_some() || self.format == "MKV" {
                let selector =
                    exact.unwrap_or_else(|| format!("bv[height<={height}]+ba/b[height<={height}]"));
                let ext = self.format.to_lowercase();
                cmd.args([
                    "-f",
                    &selector,
                    "--merge-output-format",
                    &ext,
                    "--remux-video",
                    &ext,
                ]);
            } else {
                let (ext, audio) = if self.format == "MP4" {
                    ("mp4", "m4a")
                } else {
                    ("webm", "webm")
                };
                cmd.arg("-f").arg(format!("bv[ext={ext}][height<={height}]+ba[ext={audio}]/b[ext={ext}][height<={height}]"))
               .args(["--merge-output-format",ext]);
            }
        }
        // Integration fixtures are available only in the Rust test binary.
        #[cfg(test)]
        if folder.join("fixture.json").exists() {
            if self.limit > 0 {
                cmd.arg("--limit-rate").arg(format!("{}K", self.limit));
            }
            if folder.join("throttle").exists() {
                cmd.args([
                    "--limit-rate",
                    "256K",
                    "--buffer-size",
                    "256K",
                    "--no-resize-buffer",
                    "--progress-delta",
                    "0",
                ]);
            }
            if cached {
                cmd.args(["--enable-file-urls", "--load-info-json", "-"]);
                return cmd;
            }
            cmd.args(["--enable-file-urls", "--load-info-json"])
                .arg(folder.join("fixture.json"));
            return cmd;
        }
        if cached {
            cmd.args(["--load-info-json", "-"]);
            return cmd;
        }
        cmd.arg(if self.url.contains("/playlist?") {
            "--yes-playlist"
        } else {
            "--no-playlist"
        })
        .arg("--")
        .arg(&self.url);
        cmd
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Scheduled,
    Active,
    Paused,
    Done,
    Error,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Transport {
    pub connections: u32,
    pub attempts: u32,
    pub connect_after_ms: u64,
    pub dns_ms: Option<u64>,
    pub tcp_ms: Option<u64>,
    pub encrypted_after_ms: Option<u64>,
    pub throttled_ms: u64,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Timing {
    pub transport: Option<Transport>,
    pub site_wait_ms: Option<u64>,
    pub internal_retries: u32,
    pub dispatch_ms: Option<u64>,
    pub metadata_enabled: bool,
    pub lookup: Option<crate::preview::LookupTiming>,
    pub before_priority: Option<bool>,
    pub lookup_ms: Option<u64>,
    pub cache_age_ms: Option<u64>,
    pub ready_ms: Option<u64>,
    pub waiting_ms: Option<u64>,
    pub slot_ms: Option<u64>,
    pub spawn_ms: Option<u64>,
    pub metadata_ms: Option<u64>,
    pub priority_progress_ms: Option<u64>,
    pub retry: bool,
    pub parallel: usize,
    pub bytes_per_second: u32,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Media {
    #[serde(default)]
    pub album: Option<crate::engine::Album>,
    #[serde(default)]
    pub audio_warning: String,
    #[serde(default)]
    pub finished_at: u64,
    #[serde(default)]
    pub pattern: String,
    #[serde(default)]
    pub position: usize,
    #[serde(default)]
    pub caption_warning: String,
    #[serde(default)]
    pub batch_id: u64,
    #[serde(default)]
    pub organization: crate::engine::Group,
    #[serde(default)]
    pub playlist: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timing: Option<Timing>,
    #[serde(default)]
    pub transferring: bool,
    pub id: u64,
    #[serde(default)]
    pub priority: bool,
    #[serde(default)]
    pub first_progress_ms: Option<u64>,
    #[serde(default)]
    pub cache_hit: bool,
    #[serde(default)]
    pub metadata: bool,
    #[serde(flatten)]
    pub request: Request,
    #[serde(default)]
    pub scheduled_at: Option<u64>,
    pub state: Status,
    pub title: String,
    pub channel: String,
    pub thumbnail: Option<String>,
    pub duration: Option<String>,
    pub phase: String,
    pub mb: f64,
    pub received: f64,
    pub speed: f64,
    pub percent: f64,
    pub eta: Option<u64>,
    pub error: Option<String>,
    pub file: Option<String>,
    pub completed: usize,
    pub destination: std::path::PathBuf,
    pub files: Vec<String>,
}

impl Media {
    pub fn new(id: u64, request: Request) -> Self {
        let title = if request.url.contains("/playlist?") {
            "Playlist do YouTube"
        } else {
            "Vídeo do YouTube"
        };
        Self {
            id,
            batch_id: id,
            album: None,
            audio_warning: String::new(),
            finished_at: 0,
            pattern: String::new(),
            position: 1,
            caption_warning: String::new(),
            organization: Default::default(),
            playlist: String::new(),
            request,
            title: title.into(),
            channel: "YouTube".into(),
            scheduled_at: None,
            state: Status::Active,
            timing: None,
            transferring: false,
            priority: false,
            first_progress_ms: None,
            cache_hit: false,
            metadata: false,
            phase: "Na fila".into(),
            thumbnail: None,
            duration: None,
            mb: 0.,
            received: 0.,
            speed: 0.,
            percent: 0.,
            eta: None,
            error: None,
            file: None,
            completed: 0,
            destination: Default::default(),
            files: vec![],
        }
    }
    pub fn completed_file(line: &str) -> Option<(String, u64)> {
        let path = serde_json::from_str::<String>(line.strip_prefix('F')?).ok()?;
        let metadata = std::fs::metadata(&path).ok()?;
        metadata.is_file().then_some((path, metadata.len()))
    }
    pub fn finish_file(&mut self, path: String, size: u64) {
        self.mb = size as f64 / 1e6;
        if !self.files.contains(&path) {
            self.files.push(path.clone())
        }
        self.file = Some(path);
        self.completed += 1;
    }
    pub fn update(&mut self, line: &str) {
        if let Some(delay) = line
            .strip_prefix("[download] Sleeping ")
            .and_then(|s| s.strip_suffix(" seconds as required by the site..."))
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|s| s.is_finite() && *s >= 0.)
        {
            if self.first_progress_ms.is_none() {
                if let Some(timing) = self.timing.as_mut() {
                    let ms = timing.site_wait_ms.get_or_insert(0);
                    *ms = ms.saturating_add((delay * 1000.).round() as u64);
                }
            }
            return;
        }
        if line.starts_with('P') {
            self.phase = "Processando".into();
            self.speed = 0.;
            self.eta = None;
            return;
        }
        if let Some(data) = line.strip_prefix('M') {
            let Ok(v) = serde_json::from_str::<Value>(data) else {
                return;
            };
            self.title = v["title"].as_str().unwrap_or("YouTube").into();
            self.channel = v["channel"]
                .as_str()
                .or(v["uploader"].as_str())
                .unwrap_or("YouTube")
                .into();
            if let Some(i) = v["playlist_index"].as_u64() {
                self.channel = format!("Faixa {i} • {}", self.channel)
            }
            self.duration = v["duration_string"].as_str().map(String::from);
            self.thumbnail = v["id"]
                .as_str()
                .filter(|id| valid_id(id) && id.len() == 11)
                .map(|id| format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"));
            self.phase = "Conectando à mídia".into();
            self.percent = 0.;
            self.mb = 0.;
            self.speed = 0.;
            self.received = 0.;
            self.eta = None;
        }
        if let Some(data) = line.strip_prefix('D') {
            let Ok(v) = serde_json::from_str::<Value>(data) else {
                return;
            };
            self.received = v["downloaded_bytes"].as_f64().unwrap_or_default() / 1e6;
            self.mb = v["total_bytes"]
                .as_f64()
                .or(v["total_bytes_estimate"].as_f64())
                .unwrap_or_default()
                / 1e6;
            self.speed = v["speed"].as_f64().unwrap_or_default() / 1e6;
            self.eta = v["eta"].as_u64();
            self.percent = if self.mb > 0. {
                (100. * self.received / self.mb).clamp(0., 100.)
            } else {
                0.
            };
            self.phase = "Baixando".into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn urls() {
        for s in [
            "https://youtube.com.evil.org/watch?v=abcdefghijk",
            "--exec",
            "https://youtube.com/watch?v=12%20--exec",
            "file:///test",
            "https://user@youtu.be/abcdefghijk",
            "https://youtube.com/playlist?list=../a",
        ] {
            assert!(youtube(s).is_none())
        }
        for s in [
            "https://youtu.be/abcdefghijk?t=22",
            "https://youtube.com/shorts/abcdefghijk",
        ] {
            assert_eq!(
                youtube(s).unwrap(),
                "https://www.youtube.com/watch?v=abcdefghijk"
            )
        }
        assert!(youtube("https://youtube.com/playlist?list=PLabc_12").is_some());
    }
    #[test]
    fn progress() {
        let mut m = Media::new(
            1,
            Request {
                url: String::new(),
                format: "MP3".into(),
                quality: "128 kbps".into(),
                limit: 0,
                private: false,
                selection: None,
                captions: None,
                clip: None,
            },
        );
        m.update(r#"M{"title":"Teste","id":"1234567890A"}"#);
        m.update(r#"D{"downloaded_bytes":500000,"total_bytes_estimate":2000000,"speed":3000000,"eta":1}"#);
        assert_eq!((m.percent, m.speed, m.eta), (25., 3., Some(1)));
        m.update("P");
        assert_eq!(m.speed, 0.);
        assert_eq!(m.title, "Teste");
    }
}

// Keep the diagnostic prefix, never a URL, local path, command or authentication tail.
pub fn diagnostic(reason: &str) -> String {
    let mut parts = Vec::new();
    for word in reason.split_whitespace() {
        let lower = word.to_ascii_lowercase();
        if word.contains(['/', '\\', '@', '=', '?', '&'])
            || word.len() > 90
            || [
                "cookie",
                "password",
                "authorization",
                "token",
                "bearer",
                "secret",
                "credential",
                "api-key",
                "apikey",
                "proxy",
                "signature",
                "session",
                "header",
            ]
            .iter()
            .any(|key| lower.contains(key))
        {
            parts.push("[oculto]");
            break;
        }
        parts.push(word);
    }
    parts.join(" ").chars().take(480).collect()
}
#[test]
fn diagnostic_omits_secrets() {
    let clean = "ERROR: [youtube] 00000000000: This video is unavailable";
    assert_eq!(diagnostic(clean), clean);
    for tail in [
        "Authorization: Bearer secret",
        "https://host/?key=secret",
        "C:\\private\\secret",
        "cookies secret",
    ] {
        assert_eq!(
            diagnostic(&format!("{clean} {tail}")),
            format!("{clean} [oculto]")
        );
    }
}
