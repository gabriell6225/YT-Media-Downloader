//! Windows update services. The webview can select an offered version but never
//! supply a URL, program, signing key, or command line.
use crate::{
    engine::Queue,
    extractor::{unpack, valid, BUNDLED, STORAGE, ZIP},
};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, State};
use tauri_plugin_updater::UpdaterExt;

const SUM: &str = "SHA2-256SUMS";
const SIG: &str = "SHA2-256SUMS.sig";
const MAX: u64 = 80 * 1024 * 1024;
const OFFLINE: &str = "Não foi possível consultar o GitHub. Confira sua conexão e tente novamente.";
const BUSY: &str =
    "Aguarde a conclusão dos downloads e análises ou pause a fila e tente novamente.";
const FAILED: &str = "O teste do novo yt-dlp falhou. A versão anterior foi mantida.";
const UNSIGNED: &str = "Assinatura ou versão do pacote inválida. A instalação foi bloqueada.";
const NO_CHANNEL: &str = "Canal privado · Nenhum pacote disponível nesta pasta.";
const APP_FEED: &str =
    "https://github.com/gabriell6225/YT-Media-Downloader/releases/latest/download/latest.json";
// Only the disposable RC client receives this build-time override.
const QA_KEY: Option<&str> = option_env!("YTM_QA_PUBKEY");
const KEY: &str = match QA_KEY {
    Some(key) => key,
    None => include_str!("../../packaging/updater.pub"),
};
fn approved_package(version: &str, url: &str) -> bool {
    url == format!("https://github.com/gabriell6225/YT-Media-Downloader/releases/download/v{version}/YT-Media-Downloader-{version}-windows-x64-setup.exe")
}
struct Runtime {
    version: String,
    dir: tempfile::TempDir,
}
static ACTIVE: Mutex<Option<Runtime>> = Mutex::new(None);
pub fn selected() -> Option<PathBuf> {
    ACTIVE
        .lock()
        .unwrap()
        .as_ref()
        .map(|r| r.dir.path().join("yt-dlp.exe"))
}
pub fn cleanup() {
    ACTIVE.lock().unwrap().take();
}
fn current() -> String {
    ACTIVE
        .lock()
        .unwrap()
        .as_ref()
        .map(|r| r.version.clone())
        .unwrap_or_else(|| BUNDLED.into())
}

