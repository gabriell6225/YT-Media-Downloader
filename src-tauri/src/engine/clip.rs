use super::*;
use std::{path::Path, process::Command};

#[derive(Clone, Copy, PartialEq, Debug, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    pub start: u32,
    pub end: u32,
    pub precise: bool,
}

impl Clip {
    pub fn validate(self, r: &Request) -> Result<(), String> {
        if self.start >= self.end || self.end > 3599999 {
            return Err("Intervalo de recorte inválido.".into());
        }
        if self.precise && r.format.starts_with("Original") {
            return Err("Use o recorte rápido para manter o áudio original.".into());
        }
        Ok(())
    }

    pub fn suffix(self) -> String {
        format!(
            " {}-{}s {}",
            self.start,
            self.end,
            if self.precise { "preciso" } else { "rapido" }
        )
    }

    pub(super) fn render(
        self,
        tools: &Path,
        r: &Request,
        input: &Path,
        cancel: &AtomicBool,
    ) -> Result<Rendered, String> {
        self.validate(r)?;
        let before = probe(tools, input, cancel)?;
        if self.start as f64 >= before.duration || self.end as f64 > before.duration + 0.5 {
            return Err("Intervalo de recorte fora da duração da mídia.".into());
        }
        let ext = if self.precise && r.audio() {
            match r.format.as_str() {
                "MP3" => "mp3",
                "Opus" => "opus",
                "AAC" => "m4a",
                "OGG Vorbis" => "ogg",
                _ => return Err("Formato incompatível com o recorte preciso.".into()),
            }
        } else {
            input
                .extension()
                .and_then(|x| x.to_str())
                .filter(|x| {
                    matches!(
                        *x,
                        "mp4" | "webm" | "mkv" | "m4a" | "mp3" | "opus" | "ogg" | "aac"
                    )
                })
                .ok_or("Formato incompatível com o recorte.")?
        };
        let output = input.with_file_name(format!("clip.{ext}"));
        let length = self.end - self.start;
        let mut cmd = Command::new(tools.join("ffmpeg.exe"));
        cmd.args(["-nostdin", "-v", "error", "-y"]);
        // Input seeking with stream copy retains packets back to the previous
        // WebM cluster. Audio can discard them without waiting for a keyframe.
        if r.audio() && !self.precise {
            cmd.arg("-i")
                .arg(input)
                .arg("-ss")
                .arg(self.start.to_string());
        } else {
            cmd.arg("-ss")
                .arg(self.start.to_string())
                .arg("-i")
                .arg(input);
        }
        cmd.arg("-t")
            .arg(length.to_string())
            .args(["-map_chapters", "-1", "-map_metadata", "0"]);
        if r.audio() {
            cmd.args(["-map", "0:a:0"]);
        } else {
            cmd.args(["-map", "0:V:0", "-map", "0:a:0?"]);
        }
        if !self.precise {
            cmd.args(["-c", "copy"]);
        } else if r.audio() {
            let codec = match ext {
                "mp3" => "libmp3lame",
                "opus" => "libopus",
                "ogg" => "libvorbis",
                _ => "aac",
            };
            cmd.args(["-c:a", codec, "-b:a"])
                .arg(r.quality.replace(" kbps", "k"));
        } else if ext == "webm" {
            cmd.args([
                "-c:v",
                "libvpx-vp9",
                "-crf",
                "28",
                "-b:v",
                "0",
                "-cpu-used",
                "4",
                "-row-mt",
                "1",
                "-c:a",
                "libopus",
            ]);
        } else {
            // The bundled LGPL build does not include x264.
            cmd.args([
                "-c:v", "mpeg4", "-q:v", "3", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k",
            ]);
        }
        if !self.precise && r.captions.is_some() {
            cmd.args(["-avoid_negative_ts", "make_zero"]);
        }
        // Matroska stores artwork as an attachment. Mapping it as another
        // video stream shifts the start of both real streams on some seeks.
        let mut artwork = None;
        if before.cover && ext == "mkv" {
            let temp = tempfile::tempdir_in(input.parent().ok_or("Destino inválido.")?)
                .map_err(|_| "Não foi possível preparar a capa.")?;
            let (name, mime) = if before.png {
                ("cover.png", "image/png")
            } else {
                ("cover.jpg", "image/jpeg")
            };
            let image = temp.path().join(name);
            let mut extract = Command::new(tools.join("ffmpeg.exe"));
            extract
                .args(["-nostdin", "-v", "error", "-i"])
                .arg(input)
                .args([
                    "-map",
                    "0:v:disp:attached_pic",
                    "-frames:v",
                    "1",
                    "-c:v",
                    if before.jpeg || before.png {
                        "copy"
                    } else {
                        "mjpeg"
                    },
                ])
                .arg(&image);
            music::run(extract, cancel).map_err(|_| "Falha ao extrair a capa do MKV.")?;
            cmd.arg("-attach")
                .arg(&image)
                .arg("-metadata:s:t:0")
                .arg(format!("mimetype={mime}"))
                .arg("-metadata:s:t:0")
                .arg(format!("filename={name}"));
            artwork = Some(temp);
        } else if before.cover && !r.audio() {
            cmd.args([
                "-map",
                "0:v:disp:attached_pic?",
                "-c:v:1",
                "copy",
                "-disposition:v:1",
                "attached_pic",
            ]);
        }
        cmd.arg(&output);
        music::run(cmd, cancel)
            .map_err(|_| "Falha no recorte com FFmpeg. Tente outro método ou formato.")?;
        let after = probe(tools, &output, cancel)?;
        if before.audio != after.audio || (!r.audio() && !after.video) {
            return Err("Falha no recorte. Faixa de áudio ou vídeo ausente ou inesperada.".into());
        }
        if artwork.is_some() && !after.cover {
            return Err("Falha no recorte. A capa do MKV não foi preservada.".into());
        }
        if (self.precise || r.audio()) && (after.duration - length as f64).abs() > 0.55 {
            return Err(format!(
                "Falha no recorte. Duração esperada de {length} s, obtida de {:.3} s.",
                after.duration
            ));
        }
        let window = r.captions.as_ref().and_then(|_| {
            let mut origin = self.start as f64;
            if !self.precise {
                origin += first_pts(tools, input, self.start, cancel)? - after.video_start?;
            }
            Some(crate::captions::Window {
                origin: (origin * 1000.).round() as i64,
                duration: ((self.end as f64 - origin).min(after.duration) * 1000.).round() as i64,
            })
        });
        Ok(Rendered {
            file: output,
            window,
        })
    }
}

