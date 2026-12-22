mod publication_tests;

use super::*;
pub(super) fn request() -> Request {
    Request {
        url: "https://youtu.be/abcdefghijk".into(),
        format: "MP3".into(),
        quality: "192 kbps".into(),
        limit: 0,
        private: false,
        selection: None,
        captions: None,
        clip: None,
    }
}
#[test]
fn invalid_input() {
    let mut r = request();
    r.quality = "--exec".into();
    assert!(r.validate().is_err());
    let q = Queue::new(PathBuf::new(), PathBuf::new());
    assert!(q.control(None, Action::Remove).is_err());
    assert!(q.control(Some(123), Action::Resume).is_err());
    assert!(serde_json::from_str::<Request>(
        r#"{"url":"https://youtu.be/abcdefghijk","format":"MP4","quality":"720p","args":"--exec"}"#
    )
    .is_err());
}
#[test]
fn missing_tools() {
    let root = temp();
    let q = Queue::new(root.clone(), root.clone());
    assert!(q.add(request()).unwrap_err().contains("yt-dlp.exe"));
    assert!(q.list().is_empty());
    fs::remove_dir(root).unwrap();
}
pub(super) fn tools() -> PathBuf {
    PathBuf::from(std::env::var_os("YTM_TEST_TOOLS").unwrap_or_else(|| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tools")
            .into_os_string()
    }))
}
pub(super) fn temp() -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "yt-media-test-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    root
}
fn fixture(throttle: bool) -> Queue {
    use serde_json::json;
    let root = temp();
    let tools = tools();
    let mut formats = vec![];
    for (ext, vcodec, acodec) in [("mp4", "mpeg4", "aac"), ("webm", "libvpx-vp9", "libopus")] {
        // A large source and fixed blocks leave time for cancellation after a real disk write.
        if throttle && ext == "webm" {
            continue;
        }
        let source = if throttle {
            "testsrc2=s=640x360:d=16"
        } else {
            "testsrc2=s=320x180:d=2"
        };
        let path = root.join(format!("source.{ext}"));
        assert!(std::process::Command::new(tools.join("ffmpeg.exe"))
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                source,
                "-f",
                "lavfi",
                "-i",
                if throttle {
                    "sine=duration=16"
                } else {
                    "sine=duration=2"
                },
                "-c:v",
                vcodec,
                "-c:a",
                acodec
            ])
            .arg(&path)
            .status()
            .unwrap()
            .success());
        formats.push(json!({"url":url::Url::from_file_path(&path).unwrap().as_str(),"ext":ext,"format_id":ext,"vcodec":vcodec,"acodec":acodec,"height":180}));
    }
    let data = json!({"id":"abcdefghijk","title":"Teste","extractor":"generic","extractor_key":"Generic","webpage_url":"https://youtu.be/abcdefghijk","formats":formats});
    fs::write(root.join("fixture.json"), data.to_string()).unwrap();
    Queue::new(tools, root)
}

