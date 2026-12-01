use image::imageops::FilterType;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::{Buffer, InputStreamOptions};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

#[derive(Debug, Clone)]
pub struct SmtcSnapshot {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub app_id: String,
    pub playing: bool,
    pub pos_ms: i64,
    pub dur_ms: i64,
    pub cover_raw: Option<Vec<u8>>,
    pub accent: String,
}

#[derive(Debug, Clone, Copy)]
pub enum MediaCmd {
    PlayPause,
    Next,
    Prev,
    Seek(i64),
}

pub struct SmtcClient {
    mgr: GlobalSystemMediaTransportControlsSessionManager,
    last_cover_key: String,
    track_changed_at: Instant,
    last_thumb_poll: Instant,
    prev_track_raw_hash: u64,
    cached_raw_hash: u64,
    cached_cover: Option<Vec<u8>>,
    cached_accent: String,
}

impl SmtcClient {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let op = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
            .map_err(|e| format!("SMTC RequestAsync failed: {:?}", e))?;
        let mgr = op
            .get()
            .map_err(|e| format!("SMTC manager get failed: {:?}", e))?;
        let now = Instant::now();
        Ok(Self {
            mgr,
            last_cover_key: String::new(),
            track_changed_at: now - Duration::from_secs(10),
            last_thumb_poll: now - Duration::from_secs(10),
            prev_track_raw_hash: 0,
            cached_raw_hash: 0,
            cached_cover: None,
            cached_accent: "#000000".to_string(),
        })
    }

    fn pick_session(&self) -> Option<GlobalSystemMediaTransportControlsSession> {
        if let Ok(sessions) = self.mgr.GetSessions() {
            let count = sessions.Size().unwrap_or(0);
            // Prefer NetEase Cloud Music if active
            for i in 0..count {
                if let Ok(s) = sessions.GetAt(i) {
                    if let Ok(id) = s.SourceAppUserModelId() {
                        let low = id.to_string_lossy().to_ascii_lowercase();
                        if low.contains("cloudmusic") || low.contains("netease") {
                            return Some(s);
                        }
                    }
                }
            }
        }
        self.mgr.GetCurrentSession().ok()
    }

    pub fn send_cmd(&self, cmd: MediaCmd) -> bool {
        let Some(session) = self.pick_session() else {
            return false;
        };
        let res = match cmd {
            MediaCmd::PlayPause => session.TryTogglePlayPauseAsync(),
            MediaCmd::Next => session.TrySkipNextAsync(),
            MediaCmd::Prev => session.TrySkipPreviousAsync(),
            MediaCmd::Seek(pos_ms) => session.TryChangePlaybackPositionAsync(pos_ms.max(0) * 10_000),
        };
        if let Ok(op) = res {
            return op.get().unwrap_or(false);
        }
        false
    }

    pub fn poll(&mut self) -> Option<SmtcSnapshot> {
        let session = self.pick_session()?;
        let app_id = session
            .SourceAppUserModelId()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();

        let props_op = session.TryGetMediaPropertiesAsync().ok()?;
        let props = props_op.get().ok()?;
        let title = props.Title().map(|s| s.to_string_lossy()).unwrap_or_default();
        let artist = props.Artist().map(|s| s.to_string_lossy()).unwrap_or_default();
        let album = props.AlbumTitle().map(|s| s.to_string_lossy()).unwrap_or_default();

        if title.trim().is_empty() && artist.trim().is_empty() {
            return None;
        }

        let playing = session
            .GetPlaybackInfo()
            .and_then(|pb| pb.PlaybackStatus())
            .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
            .unwrap_or(false);

        let mut pos_ms: i64 = 0;
        let mut dur_ms: i64 = 0;
        if let Ok(tl) = session.GetTimelineProperties() {
            let raw_pos = tl.Position().map(|t| t.Duration / 10_000).unwrap_or(0);
            let raw_end = tl.EndTime().map(|t| t.Duration / 10_000).unwrap_or(0);
            dur_ms = raw_end.max(0);
            pos_ms = raw_pos.max(0);

            if playing {
                if let Ok(lu) = tl.LastUpdatedTime() {
                    // WinRT DateTime.UniversalTime is 100ns ticks since 1601-01-01 UTC
                    let now_ft = unix_to_filetime_100ns();
                    if lu.UniversalTime > 0 && now_ft >= lu.UniversalTime {
                        let delta_ms = (now_ft - lu.UniversalTime) / 10_000;
                        // Extrapolate smoothly when player doesn't tick Position every second
                        if delta_ms < 600_000 {
                            pos_ms += delta_ms;
                        }
                    }
                }
            }
            if dur_ms > 0 {
                pos_ms = pos_ms.min(dur_ms);
            }
        }

        let cover_key = format!("{}|{}|{}", title, artist, album);
        if cover_key != self.last_cover_key {
            self.prev_track_raw_hash = self.cached_raw_hash;
            self.last_cover_key = cover_key;
            self.track_changed_at = Instant::now();
            self.last_thumb_poll = Instant::now() - Duration::from_secs(5);
            self.cached_raw_hash = 0;
            self.cached_cover = None;
            self.cached_accent = "#000000".to_string();
        }

        let in_settle_window = self.track_changed_at.elapsed() < Duration::from_secs(5);
        let should_poll_thumb = (self.cached_cover.is_none() || in_settle_window)
            && self.last_thumb_poll.elapsed() >= Duration::from_millis(320);

        if should_poll_thumb {
            self.last_thumb_poll = Instant::now();
            if let Some(raw_bytes) = read_thumbnail_raw_bytes(&props) {
                let raw_hash = hash_raw(&raw_bytes);
                let is_stale_prev = self.prev_track_raw_hash != 0
                    && raw_hash == self.prev_track_raw_hash
                    && self.track_changed_at.elapsed() < Duration::from_millis(2000);
                if !is_stale_prev && raw_hash != self.cached_raw_hash {
                    if let Ok(img) = image::load_from_memory(&raw_bytes) {
                        self.cached_accent = extract_kaleido_accent(&img);
                        let rgb = img.resize_to_fill(410, 410, FilterType::Triangle).to_rgb8();
                        self.cached_cover = Some(rgb.into_raw());
                        self.cached_raw_hash = raw_hash;
                    }
                }
            }
        }

        Some(SmtcSnapshot {
            title,
            artist,
            album,
            app_id,
            playing,
            pos_ms,
            dur_ms,
            cover_raw: self.cached_cover.clone(),
            accent: self.cached_accent.clone(),
        })
    }
}

