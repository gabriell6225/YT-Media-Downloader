#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod batch;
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
    use tauri::{Manager, State};
    use tauri_plugin_opener::OpenerExt;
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
    fn load_settings(
        legacy: serde_json::Value,
        queue: State<'_, Queue>,
    ) -> Result<(Settings, Settings), String> {
        queue.load_settings(legacy)
    }
    #[tauri::command]
    fn save_settings(settings: Settings, queue: State<'_, Queue>) -> Result<(), String> {
        queue.save_settings(settings)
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
    fn open_folder(
        app: tauri::AppHandle,
        id: Option<u64>,
        queue: State<'_, Queue>,
    ) -> Result<(), String> {
        let dir = queue.destination(id)?;
        if !dir.is_dir() {
            return Err("Pasta não encontrada.".into());
        }
        app.opener()
            .open_path(dir.to_string_lossy().to_string(), None::<&str>)
            .map_err(|e| e.to_string())
    }
    #[tauri::command]
    async fn recycle_download(id: u64, queue: State<'_, Queue>) -> Result<(), String> {
        let q = queue.inner().clone();
        tauri::async_runtime::spawn_blocking(move || q.recycle(id))
            .await
            .map_err(|e| e.to_string())?
    }

    #[tauri::command]
    fn parse_links(text: String) -> Result<crate::batch::Links, String> {
        crate::batch::parse(&text)
    }

    #[tauri::command]
    async fn start_batch(
        items: Vec<crate::engine::BatchItem>,
        use_picked: bool,
        queue: State<'_, Queue>,
    ) -> Result<Vec<u64>, String> {
        let q = queue.inner().clone();
        tauri::async_runtime::spawn_blocking(move || q.add_batch(items, use_picked))
            .await
            .map_err(|e| e.to_string())?
    }

    #[tauri::command]
    pub fn start_download(
        request: Request,
        use_picked: Option<bool>,
        queue: State<'_, Queue>,
    ) -> Result<u64, String> {
        if use_picked == Some(true) {
            let path = queue
                .picked
                .lock()
                .unwrap()
                .last()
                .cloned()
                .ok_or("Escolha uma pasta.")?;
            return queue.add_in(request, path);
        }
        queue.add(request)
    }
    #[tauri::command]
    pub fn list_downloads(queue: State<'_, Queue>) -> Vec<Media> {
        queue.list()
    }
    #[tauri::command]
    pub fn control_download(
        id: Option<u64>,
        action: Action,
        queue: State<'_, Queue>,
    ) -> Result<(), String> {
        queue.control(id, action)
    }
    pub fn run() {
        tauri::Builder::default()
            .plugin(tauri_plugin_single_instance::init(|app, _, _| {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.unminimize();
                    let _ = win.set_focus();
                }
            }))
            .plugin(tauri_plugin_opener::init())
            .setup(|app| {
                let dir = app.path().resource_dir()?.join("tools");
                app.manage(Queue::restore(
                    dir,
                    app.path().download_dir()?,
                    app.path().app_local_data_dir()?,
                )?);
                Ok(())
            })
            .invoke_handler(tauri::generate_handler![
                start_download,
                parse_links,
                start_batch,
                list_downloads,
                control_download,
                analyze_link,
                cancel_analysis,
                load_settings,
                clear_picked,
                choose_folder,
                save_settings,
                open_folder,
                recycle_download
            ])
            .build(tauri::generate_context!())
            .expect("Falha ao iniciar o YT-Media-Downloader")
            .run(|app, event| {
                if matches!(event, tauri::RunEvent::Exit) {
                    app.state::<Queue>().shutdown();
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
