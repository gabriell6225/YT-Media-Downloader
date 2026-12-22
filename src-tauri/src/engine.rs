mod automation;
mod bandwidth;
mod clip;
#[cfg(windows)]
pub use automation::PowerStatus;
pub use clip::Clip;
mod prepare;
mod private_work;
mod published_work;
pub use prepare::{Candidate, Interest};
mod library;
mod music;
pub use music::Album;
mod settings;
mod statistics;
mod storage;
use crate::media::{Media, Request, Status};
pub use library::{Conflict, Group};
use serde::Deserialize;
pub use settings::Settings;
pub use statistics::Outcome;
use std::{
    fs,
    io::{BufRead, BufReader},
    path::PathBuf,
    process::Stdio,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Pause,
    Resume,
    Remove,
    Prioritize,
    Clear,
}

#[derive(serde::Serialize, Deserialize, Clone)]
struct Task {
    media: Media,
    work: PathBuf,
    #[serde(skip)]
    running: Option<Arc<AtomicBool>>,
    #[serde(skip)]
    worker: Option<thread::Thread>,
    // The worker owns finalization until its epilogue, including on I/O error.
    #[serde(skip)]
    publishing: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cleanup_marker: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    publication: Option<published_work::Receipt>,
    #[serde(skip)]
    removed: bool,
    #[serde(skip)]
    held: bool,
    #[serde(skip)]
    attempts: u8,
    #[serde(skip)]
    interest: Option<(Interest, Instant)>,
    #[serde(skip)]
    promoted: Option<Instant>,
}

impl Task {
    fn finish_interrupted_publication(&mut self, at: u64) {
        let media = &mut self.media;
        media.state = Status::Done;
        media.percent = 100.;
        media.phase = "Concluído".into();
        media.finished_at = at;
        if media.request.captions.is_some() && media.caption_warning.is_empty() {
            media.caption_warning =
                "Encerramento durante a finalização. Confira as legendas.".into();
        }
    }

    fn cancel_worker(&self) {
        if let Some(cancel) = &self.running {
            cancel.store(true, Ordering::Release);
            if let Some(worker) = &self.worker {
                worker.unpark();
            }
        }
    }

