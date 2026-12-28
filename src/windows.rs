use anyhow::{Context, Result, ensure};
use codex_timeline::diagnostics;
use std::{
    cell::OnceCell,
    fs::{self, File},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use tao::event_loop::EventLoopProxy;
use windows_sys::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::{LibraryLoader::GetModuleHandleW, Registry::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::PCWSTR,
    w,
};

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("CodexTimeline");
fn startup_command() -> Result<String> {
    let exe = std::env::current_exe()?;
    let command = format!("\"{}\" --autostart", exe.to_str().context("启动路径无效")?);
    ensure!(
        command.encode_utf16().count() <= 260,
        "程序路径过长，无法设置开机自启动"
    );
    Ok(command)
}
fn read_entry(key: PCWSTR) -> Result<Option<String>> {
    let mut buffer = [0u16; 1024];
    let mut bytes = size_of_val(&buffer) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            NAME,
            RRF_RT_REG_SZ,
            null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if status != ERROR_SUCCESS {
        return Err(std::io::Error::from_raw_os_error(status as i32).into());
    }
    Ok(Some(
        String::from_utf16_lossy(&buffer[..bytes as usize / 2])
            .trim_end_matches('\0')
            .to_string(),
    ))
}
fn set_entry(key: PCWSTR, on: bool) -> Result<()> {
    let command = startup_command()?;
    if let Some(value) = read_entry(key)? {
        ensure!(
            value.eq_ignore_ascii_case(&command),
            "同名自启动项指向其他程序，请先检查 Windows 启动项"
        );
    } else if !on {
        return Ok(());
    }
    let status = if on {
        let data: Vec<u16> = command.encode_utf16().chain([0]).collect();
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key,
                NAME,
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            )
        }
    } else {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, NAME) }
    };
    if status != ERROR_SUCCESS {
        return Err(std::io::Error::from_raw_os_error(status as i32).into());
    }
    Ok(())
}
pub fn startup() -> Result<bool> {
    let command = startup_command()?;
    Ok(read_entry(RUN)?.is_some_and(|v| v.eq_ignore_ascii_case(&command)))
}
pub fn change_startup(on: bool) -> Result<()> {
    set_entry(RUN, on).context("无法更改当前用户的自启动项")?;
    ensure!(startup()? == on, "Windows 未保存自启动设置");
    Ok(())
}

const TRAY: u32 = WM_APP + 0x511;
const RESTORE: u32 = WM_APP + 0x512;
thread_local! {
    static EVENTS:OnceCell<(EventLoopProxy<String>,u32)>=const{OnceCell::new()};
}

unsafe extern "system" fn dispatch(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    let handled = EVENTS.with(|events| {
        let Some((proxy, taskbar)) = events.get() else {
            return false;
        };
        let action = match msg {
            RESTORE => "@open",
            TRAY if w == 1 => match l as u32 {
                WM_LBUTTONUP => "@open",
                WM_RBUTTONUP | WM_CONTEXTMENU => "@menu",
                _ => return true,
            },
            m if m != 0 && m == *taskbar => "@restoreTray",
            WM_ENDSESSION if w != 0 => "@exit",
            _ => return false,
        };
        let _ = proxy.send_event(action.into());
        msg == TRAY || msg == RESTORE
    });
    if handled {
        0
    } else {
        unsafe { DefSubclassProc(hwnd, msg, w, l) }
    }
}

