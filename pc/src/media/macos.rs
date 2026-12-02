use crate::artwork::{hash_raw_cover, process_cover_bytes};
use crate::media::{MediaBackend, MediaCmd, MediaSnapshot};
use base64::Engine;
use serde::Deserialize;
use serde_json::{Map, Value};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const PERL_BIN: &str = "/usr/bin/perl";
const OSASCRIPT_BIN: &str = "/usr/bin/osascript";
const SIPS_BIN: &str = "/usr/bin/sips";
const MAX_QUICK_FAILURES: u32 = 3;

static ACTIVE_ADAPTER_PID: AtomicU32 = AtomicU32::new(0);
static SHUTDOWN_REQUESTED: AtomicBool = AtomicBool::new(false);

pub fn shutdown() {
    SHUTDOWN_REQUESTED.store(true, Ordering::SeqCst);
    let pid = ACTIVE_ADAPTER_PID.swap(0, Ordering::SeqCst);
    if pid != 0 {
        unsafe {
            libc::kill(pid as libc::pid_t, libc::SIGTERM);
        }
    }
}

#[derive(Clone, Debug)]
struct AdapterPaths {
    pl: PathBuf,
    framework: PathBuf,
}

fn find_adapter_paths() -> Option<AdapterPaths> {
    if !Path::new(PERL_BIN).is_file() {
        return None;
    }

    if let (Ok(pl_env), Ok(fw_env)) = (
        std::env::var("INKLYRICS_MEDIAREMOTE_PL"),
        std::env::var("INKLYRICS_MEDIAREMOTE_FRAMEWORK"),
    ) {
        let pl = PathBuf::from(pl_env);
        let fw = PathBuf::from(fw_env);
        if let Some(resolved) = validate_adapter_paths(&pl, &fw) {
            return Some(resolved);
        }
    }

    if let Ok(res_dir) = std::env::var("INKLYRICS_RESOURCES_DIR") {
        let dir = PathBuf::from(res_dir);
        if let Some(resolved) = validate_adapter_paths(
            &dir.join("mediaremote-adapter.pl"),
            &dir.join("MediaRemoteAdapter.framework"),
        ) {
            return Some(resolved);
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            let candidates = [
                exe_dir.join("../Resources"),
                exe_dir.to_path_buf(),
            ];
            for dir in candidates {
                if let Some(resolved) = validate_adapter_paths(
                    &dir.join("mediaremote-adapter.pl"),
                    &dir.join("MediaRemoteAdapter.framework"),
                ) {
                    return Some(resolved);
                }
            }
        }
    }

    None
}

fn validate_adapter_paths(pl: &Path, framework: &Path) -> Option<AdapterPaths> {
    if !pl.is_file() || !framework.is_dir() {
        return None;
    }
    let pl_abs = fs::canonicalize(pl).unwrap_or_else(|_| pl.to_path_buf());
    let fw_abs = fs::canonicalize(framework).unwrap_or_else(|_| framework.to_path_buf());
    Some(AdapterPaths {
        pl: pl_abs,
        framework: fw_abs,
    })
}

#[derive(Debug, Deserialize)]
struct StreamEnvelope {
    #[serde(default)]
    r#type: String,
    #[serde(default)]
    diff: bool,
    payload: Option<Value>,
}

#[derive(Clone, Debug)]
struct TrackTimeAnchor {
    pos_ms: i64,
    rate: f64,
    playing: bool,
    anchored_at: Instant,
}

struct AdapterState {
    degraded: bool,
    initial_ready: bool,
    has_track: bool,
    title: String,
    artist: String,
    album: String,
    app_id: String,
    playing: bool,
    dur_ms: i64,
    anchor: TrackTimeAnchor,
    last_elapsed_key: Option<i64>,
    last_ts_key: Option<String>,
    last_b64_hash: u64,
    cached_cover: Option<Vec<u8>>,
    cached_accent: String,
}

impl AdapterState {
    fn new(degraded: bool) -> Self {
        Self {
            degraded,
            initial_ready: degraded,
            has_track: false,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            app_id: String::new(),
            playing: false,
            dur_ms: 0,
            anchor: TrackTimeAnchor {
                pos_ms: 0,
                rate: 1.0,
                playing: false,
                anchored_at: Instant::now(),
            },
            last_elapsed_key: None,
            last_ts_key: None,
            last_b64_hash: 0,
            cached_cover: None,
            cached_accent: "#000000".to_string(),
        }
    }

