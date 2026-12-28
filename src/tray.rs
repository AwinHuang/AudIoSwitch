//! The main window receives Explorer callbacks and profile hotkeys on its UI thread.
use crate::platform;
use anyhow::{Result, ensure};
use audioswitch::{
    config::Config,
    profile::{Snapshot, Status, status},
};
use audioswitch::{i18n::tr, msg};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use windows::{
    Win32::{
        Foundation::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Input::KeyboardAndMouse::GetDoubleClickTime, Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, PCWSTR, w},
};

const CALLBACK: u32 = WM_APP + 0x241;
const CLICK_TIMER: usize = 0x4153;
const ICON_ID: u32 = 1;

#[derive(Clone, Debug)]
pub enum Action {
    Show,
    Restore,
    Minimized,
    Settings,
    Select(String),
    Clear,
    Reapply,
    Sound,
    Exit,
    Hotkey(i32),
    Restart,
    Resume,
    Appearance,
}

#[derive(Clone)]
struct Item {
    label: String,
    checked: bool,
    action: Action,
}

struct Events {
    tx: async_channel::Sender<Action>,
    taskbar_created: u32,
    items: RefCell<Vec<Item>>,
    double_click: Cell<bool>,
}

impl Events {
    fn send(&self, action: Action) {
        let _ = self.tx.try_send(action);
    }
    fn menu(&self, hwnd: HWND, full: bool) {
        let mut entries = self.items.borrow().clone();
        if full && entries.iter().any(|item| item.checked) {
            entries.push(Item {
                label: tr("profile.reapply").into(),
                checked: false,
                action: Action::Reapply,
            });
            entries.push(Item {
                label: tr("profile.clear").into(),
                checked: false,
                action: Action::Clear,
            });
        }
        let divider = entries.len();
        for (label, action) in [
            (tr("tray.manage"), Action::Show),
            (tr("settings.title"), Action::Settings),
            (tr("tray.sound"), Action::Sound),
            (tr("tray.exit"), Action::Exit),
        ] {
            if full || matches!(action, Action::Show) {
                entries.push(Item {
                    label: label.into(),
                    checked: false,
                    action,
                });
            }
        }
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                self.send(Action::Show);
                return;
            };
            for (i, item) in entries.iter().enumerate() {
                if i > 0 && (i == divider || matches!(item.action, Action::Exit)) {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                }
                let flags = if item.checked { MF_CHECKED } else { MF_STRING };
                let _ = AppendMenuW(
                    menu,
                    flags,
                    i + 1,
                    &HSTRING::from(item.label.replace('&', "&&")),
                );
            }
            let mut point = POINT::default();
            let _ = GetCursorPos(&mut point);
            let _ = SetForegroundWindow(hwnd);
            let id = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                None,
                hwnd,
                None,
            )
            .0;
            let _ = DestroyMenu(menu);
            let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            if id > 0
                && let Some(item) = entries.get(id as usize - 1)
            {
                self.send(item.action.clone());
            }
        }
    }
}

unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    // The subclass owns one strong reference until WM_NCDESTROY. Keep a
    // local reference across TrackPopupMenu's nested message loop.
    unsafe {
        let ptr = data as *const Events;
        if msg == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(hwnd, Some(callback), subclass);
            drop(Rc::from_raw(ptr));
            return DefSubclassProc(hwnd, msg, wp, lp);
        }
        Rc::increment_strong_count(ptr);
        let events = Rc::from_raw(ptr);
        match msg {
            CALLBACK if wp.0 == ICON_ID as usize => match lp.0 as u32 {
                WM_LBUTTONUP if !events.double_click.replace(false) => {
                    if SetTimer(Some(hwnd), CLICK_TIMER, GetDoubleClickTime(), None) == 0 {
                        events.menu(hwnd, false);
                    }
                }
                WM_LBUTTONDBLCLK => {
                    events.double_click.set(true);
                    let _ = KillTimer(Some(hwnd), CLICK_TIMER);
                    events.send(Action::Restore);
                }
                WM_RBUTTONUP | WM_CONTEXTMENU => {
                    let _ = KillTimer(Some(hwnd), CLICK_TIMER);
                    events.menu(hwnd, true);
                }
                _ => {}
            },
            WM_SIZE if wp.0 == SIZE_MINIMIZED as usize => {
                events.send(Action::Minimized);
                return DefSubclassProc(hwnd, msg, wp, lp);
            }
            WM_POWERBROADCAST if wp.0 == PBT_APMRESUMEAUTOMATIC as usize => {
                events.send(Action::Resume);
                return DefSubclassProc(hwnd, msg, wp, lp);
            }
            WM_SETTINGCHANGE | WM_THEMECHANGED => {
                events.send(Action::Appearance);
                return DefSubclassProc(hwnd, msg, wp, lp);
            }
            WM_TIMER if wp.0 == CLICK_TIMER => {
                let _ = KillTimer(Some(hwnd), CLICK_TIMER);
                events.menu(hwnd, false);
            }
            WM_HOTKEY if (0x2000..0xc000).contains(&wp.0) => {
                events.send(Action::Hotkey(wp.0 as i32))
            }
            _ if msg == events.taskbar_created && msg != 0 => events.send(Action::Restart),
            _ => return DefSubclassProc(hwnd, msg, wp, lp),
        }
        LRESULT(0)
    }
}

