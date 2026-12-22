use super::*;
use std::path::Path;

pub(super) fn write(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, data)?;
    fs::rename(tmp, path)
}

impl Queue {
    pub fn restore(tools: PathBuf, default: PathBuf, dir: PathBuf) -> std::io::Result<Self> {
        let q = Self::load_queue(tools, default, dir)?;
        q.recover_published_work();
        Ok(q)
    }

    fn recover_published_work(&self) {
        // Startup is single-threaded. Resolve receipts only after portable
        // paths have been rebased, before exposing the queue to the scheduler.
        let mut tasks = self.tasks.lock().unwrap().clone();
        for task in &mut tasks {
            published_work::reconcile(task);
        }
        published_work::recover(&tasks);
        *self.tasks.lock().unwrap() = tasks;
    }

    fn load_queue(tools: PathBuf, default: PathBuf, dir: PathBuf) -> std::io::Result<Self> {
        fs::create_dir_all(&dir)?;
        let mut q = Queue::new(tools, default);
        q.private_work = Arc::new(Mutex::new(private_work::PrivateWork::new(&dir)));
        q.private_work.lock().unwrap().recover();
        q.store = Some(dir.join("queue.json"));
        let settings = dir.join("settings.json");
        if settings.exists() {
            let prefs = serde_json::from_slice::<Settings>(&fs::read(&settings)?)
                .ok()
                .map(Settings::upgraded)
                .filter(Settings::valid);
            if let Some(prefs) = prefs {
                *q.settings.lock().unwrap() = prefs;
            } else {
                fs::rename(
                    settings,
                    dir.join(format!(
                        "settings-invalid-{}.json",
                        SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_millis()
                    )),
                )?;
            }
        } else if let Ok(path) = fs::read_to_string(dir.join("destination.txt")) {
            if Path::new(&path).is_absolute() {
                q.settings.lock().unwrap().folder = path.into()
            }
        }
        let file = dir.join("queue.json");
        if !file.exists() {
            return Ok(q);
        }
        let result = serde_json::from_slice::<Vec<Task>>(&fs::read(&file)?);
        let Ok(mut tasks) = result else {
            fs::rename(
                file,
                dir.join(format!(
                    "queue-invalid-{}.json",
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis()
                )),
            )?;
            return Ok(q);
        };
        tasks.retain(|t| {
            let m = &t.media;
            !m.request.private
                && m.destination.is_absolute()
                && t.work.parent() == Some(m.destination.as_path())
                && t.work
                    .file_name()
                    .and_then(|s| s.to_str())
                    .and_then(|s| s.strip_prefix(".yt-media-"))
                    .is_some_and(|s| valid_work(s, m.id))
                && m.request.clone().validate().is_ok()
        });
        for task in &mut tasks {
            let m = &mut task.media;
            NEXT.fetch_max(m.id.saturating_add(1), Ordering::Relaxed);
            m.error = m.error.as_deref().map(crate::media::diagnostic);
            m.speed = 0.;
            m.eta = None;
        }
        *q.tasks.lock().unwrap() = tasks;
        Ok(q)
    }

    pub(super) fn schedule_save(&self) {
        if self.store.is_none() || self.save_pending.swap(true, Ordering::AcqRel) {
            return;
        }
        let q = self.clone();
        thread::spawn(move || {
            let _writer = q.disk.lock().unwrap();
            q.save_pending.store(false, Ordering::Release);
            q.save_latest();
        });
    }

    pub(super) fn persist_latest(&self) {
        let _writer = self.disk.lock().unwrap();
        self.save_latest();
    }

    // Always snapshot after acquiring the writer: slow saves cannot overwrite newer states.
    fn save_latest(&self) {
        // shutdown() owns the final synchronous pause snapshot under this same
        // writer lock. A late worker must not write into a reopened queue.
        if self.stopping.load(Ordering::Acquire) {
            return;
        }
        let snapshot = self.tasks.lock().unwrap().clone();
        if let Err(e) = self.save_live(&snapshot) {
            eprintln!("{e}")
        }
    }

    // Only changes already applied in memory may be retried (never a rejected
    // resume or removal). A successful save supersedes any pending retry.
    pub(super) fn save_live(&self, tasks: &[Task]) -> Result<(), String> {
        let result = self.save(tasks);
        if result.is_err() && !self.stopping.load(Ordering::Acquire) {
            *self.retry_at.lock().unwrap() = Some(Instant::now() + Duration::from_secs(5));
        }
        result
    }

    #[cfg(any(windows, test))]
    pub(super) fn retry_if_due(&self, now: Instant) {
        if !self.retry_at.lock().unwrap().is_some_and(|at| at <= now) {
            return;
        }
        let Ok(_writer) = self.disk.try_lock() else {
            return;
        };
        // Recheck under the writer lock. Retry once, with fresh state, even
        // if the original snapshot included a worker that has since exited.
        if self.stopping.load(Ordering::Acquire)
            || self
                .retry_at
                .lock()
                .unwrap()
                .take_if(|at| *at <= now)
                .is_none()
        {
            return;
        }
        let snapshot = self.tasks.lock().unwrap().clone();
        if let Err(e) = self.save(&snapshot) {
            eprintln!("{e}");
        }
    }