    fn clear_track(&mut self) {
        self.has_track = false;
        self.title.clear();
        self.artist.clear();
        self.album.clear();
        self.app_id.clear();
        self.playing = false;
        self.dur_ms = 0;
        self.anchor = TrackTimeAnchor {
            pos_ms: 0,
            rate: 1.0,
            playing: false,
            anchored_at: Instant::now(),
        };
        self.last_elapsed_key = None;
        self.last_ts_key = None;
        self.last_b64_hash = 0;
        self.cached_cover = None;
        self.cached_accent = "#000000".to_string();
    }

    fn apply_live_map(&mut self, map: &Map<String, Value>) {
        let title = map
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let artist = map
            .get("artist")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        if title.trim().is_empty() && artist.trim().is_empty() {
            self.clear_track();
            self.initial_ready = true;
            return;
        }

        let album = map
            .get("album")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let app_id = map
            .get("bundleIdentifier")
            .or_else(|| map.get("parentApplicationBundleIdentifier"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let playing = map
            .get("playing")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let dur_ms = extract_ms_field(map, "durationMicros", "duration").unwrap_or(0);
        let elapsed_opt = extract_ms_field(map, "elapsedTimeMicros", "elapsedTime");
        let rate = map
            .get("playbackRate")
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0);
        let ts_key = map
            .get("timestamp")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        let track_changed = !self.has_track
            || title != self.title
            || artist != self.artist
            || album != self.album
            || app_id != self.app_id;

        let timing_changed = track_changed
            || playing != self.playing
            || elapsed_opt != self.last_elapsed_key
            || ts_key != self.last_ts_key
            || (rate - self.anchor.rate).abs() > 1e-4;

        self.has_track = true;
        self.title = title;
        self.artist = artist;
        self.album = album;
        self.app_id = app_id;
        self.playing = playing;
        self.dur_ms = dur_ms;

        if timing_changed {
            let base_pos = elapsed_opt.unwrap_or(0).max(0);
            let mut anchor_pos = base_pos;
            if playing {
                let effective_rate = if rate > 0.0 { rate } else { 1.0 };
                let ts_ms_opt = map
                    .get("timestampEpochMicros")
                    .and_then(|v| v.as_f64())
                    .map(|us| (us / 1000.0).round() as i64)
                    .or_else(|| ts_key.as_deref().and_then(parse_iso8601_utc_ms));

                if let Some(ts_ms) = ts_ms_opt {
                    let now_ms = current_unix_ms();
                    let age_ms = now_ms - ts_ms;
                    // helpers.m truncates `timestamp` to whole seconds (0..999ms).
                    // Only adjust with wall-clock age when rejoining an older playback state.
                    if age_ms > 1500 && age_ms < 7_200_000 {
                        anchor_pos += ((age_ms as f64) * effective_rate).round() as i64;
                    }
                }
            }
            if dur_ms > 0 {
                anchor_pos = anchor_pos.min(dur_ms);
            }
            self.anchor = TrackTimeAnchor {
                pos_ms: anchor_pos.max(0),
                rate,
                playing,
                anchored_at: Instant::now(),
            };
            self.last_elapsed_key = elapsed_opt;
            self.last_ts_key = ts_key;
        }

        if let Some(b64) = map
            .get("artworkData")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
        {
            let h = hash_raw_cover(b64.as_bytes());
            if track_changed || h != self.last_b64_hash {
                if let Some(raw_bytes) = decode_base64_flex(b64) {
                    if let Some(processed) = process_cover_with_sips_fallback(&raw_bytes) {
                        self.cached_cover = Some(processed.rgb_410);
                        self.cached_accent = processed.accent;
                    }
                }
                self.last_b64_hash = h;
            }
        } else if track_changed || !map.contains_key("artworkData") {
            self.last_b64_hash = 0;
            self.cached_cover = None;
            self.cached_accent = "#000000".to_string();
        }

        self.initial_ready = true;
    }

    fn snapshot(&self) -> Option<MediaSnapshot> {
        if !self.has_track {
            return None;
        }
        let mut pos_ms = self.anchor.pos_ms;
        if self.anchor.playing {
            let elapsed_ms = self.anchor.anchored_at.elapsed().as_millis() as f64;
            let r = if self.anchor.rate > 0.0 {
                self.anchor.rate
            } else {
                1.0
            };
            pos_ms += (elapsed_ms * r).round() as i64;
        }
        if self.dur_ms > 0 {
            pos_ms = pos_ms.clamp(0, self.dur_ms);
        } else {
            pos_ms = pos_ms.max(0);
        }
        Some(MediaSnapshot {
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: self.album.clone(),
            app_id: self.app_id.clone(),
            playing: self.playing,
            pos_ms,
            dur_ms: self.dur_ms,
            cover_raw: self.cached_cover.clone(),
            accent: self.cached_accent.clone(),
        })
    }
}

fn extract_ms_field(map: &Map<String, Value>, micros_key: &str, secs_key: &str) -> Option<i64> {
    if let Some(v) = map.get(micros_key).and_then(|v| v.as_f64()) {
        if v.is_finite() {
            return Some((v / 1000.0).round().max(0.0) as i64);
        }
    }
    if let Some(v) = map.get(secs_key).and_then(|v| v.as_f64()) {
        if v.is_finite() {
            return Some((v * 1000.0).round().max(0.0) as i64);
        }
    }
    None
}

fn decode_base64_flex(b64: &str) -> Option<Vec<u8>> {
    if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64) {
        return Some(bytes);
    }
    let compact: String = b64.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    base64::engine::general_purpose::STANDARD
        .decode(compact.as_bytes())
        .ok()
}

