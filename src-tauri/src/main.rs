#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod batch;
#[cfg(any(windows, test))]
mod extractor;
#[cfg(windows)]
mod updates;

fn extractor_path(tools: &std::path::Path) -> std::path::PathBuf {
    #[cfg(windows)]
    if let Some(path) = updates::selected() {
        return path;
    }
    tools.join("yt-dlp.exe")
}
mod captions;
mod engine;
#[cfg(windows)]
mod job;
mod media;
mod preview;
mod tracks;

#[cfg(windows)]
mod ipc {
    use super::{
        engine::{Action, Queue, Settings},
        media::{Media, Request},
    };
    use crate::updates;
    use tauri::{Manager, State};
    use tauri_plugin_opener::OpenerExt;
    #[tauri::command]
    async fn retry_private_cleanup(queue: State<'_, Queue>) -> Result<bool, String> {
        blocking(queue, |q| Ok(q.retry_private_cleanup())).await
    }
    async fn blocking<T: Send + 'static>(
        queue: State<'_, Queue>,
        work: impl FnOnce(Queue) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let q = queue.inner().clone();
        tauri::async_runtime::spawn_blocking(move || work(q))
            .await
            .map_err(|e| e.to_string())?
    }

    #[tauri::command]
    async fn analyze_link(
        url: String,
        queue: State<'_, Queue>,
    ) -> Result<crate::preview::Preview, String> {
        let q = queue.inner().clone();
        tauri::async_runtime::spawn_blocking(move || q.preview.inspect(&q.tools, &url))
            .await
            .map_err(|e| e.to_string())?
    }
    #[tauri::command]
    fn cancel_analysis(queue: State<'_, Queue>) {
        queue.preview.cancel()
    }
    #[tauri::command]
    async fn load_settings(
        legacy: serde_json::Value,
        queue: State<'_, Queue>,
    ) -> Result<(Settings, Settings), String> {
        blocking(queue, move |q| q.load_settings(legacy)).await
    }
    #[tauri::command]
    async fn save_settings(settings: Settings, queue: State<'_, Queue>) -> Result<(), String> {
        blocking(queue, move |q| q.save_settings(settings)).await
    }
    #[tauri::command]
    async fn statistics(
        reset: bool,
        queue: State<'_, Queue>,
    ) -> Result<Vec<crate::engine::Outcome>, String> {
        blocking(queue, move |q| q.statistics(reset)).await
    }
    #[tauri::command]
    fn clear_picked(queue: State<'_, Queue>) {
        queue.picked.lock().unwrap().clear();
    }
    #[tauri::command]
    async fn choose_folder(queue: State<'_, Queue>) -> Result<Option<std::path::PathBuf>, String> {
        let current = queue.destination(None)?;
        let path = tauri::async_runtime::spawn_blocking(move || {
            rfd::FileDialog::new().set_directory(current).pick_folder()
        })
        .await
        .map_err(|e| e.to_string())?;
        if let Some(ref dir) = path {
            queue.picked.lock().unwrap().push(dir.clone());
        }
        Ok(path)
    }
    #[tauri::command]
    async fn open_folder(
        app: tauri::AppHandle,
        id: Option<u64>,
        queue: State<'_, Queue>,
    ) -> Result<(), String> {
        blocking(queue, move |q| {
            let dir = q.destination(id)?;
            if !dir.is_dir() {
                return Err("Pasta não encontrada.".into());
            }
            app.opener()
                .open_path(dir.to_string_lossy().to_string(), None::<&str>)
                .map_err(|e| e.to_string())
        })
        .await
    }
    #[tauri::command]
    async fn recycle_download(id: u64, queue: State<'_, Queue>) -> Result<(), String> {
        let q = queue.inner().clone();
        tauri::async_runtime::spawn_blocking(move || q.recycle(id))
            .await
            .map_err(|e| e.to_string())?
    }

    #[tauri::command]
    async fn parse_links(text: String) -> Result<crate::batch::Links, String> {
        tauri::async_runtime::spawn_blocking(move || crate::batch::parse(&text))
            .await
            .map_err(|e| e.to_string())?
    }

    #[tauri::command]
    async fn prepare_batch(
        revision: u64,
        candidates: Vec<crate::engine::Candidate>,
        queue: State<'_, Queue>,
    ) -> Result<(), String> {
        blocking(queue, move |q| q.prepare_batch(revision, candidates)).await
    }
    #[tauri::command]
    async fn hint_download(
        id: u64,
        interest: crate::engine::Interest,
        queue: State<'_, Queue>,
    ) -> Result<(), String> {
        blocking(queue, move |q| {
            q.hint_download(id, interest);
            Ok(())
        })
        .await
    }
    #[tauri::command]
    async fn schedule_download(
        id: u64,
        scheduled_at: Option<u64>,
        start_now: bool,
        queue: State<'_, Queue>,
    ) -> Result<(), String> {
        blocking(queue, move |q| q.reschedule(id, scheduled_at, start_now)).await
    }
    #[tauri::command]
    async fn session_power(
        enabled: Option<bool>,
        visible: bool,
        queue: State<'_, Queue>,
    ) -> Result<crate::engine::PowerStatus, String> {
        blocking(queue, move |q| q.session_power(enabled, visible)).await
    }
    #[tauri::command]
    async fn start_batch(
        items: Vec<crate::engine::BatchItem>,
        use_picked: bool,
        conflict: Option<crate::engine::Conflict>,
        scheduled_at: Option<u64>,
        queue: State<'_, Queue>,
    ) -> Result<Vec<u64>, String> {
        let q = queue.inner().clone();
        tauri::async_runtime::spawn_blocking(move || {
            q.enqueue(
                items,
                use_picked,
                conflict.unwrap_or_default(),
                scheduled_at,
            )
        })
        .await
        .map_err(|e| e.to_string())?
    }

    #[tauri::command]
    pub async fn start_download(
        request: Request,
        use_picked: Option<bool>,
        conflict: Option<crate::engine::Conflict>,
        scheduled_at: Option<u64>,
        queue: State<'_, Queue>,
    ) -> Result<u64, String> {
        blocking(queue, move |queue| {
            Ok(queue
                .enqueue(
                    vec![crate::engine::BatchItem::single(request)],
                    use_picked.unwrap_or(false),
                    conflict.unwrap_or_default(),
                    scheduled_at,
                )?
                .first()
                .copied()
                .unwrap_or_default())
        })
        .await
    }
    #[tauri::command]
    pub async fn list_downloads(queue: State<'_, Queue>) -> Result<Vec<Media>, String> {
        blocking(queue, |q| Ok(q.list())).await
    }
    #[tauri::command]
    pub async fn control_download(
        id: Option<u64>,
        action: Action,
        queue: State<'_, Queue>,
    ) -> Result<(), String> {
        blocking(queue, move |q| q.control(id, action)).await
    }
    pub fn run() {
        let mut context = tauri::generate_context!();
        let root = std::env::current_exe()
            .expect("Executável")
            .parent()
            .unwrap()
            .to_owned();
        let portable = root.join("portable.flag").is_file();
        if portable {
            let data = root.join("Data");
            let probe = data.join(format!(".write-{}", std::process::id()));
            if std::fs::create_dir_all(&data)
                .and_then(|_| std::fs::File::create_new(&probe))
                .and_then(|file| {
                    drop(file);
                    std::fs::remove_file(&probe)
                })
                .is_err()
            {
                rfd::MessageDialog::new()
                    .set_title("YT-Media-Downloader portátil")
                    .set_description(
                        "Extraia o ZIP em uma pasta com permissão de escrita e tente novamente.",
                    )
                    .show();
                return;
            }
            context.config_mut().identifier.push_str(".portable");
            context.config_mut().app.app_directories_override = Some(
                tauri::utils::config::AppDirectoriesOverride::Root(data.join("WebView")),
            );
        }
        tauri::Builder::default()
            .plugin(tauri_plugin_single_instance::init(|app, _, _| {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.unminimize();
                    let _ = win.set_focus();
                }
            }))
            .plugin(tauri_plugin_updater::Builder::new().build())
            .plugin(tauri_plugin_opener::init())
            .plugin(tauri_plugin_clipboard_manager::init())
            .plugin(tauri_plugin_notification::init())
            .setup(move |app| {
                let dir = app.path().resource_dir()?.join("tools");
                let data = if portable {
                    root.join("Data")
                } else {
                    app.path().app_local_data_dir()?
                };
                app.manage(updates::Channel::open(data, portable));
                app.manage(if portable {
                    Queue::portable(dir, &root)?
                } else {
                    Queue::restore(
                        dir,
                        app.path().download_dir()?,
                        app.path().app_local_data_dir()?,
                    )?
                });
                app.state::<Queue>().start_scheduler();
                Ok(())
            })
            .invoke_handler(tauri::generate_handler![
                retry_private_cleanup,
                updates::installed,
                updates::check_extractor,
                updates::apply_extractor,
                updates::check_app,
                updates::apply_app,
                start_download,
                schedule_download,
                session_power,
                parse_links,
                start_batch,
                prepare_batch,
                hint_download,
                list_downloads,
                control_download,
                analyze_link,
                cancel_analysis,
                load_settings,
                clear_picked,
                choose_folder,
                save_settings,
                statistics,
                open_folder,
                recycle_download
            ])
            .build(context)
            .expect("Falha ao iniciar o YT-Media-Downloader")
            .run(|app, event| {
                if matches!(event, tauri::RunEvent::Exit) {
                    app.state::<Queue>().shutdown();
                    updates::cleanup();
                }
            });
    }
}
#[cfg(windows)]
fn main() {
    ipc::run()
}
#[cfg(not(windows))]
fn main() {
    panic!("Use o alvo Windows x64")
}
