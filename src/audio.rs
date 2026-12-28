//! MMDevice objects live on the worker thread, including their final Release.
use crate::i18n::tr;
use crate::profile::*;
use anyhow::{Context, Result, ensure};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use windows::{
    Win32::{
        Devices::FunctionDiscovery::{
            PKEY_Device_DeviceDesc, PKEY_Device_FriendlyName, PKEY_DeviceInterface_FriendlyName,
        },
        Foundation::{ERROR_NOT_FOUND, PROPERTYKEY},
        Media::Audio::*,
        System::Com::*,
    },
    core::{GUID, HRESULT, HSTRING, IUnknown_Vtbl, Interface, PCWSTR, implement},
};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

#[implement(IMMNotificationClient)]
struct Listener(Box<dyn Fn() + Send + Sync>, Arc<[AtomicBool; 2]>);
impl IMMNotificationClient_Impl for Listener_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows_core::Result<()> {
        (self.0)();
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows_core::Result<()> {
        (self.0)();
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows_core::Result<()> {
        (self.0)();
        Ok(())
    }
    fn OnDefaultDeviceChanged(
        &self,
        flow: EDataFlow,
        role: ERole,
        _: &PCWSTR,
    ) -> windows_core::Result<()> {
        if role == eConsole || role == eMultimedia {
            for (index, dir) in [eRender, eCapture].into_iter().enumerate() {
                if flow == dir || flow == eAll {
                    self.1[index].store(true, Ordering::Release);
                }
            }
        }
        (self.0)();
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows_core::Result<()> {
        (self.0)();
        Ok(())
    }
}

pub struct Audio {
    enumerator: IMMDeviceEnumerator,
    listener: IMMNotificationClient,
    defaults_changed: Arc<[AtomicBool; 2]>,
    _apartment: Apartment,
}

impl Drop for Audio {
    fn drop(&mut self) {
        unsafe {
            let _ = self
                .enumerator
                .UnregisterEndpointNotificationCallback(&self.listener);
        }
    }
}

fn device_id(device: &IMMDevice) -> Result<String> {
    // GetId transfers a CoTaskMem allocation even if decoding later fails.
    unsafe {
        let ptr = device.GetId()?;
        let id = ptr.to_string();
        CoTaskMemFree(Some(ptr.0.cast()));
        Ok(id?)
    }
}

impl Audio {
    pub fn open(changed: impl Fn() + Send + Sync + 'static) -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let apartment = Apartment;
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let defaults_changed = Arc::new(Default::default());
            let listener: IMMNotificationClient =
                Listener(Box::new(changed), Arc::clone(&defaults_changed)).into();
            enumerator.RegisterEndpointNotificationCallback(&listener)?;
            Ok(Self {
                enumerator,
                listener,
                defaults_changed,
                _apartment: apartment,
            })
        }
    }

    fn default_id(&self, flow: EDataFlow, role: ERole) -> Result<Option<String>> {
        match unsafe { self.enumerator.GetDefaultAudioEndpoint(flow, role) } {
            Ok(device) => Ok(Some(device_id(&device)?)),
            Err(e) if e.code() == ERROR_NOT_FOUND.to_hresult() => Ok(None),
            Err(e) => {
                Err(e).with_context(|| format!("GetDefaultAudioEndpoint({flow:?}, {role:?})"))
            }
        }
    }
    fn side(&self, flow: EDataFlow) -> Result<Side> {
        let mut devices = Vec::new();
        unsafe {
            let list = self
                .enumerator
                .EnumAudioEndpoints(flow, DEVICE_STATE(DEVICE_STATEMASK_ALL))?;
            for i in 0..list.GetCount()? {
                let device = list.Item(i)?;
                let id = device_id(&device)?;
                let state = match device.GetState()? {
                    DEVICE_STATE_ACTIVE => Availability::Active,
                    DEVICE_STATE_DISABLED => Availability::Disabled,
                    DEVICE_STATE_UNPLUGGED => Availability::Unplugged,
                    _ => Availability::Missing,
                };
                let properties = device.OpenPropertyStore(STGM_READ).ok();
                let read = |key: &PROPERTYKEY| {
                    properties
                        .as_ref()?
                        .GetValue(key)
                        .ok()
                        .map(|v| v.to_string())
                        .filter(|s| !s.is_empty())
                };
                let name = read(&PKEY_Device_FriendlyName).unwrap_or_else(|| id.clone());
                let description = [PKEY_Device_DeviceDesc, PKEY_DeviceInterface_FriendlyName]
                    .iter()
                    .filter_map(read)
                    .collect::<Vec<_>>()
                    .join(" / ");
                devices.push(Device {
                    id,
                    name,
                    description,
                    state,
                });
            }
        }
        Ok(Side {
            devices,
            console: self.default_id(flow, eConsole)?,
            multimedia: self.default_id(flow, eMultimedia)?,
            communications: self.default_id(flow, eCommunications)?,
        })
    }
    pub fn snapshot(&self) -> Result<Snapshot> {
        Ok([
            self.side(eRender).context(tr("device.output"))?,
            self.side(eCapture).context(tr("device.input"))?,
        ])
    }

    pub fn apply(&self, profile: &Profile) -> Result<Report> {
        let before = self.snapshot()?;
        self.apply_snapshot(profile, &before)
    }

    pub fn defaults_changed(&self) -> [bool; 2] {
        self.defaults_changed
            .each_ref()
            .map(|v| v.load(Ordering::Acquire))
    }

    pub fn apply_snapshot(&self, profile: &Profile, before: &Snapshot) -> Result<Report> {
        apply_changes(profile, before, |_, id| set_default(id), || self.snapshot())
    }
}

#[derive(Debug)]
pub struct Report {
    pub plan: [Decision; 2],
    pub errors: [Option<String>; 2],
    pub after: Snapshot,
}
fn apply_changes(
    profile: &Profile,
    before: &Snapshot,
    mut write: impl FnMut(Direction, &str) -> Result<()>,
    read_back: impl FnOnce() -> Result<Snapshot>,
) -> Result<Report> {
    let plan = profile.plan(before);
    let mut errors = [None, None];
    for (i, dir) in DIRECTIONS.into_iter().enumerate() {
        if plan[i] == Decision::Change
            && let Some(id) = profile.targets()[i].id()
            && let Err(error) = write(dir, id)
        {
            errors[i] = Some(format!("{error:#}"));
        }
    }
    let after = read_back().context(tr("audio.verify"))?;
    for i in 0..2 {
        if after[i].communications != before[i].communications {
            errors[i] = Some(tr("audio.communication").into());
        }
    }
    Ok(Report {
        plan,
        errors,
        after,
    })
}

// Undocumented IPolicyConfig ABI. Only the SetDefaultEndpoint slot is used.
// https://github.com/fxsound2/fxsound-app/blob/main/audiopassthru/include/PolicyConfig.h
windows_core::imp::define_interface!(
    IPolicyConfig,
    PolicyVtable,
    0xf8679f50_850a_41cf_9c72_430f290290c8
);
#[repr(C)]
pub struct PolicyVtable {
    base: IUnknown_Vtbl,
    unused: [usize; 10],
    set_default: unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, ERole) -> HRESULT,
}
fn set_default(id: &str) -> Result<()> {
    ensure!(!id.is_empty() && !id.contains('\0'), tr("audio.endpoint"));
    let text = HSTRING::from(id);
    const CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    // Keep the role fixed. Both general roles must still match on readback.
    unsafe {
        let api: IPolicyConfig =
            CoCreateInstance(&CLIENT, None, CLSCTX_ALL).context("IPolicyConfig")?;
        (api.vtable().set_default)(api.as_raw(), PCWSTR(text.as_ptr()), eConsole)
            .ok()
            .context("SetDefaultEndpoint(eConsole)")
    }
}