fn current_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn parse_iso8601_utc_ms(s: &str) -> Option<i64> {
    let s = s.trim();
    let core = s
        .strip_suffix('Z')
        .or_else(|| s.strip_suffix("+00:00"))
        .or_else(|| s.strip_suffix("+0000"))?;
    let (date_part, time_part) = core.split_once('T')?;
    let mut dp = date_part.split('-');
    let year: i64 = dp.next()?.parse().ok()?;
    let month: i64 = dp.next()?.parse().ok()?;
    let day: i64 = dp.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    let (hms, frac_str) = match time_part.split_once('.') {
        Some((a, b)) => (a, b),
        None => (time_part, ""),
    };
    let mut tp = hms.split(':');
    let hour: i64 = tp.next()?.parse().ok()?;
    let min: i64 = tp.next()?.parse().ok()?;
    let sec: i64 = tp.next()?.parse().ok()?;
    if !(0..=23).contains(&hour) || !(0..=59).contains(&min) || !(0..=60).contains(&sec) {
        return None;
    }

    let frac_ms: i64 = if frac_str.is_empty() {
        0
    } else {
        let digits: String = frac_str
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .take(3)
            .collect();
        if digits.is_empty() {
            0
        } else {
            let v: i64 = digits.parse().ok()?;
            match digits.len() {
                1 => v * 100,
                2 => v * 10,
                _ => v,
            }
        }
    };

    let days = days_from_civil(year, month, day);
    let secs = days * 86_400 + hour * 3_600 + min * 60 + sec;
    Some(secs * 1000 + frac_ms)
}

