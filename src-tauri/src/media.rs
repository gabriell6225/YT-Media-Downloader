use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{path::Path, process::Command};
use url::Url;

#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub url: String,
    pub format: String,
    pub quality: String,
}

fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

// Only pass canonical, public YouTube URLs to the extractor. Never accept CLI options over IPC.
fn youtube(raw: &str) -> Option<String> {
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
                return valid_id(&list)
                    .then(|| format!("https://www.youtube.com/playlist?list={list}"));
            }
            _ => path
                .strip_prefix("/shorts/")
                .or_else(|| path.strip_prefix("/live/"))
                .or_else(|| path.strip_prefix("/embed/"))?
                .to_owned(),
        },
        _ => return None,
    };
    (valid_id(&id) && id.len() == 11).then(|| format!("https://www.youtube.com/watch?v={id}"))
}

impl Request {
    pub fn validate(mut self) -> Result<Self, String> {
        self.url =
            youtube(&self.url).ok_or("Informe o link de um vídeo ou playlist do YouTube.")?;
        match (self.format.as_str(), self.quality.as_str()) {
            ("MP3", "128 kbps" | "192 kbps" | "320 kbps")
            | ("MP4" | "WEBM", "4K" | "1440p" | "1080p" | "720p" | "480p") => Ok(self),
            _ => Err("Formato ou qualidade inválidos.".into()),
        }
    }

    pub fn command(&self, tools: &Path, folder: &Path, work: &Path) -> Command {
        let mut cmd = Command::new(tools.join("yt-dlp.exe"));
        cmd.current_dir(tools)
            .env("DENO_NO_UPDATE_CHECK","1")
            .args(["--ignore-config","--no-plugin-dirs","--no-simulate","--newline","--no-color","--encoding","utf-8",
                "--continue","--no-overwrites","--windows-filenames","--no-js-runtimes","--js-runtimes"])
            .arg(format!("deno:{}",tools.join("deno.exe").display()))
            .arg("--ffmpeg-location").arg(tools)
            .arg("-P").arg(folder).arg("-P").arg(format!("temp:{}",work.display()))
            .arg("-o").arg(format!("%(title).100s [%(id)s] [{}].%(ext)s",self.quality))
            .args(["--print","before_dl:M%(.{title,channel,uploader,id,duration_string,playlist_index,playlist_count})j",
                   "--print","post_process:P%(id)j","--print","after_move:F%(filepath)j",
                   "--progress","--progress-delta","0.4","--progress-template",
                   "download:D%(progress.{downloaded_bytes,total_bytes,total_bytes_estimate,speed,eta})j"]);
        if self.format == "MP3" {
            cmd.args([
                "-f",
                "ba/b",
                "-x",
                "--audio-format",
                "mp3",
                "--audio-quality",
            ])
            .arg(self.quality.replace(" kbps", "K"));
        } else {
            let height = if self.quality == "4K" {
                "2160"
            } else {
                self.quality.trim_end_matches('p')
            };
            let (ext, audio) = if self.format == "MP4" {
                ("mp4", "m4a")
            } else {
                ("webm", "webm")
            };
            cmd.arg("-f").arg(format!("bv[ext={ext}][height<={height}]+ba[ext={audio}]/b[ext={ext}][height<={height}]"))
               .args(["--merge-output-format",ext]);
        }
        // Integration fixtures are available only in the Rust test binary.
        #[cfg(test)]
        if folder.join("fixture.json").exists() {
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
            cmd.args(["--enable-file-urls", "--load-info-json"])
                .arg(folder.join("fixture.json"));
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

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Active,
    Paused,
    Done,
    Error,
}

#[derive(Serialize, Clone)]
pub struct Media {
    pub id: u64,
    #[serde(flatten)]
    pub request: Request,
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
            request,
            title: title.into(),
            channel: "YouTube".into(),
            state: Status::Active,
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
        }
    }
    pub fn update(&mut self, line: &str) {
        if line.starts_with('P') {
            self.phase = "Processando".into();
            self.speed = 0.;
            self.eta = None;
            return;
        }
        if let Some(data) = line.strip_prefix('F') {
            if let Ok(path) = serde_json::from_str::<String>(data) {
                if let Ok(meta) = std::fs::metadata(&path) {
                    if meta.is_file() {
                        self.mb = meta.len() as f64 / 1e6;
                        self.file = Some(path);
                        self.completed += 1;
                    }
                }
            }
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
            self.phase = "Preparando".into();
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
            "https://music.youtube.com/watch?v=abcdefghijk&list=PL1",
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