fn wait_until(mut condition: impl FnMut() -> bool) {
    for _ in 0..600 {
        if condition() {
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
    panic!("timeout waiting for the backend")
}

fn check_format(format: &str, expected: &[&str]) {
    let q = fixture(false);
    let root = q.folder.clone();
    let mut req = request();
    if format != "MP3" {
        req.format = format.into();
        if !req.audio() {
            req.quality = "720p".into();
        }
    }
    let id = q.add(req.clone()).unwrap();
    assert!(q.add(req).is_err());
    wait_until(|| q.list()[0].state != Status::Active);
    let m = q.list().pop().unwrap();
    assert_eq!(m.state, Status::Done, "{:?}", m.error);
    assert_eq!(m.title, "Teste");
    assert_eq!(m.completed, 1);
    assert!(m.received > 0.);
    let path = PathBuf::from(m.file.unwrap());
    assert_eq!(
        path.extension().unwrap().to_str().unwrap(),
        match format {
            "OGG Vorbis" => "ogg".to_string(),
            "AAC" => "m4a".to_string(),
            _ => format.to_lowercase(),
        }
    );
    let output = std::process::Command::new(q.tools.join("ffprobe.exe"))
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_name",
            "-of",
            "json",
        ])
        .arg(&path)
        .output()
        .unwrap();
    assert!(output.status.success());
    let data: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let codecs: Vec<_> = data["streams"]
        .as_array()
        .unwrap()
        .iter()
        .map(|stream| stream["codec_name"].as_str().unwrap())
        .collect();
    assert_eq!(codecs, expected);
    println!(
        "{format}: metadata={}, received={} MB, codecs={codecs:?}",
        m.title, m.received
    );
    q.control(Some(id), Action::Remove).unwrap();
    assert!(path.is_file() && q.list().is_empty());
    let before = fs::metadata(&path).unwrap().modified().unwrap();
    assert!(q
        .add(m.request.clone())
        .unwrap_err()
        .starts_with("DUPLICATE|"));
    let retry = q
        .submit(vec![BatchItem::single(m.request)], false, Conflict::Copy)
        .unwrap()[0];
    wait_until(|| q.list()[0].state != Status::Active);
    let second = q.list().pop().unwrap();
    assert_eq!(second.state, Status::Done, "{:?}", second.error);
    assert_ne!(PathBuf::from(second.file.unwrap()), path);
    assert_eq!(before, fs::metadata(&path).unwrap().modified().unwrap());
    q.control(Some(retry), Action::Remove).unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires media tools"]
fn mp3_conversion() {
    check_format("MP3", &["mp3"])
}
#[test]
#[ignore = "requires media tools"]
fn mp4_streams() {
    check_format("MP4", &["mpeg4", "aac"])
}
#[test]
#[ignore = "requires media tools"]
fn webm_streams() {
    check_format("WEBM", &["vp9", "opus"])
}

#[test]
#[ignore = "requires media tools"]
fn extractor_error() {
    let q = fixture(false);
    fs::write(q.folder.join("fixture.json"), "invalid json").unwrap();
    let id = q.add(request()).unwrap();
    wait_until(|| q.list()[0].state != Status::Active);
    let m = q.list().pop().unwrap();
    assert_eq!(m.state, Status::Error);
    assert!(m.error.is_some_and(|e| !e.is_empty()));
    q.control(Some(id), Action::Remove).unwrap();
    fs::remove_dir_all(q.folder).unwrap();
}

#[test]
#[ignore = "requires media tools"]
fn concurrency_cancel_pause_resume() {
    let q = fixture(true);
    assert!(fs::metadata(q.folder.join("source.mp4")).unwrap().len() > 524288);
    fs::write(q.folder.join("throttle"), "").unwrap();
    let mut ids = vec![];
    for quality in ["128 kbps", "192 kbps", "320 kbps"] {
        let mut req = request();
        req.quality = quality.into();
        ids.push(q.add(req).unwrap());
    }
    // Wait for actual byte counters, not just the scheduler's state.
    wait_until(|| {
        q.list()
            .iter()
            .filter(|m| m.received >= 0.262144 && m.percent < 100.)
            .count()
            == 2
    });
    {
        let t = q.tasks.lock().unwrap();
        assert_eq!(t.iter().filter(|x| x.running.is_some()).count(), 2);
        assert!(t[2].running.is_none());
        assert_eq!(t[2].media.received, 0.);
    }
    q.control(Some(ids[0]), Action::Pause).unwrap();
    wait_until(|| q.tasks.lock().unwrap()[0].running.is_none());
    assert_eq!(q.list()[2].state, Status::Paused);
    let work = q.tasks.lock().unwrap()[0].work.clone();
    let bytes: u64 = fs::read_dir(work)
        .unwrap()
        .map(|f| f.unwrap().metadata().unwrap().len())
        .sum();
    println!("Paused with {bytes} bytes on disk");
    assert!(bytes >= 262144);
    wait_until(|| q.list()[0].received > 0.);
    for id in &ids[1..] {
        q.control(Some(*id), Action::Remove).unwrap()
    }
    wait_until(|| q.tasks.lock().unwrap().len() == 1);
    assert_eq!(q.list().len(), 1);
    fs::remove_file(q.folder.join("throttle")).unwrap();
    q.control(None, Action::Resume).unwrap();
    wait_until(|| q.list()[0].state != Status::Active);
    let m = q.list().pop().unwrap();
    assert_eq!(m.state, Status::Done, "{:?}", m.error);
    assert_eq!(m.completed, 1);
    assert_eq!(
        fs::read_dir(&q.folder)
            .unwrap()
            .filter(|f| f.as_ref().unwrap().path().is_dir())
            .count(),
        0
    );
    fs::remove_dir_all(q.folder).unwrap();
}

#[cfg(windows)]
#[test]
#[ignore = "requires native Windows tools"]
fn windows_job_kills_descendants() {
    use std::{
        io::Read,
        os::windows::{
            io::{AsRawHandle, FromRawHandle, OwnedHandle},
            process::CommandExt,
        },
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, CREATE_SUSPENDED, PROCESS_SYNCHRONIZE,
    };
    let mut parent=std::process::Command::new(tools().join("deno.exe"))
        .current_dir(tools()).creation_flags(CREATE_SUSPENDED)
        .args(["eval","--no-config",r#"const p = new Deno.Command("./ffmpeg.exe",{args:["-nostdin","-v","error","-re","-f","lavfi","-i","sine=duration=60","-f","null","-"], stdout:"null",stderr:"null"}).spawn(); console.log(p.pid); await p.status;"#])
        .stdout(Stdio::piped()).spawn().unwrap();
    let job = crate::job::attach_and_resume(&parent).unwrap();
    let mut line = String::new();
    BufReader::new(parent.stdout.take().unwrap().take(64))
        .read_line(&mut line)
        .unwrap();
    let pid = line.trim().parse().unwrap();
    // SAFETY: own the process handle for both waits, never use it after drop.
    let descendant = unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        assert!(!h.is_null());
        OwnedHandle::from_raw_handle(h)
    };
    assert_eq!(
        unsafe { WaitForSingleObject(descendant.as_raw_handle(), 200) },
        258
    );
    assert!(parent.try_wait().unwrap().is_none());
    drop(job);
    assert_eq!(
        unsafe { WaitForSingleObject(descendant.as_raw_handle(), 5000) },
        0
    );
    // KILL_ON_JOB_CLOSE can return zero. Verify bounded termination of both handles.
    assert_eq!(
        unsafe { WaitForSingleObject(parent.as_raw_handle(), 5000) },
        0
    );
    let status = parent.wait().unwrap();
    println!("Deno and FFmpeg both terminated within deadline, Deno {status}");
}
#[test]
fn music_audio_only_and_limits() {
    let mut r = request();
    r.url = "https://music.youtube.com/watch?v=9xnRi9F-m40&si=NS_Y0GfcypAmOYoW&drli=1".into();
    r.format = "MP4".into();
    r.quality = "720p".into();
    assert!(r.clone().validate().is_err());
    r.quality = "192 kbps".into();
    for format in ["MP3", "AAC", "Opus", "OGG Vorbis"] {
        r.format = format.into();
        assert_eq!(
            r.clone().validate().unwrap().url,
            "https://music.youtube.com/watch?v=9xnRi9F-m40"
        );
    }
    r.limit = 2_000_000;
    assert!(r.validate().is_err());
}

#[test]
#[ignore = "requires media tools"]
fn aac_conversion() {
    check_format("AAC", &["aac"])
}
#[test]
#[ignore = "requires media tools"]
fn opus_conversion() {
    check_format("Opus", &["opus"])
}
#[test]
#[ignore = "requires media tools"]
fn vorbis_conversion() {
    check_format("OGG Vorbis", &["vorbis"])
}
#[test]
#[ignore = "requires media tools"]
fn restart_preserves_work_and_history() {
    let base = fixture(true);
    let root = base.folder.clone();
    let state = temp();
    let q = Queue::restore(tools(), root.clone(), state.clone()).unwrap();
    let mut r = request();
    r.limit = 128;
    let id = q.add(r).unwrap();
    wait_until(|| q.list()[0].received > 0.1);
    let work = q.tasks.lock().unwrap()[0].work.clone();
    q.shutdown();
    assert!(work.exists());
    drop(q);
    let q = Queue::restore(tools(), root.clone(), state.clone()).unwrap();
    assert_eq!(q.list()[0].state, Status::Paused);
    assert_eq!(q.list()[0].request.limit, 128);
    assert_eq!(q.tasks.lock().unwrap()[0].work, work);
    q.control(Some(id), Action::Resume).unwrap();
    wait_until(|| q.list()[0].state != Status::Active);
    assert_eq!(q.list()[0].state, Status::Done);
    q.shutdown();
    let q = Queue::restore(tools(), root.clone(), state.clone()).unwrap();
    assert_eq!(q.list()[0].state, Status::Done);
    assert!(PathBuf::from(&q.list()[0].files[0]).is_file());
    q.control(Some(id), Action::Remove).unwrap();
    assert!(Queue::restore(tools(), root.clone(), state.clone())
        .unwrap()
        .list()
        .is_empty());
    fs::remove_dir_all(root).unwrap();
    fs::remove_dir_all(state).unwrap();
}

#[test]
#[ignore = "requires media tools"]
fn cached_metadata_download() {
    let q = fixture(false);
    let json = fs::read(q.folder.join("fixture.json")).unwrap();
    let r = request().validate().unwrap();
    q.preview.cache_fixture(r.url.clone(), json);
    fs::write(q.folder.join("fixture.json"), "invalid if cache is missed").unwrap();
    q.add(r).unwrap();
    assert_eq!(q.list()[0].title, "Teste");
    wait_until(|| q.list()[0].state != Status::Active);
    let m = q.list().pop().unwrap();
    assert_eq!(m.state, Status::Done, "{:?}", m.error);
    assert!(m.received > 0.);
    fs::remove_dir_all(q.folder).unwrap();
}

#[test]
fn exact_selection_validation() {
    use crate::tracks::{Selection, Track};
    use serde_json::json;
    let tracks = [
        Track::parse(&json!({"format_id":"137","vcodec":"avc1","acodec":"none","height":1080,"fps":60,"dynamic_range":"HDR10","tbr":2000}),Some(10.)).unwrap(),
        Track::parse(&json!({"format_id":"251","vcodec":"none","acodec":"opus","language":"pt","filesize":1000}),None).unwrap(),
    ];
    let info = serde_json::to_value(&tracks).unwrap();
    assert_eq!(info[0]["bytes"], 2500000.0);
    assert_eq!(info[0]["estimated"], true);
    assert_eq!(info[1]["estimated"], false);
    assert_eq!(info[1]["language"], "pt");
    assert!(Track::parse(
        &json!({"format_id":"18","has_drm":true,"acodec":"aac"}),
        None
    )
    .is_none());
    let mut sel = Selection {
        video: Some("137".into()),
        audio: Some("251".into()),
    };
    assert!(Track::check(&tracks, &sel, "MKV", Some(1080)).is_ok());
    assert!(Track::check(&tracks, &sel, "MP4", Some(1080)).is_err());
    assert!(Track::check(&tracks, &sel, "WEBM", Some(1080)).is_err());
    assert!(Track::check(&tracks, &sel, "MKV", Some(720)).is_err());
    sel.audio = Some("140".into());
    assert!(Track::check(&tracks, &sel, "MKV", Some(1080)).is_err());
    sel.audio = Some("140/best".into());
    assert!(!sel.valid(false));
}

#[test]
#[ignore = "requires media tools"]
fn exact_tracks_merge_silent_and_original() {
    use serde_json::json;
    use std::process::Command;
    let q = fixture(false);
    let mut r = request().validate().unwrap();
    let mut formats = vec![];
    for (name, flag, id, v, a) in [
        ("video.mp4", "-an", "137", "mpeg4", "none"),
        ("audio.m4a", "-vn", "140", "none", "aac"),
    ] {
        let path = q.folder.join(name);
        assert!(Command::new(q.tools.join("ffmpeg.exe"))
            .args(["-v", "error", "-i"])
            .arg(q.folder.join("source.mp4"))
            .args([flag, "-c", "copy"])
            .arg(&path)
            .status()
            .unwrap()
            .success());
        formats.push(json!({"format_id":id,"url":url::Url::from_file_path(&path).unwrap().as_str(),"ext":path.extension().unwrap().to_str().unwrap(),"vcodec":v,"acodec":a,"height":if id=="137"{Some(180)}else{None}}));
    }
    let fixture = json!({"id":"abcdefghijk","title":"Faixas","extractor":"generic","extractor_key":"Generic","webpage_url":r.url,"formats":formats});
    q.preview
        .cache_fixture(r.url.clone(), fixture.to_string().into_bytes());
    for (format, video, audio, expected) in [
        ("MKV", true, true, vec!["mpeg4", "aac"]),
        ("MP4", true, false, vec!["mpeg4"]),
        ("Original", false, true, vec!["aac"]),
        ("MP3", false, true, vec!["mp3"]),
    ] {
        r.selection = Some(crate::tracks::Selection {
            video: video.then(|| "137".into()),
            audio: audio.then(|| "140".into()),
        });
        r.format = format.into();
        r.quality = if video {
            "180p"
        } else if format == "Original" {
            "Original"
        } else {
            "192 kbps"
        }
        .into();
        q.add(r.clone()).unwrap();
        wait_until(|| q.list()[0].state != Status::Active);
        let m = q.list().remove(0);
        assert_eq!(m.state, Status::Done, "{:?}", m.error);
        let path = PathBuf::from(m.file.unwrap());
        assert_eq!(
            path.extension().unwrap().to_str().unwrap(),
            if format == "Original" {
                "m4a".to_owned()
            } else {
                format.to_lowercase()
            }
        );
        if format == "Original" {
            assert_eq!(
                fs::read(&path).unwrap(),
                fs::read(q.folder.join("audio.m4a")).unwrap()
            )
        }
        let output = Command::new(q.tools.join("ffprobe.exe"))
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=codec_name",
                "-of",
                "json",
            ])
            .arg(path)
            .output()
            .unwrap();
        let streams: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            streams["streams"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| s["codec_name"].as_str().unwrap())
                .collect::<Vec<_>>(),
            expected
        );
        println!("{format} exact selection verified {expected:?}");
    }
    fs::remove_dir_all(q.folder).unwrap();
}