fn spawn_adapter_reader(paths: AdapterPaths, shared: Arc<(Mutex<AdapterState>, Condvar)>) {
    std::thread::spawn(move || {
        let mut quick_failures: u32 = 0;

        while !SHUTDOWN_REQUESTED.load(Ordering::SeqCst) {
            let spawn_time = Instant::now();
            let child_res = Command::new(PERL_BIN)
                .arg(&paths.pl)
                .arg(&paths.framework)
                .arg("stream")
                .env("LANG", "en_US.UTF-8")
                .env("LC_ALL", "en_US.UTF-8")
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn();

            let mut child = match child_res {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("[MediaRemote] Failed to spawn perl adapter: {}", e);
                    quick_failures += 1;
                    if quick_failures >= MAX_QUICK_FAILURES {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(500));
                    continue;
                }
            };

            ACTIVE_ADAPTER_PID.store(child.id(), Ordering::SeqCst);
            let mut live_map: Map<String, Value> = Map::new();
            let mut saw_valid_packet = false;

            if let Some(stdout) = child.stdout.take() {
                let mut reader = BufReader::new(stdout);
                let mut line = String::new();
                loop {
                    line.clear();
                    match reader.read_line(&mut line) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {}
                    }
                    if SHUTDOWN_REQUESTED.load(Ordering::SeqCst) {
                        break;
                    }
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let Ok(env) = serde_json::from_str::<StreamEnvelope>(trimmed) else {
                        continue;
                    };
                    if env.r#type != "data" {
                        continue;
                    }
                    let Some(Value::Object(obj)) = env.payload else {
                        continue;
                    };
                    saw_valid_packet = true;
                    if !env.diff {
                        live_map = obj;
                    } else {
                        for (k, v) in obj {
                            if v.is_null() {
                                live_map.remove(&k);
                            } else {
                                live_map.insert(k, v);
                            }
                        }
                    }

                    let (lock, cv) = &*shared;
                    let mut st = lock.lock().unwrap();
                    st.apply_live_map(&live_map);
                    cv.notify_all();
                }
            }

            ACTIVE_ADAPTER_PID.store(0, Ordering::SeqCst);
            if SHUTDOWN_REQUESTED.load(Ordering::SeqCst) {
                let _ = child.kill();
                let _ = child.wait();
                return;
            }
            let exit_ok = child.wait().map(|s| s.success()).unwrap_or(false);

            let uptime = spawn_time.elapsed();
            if uptime >= Duration::from_secs(10) && saw_valid_packet {
                quick_failures = 0;
            } else if !exit_ok || !saw_valid_packet || uptime < Duration::from_secs(5) {
                quick_failures += 1;
            }

            if quick_failures >= MAX_QUICK_FAILURES {
                eprintln!(
                    "[MediaRemote] Adapter exited repeatedly ({} failures); falling back to AppleScript",
                    quick_failures
                );
                break;
            }

            let backoff_ms = (500 * quick_failures.max(1) as u64).min(2000);
            std::thread::sleep(Duration::from_millis(backoff_ms));
        }

        let (lock, cv) = &*shared;
        let mut st = lock.lock().unwrap();
        st.degraded = true;
        st.initial_ready = true;
        st.clear_track();
        cv.notify_all();
    });
}

