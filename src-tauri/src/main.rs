#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod engine;
#[cfg(windows)]
mod job;
mod media;

#[cfg(windows)]
mod ipc {
    use super::{
        engine::{Action, Queue},
        media::{Media, Request},
    };
    use tauri::{Manager, State};

    #[tauri::command]
    pub fn start_download(request: Request, queue: State<'_, Queue>) -> Result<u64, String> {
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
            .plugin(tauri_plugin_opener::init())
            .setup(|app| {
                let dir = app.path().resource_dir()?.join("tools");
                app.manage(Queue::new(dir, app.path().download_dir()?));
                Ok(())
            })
            .invoke_handler(tauri::generate_handler![
                start_download,
                list_downloads,
                control_download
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
