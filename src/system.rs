use crate::tray::Action;
use anyhow::{Context, Result, ensure};
use audioswitch::config::{Config, Store};
use audioswitch::{i18n::tr, msg};
use std::path::{Path, PathBuf};
use windows::{
    Data::Xml::Dom::XmlDocument,
    Foundation::TypedEventHandler,
    UI::Notifications::{ToastNotification, ToastNotificationManager},
    Win32::{
        Foundation::ERROR_CANCELLED,
        System::Com::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::HSTRING,
};
use windows_registry::{CURRENT_USER, LOCAL_MACHINE};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP: &str = "AudIoSwitch";
pub fn exe_dir() -> Result<PathBuf> {
    Ok(std::env::current_exe()?
        .parent()
        .context(tr("startup.folder"))?
        .to_owned())
}
fn launch_command(path: &Path) -> Result<String> {
    Ok(format!(
        "\"{}\" --login",
        path.to_str().context(tr("startup.path"))?
    ))
}
pub fn startup_matches(enabled: bool) -> Result<bool> {
    let key = match CURRENT_USER.open(RUN) {
        Ok(key) => key,
        Err(e) if e.code() == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND.to_hresult() => {
            return Ok(!enabled);
        }
        Err(e) => return Err(e.into()),
    };
    match key.get_string(APP) {
        Ok(value) => Ok(enabled && value == launch_command(&std::env::current_exe()?)?),
        Err(e) if e.code() == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND.to_hresult() => {
            Ok(!enabled)
        }
        Err(e) => Err(e.into()),
    }
}
pub fn register(enabled: bool) -> Result<()> {
    let key = CURRENT_USER.create(RUN)?;
    if enabled {
        key.set_string(APP, launch_command(&std::env::current_exe()?)?)?;
    } else if !startup_matches(false)? {
        key.remove_value(APP)?;
    }
    ensure!(startup_matches(enabled)?, tr("startup.verify"));
    Ok(())
}
pub fn version() -> String {
    let build = LOCAL_MACHINE
        .open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .and_then(|key| key.get_string("CurrentBuildNumber"))
        .unwrap_or_else(|_| tr("startup.unknown").into());
    format!(
        "AudIoSwitch {}   ·   Windows build {build}",
        env!("CARGO_PKG_VERSION")
    )
}

pub fn ask(text: &str) -> MESSAGEBOX_RESULT {
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            &HSTRING::from(APP),
            MB_YESNOCANCEL | MB_ICONQUESTION | MB_DEFBUTTON3,
        )
    }
}

fn pick_directory() -> Result<Option<PathBuf>> {
    // Startup recovery runs before GPUI can own a file dialog.
    std::thread::spawn(move || unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = (|| -> Result<Option<PathBuf>> {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetOptions(
                dialog.GetOptions()?
                    | FOS_FORCEFILESYSTEM
                    | FOS_NOCHANGEDIR
                    | FOS_PATHMUSTEXIST
                    | FOS_PICKFOLDERS,
            )?;
            dialog.SetTitle(&HSTRING::from(tr("storage.folder")))?;
            if let Err(e) = dialog.Show(None) {
                if e.code() == ERROR_CANCELLED.to_hresult() {
                    return Ok(None);
                }
                return Err(e.into());
            }
            let ptr = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = ptr.to_string();
            CoTaskMemFree(Some(ptr.0.cast()));
            Ok(Some(PathBuf::from(path?)))
        })();
        CoUninitialize();
        result
    })
    .join()
    .map_err(|_| anyhow::anyhow!(tr("startup.picker")))?
}

pub fn load(dir: &Path) -> Result<Option<(Store, Config, bool)>> {
    let mut recovered = false;
    loop {
        match Store::load(dir) {
            Ok((store, config)) => return Ok(Some((store, config, recovered))),
            Err(err) => {
                let path = Store::resolve(dir).unwrap_or_else(|_| dir.join("location.toml"));
                let prompt = msg!(
                    "startup.load",
                    path = path.display(),
                    error = format!("{err:#}")
                );
                match ask(&prompt) {
                    IDYES => continue,
                    IDNO => {}
                    _ => return Ok(None),
                }
                let result = (|| -> Result<bool> {
                    if path.ends_with("AudIoSwitch.toml")
                        && path.with_extension("toml.bak").try_exists()?
                    {
                        match ask(tr("startup.recover")) {
                            IDYES => {
                                Store::restore(&path)?;
                                return Ok(true);
                            }
                            IDNO => {}
                            _ => return Ok(false),
                        }
                    }
                    let file = match ask(tr("startup.choose")) {
                        IDYES => {
                            let Some(folder) = pick_directory()? else {
                                return Ok(false);
                            };
                            folder.join("AudIoSwitch.toml")
                        }
                        IDNO => dir.join("AudIoSwitch.toml"),
                        _ => return Ok(false),
                    };
                    let (store, _) = Store::existing(file)?;
                    store.point_to(dir)?;
                    Ok(true)
                })();
                match result {
                    Ok(ok) => recovered |= ok,
                    Err(e) => {
                        crate::platform::message(&msg!("startup.failed", error = format!("{e:#}")))
                    }
                }
            }
        }
    }
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub fn toast(offline: bool, tx: async_channel::Sender<Action>) -> Result<ToastNotification> {
    // Register the unpackaged application's own notification identity on demand.
    let key = CURRENT_USER.create(r"Software\Classes\AppUserModelId\AudIoSwitch.Desktop")?;
    if key.get_string("DisplayName").as_deref() != Ok(APP) {
        key.set_string("DisplayName", APP)?;
    }
    let body = if offline {
        tr("toast.offline")
    } else {
        tr("toast.diff")
    };
    let doc = XmlDocument::new()?;
    let body = escape_xml(body);
    let hint = escape_xml(tr("toast.open"));
    doc.LoadXml(&HSTRING::from(format!(r#"<toast><visual><binding template="ToastGeneric"><text>{body}</text><text>{hint}</text></binding></visual><audio silent="true"/></toast>"#)))?;
    let toast = ToastNotification::CreateToastNotification(&doc)?;
    toast.SetTag(&HSTRING::from("difference"))?;
    toast.Activated(&TypedEventHandler::new(move |_, _| {
        let _ = tx.try_send(Action::Show);
        Ok(())
    }))?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from("AudIoSwitch.Desktop"))?
        .Show(&toast)?;
    Ok(toast)
}

#[test]
fn windows_login_quotes_executable_and_distinguishes_old_location() {
    let path = Path::new(r"C:\音訊 工具\AudIoSwitch.exe");
    let command = launch_command(path).unwrap();
    assert_eq!(command, r#""C:\音訊 工具\AudIoSwitch.exe" --login"#);
    assert_ne!(
        command,
        launch_command(Path::new(r"D:\AudIoSwitch.exe")).unwrap()
    );
}

#[test]
fn toast_text_is_xml_data() {
    assert_eq!(escape_xml("A&B <x>"), "A&amp;B &lt;x&gt;");
}