#[test]
#[ignore = "Requires Windows Audio service. Read only."]
fn enumerate_windows_audio() -> Result<()> {
    let audio = Audio::open(|| {})?;
    for side in audio.snapshot()? {
        println!(
            "{} active / {} total",
            side.devices
                .iter()
                .filter(|d| d.state == Availability::Active)
                .count(),
            side.devices.len()
        );
        for device in &side.devices {
            assert!(!device.id.is_empty() && !device.name.is_empty());
            if device.state == Availability::Active {
                println!("{} ({})", device.name, device.description)
            }
        }
        for id in [side.console, side.multimedia, side.communications] {
            println!(
                "  {}",
                side.devices
                    .iter()
                    .find(|d| Some(&d.id) == id.as_ref())
                    .map_or("—", |d| &d.name)
            );
        }
    }
    Ok(())
}

#[test]
fn write_failure_does_not_block_other_side_or_skip_readback() {
    let mut after: Snapshot = Default::default();
    for (i, side) in after.iter_mut().enumerate() {
        let id = i.to_string();
        side.devices.push(Device {
            id: id.clone(),
            name: id.clone(),
            description: String::new(),
            state: Availability::Active,
        });
        side.console = Some(id.clone());
        side.multimedia = Some(id);
    }
    let profile = Profile {
        id: "p".into(),
        name: "test".into(),
        icon: String::new(),
        include_in_switcher: true,
        hotkey: None,
        output: after[0].current(),
        input: after[1].current(),
    };
    let mut before = after.clone();
    before[0].console = None;
    before[1].console = None;
    after[0].console = None;
    let mut writes = vec![];
    let report = apply_changes(
        &profile,
        &before,
        |dir, id| {
            writes.push(id.to_owned());
            ensure!(dir != Direction::Output, "device removed");
            Ok(())
        },
        || Ok(after),
    )
    .unwrap();
    assert_eq!(writes, ["0", "1"]);
    assert_eq!(report.errors, [Some("device removed".into()), None]);
    assert_eq!(
        profile.plan(&report.after),
        [Decision::Change, Decision::Matched]
    );
    assert!(
        apply_changes(
            &profile,
            &before,
            |_, _| Ok(()),
            || anyhow::bail!("read failed")
        )
        .is_err()
    );
}

#[test]
fn missing_and_keep_current_do_not_call_policy_config() {
    let p = Profile {
        id: "p".into(),
        name: "test".into(),
        icon: String::new(),
        include_in_switcher: true,
        hotkey: None,
        output: Target::KeepCurrent,
        input: Target::Endpoint {
            endpoint_id: "absent".into(),
            last_known_name: "mic".into(),
        },
    };
    let report = apply_changes(
        &p,
        &Default::default(),
        |_, _| panic!("unexpected write"),
        || Ok(Default::default()),
    )
    .unwrap();
    assert_eq!(
        report.plan,
        [Decision::Keep, Decision::Unavailable(Availability::Missing)]
    );
}