#[derive(Clone)]
pub struct Channel {
    root: PathBuf,
    portable: bool,
    warning: Option<String>,
    operation: Arc<Mutex<()>>,
}
fn limited(reader: impl Read, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Falha ao ler o pacote de atualização.")?;
    if bytes.len() as u64 > limit {
        return Err("Pacote de atualização maior que o permitido.".into());
    }
    Ok(bytes)
}
fn read(file: PathBuf, limit: u64) -> Result<Vec<u8>, String> {
    limited(
        fs::File::open(file).map_err(|_| "Pacote de atualização ausente.")?,
        limit,
    )
}
fn response(url: &str) -> Result<reqwest::blocking::Response, String> {
    reqwest::blocking::Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(100))
        .connect_timeout(Duration::from_secs(12))
        .user_agent(concat!("YT-Media-Downloader/", env!("CARGO_PKG_VERSION")))
        .build()
        .and_then(|client| client.get(url).send())
        .and_then(|r| r.error_for_status())
        .map_err(|_| OFFLINE.to_owned())
}
fn latest() -> Result<String, String> {
    // The final URL identifies the stable tag even when the API rate limit is exhausted.
    let r = response("https://github.com/yt-dlp/yt-dlp/releases/latest")?;
    let v = r
        .url()
        .as_str()
        .strip_prefix("https://github.com/yt-dlp/yt-dlp/releases/tag/")
        .filter(|s| valid(s))
        .ok_or("Não foi possível identificar a versão estável para Windows.")?;
    Ok(v.to_owned())
}
fn health(dir: &Path, version: &str) -> Result<(), String> {
    use std::{
        os::windows::process::CommandExt,
        process::{Command, Stdio},
    };
    use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED};
    let mut p = Command::new(dir.join("yt-dlp.exe"))
        .current_dir(dir)
        .args([
            "--ignore-config",
            "--no-plugin-dirs",
            "--no-cache-dir",
            "--version",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED)
        .spawn()
        .map_err(|_| FAILED)?;
    let _job = crate::job::attach_and_resume(&p).map_err(|_| {
        let _ = p.kill();
        let _ = p.wait();
        FAILED
    })?;
    let start = Instant::now();
    while p.try_wait().map_err(|_| FAILED)?.is_none() {
        if start.elapsed() > Duration::from_secs(15) {
            let _ = p.kill();
            let _ = p.wait();
            return Err(FAILED.into());
        }
        thread::sleep(Duration::from_millis(50))
    }
    let output = p.wait_with_output().map_err(|_| FAILED)?;
    if !output.status.success() || String::from_utf8_lossy(&output.stdout).trim() != version {
        return Err(FAILED.into());
    }
    Ok(())
}
fn stage(package: &Path, version: &str) -> Result<Runtime, String> {
    if !valid(version) || version <= BUNDLED {
        return Err(FAILED.into());
    }
    let dir = tempfile::Builder::new()
        .prefix("ytm-runtime-")
        .tempdir_in(package.parent().ok_or(STORAGE)?)
        .map_err(|_| STORAGE)?;
    unpack(
        &read(package.join(SUM), 65536)?,
        &read(package.join(SIG), 16384)?,
        &read(package.join(ZIP), MAX)?,
        dir.path(),
    )?;
    health(dir.path(), version)?;
    Ok(Runtime {
        version: version.into(),
        dir,
    })
}
impl Channel {
    pub fn open(data: PathBuf, portable: bool) -> Self {
        let mut channel = Self {
            root: data.join("Updates"),
            portable,
            warning: None,
            operation: Default::default(),
        };
        let pointer = channel.root.join("active.txt");
        if pointer.is_file() {
            let versions = fs::read_to_string(&pointer).unwrap_or_default();
            for version in versions.lines().take(2) {
                if !valid(version) || version <= BUNDLED {
                    continue;
                }
                if let Ok(rt) = stage(&channel.root.join(version), version) {
                    *ACTIVE.lock().unwrap() = Some(rt);
                    return channel;
                }
                channel.warning =
                    Some("Falha ao validar o yt-dlp salvo. Versão anterior restaurada.".into());
            }
        }
        channel
    }
    fn publish(&self, rt: Option<Runtime>) -> Result<(), String> {
        fs::create_dir_all(&self.root).map_err(|_| STORAGE)?;
        let marker = if let Some(r) = &rt {
            format!("{}\n{}", r.version, current())
        } else {
            String::new()
        };
        let mut tmp = tempfile::NamedTempFile::new_in(&self.root).map_err(|_| STORAGE)?;
        tmp.write_all(marker.as_bytes())
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(|_| STORAGE)?;
        tmp.persist(self.root.join("active.txt"))
            .map_err(|_| STORAGE)?;
        *ACTIVE.lock().unwrap() = rt;
        Ok(())
    }
    fn upgrade(&self, q: &Queue, target: &str) -> Result<String, String> {
        let _op = self
            .operation
            .try_lock()
            .map_err(|_| "Já há uma atualização em andamento.")?;
        if target == BUNDLED {
            return q
                .when_idle(false, || self.publish(None))?
                .map(|_| current())
                .ok_or(BUSY.into());
        }
        if !valid(target) || target <= current().as_str() || target != latest()? {
            return Err("Versão indisponível. Verifique novamente.".into());
        }
        fs::create_dir_all(&self.root).map_err(|_| STORAGE)?;
        let temp = tempfile::tempdir_in(&self.root).map_err(|_| STORAGE)?;
        for (name, limit) in [(SUM, 65536), (SIG, 16384), (ZIP, MAX)] {
            let url = format!("https://github.com/yt-dlp/yt-dlp/releases/download/{target}/{name}");
            fs::write(temp.path().join(name), limited(response(&url)?, limit)?)
                .map_err(|_| STORAGE)?;
        }
        let mut ready = Some(stage(temp.path(), target)?);
        // Keep the old runtime intact until verification, a successful launch,
        // and acquisition of an idle queue. No in-place replacement of DLLs.
        let until = Instant::now() + Duration::from_secs(120);
        loop {
            if q.when_idle(false, || {
                let dest = self.root.join(target);
                if dest.exists() {
                    // A previously cached or damaged package may already exist.
                    // Replace only our three files, never recursively remove user data.
                    for name in [SUM, SIG, ZIP] {
                        fs::rename(temp.path().join(name), dest.join(name)).map_err(|_| STORAGE)?;
                    }
                } else {
                    fs::rename(temp.path(), &dest).map_err(|_| STORAGE)?;
                }
                self.publish(ready.take())
            })?
            .is_some()
            {
                return Ok(current());
            }
            if Instant::now() >= until {
                return Err(BUSY.into());
            }
            thread::sleep(Duration::from_millis(500));
        }
    }
}