    fn resume(&mut self) {
        self.attempts = 0;
        self.promoted = None;
        self.media.state = Status::Active;
        self.media.phase = "Na fila".into();
        self.media.error = None;
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BatchItem {
    #[serde(default)]
    album: Option<Album>,
    #[serde(default)]
    position: usize,
    request: Request,
    title: String,
    #[serde(default)]
    playlist: String,
}
impl BatchItem {
    pub fn single(request: Request) -> Self {
        Self {
            request,
            title: String::new(),
            album: None,
            position: 1,
            playlist: String::new(),
        }
    }
}

#[derive(Clone)]
pub struct Queue {
    artwork: Arc<Mutex<music::Artwork>>,
    audio_files: Arc<Mutex<library::AudioIndex>>,
    pub(crate) tools: PathBuf,
    #[cfg(test)]
    folder: PathBuf,
    pub(crate) picked: Arc<Mutex<Vec<PathBuf>>>,
    settings: Arc<Mutex<Settings>>,
    governor: bandwidth::Governor,
    default_folder: PathBuf,
    store: Option<PathBuf>,
    private_work: Arc<Mutex<private_work::PrivateWork>>,
    pub(crate) preview: Arc<crate::preview::Probe>,
    prepared: Arc<crate::preview::Probe>,
    preparing: Arc<Mutex<prepare::Pool>>,
    #[cfg(test)]
    lookup: Option<prepare::Lookup>,
    #[cfg(test)]
    hooks: Arc<test_support::Hooks>,
    tasks: Arc<Mutex<Vec<Task>>>,
    // Serialize durable changes, but never wait for the disk while holding the task lock.
    disk: Arc<Mutex<()>>,
    save_pending: Arc<AtomicBool>,
    retry_at: Arc<Mutex<Option<Instant>>>,
    power: Arc<Mutex<automation::Power>>,
    stopping: Arc<AtomicBool>,
    // Updated under disk, after the bounded worker drain.
    publication_closed: Arc<AtomicBool>,
}
static NEXT: AtomicU64 = AtomicU64::new(1);

impl Queue {
    pub fn new(tools: PathBuf, folder: PathBuf) -> Self {
        Self {
            tools,
            artwork: Default::default(),
            audio_files: Default::default(),
            #[cfg(test)]
            folder: folder.clone(),
            picked: Default::default(),
            governor: Default::default(),
            settings: Arc::new(Mutex::new(Settings::defaults(folder.clone()))),
            private_work: Arc::new(Mutex::new(private_work::PrivateWork::new(&folder))),
            default_folder: folder,
            store: None,
            preview: Default::default(),
            prepared: Default::default(),
            preparing: Default::default(),
            #[cfg(test)]
            lookup: None,
            #[cfg(test)]
            hooks: Default::default(),
            tasks: Default::default(),
            disk: Default::default(),
            save_pending: Default::default(),
            retry_at: Default::default(),
            power: Default::default(),
            stopping: Default::default(),
            publication_closed: Default::default(),
        }
    }
    pub fn retry_private_cleanup(&self) -> bool {
        self.private_work.lock().unwrap().retry()
    }
    fn release_work(&self, work: &std::path::Path, private: bool) {
        if private {
            self.private_work.lock().unwrap().release(work);
        } else {
            let _ = fs::remove_dir_all(work);
        }
    }
    pub fn list(&self) -> Vec<Media> {
        let mut media: Vec<_> = self
            .tasks
            .lock()
            .unwrap()
            .iter()
            .rev()
            .filter(|t| !t.removed)
            .map(|t| {
                let mut m = t.media.clone();
                if let (Some(promoted), Some(timing)) = (t.promoted, m.timing.as_mut()) {
                    if m.priority && m.state == Status::Active {
                        timing.waiting_ms = Some(promoted.elapsed().as_millis() as u64);
                    }
                }
                m.transferring =
                    t.running.is_some() && m.state == Status::Active && m.phase != "Na fila";
                m
            })
            .collect();
        media.sort_by_key(|m| !m.priority);
        media
    }
    #[cfg(test)]
    pub fn add(&self, request: Request) -> Result<u64, String> {
        Ok(self.add_batch(vec![BatchItem::single(request)], false)?[0])
    }
    #[cfg(test)]
    pub fn add_batch(&self, items: Vec<BatchItem>, use_picked: bool) -> Result<Vec<u64>, String> {
        self.submit(items, use_picked, Conflict::Ask)
    }
    #[cfg(test)]
    pub fn submit(
        &self,
        items: Vec<BatchItem>,
        use_picked: bool,
        policy: Conflict,
    ) -> Result<Vec<u64>, String> {
        self.enqueue(items, use_picked, policy, None)
    }
    pub fn enqueue(
        &self,
        items: Vec<BatchItem>,
        use_picked: bool,
        policy: Conflict,
        scheduled_at: Option<u64>,
    ) -> Result<Vec<u64>, String> {
        let folder = if use_picked {
            let picked = self.picked.lock().unwrap();
            Some(picked.last().cloned().ok_or("Escolha uma pasta.")?)
        } else {
            None
        };
        if items.is_empty() || items.len() > 300 {
            return Err("Selecione entre 1 e 300 itens.".into());
        }
        let settings = self.settings.lock().unwrap().clone();
        let _writer = self.disk.lock().unwrap();
        if self.stopping.load(Ordering::Acquire) {
            return Err("Aplicativo encerrando.".into());
        }
        let mut tasks = self.tasks.lock().unwrap().clone();
        automation::validate(scheduled_at)?;
        let mut index = library::Index::default();
        let audio = self.audio_index();
        let mut accepted = vec![];
        let mut duplicates = vec![];
        for (i, mut item) in items.into_iter().enumerate() {
            if item.position == 0 {
                item.position = i + 1;
            }
            item.request = item.request.validate()?;
            let dest = folder
                .clone()
                .unwrap_or_else(|| settings.destination(item.request.audio()));
            if !matches!(policy, Conflict::Copy)
                && (audio.conflict(&item.request, &dest)
                    || index.conflict(&item.request, &dest, &tasks, settings.organization)
                    || accepted
                        .iter()
                        .any(|prior: &BatchItem| prior.request == item.request))
            {
                duplicates.push((i + 1).to_string());
                continue;
            }
            accepted.push(item)
        }
        if !duplicates.is_empty() && matches!(policy, Conflict::Ask) {
            return Err(format!("DUPLICATE|{}", duplicates.join(",")));
        }
        let items = accepted;
        if items.is_empty() {
            return Ok(vec![]);
        }
        if tasks.len() + items.len() > 300 {
            let free = 300_usize.saturating_sub(tasks.len());
            return Err(format!("A fila tem {free} vagas. Selecione menos itens."));
        }
        // Prepare a private copy. Publish only the new tasks after committing the whole batch.
        let before = tasks.len();
        let mut ids = Vec::with_capacity(items.len());
        let result = items.into_iter().enumerate().try_for_each(|(i, item)| {
            let dest = folder
                .clone()
                .unwrap_or_else(|| settings.destination(item.request.audio()));
            let id = self
                .stage(item, dest, &mut tasks, settings.metadata)
                .map_err(|e| format!("Item {} · {e}", i + 1))?;
            ids.push(id);
            Ok::<(), String>(())
        });
        if let Some(&first) = ids.first() {
            for t in &mut tasks[before..] {
                if scheduled_at.is_some() {
                    t.media.state = Status::Scheduled;
                    t.media.scheduled_at = scheduled_at;
                }
                t.media.batch_id = first;
                t.media.organization = settings.organization;
                t.media.pattern.clone_from(&settings.pattern);
            }
        }
        if let Err(e) = result.and_then(|_| self.save(&tasks)) {
            for task in tasks.drain(before..) {
                if task.media.request.private {
                    self.release_work(&task.work, true);
                } else {
                    let _ = fs::remove_dir(task.work);
                }
            }
            return Err(e);
        }
        self.preparing
            .lock()
            .unwrap()
            .apply_interests(&mut tasks[before..]);
        self.disarm();
        self.tasks.lock().unwrap().extend(tasks.drain(before..));
        drop(_writer);
        self.pump();
        Ok(ids)
    }
    fn stage(
        &self,
        item: BatchItem,
        folder: PathBuf,
        tasks: &mut Vec<Task>,
        metadata: bool,
    ) -> Result<u64, String> {
        let request = item.request.validate()?;
        if request.url.contains("/playlist?") {
            return Err("Analise a playlist e selecione os vídeos antes de iniciar.".into());
        }
        if let Some(clip) = request.clip {
            if self
                .preview
                .metadata(&request.url)
                .and_then(|m| m.seconds)
                .is_some_and(|d| clip.end as f64 > d + 0.5)
            {
                return Err("Intervalo de recorte fora da duração da mídia.".into());
            }
        }
        if let Some(selection) = &request.selection {
            let meta = self
                .preview
                .metadata(&request.url)
                .ok_or("Análise expirada. Atualize a prévia e confira as faixas.")?;
            crate::tracks::Track::check(
                &meta.tracks,
                selection,
                &request.format,
                request.height(),
            )?;
        }
        for exe in ["yt-dlp.exe", "ffmpeg.exe", "ffprobe.exe", "deno.exe"] {
            if !self.tools.join(exe).is_file() {
                return Err(format!("{exe} ausente. Reinstale o aplicativo."));
            }
        }

        fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let work = if request.private {
            self.private_work
                .lock()
                .unwrap()
                .create()
                .map_err(|_| "Não foi possível preparar o temporário privado.")?
        } else {
            let work = folder.join(format!(".yt-media-{stamp}-{id}"));
            fs::create_dir(&work).map_err(|e| format!("Não foi possível gravar na pasta: {e}"))?;
            work
        };
        let mut media = Media::new(id, request);
        media.destination = folder;
        media.position = item.position;
        media.album = item.album.filter(|a| {
            a.total >= item.position
                && a.total <= 10000
                && a.name.len() <= 1024
                && a.artist.len() <= 1024
        });
        media.playlist = item.playlist.chars().take(300).collect();
        media.metadata = metadata && media.request.format != "Original";
        if !item.title.is_empty() {
            media.title = item.title.chars().take(300).collect();
            if let Some((_, id)) = media.request.url.split_once("?v=") {
                media.thumbnail = Some(format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"));
            }
        }
        if let Some(meta) = self.preview.metadata(&media.request.url) {
            media.title = meta.title;
            media.thumbnail = meta.thumbnail;
            media.duration = Some(meta.duration);
            if !meta.channel.is_empty() {
                media.channel = meta.channel
            }
        }
        tasks.push(Task {
            media,
            work,
            running: None,
            worker: None,
            publishing: false,
            cleanup_marker: None,
            publication: None,
            removed: false,
            held: false,
            attempts: 0,
            interest: None,
            promoted: None,
        });
        Ok(id)
    }
    pub fn shutdown(&self) {
        if self.stopping.swap(true, Ordering::AcqRel) {
            return;
        }
        self.disarm();
        self.preview.stop();
        self.preparing.lock().unwrap().stop();
        // No new publication can start after stopping. The first save protects
        // pauses; a worker already past the boundary may still finish captions.
        let finishing = self
            .tasks
            .lock()
            .unwrap()
            .iter()
            .any(|t| t.publishing && !t.removed && !t.media.request.private);
        if let Err(e) = self.control_inner(None, Action::Pause, true) {
            eprintln!("Falha ao salvar a fila no encerramento: {e}");
        }
        let deadline = Instant::now() + Duration::from_secs(4);
        while Instant::now() < deadline {
            if !self
                .tasks
                .lock()
                .unwrap()
                .iter()
                .any(|t| t.running.is_some())
            {
                break;
            }
            thread::sleep(
                Duration::from_millis(50).min(deadline.saturating_duration_since(Instant::now())),
            );
        }
        {
            // A publisher either registered its file under this writer or
            // must discard its staging file. Never join a slow copy here.
            let _writer = self.disk.lock().unwrap();
            self.publication_closed.store(true, Ordering::Release);
            let mut tasks = self.tasks.lock().unwrap();
            for task in tasks.iter_mut().filter(|t| t.publishing) {
                task.cancel_worker();
                let media = &mut task.media;
                media.speed = 0.;
                media.priority = false;
                if media.completed > 0 {
                    task.publication = None;
                    task.finish_interrupted_publication(statistics::now());
                } else {
                    media.state = Status::Paused;
                }
            }
            let snapshot = finishing.then(|| tasks.clone());
            drop(tasks);
            if let Some(snapshot) = snapshot {
                if let Err(e) = self.save(&snapshot) {
                    eprintln!("Falha ao finalizar a fila no encerramento: {e}");
                }
            }
        }
        let mut tasks = self.tasks.lock().unwrap();
        for t in tasks
            .iter()
            .filter(|t| t.media.request.private && t.running.is_none())
        {
            self.release_work(&t.work, true);
        }
        tasks.retain(|t| !t.media.request.private);
    }
    pub fn control(&self, id: Option<u64>, action: Action) -> Result<(), String> {
        self.control_inner(id, action, false)
    }
    fn control_inner(&self, id: Option<u64>, action: Action, closing: bool) -> Result<(), String> {
        if matches!(action, Action::Clear) {
            if id.is_some() {
                return Err("Ação inválida.".into());
            }
            let _writer = self.disk.lock().unwrap();
            if self.stopping.load(Ordering::Acquire) {
                return Err("Aplicativo encerrando.".into());
            }
            let mut snapshot = self.tasks.lock().unwrap().clone();
            let mut cleared = Vec::new();
            snapshot.retain(|t| {
                if t.media.state == Status::Done && t.running.is_none() && !t.removed {
                    cleared.push(t.media.id);
                    return false;
                }
                true
            });
            self.save(&snapshot)?;
            self.tasks
                .lock()
                .unwrap()
                .retain(|t| !cleared.contains(&t.media.id));
            return Ok(());
        }
        if id.is_none() && matches!(action, Action::Remove | Action::Prioritize) {
            return Err("Selecione um item.".into());
        }
        if matches!(action, Action::Prioritize) {
            let mut tasks = self.tasks.lock().unwrap();
            if self.stopping.load(Ordering::Acquire) {
                return Err("Aplicativo encerrando.".into());
            }
            let chosen = tasks
                .iter()
                .find(|t| !t.removed && Some(t.media.id) == id && t.media.state == Status::Active)
                .ok_or("Priorize um download ativo ou na fila.")?;
            let enable = !chosen.media.priority;
            for t in tasks.iter_mut() {
                t.media.priority = enable && Some(t.media.id) == id;
                if t.running.is_none() {
                    t.promoted = (t.media.priority && !t.media.request.private).then(Instant::now);
                    if t.media.priority && !t.media.request.private {
                        t.media.timing = None;
                        t.media.first_progress_ms = None;
                        t.media.cache_hit = false;
                    }
                }
            }
            drop(tasks);
            self.pump();
            self.schedule_save();
            return Ok(());
        }
        let writer = self.disk.lock().unwrap();
        if self.stopping.load(Ordering::Acquire) && !closing {
            return Err("Aplicativo encerrando.".into());
        }
        let mut tasks = self.tasks.lock().unwrap();
        if id.is_some_and(|n| !tasks.iter().any(|t| !t.removed && t.media.id == n)) {
            return Err("Item não encontrado.".into());
        }
        self.disarm();

        // Pausing must stop the transfer even when queue.json cannot be written.
        if matches!(action, Action::Pause) {
            let mut durable = id.is_none();
            for task in tasks.iter_mut().filter(|t| {
                !t.removed
                    && !t.publishing
                    && id.is_none_or(|n| n == t.media.id)
                    && t.media.state == Status::Active
            }) {
                durable |= !task.media.request.private;
                task.promoted = None;
                task.media.state = Status::Paused;
                task.media.priority = false;
                task.media.speed = 0.;
                task.cancel_worker();
            }
            let snapshot = durable.then(|| tasks.clone());
            drop(tasks);
            let saved = snapshot
                .as_deref()
                .map_or(Ok(()), |tasks| self.save_live(tasks));
            drop(writer);
            self.pump();
            return saved;
        }

        // Only the writer lock spans I/O. A snapshot can contain live cancellation
        // flags, so never signal a worker or publish the snapshot wholesale.
        let mut snapshot = tasks.clone();
        drop(tasks);
        let mut cleanup = None;
        match action {
            Action::Resume => {
                let mut targets = std::collections::HashSet::new();
                let mut durable = false;
                for task in snapshot.iter_mut().filter(|t| {
                    !t.removed
                        && id.is_none_or(|n| n == t.media.id)
                        && (t.media.state == Status::Paused
                            || (id.is_some() && t.media.state == Status::Error))
                }) {
                    if !task.media.destination.is_dir() {
                        return Err("Pasta de destino indisponível.".into());
                    }
                    fs::create_dir_all(&task.work).map_err(|e| e.to_string())?;
                    targets.insert(task.media.id);
                    durable |= !task.media.request.private;
                    task.resume();
                }
                if durable {
                    self.save(&snapshot)?;
                }
                // A canceled worker may have exited during the save. Preserve
                // its current handles and all unrelated workers' progress.
                for task in self.tasks.lock().unwrap().iter_mut() {
                    if targets.contains(&task.media.id) {
                        task.resume();
                    }
                }
            }
            Action::Remove => {
                let target = snapshot
                    .iter_mut()
                    .find(|t| !t.removed && Some(t.media.id) == id)
                    .ok_or("Item não encontrado.")?;
                target.removed = true;
                if !target.media.request.private {
                    self.save(&snapshot)?;
                }
                let mut tasks = self.tasks.lock().unwrap();
                if let Some(index) = tasks.iter().position(|t| Some(t.media.id) == id) {
                    let task = &mut tasks[index];
                    if task.running.is_some() {
                        // The writer also guards each final link/rename. A
                        // committed name survives removal, later ones must stop.
                        task.removed = true;
                        task.cancel_worker();
                    } else {
                        let task = tasks.remove(index);
                        if task.media.state != Status::Done {
                            cleanup = Some((task.work, task.media.request.private));
                        }
                    }
                }
            }
            _ => unreachable!("other actions handled above"),
        }
        drop(writer);
        self.pump();
        if let Some((path, private)) = cleanup {
            self.release_work(&path, private);
        }
        Ok(())
    }
    // A paused process keeps its slot until it exits. Never start two writers for one task.
    fn pump(&self) {
        if self.stopping.load(Ordering::Acquire) {
            return;
        }
        let settings = self.settings.lock().unwrap().clone();
        let mut tasks = self.tasks.lock().unwrap();
        if self.stopping.load(Ordering::Acquire) {
            return;
        }
        let running = tasks.iter().filter(|t| t.running.is_some()).count();
        let free = settings.parallel.saturating_sub(running);
        self.prepare(&mut tasks, settings.parallel, free);
        for t in tasks
            .iter_mut()
            .filter(|t| t.promoted.is_some() && t.media.priority)
        {
            let timing = t.media.timing.get_or_insert_default();
            timing.parallel = settings.parallel;
            timing.bytes_per_second = settings.bandwidth;
            if !t.held && timing.ready_ms.is_none() {
                timing.ready_ms = t.promoted.map(|t| t.elapsed().as_millis() as u64);
            }
        }
        let priority = tasks
            .iter()
            .find(|t| !t.removed && t.media.priority && t.media.state == Status::Active)
            .map(|t| t.media.id);
        self.governor.configure(settings.bandwidth, priority);
        let needs_slot = tasks
            .iter()
            .any(|t| Some(t.media.id) == priority && t.running.is_none() && !t.held);
        let mut excess = (running + usize::from(needs_slot)).saturating_sub(settings.parallel);
        // An exiting writer still owns its slot. Do not interrupt a final remux.
        excess = excess.saturating_sub(
            tasks
                .iter()
                .filter(|t| {
                    t.running
                        .as_ref()
                        .is_some_and(|flag| flag.load(Ordering::Acquire))
                })
                .count(),
        );
        let mut victims: Vec<_> = tasks
            .iter_mut()
            .filter(|t| {
                t.running
                    .as_ref()
                    .is_some_and(|f| !f.load(Ordering::Acquire))
                    && !t.media.priority
                    && !t.publishing
                    && t.media.phase != "Processando"
                    && t.media.state == Status::Active
                    && t.media.completed == 0
            })
            .collect();
        victims.sort_by(|a, b| a.media.percent.total_cmp(&b.media.percent));
        for t in victims.into_iter().take(excess) {
            t.running.as_ref().unwrap().store(true, Ordering::Release);
            if let Some(w) = &t.worker {
                w.unpark()
            }
            t.media.phase = "Na fila".into();
            t.media.speed = 0.;
            t.media.eta = None;
        }
        let mut waiting: Vec<_> = tasks
            .iter_mut()
            .filter(|t| !t.removed && t.running.is_none() && t.media.state == Status::Active)
            .collect();
        waiting.sort_by_key(|t| !t.media.priority);
        for task in waiting.into_iter().take(free).filter(|t| !t.held) {
            let queue = self.clone();
            let cancel = Arc::new(AtomicBool::new(false));
            task.running = Some(cancel.clone());
            #[cfg(test)]
            self.hooks.reservations.fetch_add(1, Ordering::Relaxed);
            let info = self.cached_source(&task.media);
            let reserved = Instant::now();
            let promoted = task.promoted.take();
            task.media.phase = if info.is_some() {
                "Iniciando yt-dlp"
            } else {
                "Analisando link"
            }
            .into();
            task.media.timing = (!task.media.request.private).then(|| crate::media::Timing {
                ready_ms: task
                    .media
                    .timing
                    .as_ref()
                    .and_then(|t| t.ready_ms)
                    .filter(|_| promoted.is_some()),
                slot_ms: promoted.map(|t| reserved.duration_since(t).as_millis() as u64),
                metadata_enabled: task.media.metadata,
                lookup: info.as_ref().map(|s| s.lookup),
                before_priority: promoted.zip(info.as_ref()).map(|(at, s)| s.produced <= at),
                lookup_ms: info.as_ref().map(|s| s.lookup_ms),
                cache_age_ms: info.as_ref().map(|s| s.age_ms),
                parallel: settings.parallel,
                bytes_per_second: settings.bandwidth,
                ..Default::default()
            });
            task.media.first_progress_ms = None;
            task.media.cache_hit = !task.media.request.private && info.is_some();
            task.media.eta = None;
            task.media.received = 0.;
            task.media.mb = 0.;
            task.media.percent = 0.;
            task.media.completed = 0;
            task.media.file = None;
            let m = task.media.clone();
            let work = task.work.clone();
            let worker = thread::spawn(move || {
                let started = reserved;
                if let Some(timing) = queue
                    .tasks
                    .lock()
                    .unwrap()
                    .iter_mut()
                    .find(|t| t.media.id == m.id)
                    .and_then(|t| t.media.timing.as_mut())
                {
                    timing.dispatch_ms = Some(reserved.elapsed().as_millis() as u64);
                }
                let mut result = queue.run(&m, &work, &cancel, info, started, promoted);
                if result.as_ref().is_err_and(|e| {
                    [
                        "HTTP Error 403",
                        "HTTP Error 410",
                        "Requested format is not available",
                    ]
                    .iter()
                    .any(|msg| e.contains(msg))
                }) && !cancel.load(Ordering::Acquire)
                {
                    let retry = {
                        let mut tasks = queue.tasks.lock().unwrap();
                        tasks
                            .iter_mut()
                            .find(|t| t.media.id == m.id)
                            .is_some_and(|t| {
                                if !t.media.cache_hit
                                    || t.media.received > 0.
                                    || t.media.completed > 0
                                {
                                    return false;
                                }
                                t.media.phase = "Renovando análise".into();
                                if let Some(timing) = &mut t.media.timing {
                                    timing.retry = true;
                                    timing.metadata_ms = None;
                                    timing.transport = None;
                                }
                                true
                            })
                    };
                    if retry {
                        queue.preview.invalidate(&m.request.url);
                        queue.prepared.invalidate(&m.request.url);
                        result = queue.run(&m, &work, &cancel, None, started, promoted);
                    }
                }
                // Hold the lease through the worker epilogue, even if shutdown
                // sees running == None before the worker can remove its files.
                let lease = result.as_mut().ok().and_then(Option::take);
                let mut cleanup = false;
                let mut publishing = false;
                let mut tasks = queue.tasks.lock().unwrap();
                if let Some(t) = tasks.iter_mut().find(|t| t.media.id == m.id) {
                    t.running = None;
                    t.worker = None;
                    publishing = std::mem::take(&mut t.publishing);
                    t.publication = None;
                    t.media.speed = 0.;
                    // Shutdown may have set stopping just before it signals
                    // cancellation. Leave that item for its synchronous pause.
                    if !cancel.load(Ordering::Acquire)
                        && (publishing || !queue.stopping.load(Ordering::Acquire))
                    {
                        t.media.priority = false;
                        t.media.finished_at = statistics::now();
                        match result {
                            Ok(_) if t.media.completed > 0 => {
                                t.media.state = Status::Done;
                                t.media.percent = 100.;
                                t.media.phase = "Concluído".into();
                            }
                            other => {
                                t.media.state = Status::Error;
                                t.media.error = Some(crate::media::diagnostic(
                                    &other.err().unwrap_or("Nenhum arquivo foi gerado.".into()),
                                ));
                            }
                        }
                    }
                    if t.removed || t.media.state == Status::Done {
                        cleanup = true;
                    }
                }
                tasks.retain(|t| !t.removed || t.running.is_some());
                drop(tasks);
                queue.pump();
                if cleanup || (m.request.private && queue.stopping.load(Ordering::Acquire)) {
                    #[cfg(test)]
                    queue.hooks.reach(test_support::Point::BeforeCleanup(m.id));
                    if let Some(marker) = lease {
                        if published_work::finish(marker).is_ok() {
                            if let Some(t) = queue
                                .tasks
                                .lock()
                                .unwrap()
                                .iter_mut()
                                .find(|t| t.media.id == m.id)
                            {
                                t.cleanup_marker = None;
                            }
                        }
                    } else if m.request.private || !publishing {
                        queue.release_work(&work, m.request.private);
                    }
                }
                queue.persist_latest();
                #[cfg(test)]
                queue.hooks.reach(test_support::Point::WorkerFinished(m.id));
            });
            task.worker = Some(worker.thread().clone());
        }
    }
    fn run(
        &self,
        m: &Media,
        work: &std::path::Path,
        cancel: &AtomicBool,
        info: Option<crate::preview::Source>,
        started: Instant,
        promoted: Option<Instant>,
    ) -> Result<Option<tempfile::NamedTempFile>, String> {
        if cancel.load(Ordering::Acquire) {
            return Err("Cancelado.".into());
        }
        #[cfg(test)]
        if self.hooks.simulate_transfer {
            return self.hooks.transfer(m.id, cancel).map(|()| None);
        }
        let relay = self
            .governor
            .listen(m.id, !m.request.private)
            .map_err(|e| format!("Falha no controle de banda: {e}"))?;
        let mut cmd = m.request.command(
            &self.tools,
            &m.destination,
            work,
            info.is_some(),
            m.metadata,
            &relay.url,
        );
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED};
            cmd.creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED);
        }
        let mut child = cmd
            .stdin(if info.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Falha ao iniciar yt-dlp: {e}"))?;
        #[cfg(windows)]
        let mut job = Some(crate::job::attach_and_resume(&child).map_err(|e| {
            let _ = child.kill();
            let _ = child.wait();
            format!("Falha ao controlar o processo: {e}")
        })?);
        let spawn_ms = started.elapsed().as_millis() as u64;
        if let Some(timing) = self
            .tasks
            .lock()
            .unwrap()
            .iter_mut()
            .find(|t| t.media.id == m.id)
            .and_then(|t| t.media.timing.as_mut())
        {
            timing.spawn_ms = Some(spawn_ms);
        }
        let raw = info
            .as_ref()
            .and_then(|s| m.request.captions.as_ref().map(|_| s.raw.clone()));
        if let Some(data) = info {
            use std::io::Write;
            let mut stdin = child.stdin.take().unwrap();
            thread::spawn(move || {
                let _ = stdin.write_all(&data.raw);
            });
        }
        let stderr = child.stderr.take().unwrap();
        let retries = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let retry_counter = retries.clone();
        let errors = thread::spawn(move || {
            let mut last = String::new();
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                if line.contains("The info failed to download:") && line.contains("trying with URL")
                {
                    retry_counter.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                if line.contains("ERROR:") || last.is_empty() {
                    last = line.chars().take(700).collect()
                }
            }
            last
        });
        let stdout = child.stdout.take().unwrap();
        let tasks = self.tasks.clone();
        let id = m.id;
        let trace = relay.trace.clone();

        let output = thread::spawn(move || {
            let mut completed = None;

            let mut tags = serde_json::Value::Null;
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let line = match line.strip_prefix("YTM|") {
                    Some(event) => event,
                    None if line.starts_with("[download] Sleeping ") => line.as_str(),
                    _ => continue,
                };
                let received = Instant::now();
                if let Some(json) = line.strip_prefix('M') {
                    trace.formats(received);
                    if let Ok(data) = serde_json::from_str(json) {
                        tags = data;
                    }
                }
                // The destination may be a slow disk. Stat the file before locking the queue.
                if line.starts_with('F') {
                    completed = Media::completed_file(line);
                    continue;
                }
                if let Some(t) = tasks.lock().unwrap().iter_mut().find(|t| t.media.id == id) {
                    if t.media.state == Status::Active
                        && !t.removed
                        && t.running
                            .as_ref()
                            .is_some_and(|flag| !flag.load(Ordering::Acquire))
                    {
                        t.media.update(line);
                        if let Some(timing) = &mut t.media.timing {
                            if line.starts_with('M') && timing.metadata_ms.is_none() {
                                timing.metadata_ms =
                                    Some(received.duration_since(started).as_millis() as u64);
                            }
                            if line.starts_with('D')
                                && t.media.received > 0.
                                && t.media.first_progress_ms.is_none()
                            {
                                t.media.first_progress_ms =
                                    Some(received.duration_since(started).as_millis() as u64);
                                timing.priority_progress_ms =
                                    promoted.map(|t| received.duration_since(t).as_millis() as u64);
                                timing.transport = trace.snapshot();
                                timing.internal_retries = retries.load(Ordering::Relaxed);
                            }
                        }
                    }
                }
            }
            (completed, tags)
        });
        let result = loop {
            if cancel.load(Ordering::Acquire) {
                #[cfg(windows)]
                drop(job.take());
                let _ = child.kill();
                break child.wait();
            }
            match child.try_wait() {
                Ok(Some(status)) => break Ok(status),
                Ok(None) => thread::park_timeout(Duration::from_millis(120)),
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err(e);
                }
            }
        };
        // A descendant holding a pipe must not keep the worker blocked.
        #[cfg(windows)]
        drop(job);
        let (completed, tags) = output.join().map_err(|_| "Falha ao ler a saída.")?;
        let err = errors.join().unwrap_or_default();
        let status = result.map_err(|e| e.to_string())?;
        if status.success() {
            if let Some((path, bytes)) = completed {
                if cancel.load(Ordering::Acquire) {
                    return Err("Cancelado.".into());
                }
                let captions = if let Some(choice) = &m.request.captions {
                    if let Some(t) = self
                        .tasks
                        .lock()
                        .unwrap()
                        .iter_mut()
                        .find(|t| t.media.id == id)
                    {
                        t.media.phase = "Salvando legendas".into();
                    }
                    choice.fetch(&self.tools, work, m, raw, &relay.url, cancel)
                } else {
                    vec![]
                };
                if cancel.load(Ordering::Acquire) {
                    return Err("Cancelado.".into());
                }
                let mut tags = tags;
                let mut stem = music::name(m, &mut tags);
                let group = library::group_name(m.organization, &m.playlist, &tags);
                if m.metadata && m.album.is_some() && m.request.audio() {
                    music::share_artwork(&self.artwork, m, &work.join("cover.jpg"));
                }
                let original = std::path::Path::new(&path);
                if original.parent() != Some(work)
                    || !original
                        .symlink_metadata()
                        .is_ok_and(|v| v.is_file() && !library::linked(&v))
                {
                    return Err("Saída inesperada do yt-dlp.".into());
                }
                let cut;
                let mut window = None;
                let original = if let Some(clip) = m.request.clip {
                    if let Some(t) = self
                        .tasks
                        .lock()
                        .unwrap()
                        .iter_mut()
                        .find(|t| t.media.id == id)
                    {
                        t.media.phase = "Recortando mídia".into();
                        t.media.speed = 0.;
                        t.media.eta = None;
                    }
                    if let Some(name) = stem.as_mut() {
                        name.push_str(&clip.suffix())
                    } else {
                        stem = Some(original.file_stem().unwrap().to_string_lossy().into_owned())
                    }
                    cut = clip.render(&self.tools, &m.request, original, cancel)?;
                    window = cut.window;
                    cut.file.as_path()
                } else {
                    original
                };
                let mut warning = String::new();
                let output =
                    music::finish(&self.tools, m, original, &tags, cancel).unwrap_or_else(|_| {
                        warning =
                            "Otimização ou metadados incompatíveis. Arquivo preservado.".into();
                        original.to_owned()
                    });
                if cancel.load(Ordering::Acquire) {
                    return Err("Cancelado.".into());
                }
                // Prepare the sidecars before taking the cleanup inventory.
                // Never add files discovered later to that inventory.
                let mut missing = Vec::new();
                let mut empty = Vec::new();
                let mut prepared = Vec::new();
                for (lang, file) in captions {
                    if cancel.load(Ordering::Acquire) {
                        return Err("Cancelado.".into());
                    }
                    if m.request.clip.is_some() {
                        match window.ok_or(()).and_then(|w| w.trim_file(&file)) {
                            Ok(Some(trimmed)) => prepared.push((lang, trimmed)),
                            Ok(None) => empty.push(lang),
                            Err(()) => missing.push(lang),
                        }
                    } else {
                        prepared.push((lang, file));
                    }
                }
                let bytes = output.metadata().map(|m| m.len()).unwrap_or(bytes);
                #[cfg(test)]
                self.hooks.reach(test_support::Point::BeforePublish(m.id));
                // Serialize the handoff with pause, removal and preemption.
                // Never hold the task lock over filesystem or caption I/O.
                {
                    let mut tasks = self.tasks.lock().unwrap();
                    let task = tasks
                        .iter_mut()
                        .find(|t| t.media.id == id)
                        .ok_or("Cancelado.")?;
                    if self.stopping.load(Ordering::Acquire)
                        || task.removed
                        || task.media.state != Status::Active
                        || cancel.load(Ordering::Acquire)
                    {
                        return Err("Cancelado.".into());
                    }
                    task.publishing = true;
                }
                #[cfg(test)]
                self.hooks.reach(test_support::Point::Publishing(id));
                let acquire = || {
                    let guard = self.disk.lock().unwrap();
                    if self.publication_closed.load(Ordering::Acquire) {
                        return Err(std::io::Error::other("Aplicativo encerrando."));
                    }
                    // Removal signals cancellation under this same writer,
                    // including while the fallback copy runs without it.
                    if cancel.load(Ordering::Acquire) {
                        return Err(std::io::Error::other("Cancelado."));
                    }
                    Ok(guard)
                };
                // Prepare outside the writer lock. A marker failure must not
                // prevent publication or authorize an unverified cleanup.
                let marker = if !m.request.private {
                    #[cfg(test)]
                    let work = if self.hooks.fail_marker.load(Ordering::Relaxed) {
                        std::path::Path::new("")
                    } else {
                        work
                    };
                    published_work::prepare(work).ok()
                } else {
                    None
                };
                if cancel.load(Ordering::Acquire) {
                    return Ok(marker);
                }
                let (target, writer) = match library::publish_guarded(
                    &m.destination,
                    work,
                    &output,
                    group.as_deref(),
                    stem.as_deref(),
                    acquire,
                    |src, dst| fs::hard_link(src, dst),
                    #[cfg(test)]
                    Some((&self.hooks, id)),
                ) {
                    Ok(published) => published,
                    // Keep the locked inventory for the worker's cleanup.
                    Err(_) if cancel.load(Ordering::Acquire) => return Ok(marker),
                    Err(e) => return Err(format!("Não foi possível salvar a mídia. {e}")),
                };
                // Checkpoint the winning path before waiting for subtitles.
                // Keep the writer until this snapshot is durable, but release
                // the task mutex before any disk I/O.
                let durable = !m.request.private && self.store.is_some();
                let receipt = if durable {
                    published_work::Receipt::capture(&target)
                } else {
                    None
                };
                let mut tasks = self.tasks.lock().unwrap();
                if let Some(t) = tasks.iter_mut().find(|t| t.media.id == id) {
                    t.media
                        .finish_file(target.to_string_lossy().into_owned(), bytes);
                    t.media.audio_warning = warning;
                    t.publication = receipt;
                    t.cleanup_marker = marker
                        .as_ref()
                        .and_then(|file| file.path().file_name()?.to_str())
                        .map(str::to_owned);
                }
                let snapshot = durable.then(|| tasks.clone());
                drop(tasks);
                if let Some(snapshot) = snapshot {
                    if let Err(e) = self.save_live(&snapshot) {
                        eprintln!("Falha ao registrar publicação: {e}");
                    }
                }
                drop(writer);
                #[cfg(test)]
                self.hooks.reach(test_support::Point::Published(m.id));
                if m.request.audio() && !m.request.private {
                    self.remember_audio(&m.request, &target);
                }
                for (lang, file) in prepared {
                    if cancel.load(Ordering::Acquire) {
                        break;
                    }
                    let name = format!("{}.{lang}", target.file_stem().unwrap().to_string_lossy());
                    match library::publish_guarded(
                        &m.destination,
                        work,
                        &file,
                        group.as_deref(),
                        Some(&name),
                        acquire,
                        |src, dst| fs::hard_link(src, dst),
                        #[cfg(test)]
                        None,
                    ) {
                        Ok((p, _writer)) => {
                            if let Some(t) = self
                                .tasks
                                .lock()
                                .unwrap()
                                .iter_mut()
                                .find(|t| t.media.id == id)
                            {
                                t.media.files.push(p.to_string_lossy().into_owned());
                            }
                        }
                        Err(_) => missing.push(lang),
                    }
                }
                if let Some(t) = self
                    .tasks
                    .lock()
                    .unwrap()
                    .iter_mut()
                    .find(|t| t.media.id == id)
                {
                    if cancel.load(Ordering::Acquire) {
                        return Ok(marker);
                    }
                    let mut notes = Vec::new();
                    if !missing.is_empty() {
                        notes.push(format!(
                            "Legendas indisponíveis ou com erro · {}",
                            missing.join(", ")
                        ));
                    }
                    if !empty.is_empty() {
                        notes.push(format!("Sem falas no trecho · {}", empty.join(", ")));
                    }
                    t.media.caption_warning = notes.join(" · ");
                }
                return Ok(marker);
            }
            Ok(None)
        } else if err.is_empty() {
            Err(format!("yt-dlp terminou com {status}"))
        } else {
            Err(err)
        }
    }
}

