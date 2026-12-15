use crate::media::youtube;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;

#[derive(Serialize)]
pub struct Links {
    urls: Vec<String>,
    invalid: usize,
    duplicates: usize,
}

pub fn parse(text: &str) -> Result<Links, String> {
    if text.len() > 1_048_576 {
        return Err("Use até 1 MiB de texto por importação.".into());
    }
    let mut seen = HashSet::new();
    let mut result = Links {
        urls: Vec::new(),
        invalid: 0,
        duplicates: 0,
    };
    for part in text.trim_start_matches('\u{feff}').split_whitespace() {
        let Some(url) = youtube(part.trim_matches([',', ';', '<', '>'])) else {
            result.invalid += 1;
            continue;
        };
        if seen.insert(url.clone()) {
            result.urls.push(url);
        } else {
            result.duplicates += 1;
        }
    }
    if result.urls.is_empty() {
        return Err("Nenhum link válido do YouTube encontrado.".into());
    }
    Ok(result)
}

#[derive(Clone, Serialize)]
pub struct Entry {
    id: String,
    title: String,
    channel: String,
    seconds: Option<u64>,
    available: bool,
}

pub fn entries(data: &Value) -> Vec<Entry> {
    data["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| {
            let raw = item["id"].as_str().unwrap_or_default();
            let valid = raw.len() == 11 && crate::media::valid_id(raw);
            let title = item["title"].as_str().unwrap_or_default();
            let blocked = matches!(
                item["availability"].as_str(),
                Some("private" | "premium_only" | "subscriber_only" | "needs_auth")
            ) || matches!(title, "[Private video]" | "[Deleted video]");
            Entry {
                id: if valid { raw.to_owned() } else { String::new() },
                title: title.chars().take(300).collect(),
                channel: item["channel"]
                    .as_str()
                    .or_else(|| item["uploader"].as_str())
                    .unwrap_or_default()
                    .chars()
                    .take(120)
                    .collect(),
                seconds: item["duration"].as_f64().map(|n| n as u64),
                available: valid && !blocked,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn text_normalizes_playlist_and_deduplicates_videos() {
        let input = concat!(
            "\u{feff}https://youtube.com/playlist?list=PLDi3BgFShKRyoEW2eyKAtV790PSGNVlzM&si=test\r\n",
            "https://youtu.be/abcdefghijk https://youtube.com/watch?v=abcdefghijk&list=PLabc\n",
            "https://music.youtube.com/watch?v=9xnRi9F-m40\nfile:///test\n--exec"
        );
        let parsed = parse(input).unwrap();
        assert_eq!(parsed.duplicates, 1);
        assert_eq!(parsed.invalid, 2);
        assert_eq!(parsed.urls.len(), 3);
        assert_eq!(
            parsed.urls[0],
            "https://www.youtube.com/playlist?list=PLDi3BgFShKRyoEW2eyKAtV790PSGNVlzM"
        );
        assert_eq!(
            parsed.urls[1],
            "https://www.youtube.com/watch?v=abcdefghijk"
        );
        assert!(parsed.urls[2].starts_with("https://music.youtube.com/"));
        assert!(parse(" \n --exec https://example.com").is_err());
        assert!(parse(&"a".repeat(1_048_577)).is_err());
    }

    #[test]
    fn playlist_preserves_positions_without_exposing_extractor_urls() {
        let data = json!({"entries":[
            {"id":"abcdefghijk","title":"A","duration":75.1,"url":"secret"},
            null,
            {"id":"1234567890A","availability":"private"},
            {"id":"aaaaaaaaaa/","title":"B"},
            {"id":"1234567890B","title":"C"}
        ]});
        let rows = entries(&data);
        assert_eq!(rows.len(), 5);
        assert!(rows[0].available && rows[4].available);
        assert_eq!(rows[0].seconds, Some(75));
        assert!(rows[1..4].iter().all(|row| !row.available));
        assert!(!serde_json::to_string(&rows).unwrap().contains("secret"));
    }
}