#[test]
#[ignore = "requires media tools"]
fn batch_rolls_back_and_preserves_individual_quality() {
    let base = fixture(false);
    let state = temp();
    let q = Queue::restore(tools(), base.folder.clone(), state.clone()).unwrap();
    let item = |url: &str, quality: &str| {
        let mut req = request();
        req.url = url.into();
        req.quality = quality.into();
        BatchItem {
            album: None,
            position: 0,
            playlist: String::new(),
            request: req,
            title: "Faixa".into(),
        }
    };
    let one = || item("https://youtu.be/abcdefghijk", "128 kbps");
    assert!(q.add_batch(vec![], false).is_err());
    assert!(q.add_batch(vec![one(), one()], false).is_err());
    let playlist = item("https://youtube.com/playlist?list=PLabc", "192 kbps");
    assert!(q.add_batch(vec![one(), playlist], false).is_err());
    assert!(q.list().is_empty());
    assert!(fs::read_dir(&base.folder)
        .unwrap()
        .all(|e| !e.unwrap().path().is_dir()));
    let two = item("https://youtu.be/1234567890A", "192 kbps");
    let ids = q.add_batch(vec![one(), two], false).unwrap();
    assert_eq!(ids.len(), 2);
    wait_until(|| q.list().iter().all(|m| m.state != Status::Active));
    q.shutdown();
    let saved = Queue::restore(tools(), base.folder.clone(), state.clone()).unwrap();
    let items = saved.list();
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(|m| m.state == Status::Done));
    assert_eq!(items[0].request.quality, "192 kbps");
    assert_eq!(items[1].request.quality, "128 kbps");
    fs::remove_dir_all(base.folder).unwrap();
    fs::remove_dir_all(state).unwrap();
}

#[test]
fn migrate_kib_per_task_to_one_shared_budget() {
    let root = temp();
    let settings = serde_json::json!({"version":1,"advanced":true,"sound":false,"video":"MP4","audio":"AAC","quality":"720p","bitrate":"128 kbps","limit":1024,"folder":root,"audioFolder":null});
    fs::write(root.join("settings.json"), settings.to_string()).unwrap();
    let q = Queue::restore(tools(), root.clone(), root.clone()).unwrap();
    let (s, _) = q.load_settings(serde_json::Value::Null).unwrap();
    assert_eq!(s.bandwidth, 1048576);
    assert_eq!(s.parallel, 2);
    assert!(!s.metadata);
    let mut bad = s.clone();
    bad.parallel = 5;
    assert!(q.save_settings(bad).is_err());
    q.save_settings(s).unwrap();
    let state = fs::read_to_string(root.join("settings.json")).unwrap();
    assert!(state.contains("\"version\": 2"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires media tools"]
fn private_history_and_clear_only_completed() {
    let base = fixture(false);
    let state = temp();
    let q = Queue::restore(tools(), base.folder.clone(), state.clone()).unwrap();
    let mut private = request();
    private.private = true;
    assert!(q.add(private).is_ok());
    assert_eq!(fs::read_to_string(state.join("queue.json")).unwrap(), "[]");
    wait_until(|| q.list()[0].state == Status::Done);
    let file = PathBuf::from(q.list()[0].file.clone().unwrap());
    let mut normal = request();
    normal.quality = "128 kbps".into();
    let id = q.add(normal).unwrap();
    q.control(Some(id), Action::Pause).unwrap();
    q.shutdown();
    assert!(file.is_file());
    let q = Queue::restore(tools(), base.folder.clone(), state.clone()).unwrap();
    assert_eq!(q.list().len(), 1);
    let mut normal = request();
    normal.quality = "320 kbps".into();
    q.add(normal).unwrap();
    wait_until(|| q.list()[0].state == Status::Done);
    let done = PathBuf::from(q.list()[0].file.clone().unwrap());
    q.control(None, Action::Clear).unwrap();
    assert!(done.is_file() && file.is_file());
    let remaining = Queue::restore(tools(), base.folder.clone(), state.clone())
        .unwrap()
        .list();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].state, Status::Paused);
    fs::remove_dir_all(base.folder).unwrap();
    fs::remove_dir_all(state).unwrap();
}

#[test]
#[ignore = "requires media tools"]
fn promote_queued_item_and_resume_displaced_transfer() {
    let q = fixture(true);
    fs::write(q.folder.join("throttle"), "").unwrap();
    q.settings.lock().unwrap().parallel = 1;
    let first = q.add(request()).unwrap();
    wait_until(|| q.list()[0].received > 0.1);
    let work = q.tasks.lock().unwrap()[0].work.clone();
    let mut next = request();
    next.quality = "128 kbps".into();
    let second = q.add(next).unwrap();
    q.control(Some(second), Action::Prioritize).unwrap();
    wait_until(|| q.list()[0].received > 0.1);
    assert!(q.list()[0].priority);
    assert!(work.is_dir());
    assert_eq!(q.list()[1].phase, "Na fila");
    q.control(Some(second), Action::Pause).unwrap();
    wait_until(|| q.tasks.lock().unwrap()[0].running.is_some());
    assert_eq!(q.list()[1].id, first);
    q.shutdown();
    fs::remove_dir_all(q.folder).unwrap();
}

#[test]
#[ignore = "requires media tools"]
fn artist_album_and_cover() {
    let q = fixture(false);
    let cover = q.folder.join("cover.jpg");
    assert!(std::process::Command::new(q.tools.join("ffmpeg.exe"))
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=red:s=100x100",
            "-frames:v",
            "1",
            "-threads",
            "1"
        ])
        .arg(&cover)
        .status()
        .unwrap()
        .success());
    let path = q.folder.join("fixture.json");
    let mut data: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    data["artist"] = "Artista de teste".into();
    data["album"] = "Disco de teste".into();
    data["thumbnails"] =
        serde_json::json!([{"url":url::Url::from_file_path(cover).unwrap().as_str()}]);
    fs::write(path, data.to_string()).unwrap();
    for enabled in [false, true] {
        q.settings.lock().unwrap().metadata = enabled;
        let mut r = request();
        if enabled {
            r.quality = "320 kbps".into();
        }
        q.add(r).unwrap();
        wait_until(|| q.list()[0].state != Status::Active);
        let m = q.list().remove(0);
        assert_eq!(m.state, Status::Done, "{:?}", m.error);
        let out = std::process::Command::new(q.tools.join("ffprobe.exe"))
            .args([
                "-v",
                "error",
                "-show_entries",
                "format_tags=artist,album:stream_disposition=attached_pic",
                "-of",
                "json",
            ])
            .arg(m.file.unwrap())
            .output()
            .unwrap();
        let info: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(
            info["format"]["tags"]["album"] == "Disco de teste",
            enabled,
            "{info}"
        );
        assert_eq!(
            info["format"]["tags"]["artist"] == "Artista de teste",
            enabled,
            "{info}"
        );
        assert_eq!(
            info["streams"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["disposition"]["attached_pic"] == 1),
            enabled,
            "{info}"
        );
    }
    fs::remove_dir_all(q.folder).unwrap();
}

