use anyhow::{Context, Result, bail, ensure};
use audioswitch::i18n::tr;
use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow},
        System::Threading::*,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::w,
};

pub struct Instance(HANDLE);
impl Instance {
    pub fn acquire() -> Result<Option<Self>> {
        unsafe {
            let instance = Self(CreateMutexW(None, false, w!("Local\\AudIoSwitch.Desktop"))?);
            if GetLastError() == ERROR_ALREADY_EXISTS {
                if let Ok(window) = FindWindowW(None, w!("AudIoSwitch")) {
                    show(window);
                }
                return Ok(None);
            }
            Ok(Some(instance))
        }
    }
}
pub fn show(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(
            hwnd,
            if IsIconic(hwnd).as_bool() {
                SW_RESTORE
            } else {
                SW_SHOW
            },
        );
        // A launcher can supply SW_HIDE for the first ShowWindow call.
        // An explicit request to reveal the existing instance must still win.
        if !IsWindowVisible(hwnd).as_bool() {
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_SHOWWINDOW,
            );
        }
        let _ = SetForegroundWindow(hwnd);
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub fn display() -> gpui::DisplayId {
    unsafe {
        gpui::DisplayId::new(
            MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTONEAREST).0 as u64,
        )
    }
}

pub struct Foreground(HWND);
impl Foreground {
    pub fn capture() -> Self {
        Self(unsafe { GetForegroundWindow() })
    }
    pub fn restore(self) {
        unsafe {
            if IsWindow(Some(self.0)).as_bool() {
                let _ = SetForegroundWindow(self.0);
            }
        }
    }
}