fn icon() -> windows_core::Result<HICON> {
    // Load a private copy of GPUI's app icon at the system tray size.
    unsafe {
        let handle = LoadImageW(
            Some(GetModuleHandleW(None)?.into()),
            PCWSTR(1 as _),
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_DEFAULTCOLOR,
        )?;
        Ok(HICON(handle.0))
    }
}

pub struct Tray {
    pub hwnd: HWND,
    data: NOTIFYICONDATAW,
    events: Rc<Events>,
    pub visible: bool,
}

impl Tray {
    pub fn attach(window: &gpui::Window, tx: async_channel::Sender<Action>) -> Result<Self> {
        let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window)
            .map_err(|e| anyhow::anyhow!(msg!("tray.not_ready", error = e)))?
            .as_raw()
        else {
            anyhow::bail!(tr("tray.no_window"))
        };
        let hwnd = HWND(handle.hwnd.get() as _);
        let events = Rc::new(Events {
            tx,
            taskbar_created: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
            items: RefCell::default(),
            double_click: Cell::new(false),
        });
        let data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: ICON_ID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: CALLBACK,
            hIcon: icon()?,
            ..Default::default()
        };
        let mut tray = Self {
            hwnd,
            data,
            events,
            visible: false,
        };
        let ptr = Rc::into_raw(tray.events.clone());
        if !unsafe { SetWindowSubclass(hwnd, Some(callback), CALLBACK as usize, ptr as usize) }
            .as_bool()
        {
            unsafe {
                drop(Rc::from_raw(ptr));
            }
            anyhow::bail!(tr("tray.handler"));
        }
        tray.set_tip("AudIoSwitch");
        tray.add();
        Ok(tray)
    }
    pub fn sender(&self) -> async_channel::Sender<Action> {
        self.events.tx.clone()
    }
    fn set_tip(&mut self, tip: &str) {
        self.data.szTip.fill(0);
        let mut offset = 0;
        for ch in tip.chars() {
            if offset + ch.len_utf16() >= self.data.szTip.len() {
                break;
            }
            offset += ch.encode_utf16(&mut self.data.szTip[offset..]).len();
        }
    }
    pub fn add(&mut self) {
        self.visible = unsafe {
            Shell_NotifyIconW(NIM_ADD, &self.data).as_bool()
                || Shell_NotifyIconW(NIM_MODIFY, &self.data).as_bool()
        };
        if !self.visible {
            platform::show(self.hwnd);
        }
    }
    pub fn update(&mut self, c: &Config, snapshot: &Snapshot, confirmed: bool) {
        let selected = c.selected();
        self.events.items.replace(
            c.profiles
                .iter()
                .map(|p| {
                    let mark = match status(Some(p), snapshot) {
                        Status::Unavailable if confirmed => tr("tray.offline"),
                        Status::OutOfSync if confirmed && selected == Some(p) => tr("tray.diff"),
                        _ => "",
                    };
                    Item {
                        label: format!("{}{}", p.name, mark),
                        checked: selected == Some(p),
                        action: Action::Select(p.id.clone()),
                    }
                })
                .collect(),
        );
        let name = selected.map_or(tr("status.none"), |p| p.name.as_str());
        let current = |i: usize| {
            if confirmed {
                snapshot[i].label(snapshot[i].console.as_deref())
            } else {
                tr("status.pending").into()
            }
        };
        let tip = msg!(
            "tray.tip",
            name = format!("{name:.24}"),
            output = format!("{:.36}", current(0)),
            input = format!("{:.36}", current(1))
        );
        let old = self.data.szTip;
        self.set_tip(&tip);
        if old != self.data.szTip && !unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.data) }.as_bool()
        {
            self.add();
        }
    }
    pub fn is_minimized(&self) -> bool {
        unsafe { IsIconic(self.hwnd).as_bool() }
    }
    pub fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
    pub fn open_sound(&self) -> Result<()> {
        let result = unsafe {
            ShellExecuteW(
                Some(self.hwnd),
                w!("open"),
                w!("ms-settings:sound"),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOW,
            )
        };
        ensure!(result.0 as usize > 32, tr("tray.sound_error"));
        Ok(())
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            if self.visible {
                let _ = Shell_NotifyIconW(NIM_DELETE, &self.data);
            }
            let _ = DestroyIcon(self.data.hIcon);
        }
    }
}

#[test]
#[ignore = "Requires a running instance of AudIoSwitch and Windows Explorer"]
fn explorer_reports_tray_icon() -> Result<()> {
    let hwnd = unsafe { FindWindowW(None, w!("AudIoSwitch"))? };
    check_tray_icon(hwnd)
}

#[cfg(test)]
pub(crate) fn check_tray_icon(hwnd: HWND) -> Result<()> {
    let id = NOTIFYICONIDENTIFIER {
        cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: hwnd,
        uID: ICON_ID,
        ..Default::default()
    };
    let rect = unsafe { Shell_NotifyIconGetRect(&id)? };
    ensure!(
        rect.right > rect.left && rect.bottom > rect.top,
        "Empty tray icon rectangle"
    );
    println!(
        "Explorer icon {} x {}",
        rect.right - rect.left,
        rect.bottom - rect.top
    );
    Ok(())
}
