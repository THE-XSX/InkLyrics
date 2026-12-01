#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod artwork;
mod lyrics;
mod media;
mod tray;

use lyrics::{active_window, LyricStore, ParsedLyrics};
use media::{MediaBackend, MediaCmd};
use serde::Serialize;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const HTTP_PORT: u16 = 18923;
const UDP_PORT: u16 = 18924;
const EINK_LEAD_MS: i64 = 350; // 仅在 playing=true 时提前触发歌词，可按实机手感微调 (250~450)

#[derive(Debug, Clone, Serialize)]
pub struct MusicState {
    pub seq: u64,
    pub track_seq: u64,
    pub lyric_seq: u64,
    pub has_session: bool,
    pub has_lyrics: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub app_id: String,
    pub playing: bool,
    pub pos_ms: i64,
    pub dur_ms: i64,
    pub offset_ms: i64,
    pub cover_id: u64,
    pub accent: String,
    pub prev_line: String,
    pub prev_time_ms: Option<i64>,
    pub curr_line: String,
    pub curr_trans: String,
    pub next_lines: Vec<String>,
    pub next_time_ms: Option<i64>,
    pub lyric_status: String,
}

impl Default for MusicState {
    fn default() -> Self {
        Self {
            seq: 1,
            track_seq: 1,
            lyric_seq: 1,
            has_session: false,
            has_lyrics: false,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            app_id: String::new(),
            playing: false,
            pos_ms: 0,
            dur_ms: 0,
            offset_ms: 0,
            cover_id: 0,
            accent: "#000000".to_string(),
            prev_line: String::new(),
            prev_time_ms: None,
            curr_line: "等待电脑播放音乐...".to_string(),
            curr_trans: String::new(),
            next_lines: Vec::new(),
            next_time_ms: None,
            lyric_status: String::new(),
        }
    }
}

struct Shared {
    state: MusicState,
    cover_bytes: Option<Vec<u8>>,
    offset_ms: i64,
}

enum ControlMsg {
    Media(MediaCmd),
    OffsetDelta(i64),
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

fn run_udp_discovery() {
    let Ok(sock) = UdpSocket::bind(("0.0.0.0", UDP_PORT)) else {
        eprintln!("[UDP] Failed to bind port {}", UDP_PORT);
        return;
    };
    let mut buf = [0u8; 256];
    loop {
        if let Ok((n, src)) = sock.recv_from(&mut buf) {
            let msg = std::str::from_utf8(&buf[..n]).unwrap_or("").trim();
            if msg == "INKLYRICS_DISCOVER" {
                let reply = format!("INKLYRICS_HERE:{}", HTTP_PORT);
                let _ = sock.send_to(reply.as_bytes(), src);
            }
        }
    }
}

fn handle_http(
    stream: TcpStream,
    shared: Arc<(Mutex<Shared>, Condvar)>,
    cmd_tx: mpsc::Sender<ControlMsg>,
) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let mut reader = BufReader::new(stream);
    let mut line = String::new();

    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        let first_line = line.trim_end().to_string();
        if first_line.is_empty() {
            continue;
        }

