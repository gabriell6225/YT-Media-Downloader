mod settings;
mod storage;
use crate::media::{Media, Request, Status};
use serde::Deserialize;
pub use settings::Settings;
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
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Pause,
    Resume,
    Remove,
}

#[derive(serde::Serialize, Deserialize)]
struct Task {
    media: Media,
    work: PathBuf,
    #[serde(skip)]
    running: Option<Arc<AtomicBool>>,
    #[serde(skip)]
    removed: bool,
}

#[derive(Clone)]
pub struct Queue {
    pub(crate) tools: PathBuf,
    #[cfg(test)]
    folder: PathBuf,
    pub(crate) picked: Arc<Mutex<Vec<PathBuf>>>,
    settings: Arc<Mutex<Settings>>,
    default_folder: PathBuf,
    store: Option<PathBuf>,
    pub(crate) preview: Arc<crate::preview::Probe>,
    tasks: Arc<Mutex<Vec<Task>>>,
}
static NEXT: AtomicU64 = AtomicU64::new(1);

impl Queue {
    pub fn new(tools: PathBuf, folder: PathBuf) -> Self {
        Self {
            tools,
            #[cfg(test)]
            folder: folder.clone(),
            picked: Default::default(),
            settings: Arc::new(Mutex::new(Settings::defaults(folder.clone()))),
            default_folder: folder,
            store: None,
            preview: Default::default(),
            tasks: Default::default(),
        }
    }
    pub fn list(&self) -> Vec<Media> {
        self.tasks
            .lock()
            .unwrap()
            .iter()
            .rev()
            .filter(|t| !t.removed)
            .map(|t| t.media.clone())
            .collect()
    }
    pub fn add(&self, request: Request) -> Result<u64, String> {
        let folder = self.settings.lock().unwrap().destination(request.audio());
        self.add_in(request, folder)
    }
    pub fn add_in(&self, request: Request, folder: PathBuf) -> Result<u64, String> {
        let request = request.validate()?;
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
        let work = folder.join(format!(".yt-media-{stamp}-{id}"));
        let mut tasks = self.tasks.lock().unwrap();
        if tasks.iter().any(|t| {
            !t.removed
                && t.media.destination == folder
                && t.media.request.url == request.url
                && t.media.request.format == request.format
                && t.media.request.quality == request.quality
                && t.media.request.selection == request.selection
                && t.media.state != Status::Done
        }) {
            return Err(
                "Este download já está na lista. Retome ou remova o item existente.".into(),
            );
        }
        if tasks.len() >= 300 {
            return Err("Remova itens da lista antes de adicionar outros.".into());
        }
        fs::create_dir(&work).map_err(|e| format!("Não foi possível gravar na pasta: {e}"))?;
        let mut media = Media::new(id, request);
        media.destination = folder;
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
            removed: false,
        });
        if let Err(e) = self.save(&tasks) {
            let _ = fs::remove_dir(tasks.pop().unwrap().work);
            return Err(e);
        }
        drop(tasks);
        self.pump();
        Ok(id)
    }
    pub fn shutdown(&self) {
        #[cfg(windows)]
        self.preview.cancel();
        let _ = self.control(None, Action::Pause);
        for _ in 0..40 {
            if !self
                .tasks
                .lock()
                .unwrap()
                .iter()
                .any(|t| t.running.is_some())
            {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
    pub fn control(&self, id: Option<u64>, action: Action) -> Result<(), String> {
        if id.is_none() && matches!(action, Action::Remove) {
            return Err("Selecione um item.".into());
        }
        let mut tasks = self.tasks.lock().unwrap();
        if id.is_some_and(|n| !tasks.iter().any(|t| !t.removed && t.media.id == n)) {
            return Err("Item não encontrado.".into());
        }
        for task in tasks
            .iter_mut()
            .filter(|t| !t.removed && id.is_none_or(|id| id == t.media.id))
        {
            let m = &mut task.media;
            match action {
                Action::Pause if m.state == Status::Active => {
                    m.state = Status::Paused;
                    m.speed = 0.;
                }
                Action::Resume
                    if m.state == Status::Paused || (id.is_some() && m.state == Status::Error) =>
                {
                    if !m.destination.is_dir() {
                        return Err("Pasta de destino indisponível.".into());
                    }
                    fs::create_dir_all(&task.work).map_err(|e| e.to_string())?;
                    m.state = Status::Active;
                    m.phase = "Na fila".into();
                    m.error = None;
                    continue;
                }
                Action::Remove => task.removed = true,
                _ => continue,
            }
            if let Some(cancel) = &task.running {
                cancel.store(true, Ordering::Release)
            } else if task.removed && task.media.state != Status::Done {
                let _ = fs::remove_dir_all(&task.work);
            }
        }
        tasks.retain(|t| !t.removed || t.running.is_some());
        let saved = self.save(&tasks);
        drop(tasks);
        self.pump();
        saved
    }
    // A paused process keeps its slot until it exits. Never start two writers for one task.
    fn pump(&self) {
        let mut tasks = self.tasks.lock().unwrap();
        let slots = 2usize.saturating_sub(tasks.iter().filter(|t| t.running.is_some()).count());
        for task in tasks
            .iter_mut()
            .filter(|t| !t.removed && t.running.is_none() && t.media.state == Status::Active)
            .take(slots)
        {
            let queue = self.clone();
            let cancel = Arc::new(AtomicBool::new(false));
            task.running = Some(cancel.clone());
            task.media.phase = "Analisando link".into();
            task.media.eta = None;
            task.media.received = 0.;
            task.media.mb = 0.;
            task.media.percent = 0.;
            task.media.completed = 0;
            task.media.file = None;
            let m = task.media.clone();
            let work = task.work.clone();
            thread::spawn(move || {
                let result = queue.run(&m, &work, &cancel);
                let mut tasks = queue.tasks.lock().unwrap();
                if let Some(t) = tasks.iter_mut().find(|t| t.media.id == m.id) {
                    t.running = None;
                    t.media.speed = 0.;
                    if !cancel.load(Ordering::Acquire) {
                        match result {
                            Ok(()) if t.media.completed > 0 => {
                                t.media.state = Status::Done;
                                t.media.percent = 100.;
                                t.media.phase = "Concluído".into();
                            }
                            other => {
                                t.media.state = Status::Error;
                                t.media.error = Some(
                                    other.err().unwrap_or("Nenhum arquivo foi gerado.".into()),
                                );
                            }
                        }
                    }
                    if t.removed || t.media.state == Status::Done {
                        let _ = fs::remove_dir_all(&work);
                    }
                }
                tasks.retain(|t| !t.removed || t.running.is_some());
                if let Err(e) = queue.save(&tasks) {
                    eprintln!("{e}")
                }
                drop(tasks);
                queue.pump();
            });
        }
    }
    fn run(&self, m: &Media, work: &std::path::Path, cancel: &AtomicBool) -> Result<(), String> {
        let info = self.preview.cached(&m.request.url);
        let mut cmd = m
            .request
            .command(&self.tools, &m.destination, work, info.is_some());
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
        if let Some(data) = info {
            use std::io::Write;
            let mut stdin = child.stdin.take().unwrap();
            thread::spawn(move || {
                let _ = stdin.write_all(&data);
            });
        }
        let stderr = child.stderr.take().unwrap();
        let errors = thread::spawn(move || {
            let mut last = String::new();
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                if line.contains("ERROR:") || last.is_empty() {
                    last = line.chars().take(700).collect()
                }
            }
            last
        });
        let stdout = child.stdout.take().unwrap();
        let tasks = self.tasks.clone();
        let id = m.id;
        let output = thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some(t) = tasks.lock().unwrap().iter_mut().find(|t| t.media.id == id) {
                    if t.media.state == Status::Active
                        && !t.removed
                        && t.running
                            .as_ref()
                            .is_some_and(|flag| !flag.load(Ordering::Acquire))
                    {
                        t.media.update(&line)
                    }
                }
            }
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
                Ok(None) => thread::sleep(Duration::from_millis(120)),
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
        let _ = output.join();
        let err = errors.join().unwrap_or_default();
        let status = result.map_err(|e| e.to_string())?;
        if status.success() {
            Ok(())
        } else if err.is_empty() {
            Err(format!("yt-dlp terminou com {status}"))
        } else {
            Err(err)
        }
    }
}

#[cfg(test)]
mod tests;