fn run_adapter_cmd(paths: &AdapterPaths, args: &[&str]) -> bool {
    let mut cmd = Command::new(PERL_BIN);
    cmd.arg(&paths.pl).arg(&paths.framework);
    for a in args {
        cmd.arg(a);
    }
    cmd.env("LANG", "en_US.UTF-8")
        .env("LC_ALL", "en_US.UTF-8")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

struct OsascriptFallback {
    agent: ureq::Agent,
    last_poll_at: Instant,
    last_track_key: String,
    cached_snapshot: Option<MediaSnapshot>,
    cached_pos_ms: i64,
    cached_cover: Option<Vec<u8>>,
    cached_accent: String,
    last_app_id: Arc<Mutex<String>>,
    dirty: Arc<AtomicBool>,
}

impl OsascriptFallback {
    fn new() -> Self {
        let _ = rustls::crypto::CryptoProvider::install_default(rustls_rustcrypto::provider());
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::Rustls)
            .root_certs(ureq::tls::RootCerts::WebPki)
            .build();
        let cfg = ureq::Agent::config_builder()
            .tls_config(tls)
            .timeout_global(Some(Duration::from_secs(4)))
            .user_agent("InkLyrics/0.2.1")
            .build();

        Self {
            agent: ureq::Agent::new_with_config(cfg),
            last_poll_at: Instant::now() - Duration::from_secs(5),
            last_track_key: String::new(),
            cached_snapshot: None,
            cached_pos_ms: 0,
            cached_cover: None,
            cached_accent: "#000000".to_string(),
            last_app_id: Arc::new(Mutex::new(String::new())),
            dirty: Arc::new(AtomicBool::new(true)),
        }
    }

    fn poll(&mut self) -> Option<MediaSnapshot> {
        let dirty = self.dirty.swap(false, Ordering::AcqRel);
        if dirty || self.last_poll_at.elapsed() >= Duration::from_millis(500) {
            self.refresh();
        }

        let mut snap = self.cached_snapshot.clone()?;
        let mut pos_ms = self.cached_pos_ms;
        if snap.playing {
            pos_ms += self.last_poll_at.elapsed().as_millis() as i64;
        }
        if snap.dur_ms > 0 {
            pos_ms = pos_ms.clamp(0, snap.dur_ms);
        } else {
            pos_ms = pos_ms.max(0);
        }
        snap.pos_ms = pos_ms;
        Some(snap)
    }

    fn refresh(&mut self) {
        self.last_poll_at = Instant::now();
        let script = r#"
on sanitize(txt)
    set sep to ASCII character 30
    set AppleScript's text item delimiters to {return, linefeed, tab, sep}
    set parts to text items of (txt as string)
    set AppleScript's text item delimiters to " "
    return parts as string
end sanitize

set sep to ASCII character 30
set musicRes to ""
set musicPlaying to false
if application "Music" is running then
    try
        tell application "Music"
            set st to player state
            if st is playing or st is paused then
                set isP to "0"
                if st is playing then
                    set isP to "1"
                    set musicPlaying to true
                end if
                set tName to my sanitize(name of current track)
                set tArtist to ""
                try
                    set tArtist to my sanitize(artist of current track)
                end try
                set tAlbum to ""
                try
                    set tAlbum to my sanitize(album of current track)
                end try
                set posMs to (round (player position * 1000)) as integer
                set durMs to 0
                try
                    set durMs to (round ((duration of current track) * 1000)) as integer
                end try
                set musicRes to "com.apple.Music" & sep & isP & sep & tName & sep & tArtist & sep & tAlbum & sep & posMs & sep & durMs & sep & ""
            end if
        end tell
    end try
end if

if musicPlaying then return musicRes

set spotRes to ""
set spotPlaying to false
if application "Spotify" is running then
    try
        tell application "Spotify"
            set st to player state
            if st is playing or st is paused then
                set isP to "0"
                if st is playing then
                    set isP to "1"
                    set spotPlaying to true
                end if
                set tName to my sanitize(name of current track)
                set tArtist to ""
                try
                    set tArtist to my sanitize(artist of current track)
                end try
                set tAlbum to ""
                try
                    set tAlbum to my sanitize(album of current track)
                end try
                set posMs to (round (player position * 1000)) as integer
                set durMs to 0
                try
                    set durMs to (duration of current track) as integer
                end try
                set artUrl to ""
                try
                    set artUrl to my sanitize(artwork url of current track)
                end try
                set spotRes to "com.spotify.client" & sep & isP & sep & tName & sep & tArtist & sep & tAlbum & sep & posMs & sep & durMs & sep & artUrl
            end if
        end tell
    end try
end if

if spotPlaying then return spotRes
if musicRes is not "" then return musicRes
return spotRes
"#;

        let out = Command::new(OSASCRIPT_BIN)
            .arg("-e")
            .arg(script)
            .env("LANG", "en_US.UTF-8")
            .env("LC_ALL", "en_US.UTF-8")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();

        let Ok(out) = out else {
            self.cached_snapshot = None;
            return;
        };
        if !out.status.success() {
            self.cached_snapshot = None;
            return;
        }

        let line = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if line.is_empty() {
            self.cached_snapshot = None;
            self.last_track_key.clear();
            self.cached_cover = None;
            self.cached_accent = "#000000".to_string();
            return;
        }

        let parts: Vec<&str> = line.split('\x1e').collect();
        if parts.len() < 8 {
            self.cached_snapshot = None;
            return;
        }

        let app_id = parts[0].to_string();
        let playing = parts[1] == "1";
        let title = parts[2].to_string();
        let artist = parts[3].to_string();
        let album = parts[4].to_string();
        let pos_ms = parts[5].trim().parse::<i64>().unwrap_or(0).max(0);
        let dur_ms = parts[6].trim().parse::<i64>().unwrap_or(0).max(0);
        let art_url = parts[7].trim();

        if title.trim().is_empty() && artist.trim().is_empty() {
            self.cached_snapshot = None;
            return;
        }

        *self.last_app_id.lock().unwrap() = app_id.clone();

        let track_key = format!("{}|{}|{}|{}", app_id, title, artist, album);
        if track_key != self.last_track_key {
            self.last_track_key = track_key;
            self.cached_cover = None;
            self.cached_accent = "#000000".to_string();

            let raw_bytes = if app_id == "com.apple.Music" {
                fetch_music_artwork_bytes()
            } else if app_id == "com.spotify.client" && !art_url.is_empty() {
                self.fetch_url_bytes(art_url)
            } else {
                None
            };

            if let Some(bytes) = raw_bytes {
                if let Some(processed) = process_cover_with_sips_fallback(&bytes) {
                    self.cached_cover = Some(processed.rgb_410);
                    self.cached_accent = processed.accent;
                }
            }
        }

        self.cached_pos_ms = if dur_ms > 0 { pos_ms.min(dur_ms) } else { pos_ms };
        self.cached_snapshot = Some(MediaSnapshot {
            title,
            artist,
            album,
            app_id,
            playing,
            pos_ms: self.cached_pos_ms,
            dur_ms,
            cover_raw: self.cached_cover.clone(),
            accent: self.cached_accent.clone(),
        });
    }

    fn fetch_url_bytes(&self, url: &str) -> Option<Vec<u8>> {
        if !url.starts_with("https://") && !url.starts_with("http://") {
            return None;
        }
        let mut resp = self.agent.get(url).call().ok()?;
        resp.body_mut().read_to_vec().ok()
    }

    fn send_cmd(&self, cmd: MediaCmd) -> bool {
        let hint = self.last_app_id.lock().unwrap().clone();
        let target_app = match hint.as_str() {
            "com.spotify.client" => Some("Spotify"),
            "com.apple.Music" => Some("Music"),
            _ => None,
        };

        let action = match cmd {
            MediaCmd::PlayPause => "playpause".to_string(),
            MediaCmd::Next => "next track".to_string(),
            MediaCmd::Prev => "previous track".to_string(),
            MediaCmd::Seek(pos_ms) => {
                let secs = (pos_ms.max(0) as f64) / 1000.0;
                format!("set player position to {:.3}", secs)
            }
        };

        let script = if let Some(app_name) = target_app {
            format!(
                r#"if application "{app}" is running then
    tell application "{app}" to {act}
    return "1"
end if
return "0""#,
                app = app_name,
                act = action
            )
        } else {
            format!(
                r#"if application "Music" is running then
    tell application "Music" to {act}
    return "1"
else if application "Spotify" is running then
    tell application "Spotify" to {act}
    return "1"
end if
return "0""#,
                act = action
            )
        };

        let ok = Command::new(OSASCRIPT_BIN)
            .arg("-e")
            .arg(&script)
            .env("LANG", "en_US.UTF-8")
            .env("LC_ALL", "en_US.UTF-8")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "1")
            .unwrap_or(false);

        if ok {
            self.dirty.store(true, Ordering::Release);
        }
        ok
    }
}