        // 读取剩余请求头，判断是否要求关闭连接
        let mut close_conn = false;
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => return,
                Ok(_) => {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        break;
                    }
                    if trimmed.eq_ignore_ascii_case("connection: close") {
                        close_conn = true;
                    }
                }
            }
        }

        let mut parts = first_line.split_whitespace();
        let _method = parts.next().unwrap_or("GET");
        let full_path = parts.next().unwrap_or("/");
        let (path, query) = full_path.split_once('?').unwrap_or((full_path, ""));

        let keep_alive = !close_conn;
        let stream = reader.get_mut();

        let write_ok = match path {
            "/state" => {
                let (lock, _) = &*shared;
                let body = {
                    let g = lock.lock().unwrap();
                    serde_json::to_string(&g.state).unwrap_or_else(|_| "{}".to_string())
                };
                send_http(stream, "200 OK", "application/json; charset=utf-8", body.as_bytes(), keep_alive)
            }
            "/wait" => {
                let client_seq = parse_query_param(query, "seq")
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(0);
                let (lock, cv) = &*shared;
                let mut g = lock.lock().unwrap();
                if g.state.seq == client_seq {
                    let res = cv
                        .wait_timeout_while(g, Duration::from_secs(12), |s| s.state.seq == client_seq)
                        .unwrap();
                    g = res.0;
                }
                let body = serde_json::to_string(&g.state).unwrap_or_else(|_| "{}".to_string());
                drop(g);
                send_http(stream, "200 OK", "application/json; charset=utf-8", body.as_bytes(), keep_alive)
            }
            "/cover" => {
                let (lock, _) = &*shared;
                let cov = {
                    let g = lock.lock().unwrap();
                    g.cover_bytes.clone()
                };
                if let Some(bytes) = cov {
                    send_http(stream, "200 OK", "application/octet-stream", &bytes, keep_alive)
                } else {
                    send_http(stream, "404 Not Found", "text/plain", b"no cover", keep_alive)
                }
            }
            "/cmd" => {
                let act = parse_query_param(query, "act").unwrap_or("");
                let ok = match act {
                    "play_pause" => cmd_tx.send(ControlMsg::Media(MediaCmd::PlayPause)).is_ok(),
                    "next" => cmd_tx.send(ControlMsg::Media(MediaCmd::Next)).is_ok(),
                    "prev" => cmd_tx.send(ControlMsg::Media(MediaCmd::Prev)).is_ok(),
                    "offset_minus" => cmd_tx.send(ControlMsg::OffsetDelta(-500)).is_ok(),
                    "offset_plus" => cmd_tx.send(ControlMsg::OffsetDelta(500)).is_ok(),
                    "seek" => parse_query_param(query, "pos_ms")
                        .and_then(|v| v.parse::<i64>().ok())
                        .map(|ms| cmd_tx.send(ControlMsg::Media(MediaCmd::Seek(ms))).is_ok())
                        .unwrap_or(false),
                    _ => false,
                };
                let body = format!("{{\"ok\":{}}}", ok);
                send_http(stream, "200 OK", "application/json; charset=utf-8", body.as_bytes(), keep_alive)
            }
            _ => send_http(stream, "404 Not Found", "text/plain", b"not found", keep_alive),
        };

        if !write_ok || !keep_alive {
            return;
        }
    }
}

fn send_http(stream: &mut TcpStream, status: &str, ctype: &str, body: &[u8], keep_alive: bool) -> bool {
    let conn = if keep_alive { "keep-alive" } else { "close" };
    let hdr = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: {}\r\n\r\n",
        status,
        ctype,
        body.len(),
        conn
    );
    stream.write_all(hdr.as_bytes()).is_ok()
        && stream.write_all(body).is_ok()
        && stream.flush().is_ok()
}

fn parse_query_param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    for kv in query.split('&') {
        if let Some((k, v)) = kv.split_once('=') {
            if k == key {
                return Some(v);
            }
        }
    }
    None
}

