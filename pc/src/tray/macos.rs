use objc2::rc::autoreleasepool;
use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSAlert, NSAlertStyle, NSApplication, NSApplicationActivationPolicy, NSEventMask,
};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSString};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::io::AsRawFd;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIconBuilder};

const LAUNCH_AGENT_LABEL: &str = "com.inklyrics.pc";

pub struct SingleInstanceGuard(File);

fn support_dir() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        PathBuf::from(home).join("Library/Application Support/InkLyrics")
    } else {
        std::env::temp_dir().join("InkLyrics")
    }
}

pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    let dir = support_dir();
    if fs::create_dir_all(&dir).is_err() {
        return None;
    }
    let lock_path = dir.join("instance.lock");
    let mut file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .open(&lock_path)
        .ok()?;

    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc != 0 {
        let err = std::io::Error::last_os_error();
        if err.raw_os_error() == Some(libc::EWOULDBLOCK) {
            show_alert_with_style(
                "墨词 · InkLyrics",
                "墨词 (InkLyrics PC) 已在菜单栏后台运行。\n可点击顶部菜单栏唱片图标选择退出。",
                NSAlertStyle::Informational,
            );
        }
        return None;
    }

    let _ = file.set_len(0);
    let _ = writeln!(file, "{}", std::process::id());
    let _ = file.flush();
    Some(SingleInstanceGuard(file))
}

pub fn show_error_box(title: &str, msg: &str) {
    show_alert_with_style(title, msg, NSAlertStyle::Critical);
}

fn show_alert_with_style(title: &str, msg: &str, style: NSAlertStyle) {
    if let Some(mtm) = MainThreadMarker::new() {
        autoreleasepool(|_| {
            let app = NSApplication::sharedApplication(mtm);
            app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
            #[allow(deprecated)]
            app.activateIgnoringOtherApps(true);

            let alert = NSAlert::new(mtm);
            alert.setAlertStyle(style);
            alert.setMessageText(&NSString::from_str(title));
            alert.setInformativeText(&NSString::from_str(msg));
            let _ = alert.runModal();
        });
        return;
    }

    let escaped_title = title.replace('\\', "\\\\").replace('"', "\\\"");
    let escaped_msg = msg
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n");
    let script = format!(
        "display alert \"{}\" message \"{}\" as critical",
        escaped_title, escaped_msg
    );
    let _ = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .env("LANG", "en_US.UTF-8")
        .env("LC_ALL", "en_US.UTF-8")
        .status();
}

fn autorun_plist_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join("Library/LaunchAgents")
            .join(format!("{}.plist", LAUNCH_AGENT_LABEL)),
    )
}

fn is_autorun_enabled() -> bool {
    autorun_plist_path()
        .map(|p| p.is_file())
        .unwrap_or(false)
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn toggle_autorun() {
    let Some(plist_path) = autorun_plist_path() else {
        return;
    };
    if plist_path.is_file() {
        let _ = fs::remove_file(&plist_path);
        return;
    }
    let Some(parent) = plist_path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let exe_escaped = xml_escape(&exe.to_string_lossy());
    let plist_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{label}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{exe}</string>
    </array>
    <key>EnvironmentVariables</key>
    <dict>
        <key>LANG</key>
        <string>en_US.UTF-8</string>
        <key>LC_ALL</key>
        <string>en_US.UTF-8</string>
    </dict>
    <key>RunAtLoad</key>
    <true/>
</dict>
</plist>
"#,
        label = LAUNCH_AGENT_LABEL,
        exe = exe_escaped
    );
    let _ = fs::write(&plist_path, plist_xml);
}