fn escape_applescript_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn fetch_music_artwork_bytes() -> Option<Vec<u8>> {
    let tmp_path = std::env::temp_dir().join(format!("inklyrics_music_art_{}.bin", std::process::id()));
    let _ = fs::remove_file(&tmp_path);
    let escaped = escape_applescript_str(&tmp_path.to_string_lossy());

    let script = format!(
        r#"if application "Music" is running then
    tell application "Music"
        if (count of artworks of current track) > 0 then
            set rawData to raw data of artwork 1 of current track
            set fRef to open for access POSIX file "{path}" with write permission
            try
                set eof of fRef to 0
                write rawData to fRef starting at 0
                close access fRef
            on error errMsg
                try
                    close access fRef
                end try
                error errMsg
            end try
            return "1"
        end if
    end tell
end if
return "0""#,
        path = escaped
    );

    let ok = Command::new(OSASCRIPT_BIN)
        .arg("-e")
        .arg(&script)
        .env("LANG", "en_US.UTF-8")
        .env("LC_ALL", "en_US.UTF-8")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "1")
        .unwrap_or(false);

    if !ok {
        let _ = fs::remove_file(&tmp_path);
        return None;
    }

    let bytes = fs::read(&tmp_path).ok();
    let _ = fs::remove_file(&tmp_path);
    bytes.filter(|b| !b.is_empty())
}