    pub(super) fn save(&self, tasks: &[Task]) -> Result<(), String> {
        let Some(path) = &self.store else {
            return Ok(());
        };
        if tasks
            .iter()
            .any(|t| t.media.finished_at > 0 && !t.media.request.private)
            && statistics::record(path, tasks, false).is_err()
        {
            eprintln!("Falha ao gravar as estatísticas locais.");
        }
        let keep: Vec<_> = tasks
            .iter()
            .filter(|t| !t.removed && !t.media.request.private)
            .collect();
        #[cfg(test)]
        self.hooks.reach(test_support::Point::BeforeSave);
        write(path, &serde_json::to_vec(&keep).map_err(|e| e.to_string())?)
            .map_err(|e| format!("Não foi possível salvar a fila: {e}"))?;
        *self.retry_at.lock().unwrap() = None;
        Ok(())
    }

    #[cfg(windows)]
    pub fn destination(&self, id: Option<u64>) -> Result<PathBuf, String> {
        match id {
            None => Ok(self.settings.lock().unwrap().folder.clone()),
            Some(id) => self
                .list()
                .into_iter()
                .find(|m| m.id == id)
                .map(|m| {
                    m.file
                        .as_ref()
                        .and_then(|p| Path::new(p).parent())
                        .map(Path::to_path_buf)
                        .unwrap_or(m.destination)
                })
                .ok_or("Download ausente".into()),
        }
    }
    #[cfg(windows)]
    pub fn recycle(&self, id: u64) -> Result<(), String> {
        let media = self
            .list()
            .into_iter()
            .find(|m| m.id == id && m.state == Status::Done)
            .ok_or("Download não concluído")?;
        let mut paths = vec![];
        for name in media.files {
            let p = PathBuf::from(name);
            if !p.exists() {
                continue;
            }
            let parent = p.parent().ok_or("Arquivo sem pasta.")?;
            if (parent != media.destination
                && (parent.parent() != Some(media.destination.as_path())
                    || !parent
                        .symlink_metadata()
                        .is_ok_and(|m| !library::linked(&m))))
                || !p.is_file()
                || p.is_symlink()
                || !matches!(
                    p.extension().and_then(|s| s.to_str()),
                    Some(
                        "srt"
                            | "vtt"
                            | "mkv"
                            | "mp4"
                            | "webm"
                            | "ogg"
                            | "opus"
                            | "aac"
                            | "m4a"
                            | "mp3"
                    )
                )
            {
                return Err("O caminho do arquivo mudou. Confira a pasta.".into());
            }
            paths.push(p)
        }
        if paths.is_empty() {
            return Err("Arquivo não encontrado.".into());
        }
        let message = if paths.len() == 1 {
            paths[0].display().to_string()
        } else {
            format!(
                "{} arquivos da playlist em {}",
                paths.len(),
                media.destination.display()
            )
        };
        if rfd::MessageDialog::new()
            .set_title("Enviar à Lixeira?")
            .set_description(&message)
            .set_buttons(rfd::MessageButtons::YesNo)
            .show()
            == rfd::MessageDialogResult::Yes
        {
            trash::delete_all(&paths).map_err(|e| e.to_string())?;
            self.control(Some(id), Action::Remove)?;
        }
        Ok(())
    }
}

// Portable state is kept next to the executable. Rebase only paths inside the moved tree.
impl Queue {
    pub fn portable(tools: PathBuf, root: &Path) -> std::io::Result<Self> {
        let dir = root.join("Data");
        let default = root.join("Downloads");
        fs::create_dir_all(&default)?;
        // Do not inspect the previous portable location during recovery.
        let q = Self::load_queue(tools, default, dir.clone())?;
        let marker = dir.join("location.json");
        if marker.exists() {
            let previous: PathBuf = serde_json::from_slice(&fs::read(&marker)?)?;
            if previous != root && previous.is_absolute() && previous.parent().is_some() {
                let rebase = |path: &mut PathBuf| {
                    if let Ok(rel) = path.strip_prefix(&previous) {
                        if rel
                            .components()
                            .all(|c| matches!(c, std::path::Component::Normal(_)))
                        {
                            *path = root.join(rel)
                        }
                    }
                };
                let mut index = q.audio_index();
                if !index.0.is_empty() {
                    for file in index.0.values_mut().flatten() {
                        rebase(file)
                    }
                    write(&dir.join("audio-index.json"), &serde_json::to_vec(&index)?)?;
                }
                let mut prefs = q.settings.lock().unwrap();
                rebase(&mut prefs.folder);
                if let Some(folder) = &mut prefs.audio_folder {
                    rebase(folder)
                }
                write(
                    &dir.join("settings.json"),
                    &serde_json::to_vec_pretty(&*prefs)?,
                )?;
                let mut tasks = q.tasks.lock().unwrap();
                for t in tasks.iter_mut() {
                    rebase(&mut t.work);
                    rebase(&mut t.media.destination);
                    for f in t.media.files.iter_mut().chain(t.media.file.iter_mut()) {
                        let mut path = PathBuf::from(&*f);
                        rebase(&mut path);
                        *f = path.to_string_lossy().into_owned();
                    }
                }
                q.save(&tasks).map_err(std::io::Error::other)?;
            }
        }
        write(&marker, &serde_json::to_vec(root)?)?;
        q.recover_published_work();
        Ok(q)
    }
}

// Legacy folders contained just the task id. Never adopt another task's work.
fn valid_work(name: &str, id: u64) -> bool {
    let id = id.to_string();
    name == id
        || name.split_once('-').is_some_and(|(stamp, suffix)| {
            suffix == id && !stamp.is_empty() && stamp.bytes().all(|b| b.is_ascii_digit())
        })
}

#[test]
fn restored_folder_belongs_to_its_task() {
    assert!(valid_work("1234-8", 8));
    assert!(valid_work("8", 8));
    for name in ["9", "-8", "1234-9", "1-2-8", "0-08", "../8", "0-8.tmp"] {
        assert!(!valid_work(name, 8));
    }
}
