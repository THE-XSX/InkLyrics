#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[derive(Debug, Clone)]
pub struct MediaSnapshot {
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

pub trait MediaBackend: Send {
    fn poll(&mut self) -> Option<MediaSnapshot>;
    fn send_cmd(&self, cmd: MediaCmd) -> bool;
}

pub fn create_backend() -> Result<Box<dyn MediaBackend>, String> {
    #[cfg(target_os = "windows")]
    {
        Ok(Box::new(windows::WindowsMediaBackend::new()?))
    }
    #[cfg(target_os = "macos")]
    {
        Ok(Box::new(macos::MacosMediaBackend::new()?))
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Err("Unsupported operating system".to_string())
    }
}

pub fn shutdown() {
    #[cfg(target_os = "macos")]
    macos::shutdown();
}
