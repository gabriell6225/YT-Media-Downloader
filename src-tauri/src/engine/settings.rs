use super::*;
use serde::Serialize;

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    version: u8,
    #[serde(default)]
    pub(super) pattern: String,
    #[serde(default)]
    watch_clipboard: bool,
    #[serde(default = "enabled")]
    auto_updates: bool,
    #[serde(default)]
    theme: String,
    #[serde(default)]
    accent: String,
    advanced: bool,
    sound: bool,
    video: String,
    quality: String,
    audio: String,
    bitrate: String,
    #[serde(alias = "limit")]
    pub(super) bandwidth: u32,
    #[serde(default = "parallel_default")]
    pub(super) parallel: usize,
    #[serde(default)]
    pub(super) metadata: bool,
    #[serde(default)]
    notifications: bool,
    #[serde(default)]
    pub(super) organization: Group,
    pub(super) folder: PathBuf,
    pub(super) audio_folder: Option<PathBuf>,
}
fn enabled() -> bool {
    true
}
fn parallel_default() -> usize {
    2
}
impl Settings {
    pub(super) fn upgraded(mut self) -> Self {
        if self.version == 1 {
            self.bandwidth = self.bandwidth.saturating_mul(1024);
            self.version = 2;
        }
        self
    }
    pub(super) fn defaults(folder: PathBuf) -> Self {
        Self {
            version: 2,
            pattern: String::new(),
            watch_clipboard: false,
            auto_updates: true,
            theme: String::new(),
            accent: String::new(),
            advanced: false,
            sound: false,
            video: "MP4".into(),
            quality: "1080p".into(),
            audio: "MP3".into(),
            bitrate: "192 kbps".into(),
            bandwidth: 0,
            parallel: 2,
            metadata: false,
            notifications: false,
            organization: Group::Flat,
            folder,
            audio_folder: None,
        }
    }
    pub(super) fn destination(&self, audio: bool) -> PathBuf {
        if audio {
            self.audio_folder.as_ref().unwrap_or(&self.folder).clone()
        } else {
            self.folder.clone()
        }
    }
    pub(super) fn valid(&self) -> bool {
        self.version == 2
            && library::valid_pattern(&self.pattern)
            && matches!(self.theme.as_str(), "" | "ocean" | "graphite")
            && matches!(self.accent.as_str(), "" | "blue" | "mint" | "rose")
            && (1..=4).contains(&self.parallel)
            && (self.bandwidth == 0 || (1024..=1_073_741_824).contains(&self.bandwidth))
            && self.folder.is_absolute()
            && self.audio_folder.as_ref().is_none_or(|p| p.is_absolute())
            && matches!(self.video.as_str(), "MP4" | "WEBM" | "MKV")
            && matches!(
                self.quality.as_str(),
                "4K" | "1440p" | "1080p" | "720p" | "480p" | "360p"
            )
            && matches!(
                self.audio.as_str(),
                "Original otimizado" | "Original" | "MP3" | "AAC" | "Opus" | "OGG Vorbis"
            )
            && matches!(
                self.bitrate.as_str(),
                "128 kbps" | "192 kbps" | "256 kbps" | "320 kbps"
            )
    }
    fn migrate(&mut self, legacy: serde_json::Value) {
        let mut next = self.clone();
        if let (Some(format), Some(quality)) =
            (legacy["format"].as_str(), legacy["quality"].as_str())
        {
            next.sound = !matches!(format, "MP4" | "WEBM");
            if next.sound {
                next.audio = format.into();
                next.bitrate = quality.into();
            } else {
                next.video = format.into();
                next.quality = quality.into();
            }
        }
        next.bandwidth = 1024
            * legacy["limit"]
                .as_u64()
                .filter(|v| *v <= 1_048_576)
                .unwrap_or_default() as u32;
        if next.valid() {
            *self = next
        }
    }
}
impl Queue {
    pub fn load_settings(&self, legacy: serde_json::Value) -> Result<(Settings, Settings), String> {
        let mut prefs = self.settings.lock().unwrap();
        let path = self.store.as_ref().unwrap().with_file_name("settings.json");
        if !path.exists() {
            let mut next = prefs.clone();
            next.migrate(legacy);
            storage::write(&path, &serde_json::to_vec_pretty(&next).unwrap())
                .map_err(|e| e.to_string())?;
            *prefs = next;
        }
        Ok((
            prefs.clone(),
            Settings::defaults(self.default_folder.clone()),
        ))
    }
    pub fn save_settings(&self, next: Settings) -> Result<(), String> {
        if !next.valid() {
            return Err("Confira as preferências e o limite de velocidade.".into());
        }
        let mut prefs = self.settings.lock().unwrap();
        let mut picked = self.picked.lock().unwrap();
        for folder in std::iter::once(&next.folder).chain(&next.audio_folder) {
            if folder != &prefs.folder
                && Some(folder) != prefs.audio_folder.as_ref()
                && folder != &self.default_folder
                && !(picked.contains(folder) && folder.is_dir())
            {
                return Err("Escolha uma pasta disponível pelo seletor.".into());
            }
        }
        let path = self.store.as_ref().unwrap().with_file_name("settings.json");
        storage::write(&path, &serde_json::to_vec_pretty(&next).unwrap())
            .map_err(|e| e.to_string())?;
        *prefs = next;
        picked.clear();
        drop(picked);
        drop(prefs);
        self.pump();
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_separate_folders_and_restart() {
        let root = super::super::tests::temp();
        let videos = root.join("Vídeos");
        let audio = root.join("Músicas");
        fs::create_dir(&audio).unwrap();
        fs::write(root.join("destination.txt"), videos.to_str().unwrap()).unwrap();
        let restore = || Queue::restore(root.clone(), root.clone(), root.clone()).unwrap();
        let q = restore();
        let (mut prefs, defaults) = q
            .load_settings(serde_json::json!({"format":"Opus","quality":"256 kbps","limit":512}))
            .unwrap();
        assert!(
            prefs.sound
                && prefs.audio == "Opus"
                && prefs.bitrate == "256 kbps"
                && prefs.bandwidth == 524288
        );
        assert_eq!(prefs.folder, videos);
        prefs.audio_folder = Some(audio.clone());
        assert!(q.save_settings(prefs.clone()).is_err());
        q.picked.lock().unwrap().push(audio.clone());
        prefs.advanced = true;
        q.save_settings(prefs.clone()).unwrap();
        let (saved, _) = restore().load_settings(serde_json::Value::Null).unwrap();
        assert!(saved == prefs);
        assert_eq!(saved.destination(true), audio);
        assert_eq!(saved.destination(false), videos);
        q.save_settings(defaults.clone()).unwrap();
        assert!(restore().load_settings(serde_json::Value::Null).unwrap().0 == defaults);
        fs::remove_dir_all(root).unwrap();
    }
}