// Keep one WebView and SQLite owner per profile. File locks are released by Windows even after a crash.
pub struct Instance {
    _guard: File,
    marker: PathBuf,
    hwnd: HWND,
    has_icon: bool,
}
impl Instance {
    pub fn acquire(base: &Path) -> Result<Option<Self>> {
        fs::create_dir_all(base)?;
        let guard = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(base.join("window.lock"))?;
        let marker = base.join("running");
        match guard.try_lock() {
            Ok(()) => (),
            Err(std::fs::TryLockError::WouldBlock) => {
                if let Ok(data) = fs::read_to_string(marker)
                    && let Some((p, w)) = data.split_once(' ')
                    && let (Ok(owner), Ok(id)) = (p.parse::<u32>(), w.parse::<isize>())
                {
                    let mut actual = 0;
                    unsafe {
                        GetWindowThreadProcessId(id as HWND, &mut actual);
                        if owner == actual && actual != 0 {
                            PostMessageW(id as HWND, RESTORE, 0, 0);
                        }
                    }
                }
                return Ok(None);
            }
            Err(std::fs::TryLockError::Error(e)) => return Err(e.into()),
        }
        if marker.exists() {
            diagnostics::record("WARN", "previous session ended unexpectedly");
        }
        Ok(Some(Self {
            _guard: guard,
            marker,
            hwnd: null_mut(),
            has_icon: false,
        }))
    }
    pub fn attach(&mut self, id: isize, proxy: EventLoopProxy<String>) -> Result<()> {
        self.hwnd = id as HWND;
        unsafe {
            EVENTS.with(|e| {
                let _ = e.set((proxy, RegisterWindowMessageW(w!("TaskbarCreated"))));
            });
            ensure!(
                SetWindowSubclass(self.hwnd, Some(dispatch), 1, 0) != 0,
                "无法注册窗口消息"
            );
        }
        fs::write(&self.marker, format!("{} {id}", std::process::id()))?;
        Ok(())
    }
    pub fn set_tray(&mut self, enabled: bool) -> Result<()> {
        if self.has_icon == enabled {
            return Ok(());
        }
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_TIP | NIF_ICON | NIF_MESSAGE,
            uCallbackMessage: TRAY,
            hIcon: unsafe { LoadIconW(GetModuleHandleW(null()), 1usize as PCWSTR) },
            ..Default::default()
        };
        for (d, s) in data.szTip.iter_mut().zip("Codex Timeline".encode_utf16()) {
            *d = s;
        }
        let ok = unsafe { Shell_NotifyIconW(if enabled { NIM_ADD } else { NIM_DELETE }, &data) };
        ensure!(!enabled || ok != 0, "无法创建托盘图标，窗口将保持可见");
        self.has_icon = enabled;
        Ok(())
    }
    pub fn recreate_tray(&mut self) -> Result<()> {
        self.has_icon = false;
        self.set_tray(true)
    }
    pub fn open(&self) {
        unsafe {
            ShowWindow(
                self.hwnd,
                if IsIconic(self.hwnd) != 0 {
                    SW_RESTORE
                } else {
                    SW_SHOW
                },
            );
            SetForegroundWindow(self.hwnd);
        }
    }
    pub fn menu(&self) -> i32 {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                self.open();
                return 0;
            }
            AppendMenuW(menu, MF_STRING, 1, w!("打开 Codex Timeline"));
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, 2, w!("退出"));
            let mut pos = POINT::default();
            GetCursorPos(&mut pos);
            SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                pos.x,
                pos.y,
                0,
                self.hwnd,
                null(),
            );
            DestroyMenu(menu);
            PostMessageW(self.hwnd, WM_NULL, 0, 0);
            cmd
        }
    }
    pub fn finish(&mut self) {
        let _ = self.set_tray(false);
        unsafe {
            RemoveWindowSubclass(self.hwnd, Some(dispatch), 1);
        }
        let _ = fs::remove_file(&self.marker);
        diagnostics::record("INFO", "desktop exit");
    }
}

#[test]
fn quoted_autostart_round_trip_in_private_key() -> Result<()> {
    let key: Vec<u16> = format!(
        "Software\\CodexTimeline-Temp-{}-{}",
        std::process::id(),
        chrono::Local::now().timestamp_micros()
    )
    .encode_utf16()
    .chain([0])
    .collect();
    let key = key.as_ptr();
    let mut temp = null_mut();
    assert_eq!(
        unsafe { RegCreateKeyW(HKEY_CURRENT_USER, key, &mut temp) },
        ERROR_SUCCESS
    );
    unsafe {
        RegCloseKey(temp);
    }
    let check = (|| -> Result<_> {
        set_entry(key, true)?;
        let value = read_entry(key)?;
        set_entry(key, false)?;
        Ok((value, read_entry(key)?))
    })();
    assert_eq!(
        unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, key) },
        ERROR_SUCCESS
    );
    assert_eq!(
        check?,
        (
            Some(format!(
                "\"{}\" --autostart",
                std::env::current_exe()?.display()
            )),
            None
        )
    );
    Ok(())
}