#[derive(serde::Serialize)]
pub struct Installed {
    app: String,
    extractor: String,
    bundled: &'static str,
    portable: bool,
    warning: Option<String>,
}
#[tauri::command]
pub fn installed(app: AppHandle, c: State<'_, Channel>) -> Installed {
    Installed {
        app: app.package_info().version.to_string(),
        extractor: current(),
        bundled: BUNDLED,
        portable: c.portable,
        warning: c.warning.clone(),
    }
}
async fn background<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|_| "Falha ao verificar a atualização.".to_owned())?
}
#[tauri::command]
pub async fn check_extractor() -> Result<Option<String>, String> {
    background(|| latest().map(|v| (v > current()).then_some(v))).await
}
#[tauri::command]
pub async fn apply_extractor(
    target: String,
    c: State<'_, Channel>,
    queue: State<'_, Queue>,
) -> Result<String, String> {
    let c = c.inner().clone();
    let q = queue.inner().clone();
    background(move || c.upgrade(&q, &target)).await
}

#[derive(serde::Serialize)]
pub struct Offer {
    version: String,
    notes: String,
}

async fn discover(
    app: &AppHandle,
    c: &Channel,
) -> Result<Option<tauri_plugin_updater::Update>, String> {
    let local = c.root.join("latest.json");
    let endpoint = APP_FEED;
    if QA_KEY.is_some() && !local.is_file() {
        return Err(NO_CHANNEL.into());
    }
    let url = url::Url::parse(endpoint).map_err(|_| "Canal inválido.")?;
    if url.scheme() != "https" {
        return Err("O canal requer HTTPS.".into());
    }
    let updater = app
        .updater_builder()
        .endpoints(vec![url])
        .map_err(|_| "Canal inválido.")?
        .pubkey(KEY.trim())
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|_| "Não foi possível iniciar o atualizador.")?;
    let offer = if QA_KEY.is_none() {
        updater.check().await.map_err(|error| match error {
            tauri_plugin_updater::Error::ReleaseNotFound => {
                "Canal público sem versão disponível para consulta."
            }
            _ => "Não foi possível consultar o canal do aplicativo.",
        })?
    } else {
        let manifest =
            serde_json::from_slice(&read(local, 65536)?).map_err(|_| "Manifesto inválido.")?;
        updater
            .restore_update(manifest)
            .map_err(|_| "Manifesto incompatível com Windows x64.")?
    };
    if offer
        .as_ref()
        .is_some_and(|u| u.download_url.scheme() != "https")
    {
        return Err("O pacote requer HTTPS.".into());
    }
    if QA_KEY.is_none()
        && offer
            .as_ref()
            .is_some_and(|u| !approved_package(&u.version, u.download_url.as_str()))
    {
        return Err("Origem ou versão do instalador incompatível.".into());
    }
    Ok(offer)
}
#[tauri::command]
pub async fn check_app(app: AppHandle, c: State<'_, Channel>) -> Result<Option<Offer>, String> {
    Ok(discover(&app, &c).await?.map(|u| Offer {
        version: u.version,
        notes: u.body.unwrap_or_default().chars().take(3000).collect(),
    }))
}
#[tauri::command]
pub async fn apply_app(
    app: AppHandle,
    target: String,
    c: State<'_, Channel>,
    queue: State<'_, Queue>,
) -> Result<(), String> {
    let update = discover(&app, &c)
        .await?
        .filter(|u| u.version == target)
        .ok_or("A oferta mudou. Verifique novamente.")?;
    let c = c.inner().clone();
    let q = queue.inner().clone();
    background(move || {
        let _op = c
            .operation
            .try_lock()
            .map_err(|_| "Já há uma atualização em andamento.")?;
        if !c.portable && q.when_idle(true, || Ok(()))?.is_none() {
            return Err(BUSY.into());
        }
        let bytes = if QA_KEY.is_none() {
            limited(response(update.download_url.as_str())?, 350 * 1024 * 1024)?
        } else {
            read(c.root.join("update.exe"), 350 * 1024 * 1024)?
        };
        update.verify(&bytes).map_err(|_| UNSIGNED)?;
        // The portable layout has no installed NSIS application. Verify only.
        if c.portable {
            return Ok(());
        }
        q.when_idle(true, || {
            update
                .install(bytes)
                .map_err(|_| "Não foi possível iniciar o instalador assinado.".to_string())
        })?
        .ok_or(BUSY.into())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_versioned_installers_in_our_repository() {
        let url = "https://github.com/gabriell6225/YT-Media-Downloader/releases/download/v1.0.0/YT-Media-Downloader-1.0.0-windows-x64-setup.exe";
        assert!(approved_package("1.0.0", url));
        assert!(!approved_package("1.0.1", url));
        for other in [
            url.replace("https:", "http:"),
            url.replace("gabriell6225", "other"),
            format!("{url}?key=value"),
            url.replace("setup.exe", "portable.zip"),
        ] {
            assert!(!approved_package("1.0.0", &other));
        }
    }
}