#[cfg(test)]
mod persistence_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

#[cfg(any(windows, test))]
pub static ANALYSIS: std::sync::RwLock<()> = std::sync::RwLock::new(());

#[cfg(any(windows, test))]
impl Queue {
    // Serialize activation with queue writes and worker reservation. Never perform
    // network I/O or wait for a process while holding the queue's task lock.
    pub fn when_idle<T>(
        &self,
        installing: bool,
        work: impl FnOnce() -> Result<T, String>,
    ) -> Result<Option<T>, String> {
        let _writer = self.disk.lock().unwrap();
        if self.stopping.load(Ordering::Acquire) {
            return Err("O aplicativo está fechando.".into());
        }
        let tasks = self.tasks.lock().unwrap();
        if tasks
            .iter()
            .any(|t| t.running.is_some() || t.media.state == Status::Active)
            || !self.preparing.lock().unwrap().idle()
        {
            return Ok(None);
        }
        let Ok(_access) = ANALYSIS.try_write() else {
            return Ok(None);
        };
        if installing {
            if tasks.iter().any(|t| t.media.request.private && !t.removed) {
                return Err("Remova os itens incógnitos antes de reiniciar o aplicativo.".into());
            }
            let snapshot = tasks.clone();
            drop(tasks);
            self.save(&snapshot)?;
            self.disarm();
            return work().map(Some);
        }
        let result = work()?;
        self.preview.clear();
        self.prepared.clear();
        Ok(Some(result))
    }
}