fn process_cover_with_sips_fallback(raw_bytes: &[u8]) -> Option<crate::artwork::ProcessedCover> {
    if let Some(processed) = process_cover_bytes(raw_bytes) {
        return Some(processed);
    }
    if !Path::new(SIPS_BIN).is_file() {
        return None;
    }
    let pid = std::process::id();
    let in_path = std::env::temp_dir().join(format!("inklyrics_in_{}.img", pid));
    let out_path = std::env::temp_dir().join(format!("inklyrics_out_{}.png", pid));
    if fs::write(&in_path, raw_bytes).is_err() {
        return None;
    }
    let converted = Command::new(SIPS_BIN)
        .args(["-s", "format", "png"])
        .arg(&in_path)
        .arg("--out")
        .arg(&out_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let _ = fs::remove_file(&in_path);
    let res = if converted {
        fs::read(&out_path).ok().and_then(|png| process_cover_bytes(&png))
    } else {
        None
    };
    let _ = fs::remove_file(&out_path);
    res
}

pub struct MacosMediaBackend {
    adapter_paths: Option<AdapterPaths>,
    shared: Arc<(Mutex<AdapterState>, Condvar)>,
    fallback: OsascriptFallback,
}

impl MacosMediaBackend {
    pub fn new() -> Result<Self, String> {
        SHUTDOWN_REQUESTED.store(false, Ordering::SeqCst);
        let adapter_paths = find_adapter_paths();
        let fallback = OsascriptFallback::new();

        let shared = if let Some(paths) = adapter_paths.clone() {
            let shared = Arc::new((Mutex::new(AdapterState::new(false)), Condvar::new()));
            spawn_adapter_reader(paths, shared.clone());

            // Wait briefly for the initial MediaRemote stream snapshot (helps `--check`).
            let (lock, cv) = &*shared;
            let guard = lock.lock().unwrap();
            let _ = cv.wait_timeout_while(guard, Duration::from_millis(900), |s| !s.initial_ready);
            shared
        } else {
            eprintln!("[MediaRemote] Adapter resources not found; using AppleScript fallback");
            Arc::new((Mutex::new(AdapterState::new(true)), Condvar::new()))
        };

        Ok(Self {
            adapter_paths,
            shared,
            fallback,
        })
    }
}

impl MediaBackend for MacosMediaBackend {
    fn poll(&mut self) -> Option<MediaSnapshot> {
        let degraded = {
            let (lock, _) = &*self.shared;
            let st = lock.lock().unwrap();
            if !st.degraded {
                return st.snapshot();
            }
            true
        };
        if degraded {
            return self.fallback.poll();
        }
        None
    }

    fn send_cmd(&self, cmd: MediaCmd) -> bool {
        let degraded = self.shared.0.lock().unwrap().degraded;
        if !degraded {
            if let Some(ref paths) = self.adapter_paths {
                let ok = match cmd {
                    MediaCmd::PlayPause => {
                        run_adapter_cmd(paths, &["send", "2"])
                            || run_adapter_cmd(paths, &["send", "--force", "2"])
                    }
                    MediaCmd::Next => {
                        run_adapter_cmd(paths, &["send", "4"])
                            || run_adapter_cmd(paths, &["send", "--force", "4"])
                    }
                    MediaCmd::Prev => {
                        run_adapter_cmd(paths, &["send", "5"])
                            || run_adapter_cmd(paths, &["send", "--force", "5"])
                    }
                    MediaCmd::Seek(pos_ms) => {
                        let pos_us = pos_ms.max(0).saturating_mul(1000).to_string();
                        run_adapter_cmd(paths, &["seek", &pos_us])
                    }
                };
                if ok {
                    return true;
                }
            }
        }
        self.fallback.send_cmd(cmd)
    }
}

impl Drop for MacosMediaBackend {
    fn drop(&mut self) {
        shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_iso8601_utc_parse() {
        assert_eq!(parse_iso8601_utc_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_iso8601_utc_ms("1970-01-01T00:00:05.25Z"), Some(5250));
        assert_eq!(
            parse_iso8601_utc_ms("2026-12-01T10:30:00Z"),
            Some(1_796_121_000_000)
        );
    }

    #[test]
    fn test_adapter_state_diff_apply() {
        let mut st = AdapterState::new(false);
        let mut m = Map::new();
        m.insert("title".into(), Value::String("晴天".into()));
        m.insert("artist".into(), Value::String("周杰伦".into()));
        m.insert("bundleIdentifier".into(), Value::String("com.apple.Music".into()));
        m.insert("playing".into(), Value::Bool(true));
        m.insert("duration".into(), Value::from(269.0));
        m.insert("elapsedTime".into(), Value::from(42.5));
        st.apply_live_map(&m);
        let snap = st.snapshot().unwrap();
        assert_eq!(snap.title, "晴天");
        assert_eq!(snap.artist, "周杰伦");
        assert_eq!(snap.dur_ms, 269_000);
        assert!(snap.pos_ms >= 42_500);

        m.clear();
        st.apply_live_map(&m);
        assert!(st.snapshot().is_none());
    }
}