pub(super) struct Rendered {
    pub file: PathBuf,
    pub window: Option<crate::captions::Window>,
}

// Repeat only the input seek, copying one video packet without timestamp
// normalization. Its PTS is relative to the requested cut, often negative.
// Compare with its presentation time after the container shifted the streams.
fn first_pts(tools: &Path, input: &Path, start: u32, cancel: &AtomicBool) -> Option<f64> {
    let temp = tempfile::tempdir_in(input.parent()?).ok()?;
    let path = temp.path().join("first.crc");
    let mut cmd = Command::new(tools.join("ffmpeg.exe"));
    cmd.args(["-nostdin", "-v", "error", "-ss"])
        .arg(start.to_string())
        .arg("-i")
        .arg(input)
        .args([
            "-map",
            "0:V:0",
            "-c",
            "copy",
            "-frames:v",
            "1",
            "-avoid_negative_ts",
            "disabled",
            "-f",
            "framecrc",
        ])
        .arg(&path);
    music::run(cmd, cancel).ok()?;
    let data = fs::read_to_string(path).ok()?;
    let (num, den) = data
        .lines()
        .find_map(|l| l.strip_prefix("#tb 0: "))?
        .split_once('/')?;
    let pts = data
        .lines()
        .find(|l| l.starts_with("0,"))?
        .split(',')
        .nth(2)?
        .trim()
        .parse::<i64>()
        .ok()?;
    let seconds = pts as f64 * num.parse::<f64>().ok()? / den.parse::<f64>().ok()?;
    seconds.is_finite().then_some(seconds)
}

struct Info {
    duration: f64,
    video: bool,
    audio: bool,
    cover: bool,
    jpeg: bool,
    png: bool,
    video_start: Option<f64>,
}
fn probe(tools: &Path, file: &Path, cancel: &AtomicBool) -> Result<Info, String> {
    const ERROR: &str = "Falha no recorte. Não foi possível verificar a mídia.";
    let path = file.with_file_name("clip-probe.json");
    let mut cmd = Command::new(tools.join("ffprobe.exe"));
    cmd.args([
        "-v",
        "error",
        "-show_entries",
        "format=duration:stream=codec_type,codec_name,start_time:stream_disposition=attached_pic",
        "-of",
        "json",
        "-o",
    ])
    .arg(&path)
    .arg(file);
    if path.exists() {
        fs::remove_file(&path).map_err(|_| ERROR)?;
    }
    music::run(cmd, cancel).map_err(|_| ERROR)?;
    let data: serde_json::Value =
        serde_json::from_slice(&fs::read(path).map_err(|_| ERROR)?).map_err(|_| ERROR)?;
    let streams = data["streams"].as_array().ok_or(ERROR)?;
    let duration = data["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|d| d.is_finite() && *d > 0.)
        .ok_or(ERROR)?;
    let image = streams
        .iter()
        .find(|s| s["disposition"]["attached_pic"] == 1);
    let codec = image.and_then(|s| s["codec_name"].as_str());
    let video = streams
        .iter()
        .find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1);
    Ok(Info {
        duration,
        video: video.is_some(),
        video_start: video
            .and_then(|s| s["start_time"].as_str()?.parse::<f64>().ok())
            .filter(|s| s.is_finite()),
        audio: streams.iter().any(|s| s["codec_type"] == "audio"),
        cover: image.is_some(),
        jpeg: codec == Some("mjpeg"),
        png: codec == Some("png"),
    })
}
