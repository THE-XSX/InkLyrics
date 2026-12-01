use serde::{Deserialize, Serialize};
use std::fs;
use std::net::UdpSocket;
use std::time::Duration;

pub const CONFIG_PATH: &str = "/mnt/onboard/.adds/alpine/inklyrics_config.json";
const LEGACY_CONFIG_PATH: &str = "/mnt/onboard/.adds/alpine/music_config.json";

fn default_true() -> bool {
    true
}

fn default_display_mode() -> String {
    "color".to_string()
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MusicConfig {
    #[serde(default)]
    pub pc_addr: String,
    #[serde(default = "default_display_mode")]
    pub display_mode: String,
    #[serde(default)]
    pub dark: bool,
    #[serde(default = "default_true")]
    pub landscape: bool,
    #[serde(default)]
    pub orient_mode: String,
    #[serde(default = "default_true")]
    pub show_sub: bool,
    #[serde(default)]
    pub cover_only: bool,
    #[serde(default)]
    pub lyric_font: String,
    #[serde(default)]
    pub touch_swap: Option<bool>,
    #[serde(default)]
    pub touch_flip_x: Option<bool>,
    #[serde(default)]
    pub touch_flip_y: Option<bool>,
}

impl Default for MusicConfig {
    fn default() -> Self {
        Self {
            pc_addr: String::new(),
            display_mode: default_display_mode(),
            dark: false,
            landscape: true,
            orient_mode: String::new(),
            show_sub: true,
            cover_only: false,
            lyric_font: String::new(),
            touch_swap: None,
            touch_flip_x: None,
            touch_flip_y: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CoverImage {
    pub size: u32,
    pub is_rgb: bool,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MusicState {
    pub seq: u64,
    pub track_seq: u64,
    pub lyric_seq: u64,
    pub has_session: bool,
    #[serde(default)]
    pub has_lyrics: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub pos_ms: i64,
    pub dur_ms: i64,
    pub offset_ms: i64,
    pub cover_id: u64,
    #[serde(default)]
    pub accent: String,
    pub prev_line: String,
    #[serde(default)]
    pub prev_time_ms: Option<i64>,
    pub curr_line: String,
    pub curr_trans: String,
    pub next_lines: Vec<String>,
    #[serde(default)]
    pub next_time_ms: Option<i64>,
    pub lyric_status: String,
}

impl Default for MusicState {
    fn default() -> Self {
        Self {
            seq: 0,
            track_seq: 0,
            lyric_seq: 0,
            has_session: false,
            has_lyrics: false,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            playing: false,
            pos_ms: 0,
            dur_ms: 0,
            offset_ms: 0,
            cover_id: 0,
            accent: String::new(),
            prev_line: String::new(),
            prev_time_ms: None,
            curr_line: "正在连接 Windows 电脑...".to_string(),
            curr_trans: String::new(),
            next_lines: Vec::new(),
            next_time_ms: None,
            lyric_status: String::new(),
        }
    }
}

pub fn read_config() -> MusicConfig {
    for path in [CONFIG_PATH, LEGACY_CONFIG_PATH] {
        if let Ok(raw) = fs::read_to_string(path) {
            if let Ok(c) = serde_json::from_str::<MusicConfig>(&raw) {
                return c;
            }
        }
    }
    MusicConfig::default()
}

pub fn save_config(cfg: &MusicConfig) {
    if let Ok(s) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(CONFIG_PATH, s);
    }
}

pub fn discover_pc() -> Option<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    let _ = sock.set_broadcast(true);
    let _ = sock.set_read_timeout(Some(Duration::from_millis(1200)));

    let targets = ["255.255.255.255:18924", "192.168.1.255:18924"];
    for t in targets {
        let _ = sock.send_to(b"INKLYRICS_DISCOVER", t);
    }

    let mut buf = [0u8; 128];
    if let Ok((n, src)) = sock.recv_from(&mut buf) {
        let msg = std::str::from_utf8(&buf[..n]).unwrap_or("").trim();
        if let Some(port_str) = msg.strip_prefix("INKLYRICS_HERE:") {
            let port = port_str.trim();
            return Some(format!("{}:{}", src.ip(), port));
        }
    }
    None
}

pub fn build_agent(timeout_secs: u64) -> ureq::Agent {
    let cfg = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
        .build();
    ureq::Agent::new_with_config(cfg)
}

pub fn fetch_state(agent: &ureq::Agent, pc_addr: &str) -> Result<MusicState, String> {
    let url = format!("http://{}/state", pc_addr);
    let mut resp = agent.get(&url).call().map_err(|e| format!("{}", e))?;
    resp.body_mut().read_json::<MusicState>().map_err(|e| format!("{}", e))
}

pub fn wait_state(agent: &ureq::Agent, pc_addr: &str, seq: u64) -> Result<MusicState, String> {
    let url = format!("http://{}/wait?seq={}", pc_addr, seq);
    let mut resp = agent.get(&url).call().map_err(|e| format!("{}", e))?;
    resp.body_mut().read_json::<MusicState>().map_err(|e| format!("{}", e))
}

pub fn fetch_cover(agent: &ureq::Agent, pc_addr: &str) -> Option<CoverImage> {
    let url = format!("http://{}/cover", pc_addr);
    let mut resp = agent.get(&url).call().ok()?;
    let bytes = resp.body_mut().read_to_vec().ok()?;
    if bytes.len() == 410 * 410 * 3 {
        Some(CoverImage { size: 410, is_rgb: true, data: bytes })
    } else if bytes.len() == 410 * 410 {
        Some(CoverImage { size: 410, is_rgb: false, data: bytes })
    } else if bytes.len() == 180 * 180 {
        Some(CoverImage { size: 180, is_rgb: false, data: bytes })
    } else {
        None
    }
}

pub fn send_cmd(agent: &ureq::Agent, pc_addr: &str, act: &str) -> bool {
    let url = format!("http://{}/cmd?act={}", pc_addr, act);
    agent.get(&url).call().is_ok()
}

pub fn send_seek(agent: &ureq::Agent, pc_addr: &str, pos_ms: i64) -> bool {
    let url = format!("http://{}/cmd?act=seek&pos_ms={}", pc_addr, pos_ms.max(0));
    agent.get(&url).call().is_ok()
}
