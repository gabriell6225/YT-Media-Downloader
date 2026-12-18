use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

/// Signed milliseconds, including any lead-in retained by stream copy.
#[derive(Clone, Copy)]
pub struct Window {
    pub origin: i64,
    pub duration: i64,
}

fn parse(value: &str) -> Option<i64> {
    let (clock, ms) = value.rsplit_once(['.', ','])?;
    let mut fields = clock.rsplit(':');
    let seconds = fields.next()?.parse::<u32>().ok()?;
    let minutes = fields.next()?.parse::<u32>().ok()?;
    let hours = fields.next().unwrap_or("0").parse::<u32>().ok()?;
    if fields.next().is_some()
        || seconds >= 60
        || minutes >= 60
        || ms.len() != 3
        || !ms.bytes().all(|v| v.is_ascii_digit())
    {
        return None;
    }
    Some(
        ((hours as i64 * 60 + minutes as i64) * 60 + seconds as i64) * 1000
            + ms.parse::<i64>().ok()?,
    )
}

fn clock(ms: i64, vtt: bool) -> String {
    let sep = if vtt { '.' } else { ',' };
    format!(
        "{:02}:{:02}:{:02}{sep}{:03}",
        ms / 3600000,
        ms / 60000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

// WebVTT includes inline karaoke timestamps as well as ordinary markup.
fn inline(text: &str, origin: i64, start: i64, end: i64) -> String {
    let mut out = String::new();
    let mut last = start;
    for (i, part) in text.split('<').enumerate() {
        if i > 0 {
            if let Some((t, rest)) = part.split_once('>') {
                if let Some(time) = parse(t) {
                    let shifted = time - origin;
                    if shifted > last && shifted < end {
                        out.push_str(&format!("<{}>", clock(shifted, true)));
                        last = shifted;
                    }
                    out.push_str(rest);
                    continue;
                }
            }
            out.push('<');
        }
        out.push_str(part);
    }
    out
}

// FFmpeg's SRT conversion can leave blank rows before or inside the text
// of automatic captions. Only a new timing line (optionally preceded by
// its numeric index) starts another cue. Discard empty rows, not the text.
fn srt_blocks(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut lines = input
        .lines()
        .filter(|line| !line.trim().is_empty())
        .peekable();
    while let Some(line) = lines.next() {
        if line.trim().bytes().all(|b| b.is_ascii_digit())
            && lines.peek().is_some_and(|next| next.contains("-->"))
        {
            continue;
        }
        if line.contains("-->") && !out.is_empty() {
            out.push('\n');
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

impl Window {
    // Never modify the downloaded sidecar. Retrying a transfer must not
    // apply the same time shift twice.
    pub fn trim_file(self, path: &Path) -> Result<Option<PathBuf>, ()> {
        let meta = path.symlink_metadata().map_err(|_| ())?;
        if !meta.is_file() || meta.len() > 16 * 1024 * 1024 {
            return Err(());
        }
        let ext = path.extension().and_then(|e| e.to_str()).ok_or(())?;
        let text = fs::read_to_string(path).map_err(|_| ())?;
        let Some(trimmed) = self.trim(&text, ext == "vtt")? else {
            return Ok(None);
        };
        let mut out = tempfile::Builder::new()
            .prefix("cut-")
            .suffix(&format!(".{ext}"))
            .tempfile_in(path.parent().ok_or(())?)
            .map_err(|_| ())?;
        out.write_all(trimmed.as_bytes()).map_err(|_| ())?;
        Ok(Some(out.keep().map_err(|_| ())?.1))
    }

    fn trim(self, text: &str, vtt: bool) -> Result<Option<String>, ()> {
        if self.duration <= 0 {
            return Err(());
        }
        let normalized = text
            .trim_start_matches('\u{feff}')
            .replace("\r\n", "\n")
            .replace('\r', "\n");
        let normalized = if vtt {
            normalized
        } else {
            srt_blocks(&normalized)
        };
        let mut blocks = normalized
            .split("\n\n")
            .map(|s| s.trim_start_matches('\n'))
            .filter(|s| !s.trim().is_empty());
        let mut out = String::new();
        if vtt {
            let header = blocks
                .next()
                .filter(|s| s.starts_with("WEBVTT"))
                .ok_or(())?;
            for line in header.lines().filter(|s| !s.starts_with("X-TIMESTAMP-MAP")) {
                out.push_str(line);
                out.push('\n');
            }
            out.push('\n');
        }
        let mut count = 0;
        for block in blocks {
            let mut lines = block.lines();
            let first = lines.next().ok_or(())?;
            if vtt
                && matches!(
                    first.split_whitespace().next(),
                    Some("NOTE" | "STYLE" | "REGION")
                )
            {
                out.push_str(block);
                out.push_str("\n\n");
                continue;
            }
            let (id, timing) = if first.contains("-->") {
                (None, first)
            } else {
                (Some(first), lines.next().ok_or(())?)
            };
            let (a, b) = timing.split_once("-->").ok_or(())?;
            let b = b.trim_start();
            let (b, settings) = b.split_at(b.find(char::is_whitespace).unwrap_or(b.len()));
            let start = (parse(a.trim()).ok_or(())? - self.origin).max(0);
            let end = (parse(b).ok_or(())? - self.origin).min(self.duration);
            if start >= end {
                continue;
            }
            let body = lines.collect::<Vec<_>>().join("\n");
            if body.trim().is_empty() {
                continue;
            }
            count += 1;
            if !vtt {
                out.push_str(&format!("{count}\n"));
            } else if let Some(name) = id {
                out.push_str(name);
                out.push('\n');
            }
            out.push_str(&format!(
                "{} --> {}{settings}\n",
                clock(start, vtt),
                clock(end, vtt)
            ));
            if vtt {
                out.push_str(&inline(&body, self.origin, start, end));
            } else {
                out.push_str(&body);
            }
            out.push_str("\n\n");
        }
        Ok((count > 0).then_some(out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const CUT: Window = Window {
        origin: 975000,
        duration: 10000,
    };
    #[test]
    fn srt_overlap_bom_crlf_and_numbering() {
        let text="\u{feff}1\r\n00:16:12,000 --> 00:16:15,000\r\nfora\r\n\r\n2\r\n00:16:14,000 --> 00:16:16,100\r\nOlá\r\n<i>mundo</i>\r\n\r\n3\r\n00:16:20,000 --> 00:16:28,000\r\nfim";
        assert_eq!(CUT.trim(text,false).unwrap().unwrap(),"1\n00:00:00,000 --> 00:00:01,100\nOlá\n<i>mundo</i>\n\n2\n00:00:05,000 --> 00:00:10,000\nfim\n\n");
    }
    #[test]
    fn vtt_preserves_settings_and_retimes_inline() {
        let text="WEBVTT\nX-TIMESTAMP-MAP=LOCAL:00:00:00.000,MPEGTS:0\n\nSTYLE\n::cue { color:red }\n\nabc\n16:14.000 --> 16:30.000 align:start\n<c>Olá</c><16:14.999> <16:18.200>teste<16:25.000>";
        assert_eq!(CUT.trim(text,true).unwrap().unwrap(),"WEBVTT\n\nSTYLE\n::cue { color:red }\n\nabc\n00:00:00.000 --> 00:00:10.000 align:start\n<c>Olá</c> <00:00:03.200>teste\n\n");
    }
    #[test]
    fn ffmpeg_empty_rows_before_music_do_not_discard_subtitles() {
        let source="1070\n00:19:40,968 --> 00:19:40,978\n\n \n\n1071\n00:19:40,978 --> 00:19:45,553\n\n[música]\n\n1072\n00:19:45,553 --> 00:19:45,563\n\n \n\n1073\n00:19:45,563 --> 00:19:47,583\n\n[música]\n";
        let window = Window {
            origin: 975000,
            duration: 213954,
        };
        assert_eq!(window.trim(source,false).unwrap().unwrap(),"1\n00:03:25,978 --> 00:03:30,553\n[música]\n\n2\n00:03:30,563 --> 00:03:32,583\n[música]\n\n");
        assert_eq!(CUT.trim(source, false), Ok(None));
    }
    #[test]
    fn no_speech_and_invalid_input_are_distinct() {
        assert_eq!(
            CUT.trim("WEBVTT\n\n16:25.000 --> 16:26.000\nfora", true),
            Ok(None)
        );
        assert!(CUT.trim("1\nbad --> 00:00:03,000\nbad", false).is_err());
    }
}
