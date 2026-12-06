use std::mem::size_of;
use std::sync::{Arc, Mutex};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY_CURRENT_USER,
    KEY_READ, KEY_SET_VALUE, REG_SZ,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
    MessageBoxW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SetForegroundWindow,
    SetTimer, TrackPopupMenu, TranslateMessage, HICON, ICONINFO, MB_ICONERROR,
    MB_ICONINFORMATION, MB_OK, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG,
    TPM_BOTTOMALIGN, TPM_RETURNCMD, TPM_RIGHTALIGN, WM_APP, WM_DESTROY, WM_LBUTTONUP,
    WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_OVERLAPPEDWINDOW,
};

const WM_TRAYICON: u32 = WM_APP + 1;
const ID_TRAY_ICON: u32 = 1001;
const TIMER_STATUS: usize = 1;
const CMD_AUTORUN: u32 = 2001;
const CMD_EXIT: u32 = 2002;
const RUN_SUBKEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE: PCWSTR = w!("InkLyricsPC");

pub fn attach_parent_console() {
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

pub fn show_error_box(title: &str, msg: &str) {
    let t: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let m: Vec<u16> = msg.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(
            HWND::default(),
            PCWSTR(m.as_ptr()),
            PCWSTR(t.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

pub struct SingleInstanceGuard(windows::Win32::Foundation::HANDLE);

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

/// Acquires a per-user Windows mutex so double-clicking twice won't collide on ports.
pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    unsafe {
        let Ok(h) = CreateMutexW(None, false, w!("Local\\InkLyricsPC_SingleInstance")) else {
            return None;
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = windows::Win32::Foundation::CloseHandle(h);
            MessageBoxW(
                HWND::default(),
                w!("墨词 (InkLyrics PC) 已在系统托盘后台运行。\n可右键右下角唱片图标选择退出。"),
                w!("墨词 · InkLyrics"),
                MB_OK | MB_ICONINFORMATION,
            );
            return None;
        }
        Some(SingleInstanceGuard(h))
    }
}

fn to_wide_fixed(dst: &mut [u16], s: &str) {
    dst.fill(0);
    for (i, u) in s.encode_utf16().take(dst.len().saturating_sub(1)).enumerate() {
        dst[i] = u;
    }
}

fn is_autorun_enabled() -> bool {
    unsafe {
        let mut hkey = windows::Win32::System::Registry::HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_SUBKEY, 0, KEY_READ, &mut hkey).is_err() {
            return false;
        }
        let ok = RegQueryValueExW(hkey, RUN_VALUE, None, None, None, None).is_ok();
        let _ = RegCloseKey(hkey);
        ok
    }
}

fn toggle_autorun() {
    unsafe {
        let mut hkey = windows::Win32::System::Registry::HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            RUN_SUBKEY,
            0,
            KEY_READ | KEY_SET_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return;
        }
        if is_autorun_enabled() {
            let _ = RegDeleteValueW(hkey, RUN_VALUE);
        } else if let Ok(exe) = std::env::current_exe() {
            let cmd = format!("\"{}\"", exe.display());
            let wide: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
            let _ = RegSetValueExW(hkey, RUN_VALUE, 0, REG_SZ, Some(bytes));
        }
        let _ = RegCloseKey(hkey);
    }
}

fn is_taskbar_dark() -> bool {
    unsafe {
        let mut hkey = windows::Win32::System::Registry::HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let mut val: u32 = 1;
        let mut len: u32 = size_of::<u32>() as u32;
        let ok = RegQueryValueExW(
            hkey,
            w!("SystemUsesLightTheme"),
            None,
            None,
            Some((&mut val as *mut u32).cast()),
            Some(&mut len),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        ok && val == 0
    }
}

/// Renders the transparent InkLyrics logo tray icon embedded from assets/tray-win.png.
fn create_logo_icon() -> HICON {
    const TRAY_PNG: &[u8] = include_bytes!("../../../assets/tray-win.png");
    let img = image::load_from_memory(TRAY_PNG)
        .expect("Failed to decode embedded tray-win.png")
        .to_rgba8();
    let (w, h) = img.dimensions();
    let dark_taskbar = is_taskbar_dark();

    let mut bgra = vec![0u8; (w * h * 4) as usize];
    let mask_row_bytes = (((w + 15) / 16) * 2) as usize;
    let mut mask = vec![0xFFu8; mask_row_bytes * (h as usize)];

    for (y, row) in img.rows().enumerate() {
        for (x, px) in row.enumerate() {
            let [mut r, mut g, mut b, a] = px.0;
            if dark_taskbar && a > 0 {
                if r.saturating_sub(b) < 35 {
                    r = 242;
                    g = 236;
                    b = 225;
                } else {
                    let t = ((r.saturating_sub(b) - 35) as f32 / 100.0).min(1.0);
                    r = (242.0 * (1.0 - t) + 216.0 * t).round() as u8;
                    g = (236.0 * (1.0 - t) + 82.0 * t).round() as u8;
                    b = (225.0 * (1.0 - t) + 38.0 * t).round() as u8;
                }
            }
            if a > 0 {
                mask[y * mask_row_bytes + (x / 8)] &= !(0x80u8 >> (x % 8));
            }
            let idx = (y * (w as usize) + x) * 4;
            bgra[idx] = b;
            bgra[idx + 1] = g;
            bgra[idx + 2] = r;
            bgra[idx + 3] = a;
        }
    }

    unsafe {
        let hbm_color = CreateBitmap(w as i32, h as i32, 1, 32, Some(bgra.as_ptr().cast()));
        let hbm_mask = CreateBitmap(w as i32, h as i32, 1, 1, Some(mask.as_ptr().cast()));
        let info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let icon = CreateIconIndirect(&info).unwrap_or_default();
        let _ = DeleteObject(hbm_color);
        let _ = DeleteObject(hbm_mask);
        icon
    }
}

struct TrayState {
    status_provider: Arc<Mutex<String>>,
    http_port: u16,
    icon_raw: isize,
    taskbar_msg: u32,
}

static TRAY_STATE: Mutex<Option<TrayState>> = Mutex::new(None);

fn hicon_from_raw(raw: isize) -> HICON {
    HICON(raw as *mut core::ffi::c_void)
}

fn add_or_modify_icon(hwnd: HWND, action: windows::Win32::UI::Shell::NOTIFY_ICON_MESSAGE, tip: &str, icon: HICON) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: ID_TRAY_ICON,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAYICON,
        hIcon: icon,
        ..Default::default()
    };
    to_wide_fixed(&mut nid.szTip, tip);
    unsafe {
        let _ = Shell_NotifyIconW(action, &nid);
    }
}

