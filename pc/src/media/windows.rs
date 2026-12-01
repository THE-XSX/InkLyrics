use crate::artwork::{hash_raw_cover, process_cover_bytes};
use crate::media::{MediaBackend, MediaCmd, MediaSnapshot};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::{Buffer, InputStreamOptions};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

pub struct WindowsMediaBackend {
    mgr: GlobalSystemMediaTransportControlsSessionManager,
    last_cover_key: String,
    track_changed_at: Instant,
    last_thumb_poll: Instant,
    prev_track_raw_hash: u64,
    cached_raw_hash: u64,
    cached_cover: Option<Vec<u8>>,
    cached_accent: String,
}

impl WindowsMediaBackend {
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
}

impl MediaBackend for WindowsMediaBackend {
    fn send_cmd(&self, cmd: MediaCmd) -> bool {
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

    fn poll(&mut self) -> Option<MediaSnapshot> {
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
                let raw_hash = hash_raw_cover(&raw_bytes);
                let is_stale_prev = self.prev_track_raw_hash != 0
                    && raw_hash == self.prev_track_raw_hash
                    && self.track_changed_at.elapsed() < Duration::from_millis(2000);
                if !is_stale_prev && raw_hash != self.cached_raw_hash {
                    if let Some(processed) = process_cover_bytes(&raw_bytes) {
                        self.cached_accent = processed.accent;
                        self.cached_cover = Some(processed.rgb_410);
                        self.cached_raw_hash = processed.raw_hash;
                    }
                }
            }
        }

        Some(MediaSnapshot {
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