/// Renders a crisp 32x32 (@2x = 16x16 pt) monochrome template vinyl icon for macOS menu bar.
fn create_vinyl_icon() -> Icon {
    const SIZE: usize = 32;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];
    let c = 15.5f32;

    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            let dist = (dx * dx + dy * dy).sqrt();

            // Template image relies strictly on alpha channel so macOS adapts automatically to light/dark menu bars.
            let alpha = if dist <= 2.1 {
                0.0
            } else if dist < 2.8 {
                ((dist - 2.1) / 0.7) * 235.0
            } else if dist <= 5.2 {
                235.0
            } else if dist < 6.4 {
                0.0
            } else if dist < 7.0 {
                ((dist - 6.4) / 0.6) * 255.0
            } else if dist <= 13.0 {
                // Subtle concentric vinyl grooves
                let groove = if (dist - 8.8).abs() < 0.45 || (dist - 11.0).abs() < 0.45 {
                    165.0
                } else {
                    255.0
                };
                groove
            } else if dist <= 14.0 {
                (1.0 - (dist - 13.0)) * 255.0
            } else {
                0.0
            };

            let idx = (y * SIZE + x) * 4;
            rgba[idx] = 0;
            rgba[idx + 1] = 0;
            rgba[idx + 2] = 0;
            rgba[idx + 3] = alpha.round().clamp(0.0, 255.0) as u8;
        }
    }

    Icon::from_rgba_with_scale(rgba, SIZE as u32, SIZE as u32, 2.0)
        .expect("Failed to create 32x32 vinyl menu bar icon")
}

pub fn run_tray_loop(http_port: u16, status_provider: Arc<Mutex<String>>) {
    let mtm = MainThreadMarker::new().expect("run_tray_loop must be called on the main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    app.finishLaunching();

    autoreleasepool(|_| {
        while let Some(ev) = app.nextEventMatchingMask_untilDate_inMode_dequeue(
            NSEventMask::Any,
            None,
            unsafe { NSDefaultRunLoopMode },
            true,
        ) {
            app.sendEvent(&ev);
        }
    });

    let menu = Menu::new();
    let header_item = MenuItem::new(format!("墨词 InkLyrics · 端口 {}", http_port), false, None);
    let track_item = MenuItem::new("等待播放音乐...", false, None);
    let sep = PredefinedMenuItem::separator();
    let autorun_item = CheckMenuItem::new("开机自动启动", true, is_autorun_enabled(), None);
    let quit_item = MenuItem::new("退出 墨词", true, None);
    let _ = menu.append_items(&[&header_item, &track_item, &sep, &autorun_item, &quit_item]);

    let icon = create_vinyl_icon();
    let tray_icon = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_icon_templated(icon)
        .with_tooltip(format!("墨词 InkLyrics · 后台运行中 (:{} )", http_port))
        .with_autosave_name("com.inklyrics.pc.tray")
        .build()
        .expect("Failed to create macOS tray icon");

    let mut last_status = String::new();
    let mut last_refresh = Instant::now() - Duration::from_secs(5);
    let mut should_quit = false;

    while !should_quit {
        autoreleasepool(|_| {
            let until = NSDate::dateWithTimeIntervalSinceNow(0.25);
            if let Some(ev) = app.nextEventMatchingMask_untilDate_inMode_dequeue(
                NSEventMask::Any,
                Some(&until),
                unsafe { NSDefaultRunLoopMode },
                true,
            ) {
                app.sendEvent(&ev);
            }
            while let Some(ev) = app.nextEventMatchingMask_untilDate_inMode_dequeue(
                NSEventMask::Any,
                None,
                unsafe { NSDefaultRunLoopMode },
                true,
            ) {
                app.sendEvent(&ev);
            }
            app.updateWindows();
        });

        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            if ev.id == *autorun_item.id() {
                toggle_autorun();
                autorun_item.set_checked(is_autorun_enabled());
            } else if ev.id == *quit_item.id() {
                should_quit = true;
            }
        }

        if last_refresh.elapsed() >= Duration::from_millis(800) {
            last_refresh = Instant::now();
            let s = status_provider.lock().unwrap().clone();
            if s != last_status {
                last_status = s.clone();
                let menu_text: String = if s.is_empty() {
                    "等待播放音乐...".to_string()
                } else {
                    s.chars().take(42).collect()
                };
                track_item.set_text(&menu_text);

                let tip = if s.is_empty() {
                    format!("墨词 InkLyrics · 等待播放 (:{} )", http_port)
                } else {
                    format!("墨词 · {}", s)
                };
                let _ = tray_icon.set_tooltip(Some(&tip));
            }
        }
    }

    drop(tray_icon);
}