#[test]
#[ignore = "requires media tools"]
fn yt_dlp_uses_task_relay_for_https_media() {
    use std::{net::TcpListener, process::Command};
    let root = temp();
    let fixture = serde_json::json!({
        "id":"abcdefghijk","title":"Teste","extractor":"generic","extractor_key":"Generic",
        "webpage_url":"https://youtu.be/abcdefghijk",
        "formats":[{"format_id":"140","ext":"m4a","vcodec":"none","acodec":"aac","url":"https://media.invalid/audio.m4a"}]
    });
    fs::write(root.join("fixture.json"), fixture.to_string()).unwrap();
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    socket.set_nonblocking(true).unwrap();
    let proxy = format!("http://{}", socket.local_addr().unwrap());
    let mut cmd: Command = request().command(&tools(), &root, &root, false, false, &proxy);
    let mut child = cmd
        .args(["--retries", "0", "--socket-timeout", "4"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut line = String::new();
    for _ in 0..300 {
        if let Ok((client, _)) = socket.accept() {
            client.set_nonblocking(false).unwrap();
            client
                .set_read_timeout(Some(Duration::from_secs(4)))
                .unwrap();
            BufReader::new(client).read_line(&mut line).unwrap();
            break;
        }
        if child.try_wait().unwrap().is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
    fs::remove_dir_all(root).unwrap();
    assert!(line.starts_with("CONNECT media.invalid:443 "), "{line}");
}

#[test]
#[ignore = "requires media tools"]
fn priority_under_global_limit_with_50_tasks() {
    use std::time::Instant;
    let base = fixture(true);
    let state = temp();
    let q = Queue::restore(tools(), base.folder.clone(), state.clone()).unwrap();
    fs::write(base.folder.join("throttle"), "").unwrap();
    {
        let mut s = q.settings.lock().unwrap();
        s.bandwidth = 125000;
        s.parallel = 4;
    }
    let items = batch50();
    let ids = q.add_batch(items, false).unwrap();
    let running = || {
        q.tasks
            .lock()
            .unwrap()
            .iter()
            .filter_map(|t| t.worker.as_ref().map(|w| (t.media.id, w.id())))
            .collect::<Vec<_>>()
    };
    let initial = running();
    assert_eq!(initial.len(), 4);
    assert_eq!(q.governor.allocation(), (125000, None));
    // Simulate a slow write. Priority must not wait on the writer or start a fifth worker.
    let hold = q.disk.lock().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let control = q.clone();
    let active = ids[2];
    let start = Instant::now();
    thread::spawn(move || {
        tx.send(control.control(Some(active), Action::Prioritize))
            .unwrap()
    });
    rx.recv_timeout(Duration::from_secs(2))
        .expect("priority waited for disk")
        .unwrap();
    println!("Active priority with disk busy: {:?}", start.elapsed());
    assert_eq!(initial, running());
    assert_eq!(q.governor.allocation(), (125000, Some(active)));
    let next = ids[49];
    let start = Instant::now();
    q.control(Some(next), Action::Prioritize).unwrap();
    assert_eq!(q.list()[0].id, next);
    assert_eq!(q.governor.allocation(), (125000, Some(next)));
    wait_until(|| {
        let now = running();
        assert!(now.len() <= 4);
        now.iter().any(|(id, _)| *id == next)
    });
    println!("Queued priority acquired slot: {:?}", start.elapsed());
    assert_eq!(q.list().iter().filter(|m| m.priority).count(), 1);
    drop(hold);
    q.control(Some(next), Action::Prioritize).unwrap();
    assert_eq!(q.governor.allocation(), (125000, None));
    q.shutdown();
    let loaded = Queue::restore(tools(), base.folder.clone(), state.clone())
        .unwrap()
        .list();
    assert_eq!(loaded.len(), 49);
    assert!(loaded
        .iter()
        .all(|m| !m.request.private && m.state == Status::Paused));
    fs::remove_dir_all(base.folder).unwrap();
    fs::remove_dir_all(state).unwrap();
}

#[test]
#[ignore = "requires media tools"]
fn prepared_entry_supplies_download_and_diagnostics() {
    let q = fixture(false);
    let path = q.folder.join("fixture.json");
    let r = request().validate().unwrap();
    q.prepared
        .cache_fixture(r.url.clone(), fs::read(&path).unwrap());
    fs::write(path, "invalid unless reused").unwrap();
    let mut private = r.clone();
    private.private = true;
    assert!(q.cached_source(&Media::new(100, private)).is_none());
    q.add(r).unwrap();
    wait_until(|| q.list()[0].state != Status::Active);
    let m = q.list().remove(0);
    assert_eq!(m.state, Status::Done, "{:?}", m.error);
    assert!(m.cache_hit && m.first_progress_ms.is_some());
    fs::remove_dir_all(q.folder).unwrap();
}

fn batch50() -> Vec<BatchItem> {
    (0..50)
        .map(|i| {
            let mut r = request();
            r.url = format!("https://youtu.be/{i:011}");
            r.private = i == 4;
            BatchItem {
                album: None,
                position: 0,
                playlist: String::new(),
                request: r,
                title: format!("Mídia {i}"),
            }
        })
        .collect()
}

#[test]
#[ignore = "requires media tools"]
fn unlimited_priority_waits_for_ready_without_losing_a_slot() {
    let mut q = fixture(true);
    fs::write(q.folder.join("throttle"), "").unwrap();
    q.settings.lock().unwrap().parallel = 4;
    let data = fs::read(q.folder.join("fixture.json")).unwrap();
    let calls = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen = calls.clone();
    let release = Arc::new(AtomicBool::new(false));
    let signal = release.clone();
    q.lookup = Some(Arc::new(move |probe, url| {
        seen.lock().unwrap().push(url.to_string());
        if url.ends_with("049") {
            wait_until(|| signal.load(Ordering::Acquire));
        }
        probe.cache_fixture(url.to_string(), data.clone());
        Ok(())
    }));
    let ids = q.add_batch(batch50(), false).unwrap();
    wait_until(|| q.list().iter().filter(|m| m.phase == "Preparado").count() == 6);
    let workers = || {
        q.tasks
            .lock()
            .unwrap()
            .iter()
            .filter_map(|t| t.worker.as_ref().map(|w| w.id()))
            .collect::<Vec<_>>()
    };
    let original = workers();
    assert_eq!(original.len(), 4);
    assert_eq!(calls.lock().unwrap().len(), 6);
    assert!(!calls.lock().unwrap().iter().any(|s| s.ends_with("004")));
    let id = ids[49];
    let start = Instant::now();
    q.control(Some(id), Action::Prioritize).unwrap();
    wait_until(|| calls.lock().unwrap().iter().any(|s| s.ends_with("049")));
    thread::sleep(Duration::from_millis(350));
    assert_eq!(original, workers());
    assert_eq!(q.list()[0].phase, "Consultando YouTube");
    assert_eq!(q.governor.allocation(), (0, Some(id)));
    release.store(true, Ordering::Release);
    wait_until(|| {
        assert!(workers().len() <= 4);
        let m = q.list().remove(0);
        assert_eq!(m.id, id, "{:?}", m.error);
        m.first_progress_ms.is_some()
    });
    let m = q.list().remove(0);
    assert!(m.cache_hit);
    let timing = m.timing.unwrap();
    assert!(timing.ready_ms.unwrap() >= 350);
    assert!(timing.slot_ms.unwrap() >= timing.ready_ms.unwrap());
    assert!(timing.metadata_ms.unwrap() <= m.first_progress_ms.unwrap());
    assert!(timing.priority_progress_ms.unwrap() >= timing.slot_ms.unwrap());
    assert_eq!(
        calls
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.ends_with("049"))
            .count(),
        1
    );
    println!("Unlimited priority: slot={} ms, metadata={} ms, worker to progress={} ms, priority to progress={} ms (includes artificial 350 ms gate), observed={:?}", timing.slot_ms.unwrap(), timing.metadata_ms.unwrap(), m.first_progress_ms.unwrap(), timing.priority_progress_ms.unwrap(),start.elapsed());
    q.shutdown();
    fs::remove_dir_all(q.folder).unwrap();
}

#[test]
#[ignore = "requires media tools"]
fn priority_shares_inflight_lookup_and_preserves_download_on_failure() {
    let mut q = fixture(true);
    fs::write(q.folder.join("throttle"), "").unwrap();
    q.settings.lock().unwrap().parallel = 1;
    let calls = Arc::new(AtomicU64::new(0));
    let seen = calls.clone();
    let gate = Arc::new(AtomicBool::new(false));
    let release = gate.clone();
    q.lookup = Some(Arc::new(move |_, _| {
        seen.fetch_add(1, Ordering::Relaxed);
        wait_until(|| release.load(Ordering::Acquire));
        Err("Falha simulada".into())
    }));
    let ids = q.add_batch(batch50(), false).unwrap();
    wait_until(|| calls.load(Ordering::Relaxed) == 1);
    let active = || q.tasks.lock().unwrap()[0].worker.as_ref().unwrap().id();
    let worker = active();
    q.control(Some(ids[1]), Action::Prioritize).unwrap();
    assert_eq!(worker, active());
    gate.store(true, Ordering::Release);
    wait_until(|| {
        q.list()
            .iter()
            .any(|m| m.id == ids[1] && m.state == Status::Error)
    });
    assert_eq!(worker, active());
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    assert!(!q.list().iter().any(|m| m.priority));
    q.shutdown();
    fs::remove_dir_all(q.folder).unwrap();
}

#[test]
fn late_worker_cannot_overwrite_reopened_queue() {
    let dir = temp();
    let open = || Queue::restore(dir.clone(), dir.clone(), dir.clone()).unwrap();
    let old = open();
    old.shutdown();
    let current = open();
    let mut m = Media::new(50001, request().validate().unwrap());
    m.destination = dir.clone();
    m.state = Status::Paused;
    current.tasks.lock().unwrap().push(Task {
        media: m,
        work: dir.join(".yt-media-50001"),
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
    current.persist_latest();
    // Recreate the old worker finishing cleanup after the next instance saved.
    old.persist_latest();
    assert!(old.control(None, Action::Pause).is_err());
    assert_eq!(open().list()[0].id, 50001);
    current.control(Some(50001), Action::Remove).unwrap();
    assert!(open().list().is_empty());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn review_cancels_deselected_ignores_old_revisions_and_never_enqueues() {
    let dir = temp();
    let mut q = Queue::new(dir.clone(), dir.clone());
    let candidate = |url: &str| Candidate {
        url: url.into(),
        interest: None,
    };
    let url = "https://youtu.be/abcdefghijk";
    let rev = || vec![candidate(url)];
    let calls = Arc::new(AtomicU64::new(0));
    let gate = Arc::new(AtomicBool::new(false));
    let (seen, signal) = (calls.clone(), gate.clone());
    let (done, rx) = std::sync::mpsc::channel();
    q.lookup = Some(Arc::new(move |probe, url| {
        seen.fetch_add(1, Ordering::AcqRel);
        wait_until(|| signal.load(Ordering::Acquire));
        probe.cache_fixture(url.into(), b"{}".to_vec());
        done.send(()).unwrap();
        Ok(())
    }));
    assert!(q
        .prepare_batch(1, vec![candidate("https://youtube.com/playlist?list=abc")])
        .is_err());
    assert!(q
        .prepare_batch(1, vec![candidate(url), candidate(url)])
        .is_err());
    assert!(q
        .prepare_batch(1, (0..7).map(|_| candidate(url)).collect())
        .is_err());
    q.prepare_batch(2, rev()).unwrap();
    wait_until(|| calls.load(Ordering::Acquire) == 1);
    q.prepare_batch(3, rev()).unwrap();
    q.prepare_batch(5, vec![]).unwrap();
    q.prepare_batch(4, rev()).unwrap();
    gate.store(true, Ordering::Release);
    rx.recv_timeout(Duration::from_secs(3)).unwrap();
    wait_until(|| q.preparing.lock().unwrap().idle());
    assert!(q.list().is_empty());
    assert!(q
        .prepared
        .cached(&crate::media::youtube(url).unwrap())
        .is_none());
    assert_eq!(calls.load(Ordering::Acquire), 1);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    q.shutdown();
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "requires media tools"]
fn confirmation_joins_review_and_observes_actual_site_wait() {
    let mut q = fixture(false);
    let mut r = request().validate().unwrap();
    r.format = "MP4".into();
    r.quality = "720p".into();
    let path = q.folder.join("fixture.json");
    let info: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    // Without reuse the transfer fails, so a successful result proves the handoff.
    fs::write(path, "not valid JSON").unwrap();
    let gate = Arc::new(AtomicBool::new(false));
    let calls = Arc::new(AtomicU64::new(0));
    let (seen, signal) = (calls.clone(), gate.clone());
    q.lookup = Some(Arc::new(move |probe, url| {
        seen.fetch_add(1, Ordering::AcqRel);
        wait_until(|| signal.load(Ordering::Acquire));
        let when = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
            + 7;
        let mut prepared = info.clone();
        for f in prepared["formats"].as_array_mut().unwrap() {
            f["available_at"] = when.into();
        }
        probe.cache_fixture(url.to_string(), prepared.to_string().into_bytes());
        Ok(())
    }));
    q.prepare_batch(
        1,
        vec![Candidate {
            url: r.url.clone(),
            interest: Some(Interest::Edited),
        }],
    )
    .unwrap();
    wait_until(|| calls.load(Ordering::Acquire) == 1);
    assert!(q.list().is_empty());
    q.add_batch(
        vec![BatchItem {
            album: None,
            position: 0,
            playlist: String::new(),
            request: r,
            title: "Teste".into(),
        }],
        false,
    )
    .unwrap();
    q.prepare_batch(2, vec![]).unwrap();
    assert!(q.tasks.lock().unwrap()[0].running.is_none());
    gate.store(true, Ordering::Release);
    wait_until(|| q.list()[0].state != Status::Active);
    let m = q.list().remove(0);
    assert_eq!(m.state, Status::Done, "{:?}", m.error);
    assert_eq!(calls.load(Ordering::Acquire), 1);
    let timing = m.timing.unwrap();
    assert!(matches!(
        timing.lookup.unwrap().origin,
        crate::preview::Origin::Review
    ));
    let wait = timing.site_wait_ms.unwrap();
    let after = m.first_progress_ms.unwrap() - timing.metadata_ms.unwrap();
    println!(
        "Review handoff: one lookup, site wait={wait} ms, formats to first progress={after} ms"
    );
    assert!(wait > 0 && after + 200 >= wait);
    assert!(timing.transport.is_none());
    q.shutdown();
    fs::remove_dir_all(q.folder).unwrap();
}

#[test]
#[ignore = "requires media tools"]
fn prediction_keeps_album_order_and_avoids_private_lookups() {
    let mut q = fixture(true);
    fs::write(q.folder.join("throttle"), "").unwrap();
    q.settings.lock().unwrap().parallel = 4;
    let data = fs::read(q.folder.join("fixture.json")).unwrap();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let seen = calls.clone();
    q.lookup = Some(Arc::new(move |probe, url| {
        seen.lock().unwrap().push(url.to_string());
        probe.cache_fixture(url.to_string(), data.clone());
        Ok(())
    }));
    let ids = q.add_batch(batch50(), false).unwrap();
    wait_until(|| q.list().iter().filter(|m| m.phase == "Preparado").count() == 6);
    let active = || {
        q.tasks
            .lock()
            .unwrap()
            .iter()
            .filter(|t| t.worker.is_some())
            .map(|t| t.media.id)
            .collect::<Vec<_>>()
    };
    q.hint_download(ids[4], Interest::Details);
    q.hint_download(ids[37], Interest::Menu);
    q.hint_download(ids[37], Interest::Details);
    wait_until(|| {
        q.list()
            .iter()
            .any(|m| m.id == ids[37] && m.phase == "Preparado")
    });
    assert_eq!(active(), ids[..4]);
    assert_eq!(calls.lock().unwrap().len(), 7);
    assert!(!calls.lock().unwrap().iter().any(|s| s.ends_with("004")));
    assert!(q.list().iter().all(|m| !m.priority));
    q.control(Some(ids[37]), Action::Prioritize).unwrap();
    wait_until(|| q.list()[0].transferring);
    let timing = q.list()[0].timing.clone().unwrap();
    assert_eq!(timing.before_priority, Some(true));
    assert!(matches!(
        timing.lookup.unwrap().origin,
        crate::preview::Origin::Interest
    ));
    assert_eq!(
        calls
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.ends_with("037"))
            .count(),
        1
    );
    println!(
        "Predicted item 38: priority to ready={} ms, priority to slot={} ms",
        timing.ready_ms.unwrap(),
        timing.slot_ms.unwrap()
    );
    q.shutdown();
    fs::remove_dir_all(q.folder).unwrap();
}

#[test]
fn portable_relocation_keeps_partial_and_settings() {
    let root = temp();
    let moved = root.with_extension("moved");
    let q = Queue::portable(tools(), &root).unwrap();
    let mut settings = q.settings.lock().unwrap().clone();
    settings.organization = Group::Artist;
    q.save_settings(settings).unwrap();
    let mut m = Media::new(90001, request().validate().unwrap());
    m.destination = root.join("Downloads");
    m.state = Status::Paused;
    let work = m.destination.join(".yt-media-90001");
    fs::create_dir(&work).unwrap();
    fs::write(work.join("a.part"), b"partial").unwrap();
    q.tasks.lock().unwrap().push(Task {
        media: m,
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
    q.shutdown();
    drop(q);
    fs::rename(&root, &moved).unwrap();
    let q = Queue::portable(tools(), &moved).unwrap();
    let s = q.settings.lock().unwrap().clone();
    assert_eq!(s.folder, moved.join("Downloads"));
    assert_eq!(s.organization, Group::Artist);
    assert_eq!(q.list()[0].destination, s.folder);
    assert_eq!(
        fs::read(q.tasks.lock().unwrap()[0].work.join("a.part")).unwrap(),
        b"partial"
    );
    q.shutdown();
    fs::remove_dir_all(moved).unwrap();
}

#[test]
fn safe_group_names_and_missing_fields() {
    let data = serde_json::json!({"channel":"Canal","album":"NUL.txt"});
    assert_eq!(
        library::group_name(Group::Artist, "", &data).unwrap(),
        "Canal"
    );
    assert_eq!(
        library::group_name(Group::Album, "", &data).unwrap(),
        "_NUL.txt"
    );
    assert_eq!(
        library::group_name(Group::Album, "", &serde_json::Value::Null).unwrap(),
        "Sem álbum"
    );
    let name = library::group_name(Group::Playlist, "../teste: 1", &data).unwrap();
    assert_eq!(name, "_teste_ 1");
    assert!(library::group_name(Group::Flat, "abc", &data).is_none());
}

#[test]
#[ignore = "requires media tools"]
fn album_skip_copy_and_disk_detection() {
    let q = fixture(false);
    q.settings.lock().unwrap().organization = Group::Album;
    let path = q.folder.join("fixture.json");
    let mut data: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    data["album"] = "Disco / 1".into();
    fs::write(path, data.to_string()).unwrap();
    let item = || BatchItem::single(request());
    q.add(request()).unwrap();
    let mut other = item();
    other.request.quality = "320 kbps".into();
    assert_eq!(
        q.submit(vec![item(), other], false, Conflict::Skip)
            .unwrap()
            .len(),
        1
    );
    wait_until(|| q.list().iter().all(|m| m.state == Status::Done));
    let first = q.list().pop().unwrap().file.unwrap();
    assert!(PathBuf::from(&first).starts_with(q.folder.join("Disco _ 1")));
    q.control(None, Action::Clear).unwrap();
    assert!(q.add(request()).unwrap_err().starts_with("DUPLICATE|"));
    q.submit(vec![item()], false, Conflict::Copy).unwrap();
    wait_until(|| q.list()[0].state == Status::Done);
    assert!(q.list()[0].file.as_ref().unwrap().ends_with("(3).mp3"));
    assert!(PathBuf::from(first).is_file());
    assert!(q.folder.join("Disco _ 1").join("Teste (2).mp3").is_file());
    fs::remove_dir_all(q.folder).unwrap();
}

#[test]
fn custom_name_is_a_single_component() {
    let data = serde_json::json!({"title":"CON","channel":"A/B"});
    assert_eq!(library::filename("{titulo}", 1, &data).unwrap(), "_CON");
    assert_eq!(
        library::filename("{posicao} - {artista} - {album}", 5, &data).unwrap(),
        "05 - A_B - Sem álbum"
    );
    assert!(!library::valid_pattern("../{titulo}"));
    assert!(!library::valid_pattern("{outro}"));
    assert!(library::filename("", 1, &data).is_none());
}
#[test]
#[ignore]
fn captions_and_stats() {
    let base = fixture(false);
    let root = base.folder.clone();
    let q = Queue::restore(tools(), root.clone(), root.clone()).unwrap();
    let path = root.join("fixture.json");
    let mut data: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let sub = root.join("source.vtt");
    fs::write(&sub, "WEBVTT\n\n00:00:00.000 --> 00:00:01.000\nTeste\n").unwrap();
    let tracks = serde_json::json!({"en":[{"ext":"vtt","url":url::Url::from_file_path(sub).unwrap().as_str()}]});
    data["subtitles"] = tracks.clone();
    data["automatic_captions"] = tracks;
    fs::write(path, data.to_string()).unwrap();
    q.settings.lock().unwrap().pattern = "{posicao} - {titulo}".into();
    fs::write(root.join("01 - Teste.mp4"), "original").unwrap();
    for (format, private) in [("srt", false), ("vtt", true)] {
        let mut r = request();
        r.private = private;
        r.format = "MP4".into();
        r.quality = "720p".into();
        let (manual, automatic) = if private {
            (vec![], vec!["en"])
        } else {
            (vec!["en", "fr"], vec![])
        };
        r.captions = Some(
            serde_json::from_value(
                serde_json::json!({"format":format,"manual":manual,"automatic":automatic}),
            )
            .unwrap(),
        );
        let id = q
            .submit(vec![BatchItem::single(r)], false, Conflict::Copy)
            .unwrap()[0];
        wait_until(|| {
            q.list()
                .iter()
                .any(|m| m.id == id && m.state != Status::Active)
        });
        let m = q.list().into_iter().find(|m| m.id == id).unwrap();
        assert_eq!(m.state, Status::Done, "{:?}", m.error);
        assert_eq!(m.caption_warning.contains("fr"), !private);
        let caption = PathBuf::from(m.file.unwrap()).with_extension(format!("en.{format}"));
        assert!(
            fs::read_to_string(&caption)
                .unwrap_or_default()
                .contains("Teste"),
            "{caption:?} {}",
            m.caption_warning
        );
        assert_eq!(q.statistics(false).unwrap().len(), 1);
    }
    assert_eq!(
        fs::read_to_string(root.join("01 - Teste.mp4")).unwrap(),
        "original"
    );
    assert!(!fs::read_to_string(root.join("statistics.json"))
        .unwrap()
        .contains("Teste"));
    q.statistics(true).unwrap();
    assert!(q.statistics(false).unwrap().is_empty());
    q.shutdown();
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore]
fn optimized_album_tags_and_packets() {
    use std::process::Command;
    let q = fixture(false);
    let root = q.folder.clone();
    let input = root.join("song.webm");
    let cover = root.join("test.jpg");
    let ff = || Command::new(q.tools.join("ffmpeg.exe"));
    assert!(ff()
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=duration=3",
            "-c:a",
            "libopus"
        ])
        .arg(&input)
        .status()
        .unwrap()
        .success());
    assert!(ff()
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=960x960",
            "-frames:v",
            "1",
            "-threads",
            "1"
        ])
        .arg(&cover)
        .status()
        .unwrap()
        .success());
    let data = serde_json::json!({"id":"abcdefghijk","title":"Artist - Song 1984","track":"Song 1984","artist":"Artist, Guest","release_date":"20250527","album":"Sound","extractor":"generic","extractor_key":"Generic","webpage_url":"https://youtu.be/abcdefghijk","thumbnails":[{"url":url::Url::from_file_path(cover).unwrap().as_str()}],"formats":[{"format_id":"251","ext":"webm","acodec":"opus","vcodec":"none","url":url::Url::from_file_path(&input).unwrap().as_str()}]});
    fs::write(root.join("fixture.json"), data.to_string()).unwrap();
    let probe = |file: &PathBuf, args: &[&str]| {
        let p = Command::new(q.tools.join("ffprobe.exe"))
            .args(["-v", "error"])
            .args(args)
            .arg(file)
            .output()
            .unwrap();
        assert!(p.status.success());
        String::from_utf8(p.stdout).unwrap()
    };
    let packets = |file: &PathBuf| {
        probe(
            file,
            &[
                "-select_streams",
                "a:0",
                "-show_packets",
                "-show_data_hash",
                "sha256",
                "-show_entries",
                "packet=data_hash",
            ],
        )
        .lines()
        .filter(|s| s.contains("SHA256:"))
        .collect::<String>()
    };
    for enabled in [false, true] {
        q.settings.lock().unwrap().metadata = enabled;
        let mut r = request();
        r.format = "Original otimizado".into();
        r.quality = "Original".into();
        let mut item = BatchItem::single(r);
        item.position = 10;
        item.album = Some(Album {
            name: "Sound".into(),
            total: 12,
            artist: "Artist".into(),
        });
        q.submit(vec![item], false, Conflict::Copy).unwrap();
        wait_until(|| q.list()[0].state != Status::Active);
        let m = q.list().remove(0);
        assert_eq!(m.state, Status::Done, "{:?}", m.error);
        let out = PathBuf::from(m.file.unwrap());
        assert_eq!(out.extension().unwrap(), "opus", "{out:?}");
        assert!(out
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("10 - Song 1984"));
        let fields = probe(&out, &["-show_streams", "-show_format"]).to_lowercase();
        assert_eq!(fields.contains("attached_pic=1"), enabled, "{fields}");
        for tag in [
            "date=2025",
            "artist=artist, guest",
            "album_artist=artist",
            "album=sound",
            "track=10/12",
        ] {
            assert_eq!(fields.contains(tag), enabled, "{fields}")
        }
        assert!(!packets(&input).is_empty() && packets(&input) == packets(&out));
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires media tools"]
fn scheduled_batch_restore_edit_cancel_and_missed_time() {
    let base = fixture(false);
    let root = base.folder.clone();
    let restore = || Queue::restore(tools(), root.clone(), root.join("data")).unwrap();
    let q = restore();
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
        + 60000;
    let mut private = request();
    private.private = true;
    let make = |r| BatchItem::single(r);
    assert!(q
        .enqueue(vec![make(request())], false, Conflict::Ask, Some(1))
        .is_err());
    let ids = q
        .enqueue(
            vec![make(request()), make(request()), make(private)],
            false,
            Conflict::Copy,
            Some(at),
        )
        .unwrap();
    q.release_due(at - 1);
    assert!(q.list().iter().all(|m| m.state == Status::Scheduled));
    q.reschedule(ids[1], Some(at + 60000), false).unwrap();
    q.shutdown();
    let q = restore();
    assert_eq!(q.list().len(), 2);
    assert_eq!(q.list()[0].scheduled_at, Some(at + 60000));
    q.release_due(at);
    wait_until(|| q.list()[1].state == Status::Done);
    q.reschedule(ids[1], None, false).unwrap();
    assert_eq!(q.list()[0].state, Status::Paused);
    q.reschedule(ids[1], Some(at + 60000), false).unwrap();
    q.reschedule(ids[1], None, true).unwrap();
    wait_until(|| q.list()[0].state == Status::Done);
    q.shutdown();
    fs::remove_dir_all(root).unwrap();
}
#[test]
#[ignore = "requires media tools"]
fn new_item_and_cancel_disarm_shutdown() {
    let q = fixture(false);
    let root = q.folder.clone();
    let add = || {
        q.enqueue(
            vec![BatchItem::single(request())],
            false,
            Conflict::Copy,
            Some(253402300799000),
        )
        .unwrap()
    };
    add();
    let power = |v| q.session_power(v, true).unwrap().armed;
    assert!(power(Some(true)));
    assert!(!power(Some(false)));
    assert!(power(Some(true)));
    q.tasks.lock().unwrap()[0].media.state = Status::Done;
    assert!(power(None));
    add();
    assert!(!power(None));
    q.shutdown();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn clip_rejects_empty_reversed_and_original_reencode() {
    for (start, end) in [(1, 1), (4, 1), (0, u32::MAX)] {
        let mut r = request();
        r.clip = Some(Clip {
            start,
            end,
            precise: true,
        });
        assert!(r.validate().is_err());
    }
    let mut r = request();
    r.format = "Original".into();
    r.quality = "Original".into();
    r.clip = Some(Clip {
        start: 1,
        end: 2,
        precise: true,
    });
    assert!(r.validate().is_err());
}

#[test]
#[ignore = "requires media tools"]
fn clip_original_opus_discards_leading_webm_cluster() {
    let root = temp();
    let input = root.join("long.webm");
    assert!(std::process::Command::new(tools().join("ffmpeg.exe"))
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=duration=56",
            "-c:a",
            "libopus",
            "-cluster_time_limit",
            "20000"
        ])
        .arg(&input)
        .status()
        .unwrap()
        .success());
    let mut r = request();
    r.format = "Original otimizado".into();
    r.quality = "Original".into();
    let clip = Clip {
        start: 30,
        end: 50,
        precise: false,
    };
    let output = clip
        .render(&tools(), &r, &input, &AtomicBool::new(false))
        .unwrap();
    let check = std::process::Command::new(tools().join("ffprobe.exe"))
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "json",
        ])
        .arg(output.file)
        .output()
        .unwrap();
    assert!(check.status.success());
    let info: serde_json::Value = serde_json::from_slice(&check.stdout).unwrap();
    let seconds: f64 = info["format"]["duration"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    println!("Opus 30-50s duration={seconds}");
    assert!((seconds - 20.).abs() < 0.1);
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires media tools"]
fn clip_video_audio_sync_and_publication() {
    let q = fixture(false);
    let root = q.folder.clone();
    for (format, precise) in [
        ("MP4", true),
        ("MP4", false),
        ("MP3", true),
        ("Opus", false),
        ("WEBM", true),
        ("WEBM", false),
        ("MKV", true),
        ("MKV", false),
    ] {
        let mut r = request();
        r.format = format.into();
        if !r.audio() {
            r.quality = "720p".into();
        }
        r.clip = Some(Clip {
            start: 1,
            end: 2,
            precise,
        });
        let id = q.add(r).unwrap();
        wait_until(|| q.list()[0].state != Status::Active);
        let m = q.list().remove(0);
        assert_eq!(m.id, id);
        assert_eq!(m.state, Status::Done, "{format} {:?}", m.error);
        let file = m.file.unwrap();
        assert!(file.contains("1-2s"));
        let result = std::process::Command::new(tools().join("ffprobe.exe"))
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=codec_type,start_time:format=duration",
                "-of",
                "json",
            ])
            .arg(&file)
            .output()
            .unwrap();
        let info: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        let duration = info["format"]["duration"]
            .as_str()
            .unwrap()
            .parse::<f64>()
            .unwrap();
        let streams = info["streams"].as_array().unwrap();
        println!("Clip {format} precise={precise} duration={duration} {streams:?}");
        // The generated VP9 stream has only its initial keyframe.
        // Stream copy retains it and the full first second in WebM.
        let expected = if !precise && format == "WEBM" { 2. } else { 1. };
        assert!((duration - expected).abs() < 0.2);
        if !m.request.audio() {
            let starts: Vec<_> = streams
                .iter()
                .map(|s| s["start_time"].as_str().unwrap().parse::<f64>().unwrap())
                .collect();
            assert_eq!(starts.len(), 2);
            assert!((starts[0] - starts[1]).abs() < 0.12);
        }
    }
    let mut bad = request();
    bad.clip = Some(Clip {
        start: 4,
        end: 5,
        precise: true,
    });
    q.add(bad).unwrap();
    wait_until(|| q.list()[0].state != Status::Active);
    assert_eq!(q.list()[0].state, Status::Error);
    assert!(q.list()[0].file.is_none());
    q.shutdown();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn activation_waits_and_keeps_paused_item() {
    let dir = temp();
    let q = Queue::restore(tools(), dir.clone(), dir.clone()).unwrap();
    let id = q
        .enqueue(
            vec![BatchItem::single(request())],
            false,
            Conflict::Ask,
            Some(4102444800000),
        )
        .unwrap()[0];
    q.tasks.lock().unwrap()[0].media.state = Status::Active;
    assert!(q.when_idle(false, || Ok(true)).unwrap().is_none());
    q.tasks.lock().unwrap()[0].media.state = Status::Paused;
    assert_eq!(q.when_idle(true, || Ok(42)).unwrap(), Some(42));
    let next = Queue::restore(tools(), dir.clone(), dir.clone()).unwrap();
    assert_eq!(next.list()[0].id, id);
    assert_eq!(next.list()[0].state, Status::Paused);
    fs::remove_dir_all(dir).unwrap()
}

#[test]
#[ignore = "requires media tools"]
fn mkv_attachment_and_fast_subtitle_origin() {
    use std::process::Command;
    let root = temp();
    let input = root.join("long.mkv");
    let image = root.join("cover.jpg");
    let ffmpeg = tools().join("ffmpeg.exe");
    assert!(Command::new(&ffmpeg)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=red:s=160x90",
            "-frames:v",
            "1"
        ])
        .arg(&image)
        .status()
        .unwrap()
        .success());
    assert!(Command::new(&ffmpeg)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=320x180:d=6",
            "-f",
            "lavfi",
            "-i",
            "sine=duration=6",
            "-c:v",
            "mpeg4",
            "-g",
            "50",
            "-sc_threshold",
            "1000000000",
            "-c:a",
            "aac",
            "-attach"
        ])
        .arg(&image)
        .args([
            "-metadata:s:t:0",
            "mimetype=image/jpeg",
            "-metadata",
            "title=Teste"
        ])
        .arg(&input)
        .status()
        .unwrap()
        .success());
    let mut req = request();
    req.format = "MKV".into();
    req.quality = "144p".into();
    req.captions = Some(
        serde_json::from_value(serde_json::json!({"format":"vtt","manual":["pt"],"automatic":[]}))
            .unwrap(),
    );
    for precise in [true, false] {
        let clip = Clip {
            start: 3,
            end: 6,
            precise,
        };
        let cut = clip
            .render(&tools(), &req, &input, &AtomicBool::new(false))
            .unwrap();
        let window = cut.window.unwrap();
        println!(
            "MKV precise={precise}, origin={} ms length={} ms",
            window.origin, window.duration
        );
        assert!((window.origin - if precise { 3000 } else { 2000 }).abs() < 90);
        let check = Command::new(tools().join("ffprobe.exe"))
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=start_time:stream_disposition=attached_pic:format_tags=title",
                "-of",
                "json",
            ])
            .arg(&cut.file)
            .output()
            .unwrap();
        let info: serde_json::Value = serde_json::from_slice(&check.stdout).unwrap();
        assert_eq!(info["format"]["tags"]["title"], "Teste");
        assert_eq!(info["streams"][2]["disposition"]["attached_pic"], 1);
        for i in [0, 1] {
            assert!(
                info["streams"][i]["start_time"]
                    .as_str()
                    .unwrap()
                    .parse::<f64>()
                    .unwrap()
                    .abs()
                    < 0.1
            );
        }
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires media tools"]
fn clip_with_subtitles_and_empty_language() {
    let q = fixture(false);
    let root = q.folder.clone();
    let path = root.join("fixture.json");
    let mut data: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    for (lang, times) in [
        ("en", "00:00:00.700 --> 00:00:01.800"),
        ("fr", "00:00:00.000 --> 00:00:00.100"),
    ] {
        let file = root.join(format!("{lang}.vtt"));
        fs::write(&file, format!("WEBVTT\n\n{times}\nTeste\n")).unwrap();
        data["subtitles"][lang] = serde_json::json!([{"ext":"vtt","url":url::Url::from_file_path(file).unwrap().as_str()}]);
    }
    fs::write(path, data.to_string()).unwrap();
    for (format, precise) in [("srt", true), ("vtt", false)] {
        let mut r = request();
        r.format = "MP4".into();
        r.quality = "720p".into();
        r.clip = Some(Clip {
            start: 1,
            end: 2,
            precise,
        });
        r.captions = Some(
            serde_json::from_value(
                serde_json::json!({"format":format,"manual":["en","fr"],"automatic":[]}),
            )
            .unwrap(),
        );
        q.add(r).unwrap();
        wait_until(|| q.list()[0].state != Status::Active);
        let m = q.list().remove(0);
        assert_eq!(m.state, Status::Done, "{:?}", m.error);
        assert!(
            m.caption_warning.contains("Sem falas no trecho · fr"),
            "{}",
            m.caption_warning
        );
        let video = PathBuf::from(m.file.unwrap());
        assert!(!video.with_extension(format!("fr.{format}")).exists());
        let text = fs::read_to_string(video.with_extension(format!("en.{format}"))).unwrap();
        println!("{format} precise={precise} {text}");
        assert!(text.contains("Teste") && text.contains("00:00:00"));
        if precise {
            assert!(text.contains("00:00:00,000 --> 00:00:00,800"));
        }
    }
    q.shutdown();
    fs::remove_dir_all(root).unwrap();
}