pub fn message(error: &str) {
    unsafe {
        MessageBoxW(
            None,
            &windows::core::HSTRING::from(error),
            w!("AudIoSwitch"),
            MB_ICONERROR,
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Next(bool),
    Show,
    Move(isize),
    Vertical(bool),
    Confirm,
    Cancel,
}

fn parse(shortcut: &str) -> Result<(HOT_KEY_MODIFIERS, u32, Vec<VIRTUAL_KEY>)> {
    parse_combo(shortcut, false)
}

fn parse_combo(shortcut: &str, direct: bool) -> Result<(HOT_KEY_MODIFIERS, u32, Vec<VIRTUAL_KEY>)> {
    let mut parts = shortcut.split('+').map(str::trim);
    let key = parts
        .next_back()
        .context(tr("shortcut.missing"))?
        .to_ascii_uppercase();
    ensure!(
        key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric(),
        tr("shortcut.key")
    );
    let mut mods = MOD_NOREPEAT;
    let mut keys = vec![];
    for part in parts {
        let (flag, vk) = match part.to_ascii_lowercase().as_str() {
            "alt" => (MOD_ALT, VK_MENU),
            "ctrl" => (MOD_CONTROL, VK_CONTROL),
            "shift" if direct => (MOD_SHIFT, VK_SHIFT),
            _ => bail!(tr("shortcut.modifiers")),
        };
        ensure!(!keys.contains(&vk), tr("shortcut.duplicate"));
        mods |= flag;
        keys.push(vk);
    }
    ensure!(
        keys.contains(&VK_CONTROL) || keys.contains(&VK_MENU),
        tr("shortcut.require")
    );
    Ok((mods, key.as_bytes()[0] as u32, keys))
}

pub fn normalize(text: &str, direct: bool) -> Result<Option<String>> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let (mods, key, _) = parse_combo(text, direct)?;
    let mut combo = String::new();
    for (flag, name) in [
        (MOD_CONTROL, "Ctrl+"),
        (MOD_ALT, "Alt+"),
        (MOD_SHIFT, "Shift+"),
    ] {
        if mods.contains(flag) {
            combo.push_str(name);
        }
    }
    combo.push(key as u8 as char);
    Ok(Some(combo))
}

pub struct DirectKey {
    hwnd: HWND,
    pub id: i32,
    pub shortcut: String,
}

impl DirectKey {
    pub fn register(hwnd: HWND, id: i32, shortcut: &str) -> Result<Self> {
        let (mods, vk, _) = parse_combo(shortcut, true)?;
        unsafe {
            RegisterHotKey(Some(hwnd), id, mods, vk)?;
        }
        Ok(Self {
            hwnd,
            id,
            shortcut: shortcut.to_owned(),
        })
    }
}
impl Drop for DirectKey {
    fn drop(&mut self) {
        unsafe {
            let _ = UnregisterHotKey(Some(self.hwnd), self.id);
        }
    }
}

pub struct Hotkey {
    id: u32,
    handle: Option<thread::JoinHandle<()>>,
}
impl Hotkey {
    pub fn register(shortcut: &str, tx: async_channel::Sender<Key>) -> Result<Self> {
        let (mods, key, keys) = parse(shortcut)?;
        let (ready, rx) = mpsc::sync_channel(1);
        let handle = thread::spawn(move || unsafe {
            if let Err(e) = RegisterHotKey(None, 1, mods, key) {
                let _ = ready.send(Err(e));
                return;
            }
            if let Err(e) = RegisterHotKey(None, 2, mods | MOD_SHIFT, key) {
                let _ = UnregisterHotKey(None, 1);
                let _ = ready.send(Err(e));
                return;
            }
            let _ = ready.send(Ok(GetCurrentThreadId()));
            let mut msg = MSG::default();
            let mut held = None;
            let mut timer = 0;
            let mut previous = [false; 6];
            let pressed = |vk: VIRTUAL_KEY| GetAsyncKeyState(vk.0 as i32) < 0;
            let buttons = [VK_ESCAPE, VK_RETURN, VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN];
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                if msg.message == WM_HOTKEY {
                    if held.is_none() {
                        timer = SetTimer(None, 0, 12, None);
                        if timer == 0 {
                            continue;
                        }
                        held = Some((Instant::now(), false));
                        previous.fill(false);
                    }
                    let _ = tx.try_send(Key::Next(msg.wParam.0 == 2));
                }
                if let Some((start, shown)) = &mut held {
                    let down = buttons.map(pressed);
                    let edge = |i: usize| down[i] && !previous[i];
                    let action = if edge(0) {
                        Some(Key::Cancel)
                    } else if edge(1) || !keys.iter().all(|&vk| pressed(vk)) {
                        Some(Key::Confirm)
                    } else if !*shown && (edge(4) || edge(5)) {
                        Some(Key::Vertical(edge(5)))
                    } else if !*shown && edge(2) {
                        Some(Key::Move(-1))
                    } else if !*shown && edge(3) {
                        Some(Key::Move(1))
                    } else if !*shown && start.elapsed() >= Duration::from_millis(150) {
                        *shown = true;
                        Some(Key::Show)
                    } else {
                        None
                    };
                    previous = down;
                    if let Some(action) = action {
                        if matches!(action, Key::Confirm | Key::Cancel) {
                            let _ = KillTimer(None, timer);
                            held = None;
                        }
                        let _ = tx.try_send(action);
                    }
                }
            }
            if held.is_some() {
                let _ = KillTimer(None, timer);
            }
            let _ = UnregisterHotKey(None, 1);
            let _ = UnregisterHotKey(None, 2);
        });
        let id = rx.recv()??;
        Ok(Self {
            id,
            handle: Some(handle),
        })
    }
}
impl Drop for Hotkey {
    fn drop(&mut self) {
        unsafe {
            let _ = PostThreadMessageW(self.id, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[test]
#[ignore = "Briefly registers a real shortcut and sends WM_HOTKEY only to its own thread"]
fn windows_hotkey_conflict_release_and_dispatch() -> Result<()> {
    let (tx, rx) = async_channel::unbounded();
    let combo = "Ctrl+Alt+9";
    let key = Hotkey::register(combo, tx.clone())?;
    assert!(Hotkey::register(combo, tx.clone()).is_err());
    for id in [1, 2] {
        let start = Instant::now();
        unsafe {
            PostThreadMessageW(key.id, WM_HOTKEY, WPARAM(id), LPARAM(0))?;
        }
        let next = loop {
            if let Ok(key) = rx.try_recv() {
                break key;
            }
            ensure!(
                start.elapsed() < Duration::from_secs(2),
                "WM_HOTKEY timeout"
            );
            thread::yield_now();
        };
        println!("WM_HOTKEY to preview queue {id} {:?}", start.elapsed());
        assert_eq!(next, Key::Next(id == 2));
        while rx.try_recv() != Ok(Key::Confirm) {
            ensure!(
                start.elapsed() < Duration::from_secs(2),
                "release Ctrl and Alt"
            );
            thread::sleep(Duration::from_millis(1));
        }
    }
    drop(key);
    drop(Hotkey::register(combo, tx)?);
    Ok(())
}
#[test]
fn shortcut_requires_explicit_modifiers_and_reserves_shift() {
    assert!(parse("Ctrl+Alt+J").is_ok());
    for key in ["A", "Shift+A", "Ctrl+Ctrl+J", "Alt+", "Alt+F10"] {
        assert!(parse(key).is_err());
    }
}

#[test]
fn shortcut_normalization_and_shift_reservation() {
    assert_eq!(
        normalize(" alt + ctrl + j ", false).unwrap().as_deref(),
        Some("Ctrl+Alt+J")
    );
    assert_eq!(
        normalize(" ctrl + alt + shift + 8", true)
            .unwrap()
            .as_deref(),
        Some("Ctrl+Alt+Shift+8")
    );
    assert_eq!(normalize("  ", true).unwrap(), None);
    assert!(normalize("Shift+Ctrl+J", false).is_err());
    assert!(normalize("Shift+J", true).is_err());
    assert!(normalize("Ctrl+Ctrl+J", true).is_err());
}
