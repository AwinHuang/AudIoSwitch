#![cfg(windows)]
use anyhow::{Result, ensure};
use std::{
    fs,
    path::Path,
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{Foundation::*, System::Threading::*, UI::WindowsAndMessaging::*},
    core::{HSTRING, Owned, PWSTR, w},
};

struct Process {
    handle: Owned<HANDLE>,
    pid: u32,
}

impl Process {
    fn start(exe: &Path, login: bool) -> Result<Self> {
        let startup = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            dwFlags: STARTF_USESHOWWINDOW,
            wShowWindow: SW_HIDE.0 as u16,
            ..Default::default()
        };
        let mut info = PROCESS_INFORMATION::default();
        let mut cmd: Vec<u16> = format!(
            "\"{}\" {}\0",
            exe.display(),
            if login { "--login" } else { "" }
        )
        .encode_utf16()
        .collect();
        unsafe {
            CreateProcessW(
                &HSTRING::from(exe),
                Some(PWSTR(cmd.as_mut_ptr())),
                None,
                None,
                false,
                CREATE_NO_WINDOW,
                None,
                None,
                &startup,
                &mut info,
            )?;
            let _ = CloseHandle(info.hThread);
            Ok(Self {
                handle: Owned::new(info.hProcess),
                pid: info.dwProcessId,
            })
        }
    }
    fn wait(&self) -> Result<()> {
        unsafe {
            ensure!(
                WaitForSingleObject(*self.handle, 5000) == WAIT_OBJECT_0,
                "process did not exit"
            );
            let mut code = 0;
            GetExitCodeProcess(*self.handle, &mut code)?;
            ensure!(code == 0, "exit code {code}");
        }
        Ok(())
    }
}
impl Drop for Process {
    fn drop(&mut self) {
        unsafe {
            if WaitForSingleObject(*self.handle, 0) == WAIT_TIMEOUT {
                let _ = TerminateProcess(*self.handle, 1);
                WaitForSingleObject(*self.handle, 2000);
            }
        }
    }
}

#[test]
#[ignore = "Launches two isolated copies on an interactive Windows desktop"]
fn login_then_relaunch_reveals_original_and_exits() -> Result<()> {
    ensure!(
        unsafe { FindWindowW(None, w!("AudIoSwitch")) }.is_err(),
        "close AudIoSwitch first"
    );
    let root = tempfile::tempdir()?;
    let folder = root.path().join("中文 portable");
    fs::create_dir(&folder)?;
    let exe = folder.join("AudIoSwitch.exe");
    fs::copy(env!("CARGO_BIN_EXE_AudIoSwitch"), &exe)?;
    let config = folder.join("AudIoSwitch.toml");
    let text = "schema_version=1\n[general]\nminimize_to_tray=false\nstart_minimized=true";
    fs::write(&config, text)?;
    let first = Process::start(&exe, true)?;
    let start = Instant::now();
    let hwnd = loop {
        if let Ok(hwnd) = unsafe { FindWindowW(None, w!("AudIoSwitch")) } {
            break hwnd;
        }
        ensure!(
            start.elapsed() < Duration::from_secs(8),
            "missing main window"
        );
        thread::sleep(Duration::from_millis(50));
    };
    let mut owner = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut owner));
    }
    ensure!(owner == first.pid, "unexpected owner");
    thread::sleep(Duration::from_millis(600));
    ensure!(
        !unsafe { IsWindowVisible(hwnd) }.as_bool(),
        "login window visible"
    );
    Process::start(&exe, false)?.wait()?;
    let start = Instant::now();
    while !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        ensure!(
            start.elapsed() < Duration::from_secs(3),
            "original window still hidden"
        );
        thread::sleep(Duration::from_millis(50));
    }
    unsafe {
        PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0))?;
    }
    first.wait()?;
    ensure!(
        fs::read_to_string(config)? == text,
        "unexpected config change"
    );
    Ok(())
}