fn handle_control_msg(
    msg: ControlMsg,
    backend: &dyn MediaBackend,
    fallback_pos_ms: &mut i64,
    fallback_tick: &mut Instant,
    shared_media: &(Mutex<Shared>, Condvar),
) -> bool {
    match msg {
        ControlMsg::Media(c) => {
            if let MediaCmd::Seek(ms) = c {
                *fallback_pos_ms = ms.max(0);
                *fallback_tick = Instant::now();
            }
            let _ = backend.send_cmd(c);
            true
        }
        ControlMsg::OffsetDelta(d) => {
            let mut g = shared_media.0.lock().unwrap();
            g.offset_ms = (g.offset_ms + d).clamp(-15_000, 15_000);
            false
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--check") {
        tray::attach_parent_console();
        let mut backend = media::create_backend().expect("Media backend init");
        let mut store = LyricStore::new();
        match backend.poll() {
            Some(s) => {
                println!("MEDIA: {} - {} (app={}, playing={}, pos={}ms/{}ms, cover={})",
                    s.title, s.artist, s.app_id, s.playing, s.pos_ms, s.dur_ms, s.cover_raw.is_some());
                let lyr = store.get_or_fetch(&s.title, &s.artist, s.dur_ms);
                let win = active_window(&lyr, s.pos_ms);
                println!("LYRIC_STATUS: {} (has_lyrics={})", lyr.status, win.has_lyrics);
                println!("  prev: {} ({:?})", win.prev_line, win.prev_time_ms);
                println!("  curr: {} ({})", win.curr_line, win.curr_trans);
                println!("  next: {:?} ({:?})", win.next_lines, win.next_time_ms);
            }
            None => println!("Media backend initialized OK (no active media playing right now)"),
        }
        media::shutdown();
        return;
    }
    if let Some(pos) = args.iter().position(|a| a == "--test-lyrics") {
        tray::attach_parent_console();
        let title = args.get(pos + 1).map(|s| s.as_str()).unwrap_or("");
        let artist = args.get(pos + 2).map(|s| s.as_str()).unwrap_or("");
        let mut store = LyricStore::new();
        let lyr = store.get_or_fetch(title, artist, 0);
        println!("{} - {} => {} (dur={}ms)", title, artist, lyr.status, lyr.duration_ms);
        for l in lyr.lines.iter().take(3) {
            println!("  [{}ms] {} | {}", l.time_ms, l.text, l.trans);
        }
        return;
    }

    let Some(_single_guard) = tray::acquire_single_instance() else {
        return;
    };

    let listener = match TcpListener::bind(("0.0.0.0", HTTP_PORT)) {
        Ok(l) => l,
        Err(e) => {
            tray::show_error_box(
                "墨词 · InkLyrics",
                &format!("无法监听端口 {}（可能已被其他程序占用）：\n{}", HTTP_PORT, e),
            );
            return;
        }
    };

    let tray_status = Arc::new(Mutex::new(String::new()));
    let tray_status_smtc = tray_status.clone();

    let shared = Arc::new((
        Mutex::new(Shared {
            state: MusicState::default(),
            cover_bytes: None,
            offset_ms: 0,
        }),
        Condvar::new(),
    ));

    let (cmd_tx, cmd_rx) = mpsc::channel::<ControlMsg>();
    let (lrc_req_tx, lrc_req_rx) = mpsc::channel::<(String, String, i64)>();
    let (lrc_res_tx, lrc_res_rx) = mpsc::channel::<(String, ParsedLyrics)>();

    // Background lyric fetcher thread (never blocks SMTC or HTTP)
    std::thread::spawn(move || {
        let mut store = LyricStore::new();
        while let Ok((title, artist, dur_ms)) = lrc_req_rx.recv() {
            let key = format!("{}|{}", title, artist);
            let parsed = store.get_or_fetch(&title, &artist, dur_ms);
            let _ = lrc_res_tx.send((key, parsed));
        }
    });

    // UDP discovery thread
    std::thread::spawn(run_udp_discovery);

    // Media polling & control thread
    let shared_media = shared.clone();
    std::thread::spawn(move || {
        let mut backend = match media::create_backend() {
            Ok(c) => c,
            Err(e) => {
                eprintln!("[Media] Init error: {}", e);
                return;
            }
        };

        let mut last_track_key = String::new();
        let mut current_lyrics = ParsedLyrics {
            lines: Vec::new(),
            status: String::new(),
            duration_ms: 0,
        };
        let mut last_lyric_key = String::new();
        let mut last_playing: Option<bool> = None;
        let mut last_cover_id: u64 = 0;
        let mut last_offset: i64 = 0;
        let mut fallback_pos_ms: i64 = 0;
        let mut fallback_tick = Instant::now();
        let mut last_notified_pos: i64 = -1;
        let mut last_notified_dur: i64 = -1;
        let mut last_notify_time = Instant::now();

        let mut fast_polls_left: u8 = 0;

        loop {
            let mut sent_media_cmd = false;
            while let Ok(msg) = cmd_rx.try_recv() {
                sent_media_cmd |= handle_control_msg(
                    msg,
                    backend.as_ref(),
                    &mut fallback_pos_ms,
                    &mut fallback_tick,
                    &shared_media,
                );
            }
            if sent_media_cmd {
                // 给播放器留 25ms 更新媒体会话状态，并在接下来几轮高频轮询
                std::thread::sleep(Duration::from_millis(25));
                fast_polls_left = 5;
            }

            while let Ok((key, parsed)) = lrc_res_rx.try_recv() {
                if key == last_track_key {
                    current_lyrics = parsed;
                }
            }

            let snap = backend.poll();
            let (lock, cv) = &*shared_media;
            let mut g = lock.lock().unwrap();

            if let Some(s) = snap {
                let track_key = format!("{}|{}", s.title, s.artist);
                let mut track_changed = false;
                if track_key != last_track_key {
                    last_track_key = track_key.clone();
                    track_changed = true;
                    fallback_pos_ms = s.pos_ms.max(0);
                    fallback_tick = Instant::now();
                    last_notified_pos = s.pos_ms;
                    current_lyrics = ParsedLyrics {
                        lines: Vec::new(),
                        status: "正在匹配歌词...".to_string(),
                        duration_ms: 0,
                    };
                    let _ = lrc_req_tx.send((s.title.clone(), s.artist.clone(), s.dur_ms));
                }

                // If player reports pos==0 & dur==0 (e.g. cloudmusic.exe), advance local clock only while playing
                let effective_dur = if s.dur_ms > 0 {
                    s.dur_ms
                } else {
                    current_lyrics.duration_ms
                };
                let effective_pos = if s.dur_ms == 0 && s.pos_ms == 0 {
                    let dt = fallback_tick.elapsed().as_millis() as i64;
                    fallback_tick = Instant::now();
                    if s.playing {
                        fallback_pos_ms += dt;
                        if effective_dur > 0 {
                            fallback_pos_ms = fallback_pos_ms.min(effective_dur);
                        }
                    }
                    fallback_pos_ms
                } else {
                    fallback_pos_ms = s.pos_ms;
                    fallback_tick = Instant::now();
                    s.pos_ms
                };

                let cover_id = s
                    .cover_raw
                    .as_ref()
                    .map(|b| hash_bytes(b))
                    .unwrap_or(0);
                let cover_changed = cover_id != last_cover_id;
                if cover_changed {
                    last_cover_id = cover_id;
                    g.cover_bytes = s.cover_raw;
                }

                let cur_offset = g.offset_ms;
                let lead_ms = if s.playing { EINK_LEAD_MS } else { 0 };
                let win = active_window(&current_lyrics, effective_pos + cur_offset + lead_ms);
                let l_key = format!("{:?}|{}|{}|{}", win.line_idx, win.curr_line, win.has_lyrics, current_lyrics.status);

                let playing_changed = last_playing != Some(s.playing);
                let offset_changed = last_offset != cur_offset;
                let lyric_changed = l_key != last_lyric_key;
                let dur_changed = effective_dur != last_notified_dur;
                let seek_jumped = !track_changed && (effective_pos - last_notified_pos).abs() >= 1500;
                let periodic_tick = s.playing && last_notify_time.elapsed() >= Duration::from_secs(4);

                g.state.has_session = true;
                g.state.has_lyrics = win.has_lyrics;
                g.state.title = s.title;
                g.state.artist = s.artist;
                g.state.album = s.album;
                g.state.app_id = s.app_id;
                g.state.playing = s.playing;
                g.state.pos_ms = effective_pos;
                g.state.dur_ms = effective_dur;
                g.state.offset_ms = cur_offset;
                g.state.cover_id = cover_id;
                g.state.accent = s.accent;
                g.state.prev_line = win.prev_line;
                g.state.prev_time_ms = win.prev_time_ms;
                g.state.curr_line = win.curr_line;
                g.state.curr_trans = win.curr_trans;
                g.state.next_lines = win.next_lines;
                g.state.next_time_ms = win.next_time_ms;
                g.state.lyric_status = current_lyrics.status.clone();

                let summary = if g.state.artist.is_empty() {
                    g.state.title.clone()
                } else {
                    format!("{} - {}", g.state.title, g.state.artist)
                };
                *tray_status_smtc.lock().unwrap() = summary;

                if track_changed {
                    g.state.track_seq += 1;
                }
                if lyric_changed {
                    last_lyric_key = l_key;
                    g.state.lyric_seq += 1;
                }
                if track_changed
                    || playing_changed
                    || offset_changed
                    || lyric_changed
                    || cover_changed
                    || dur_changed
                    || seek_jumped
                    || periodic_tick
                {
                    last_playing = Some(s.playing);
                    last_offset = cur_offset;
                    last_notified_pos = effective_pos;
                    last_notified_dur = effective_dur;
                    last_notify_time = Instant::now();
                    g.state.seq += 1;
                    cv.notify_all();
                }
            } else if g.state.has_session {
                last_track_key.clear();
                last_playing = None;
                last_cover_id = 0;
                g.cover_bytes = None;
                g.state = MusicState {
                    seq: g.state.seq + 1,
                    track_seq: g.state.track_seq + 1,
                    lyric_seq: g.state.lyric_seq + 1,
                    ..MusicState::default()
                };
                *tray_status_smtc.lock().unwrap() = String::new();
                cv.notify_all();
            }
            drop(g);
            // 替换原来的 std::thread::sleep(Duration::from_millis(160))：
            let wait_ms = if fast_polls_left > 0 {
                fast_polls_left -= 1;
                35
            } else {
                80
            };
            match cmd_rx.recv_timeout(Duration::from_millis(wait_ms)) {
                Ok(first_msg) => {
                    let mut media = handle_control_msg(
                        first_msg,
                        backend.as_ref(),
                        &mut fallback_pos_ms,
                        &mut fallback_tick,
                        &shared_media,
                    );
                    while let Ok(m) = cmd_rx.try_recv() {
                        media |= handle_control_msg(
                            m,
                            backend.as_ref(),
                            &mut fallback_pos_ms,
                            &mut fallback_tick,
                            &shared_media,
                        );
                    }
                    if media {
                        std::thread::sleep(Duration::from_millis(25));
                        fast_polls_left = 5;
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    let shared_http = shared.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let s_clone = shared_http.clone();
            let c_clone = cmd_tx.clone();
            std::thread::spawn(move || handle_http(stream, s_clone, c_clone));
        }
    });

    tray::run_tray_loop(HTTP_PORT, tray_status);
    media::shutdown();
}