fn unix_to_filetime_100ns() -> i64 {
    let unix_ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as i64)
        .unwrap_or(0);
    // Offset between 1601-01-01 and 1970-01-01 in 100ns units: 116_444_736_000_000_000
    116_444_736_000_000_000 + (unix_ns / 100)
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) * 0.5;
    let d = max - min;
    if d < 1e-5 {
        return (0.0, 0.0, l);
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - rf).abs() < 1e-5 {
        ((gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }) * 60.0
    } else if (max - gf).abs() < 1e-5 {
        ((bf - rf) / d + 2.0) * 60.0
    } else {
        ((rf - gf) / d + 4.0) * 60.0
    };
    (h.rem_euclid(360.0), s, l)
}

fn extract_kaleido_accent(img: &image::DynamicImage) -> String {
    // Step 1: Shrink to 32x32 and filter invalid (too dark / too light / gray) pixels
    let thumb = img.resize_exact(32, 32, FilterType::Triangle).to_rgb8();
    let total_px = 32 * 32;
    let mut valid_count = 0usize;

    // Step 2: 36 hue buckets (10 deg each), weighted by S^2
    let mut bucket_weight = [0.0f32; 36];
    let mut bucket_sin = [0.0f32; 36];
    let mut bucket_cos = [0.0f32; 36];

    for px in thumb.pixels() {
        let (h, s, l) = rgb_to_hsl(px[0], px[1], px[2]);
        if l < 0.15 || l > 0.85 || s < 0.20 {
            continue;
        }
        valid_count += 1;
        let w = s * s;
        let idx = ((h / 10.0).floor() as usize).min(35);
        let rad = h.to_radians();
        bucket_weight[idx] += w;
        bucket_sin[idx] += w * rad.sin();
        bucket_cos[idx] += w * rad.cos();
    }

    // Fallback for monochrome / B&W covers (< 5% colored pixels)
    if valid_count * 20 < total_px {
        return "#000000".to_string();
    }

    let mut best_idx = 0usize;
    let mut best_w = -1.0f32;
    for i in 0..36 {
        if bucket_weight[i] > best_w {
            best_w = bucket_weight[i];
            best_idx = i;
        }
    }

    let mean_h = bucket_sin[best_idx]
        .atan2(bucket_cos[best_idx])
        .to_degrees()
        .rem_euclid(360.0);

    // Step 3 (Strategy B): Snap to Kaleido 3 calibrated matte print palette
    const PALETTE: &[(f32, &str)] = &[
        (2.0, "#B8292F"),   // 砖红
        (15.0, "#C8461E"),  // 焦糖橘红
        (34.0, "#B56214"),  // 赭石焦糖（避开亮黄）
        (95.0, "#527A1E"),  // 橄榄苔绿
        (172.0, "#0D6E63"), // 深松石墨绿
        (200.0, "#12638A"), // 孔雀青蓝
        (220.0, "#1B49A8"), // 深普鲁士钴蓝
        (268.0, "#563096"), // 靛青绛紫
        (325.0, "#9E2563"), // 梅子洋红
    ];

    let mut best_hex = "#000000";
    let mut best_dist = 999.0f32;
    for &(ph, hex) in PALETTE {
        let diff = (mean_h - ph).abs();
        let dist = diff.min(360.0 - diff);
        if dist < best_dist {
            best_dist = dist;
            best_hex = hex;
        }
    }
    best_hex.to_string()
}

fn hash_raw(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish().max(1)
}

fn read_thumbnail_raw_bytes(
    props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<Vec<u8>> {
    let thumb = props.Thumbnail().ok()?;
    let stream = thumb.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 8 * 1024 * 1024 {
        return None;
    }
    let buf = Buffer::Create(size).ok()?;
    stream
        .ReadAsync(&buf, size, InputStreamOptions::None)
        .ok()?
        .get()
        .ok()?;
    let len = buf.Length().ok()? as usize;
    let ptr = unsafe {
        use windows::core::Interface;
        let access: windows::Win32::System::WinRT::IBufferByteAccess = buf.cast().ok()?;
        access.Buffer().ok()?
    };
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    Some(bytes.to_vec())
}
