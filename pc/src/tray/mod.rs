use std::sync::{Arc, Mutex};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "macos")]
pub use self::macos::SingleInstanceGuard;
#[cfg(target_os = "windows")]
pub use self::windows::SingleInstanceGuard;
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub struct SingleInstanceGuard;

pub fn attach_parent_console() {
    #[cfg(target_os = "windows")]
    windows::attach_parent_console();
}

pub fn show_error_box(title: &str, msg: &str) {
    #[cfg(target_os = "windows")]
    windows::show_error_box(title, msg);
    #[cfg(target_os = "macos")]
    macos::show_error_box(title, msg);
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    eprintln!("[{}] {}", title, msg);
}

pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    #[cfg(target_os = "windows")]
    {
        windows::acquire_single_instance()
    }
    #[cfg(target_os = "macos")]
    {
        macos::acquire_single_instance()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Some(SingleInstanceGuard)
    }
}

pub fn run_tray_loop(http_port: u16, status_provider: Arc<Mutex<String>>) {
    #[cfg(target_os = "windows")]
    windows::run_tray_loop(http_port, status_provider);
    #[cfg(target_os = "macos")]
    macos::run_tray_loop(http_port, status_provider);
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (http_port, status_provider);
        loop {
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
    }
}
