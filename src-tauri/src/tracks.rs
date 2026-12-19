use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub video: Option<String>,
    pub audio: Option<String>,
}

// Only YouTube itags, optionally with an extractor suffix. Never accept format expressions.
fn itag(id: &str) -> bool {
    id.len() <= 32
        && id.as_bytes().first().is_some_and(u8::is_ascii_digit)
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

impl Selection {
    pub fn valid(&self, audio: bool) -> bool {
        self.video.is_none() == audio
            && (!audio || self.audio.is_some())
            && self.video.iter().chain(&self.audio).all(|id| itag(id))
    }
    pub fn selector(&self) -> String {
        self.video
            .iter()
            .chain(&self.audio)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("+")
    }
}

#[derive(Clone, Serialize)]
pub struct Track {
    id: String,
    ext: String,
    video: String,
    audio: String,
    height: Option<u64>,
    width: Option<u64>,
    fps: Option<f64>,
    range: String,
    language: String,
    bitrate: Option<f64>,
    bytes: Option<f64>,
    estimated: bool,
    containers: Vec<&'static str>,
}

impl Track {
    pub fn parse(f: &Value, duration: Option<f64>) -> Option<Self> {
        let text = |k: &str| f[k].as_str().unwrap_or_default().to_string();
        let id = text("format_id");
        if !itag(&id) || f["has_drm"] == true {
            return None;
        }
        let codec = |key: &str| {
            if f[key] == "none" {
                String::new()
            } else {
                text(key)
            }
        };
        let video = codec("vcodec");
        let audio = codec("acodec");
        let height = f["height"].as_u64().filter(|h| (1..=16384).contains(h));
        if (video.is_empty() && audio.is_empty()) || (!video.is_empty() && height.is_none()) {
            return None;
        }
        let positive = |k: &str| f[k].as_f64().filter(|x| *x > 0.);
        let bitrate =
            positive("tbr").or_else(|| positive(if video.is_empty() { "abr" } else { "vbr" }));
        let exact = positive("filesize");
        let bytes = exact
            .or_else(|| positive("filesize_approx"))
            .or_else(|| Some(bitrate? * duration? * 125.0))
            .filter(|x| x.is_finite() && *x > 0.);
        let mut containers = vec![];
        let supports = |codec: &str, prefixes: &[&str]| {
            codec.is_empty() || prefixes.iter().any(|prefix| codec.starts_with(prefix))
        };
        if supports(&video, &["avc", "h264", "av01", "hvc", "hev", "mpeg4"])
            && supports(&audio, &["mp4a", "aac"])
        {
            containers.push("MP4")
        }
        if supports(&video, &["vp8", "vp9", "vp09", "av01"])
            && supports(&audio, &["opus", "vorbis"])
        {
            containers.push("WEBM")
        }
        containers.push("MKV");
        Some(Self {
            id,
            ext: text("ext"),
            video,
            audio,
            height,
            width: f["width"].as_u64(),
            fps: positive("fps"),
            range: text("dynamic_range"),
            language: text("language"),
            bitrate,
            bytes,
            estimated: bytes.is_some() && exact.is_none(),
            containers,
        })
    }
    pub fn check(
        tracks: &[Self],
        s: &Selection,
        format: &str,
        height: Option<u32>,
    ) -> Result<(), String> {
        let find = |id: &String| {
            tracks
                .iter()
                .find(|t| &t.id == id)
                .ok_or("Faixa indisponível. Analise o link novamente.")
        };
        let v = s.video.as_ref().map(find).transpose()?;
        let a = s.audio.as_ref().map(find).transpose()?;
        if a.is_some_and(|t| t.audio.is_empty() || !t.video.is_empty())
            || v.is_some_and(|t| {
                t.video.is_empty()
                    || t.height != height.map(u64::from)
                    || (!t.audio.is_empty() && a.is_some())
            })
        {
            return Err("Seleção de faixas inválida.".into());
        }
        if v.is_some()
            && v.into_iter()
                .chain(a)
                .any(|t| !t.containers.contains(&format))
        {
            return Err("Faixas incompatíveis com o contêiner. Escolha MKV.".into());
        }
        Ok(())
    }
}