fn show_context_menu(hwnd: HWND) {
    let (status_line, port) = {
        let guard = TRAY_STATE.lock().unwrap();
        if let Some(st) = guard.as_ref() {
            let track = st.status_provider.lock().unwrap().clone();
            (track, st.http_port)
        } else {
            (String::new(), 18923)
        }
    };

    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let hdr: Vec<u16> = format!("墨词 InkLyrics · 端口 {}", port)
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, PCWSTR(hdr.as_ptr()));

        if !status_line.is_empty() {
            let clipped: String = status_line.chars().take(42).collect();
            let trk: Vec<u16> = clipped.encode_utf16().chain(std::iter::once(0)).collect();
            let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, PCWSTR(trk.as_ptr()));
        }

        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let auto_flags = MF_STRING | if is_autorun_enabled() { MF_CHECKED } else { MF_UNCHECKED };
        let _ = AppendMenuW(menu, auto_flags, CMD_AUTORUN as usize, w!("开机自动启动"));
        let _ = AppendMenuW(menu, MF_STRING, CMD_EXIT as usize, w!("退出 墨词"));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RIGHTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
            pt.x,
            pt.y,
            0,
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);

        match cmd.0 as u32 {
            CMD_AUTORUN => toggle_autorun(),
            CMD_EXIT => {
                let _ = DestroyWindow(hwnd);
            }
            _ => {}
        }
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let taskbar_msg = {
        TRAY_STATE
            .lock()
            .unwrap()
            .as_ref()
            .map(|s| s.taskbar_msg)
            .unwrap_or(0)
    };
    if taskbar_msg != 0 && msg == taskbar_msg {
        let (icon, tip) = {
            let guard = TRAY_STATE.lock().unwrap();
            if let Some(st) = guard.as_ref() {
                let s = st.status_provider.lock().unwrap().clone();
                let tip = if s.is_empty() {
                    "墨词 InkLyrics · 后台运行中".to_string()
                } else {
                    format!("墨词 · {}", s)
                };
                (hicon_from_raw(st.icon_raw), tip)
            } else {
                (HICON::default(), String::new())
            }
        };
        add_or_modify_icon(hwnd, NIM_ADD, &tip, icon);
        return LRESULT(0);
    }

    match msg {
        WM_TRAYICON => {
            let ev = (lparam.0 as u32) & 0xFFFF;
            if ev == WM_RBUTTONUP || ev == WM_LBUTTONUP {
                show_context_menu(hwnd);
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_STATUS {
                let (icon, tip) = {
                    let guard = TRAY_STATE.lock().unwrap();
                    if let Some(st) = guard.as_ref() {
                        let s = st.status_provider.lock().unwrap().clone();
                        let tip = if s.is_empty() {
                            format!("墨词 InkLyrics · 等待播放 (:{} )", st.http_port)
                        } else {
                            format!("墨词 · {}", s)
                        };
                        (hicon_from_raw(st.icon_raw), tip)
                    } else {
                        return LRESULT(0);
                    }
                };
                add_or_modify_icon(hwnd, NIM_MODIFY, &tip, icon);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let nid = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: ID_TRAY_ICON,
                ..Default::default()
            };
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            if let Some(st) = TRAY_STATE.lock().unwrap().take() {
                let icon = hicon_from_raw(st.icon_raw);
                if !icon.is_invalid() {
                    let _ = DestroyIcon(icon);
                }
            }
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn run_tray_loop(http_port: u16, status_provider: Arc<Mutex<String>>) {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cls_name = w!("InkLyricsPCTrayWnd");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: cls_name,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            Default::default(),
            cls_name,
            w!("墨词 · InkLyrics"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            0,
            0,
            HWND::default(),
            None,
            hinst,
            None,
        )
        .unwrap_or_default();

        let icon = create_logo_icon();
        let taskbar_msg = RegisterWindowMessageW(w!("TaskbarCreated"));
        *TRAY_STATE.lock().unwrap() = Some(TrayState {
            status_provider,
            http_port,
            icon_raw: icon.0 as isize,
            taskbar_msg,
        });

        add_or_modify_icon(
            hwnd,
            NIM_ADD,
            &format!("墨词 InkLyrics · 后台运行中 (:{} )", http_port),
            icon,
        );
        SetTimer(hwnd, TIMER_STATUS, 2000, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
