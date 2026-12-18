mod trim;
use crate::media::Media;
use serde::{Deserialize, Serialize};
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
pub use trim::Window;

#[derive(Clone, Serialize)]
pub struct Language {
    code: String,
    name: String,
    automatic: bool,
}
fn valid(code: &str) -> bool {
    code.len() <= 32
        && code.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && crate::media::valid_id(code)
        && !matches!(code, "live_chat" | "all")
}
pub fn languages(data: &serde_json::Value) -> Vec<Language> {
    let mut result = vec![];
    for (key, automatic) in [("subtitles", false), ("automatic_captions", true)] {
        if let Some(map) = data[key].as_object() {
            for (code, formats) in map {
                if !valid(code) || !formats.as_array().is_some_and(|a| !a.is_empty()) {
                    continue;
                }
                result.push(Language {
                    code: code.clone(),
                    automatic,
                    name: formats[0]["name"]
                        .as_str()
                        .unwrap_or(code)
                        .chars()
                        .take(80)
                        .collect(),
                });
            }
        }
    }
    result
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    format: String,
    manual: Vec<String>,
    automatic: Vec<String>,
}
impl Choice {
    pub fn valid(&self) -> bool {
        let all: Vec<_> = self.manual.iter().chain(&self.automatic).collect();
        matches!(self.format.as_str(), "srt" | "vtt")
            && (1..=8).contains(&all.len())
            && all
                .iter()
                .enumerate()
                .all(|(i, s)| valid(s) && !all[..i].contains(s))
    }

    // Keep subtitle errors independent from the completed media and its resume file.
    pub fn fetch(
        &self,
        tools: &Path,
        work: &Path,
        m: &Media,
        raw: Option<Arc<Vec<u8>>>,
        proxy: &str,
        cancel: &AtomicBool,
    ) -> Vec<(String, PathBuf)> {
        let mut outputs = vec![];
        for (flag, codes, base) in [
            ("--write-subs", &self.manual, "manual"),
            ("--write-auto-subs", &self.automatic, "auto"),
        ] {
            if codes.is_empty() || cancel.load(Ordering::Acquire) {
                continue;
            }
            let mut cmd = Command::new(crate::extractor_path(tools));
            cmd.current_dir(tools)
                .env("DENO_NO_UPDATE_CHECK", "1")
                .args([
                    "--ignore-config",
                    "--no-plugin-dirs",
                    "--no-playlist",
                    "--no-cache-dir",
                    "--skip-download",
                    "--no-simulate",
                    "--no-overwrites",
                    "--ignore-errors",
                    "--proxy",
                    proxy,
                    "--socket-timeout",
                    "10",
                    "--retries",
                    "1",
                    "--no-js-runtimes",
                    "--js-runtimes",
                ])
                .arg(format!("deno:{}", tools.join("deno.exe").display()))
                .arg("--ffmpeg-location")
                .arg(tools)
                .arg("-P")
                .arg(work)
                .arg("-o")
                .arg(format!("{base}.%(ext)s"))
                .args([
                    flag,
                    "--sub-langs",
                    &codes.join(","),
                    "--sub-format",
                    "vtt/best",
                    "--convert-subs",
                    &self.format,
                ]);
            #[cfg(test)]
            let fixture = m.destination.join("fixture.json").is_file();
            #[cfg(not(test))]
            let fixture = false;
            if raw.is_some() {
                #[cfg(test)]
                if fixture {
                    cmd.arg("--enable-file-urls");
                }
                cmd.args(["--load-info-json", "-"]);
            } else if fixture {
                #[cfg(test)]
                cmd.args(["--enable-file-urls", "--load-info-json"])
                    .arg(m.destination.join("fixture.json"));
            } else {
                cmd.arg("--").arg(&m.request.url);
            }
            run(cmd, raw.clone(), cancel);
            for code in codes {
                outputs.push((
                    code.clone(),
                    work.join(format!("{base}.{code}.{}", self.format)),
                ));
            }
        }
        outputs
    }
}
fn run(mut cmd: Command, raw: Option<Arc<Vec<u8>>>, cancel: &AtomicBool) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED};
        cmd.creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED);
    }
    let Ok(mut child) = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };
    #[cfg(windows)]
    let Ok(_job) = crate::job::attach_and_resume(&child) else {
        let _ = child.kill();
        let _ = child.wait();
        return;
    };
    let mut stdin = child.stdin.take().unwrap();
    if let Some(data) = raw {
        thread::spawn(move || {
            let _ = stdin.write_all(&data);
        });
    } else {
        drop(stdin);
    }
    let start = Instant::now();
    while let Ok(None) = child.try_wait() {
        if cancel.load(Ordering::Acquire) || start.elapsed() > Duration::from_secs(90) {
            break;
        }
        thread::park_timeout(Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn language_lists_and_exact_codes() {
        let langs = languages(
            &serde_json::json!({"subtitles":{"live_chat":[{}],"en":[{"name":"English"}]},"automatic_captions":{"pt-BR":[{}],"x.*":[{}]}}),
        );
        assert!(langs.len() == 2 && !langs[0].automatic && langs[1].automatic);
        for code in ["all", "-en", "en.*", "en,es", "../x", "live_chat", ""] {
            assert!(!valid(code))
        }
    }
}
