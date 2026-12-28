use super::{Command, mpsc};
use audioswitch::msg;
use windows::{
    Win32::System::Services::*,
    core::{Owned, w},
};

pub(super) struct Monitor {
    registration: PSC_NOTIFICATION_REGISTRATION,
    _service: Owned<SC_HANDLE>,
    _sender: Box<mpsc::Sender<Command>>,
}

unsafe extern "system" fn changed(_: u32, context: *const std::ffi::c_void) {
    // The boxed sender stays at a stable address until unsubscribe has drained callbacks.
    let sender = unsafe { &*context.cast::<mpsc::Sender<Command>>() };
    let _ = sender.send(Command::Resume);
}

impl Monitor {
    pub(super) fn subscribe(sender: mpsc::Sender<Command>) -> anyhow::Result<Self> {
        let sender = Box::new(sender);
        let mut registration = PSC_NOTIFICATION_REGISTRATION::default();
        unsafe {
            let manager = Owned::new(OpenSCManagerW(None, None, SC_MANAGER_CONNECT)?);
            let service = Owned::new(OpenServiceW(
                *manager,
                w!("Audiosrv"),
                SERVICE_QUERY_STATUS,
            )?);
            let code = SubscribeServiceChangeNotifications(
                *service,
                SC_EVENT_STATUS_CHANGE,
                Some(changed),
                Some(std::ptr::from_ref(&*sender).cast()),
                &mut registration,
            );
            anyhow::ensure!(code == 0, msg!("audio.monitor", error = code));
            Ok(Self {
                registration,
                _service: service,
                _sender: sender,
            })
        }
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        unsafe { UnsubscribeServiceChangeNotifications(self.registration) }
    }
}

#[test]
#[ignore = "Subscribes to Windows Audio service status without changing it"]
fn windows_service_subscription() {
    let (tx, rx) = mpsc::channel();
    let monitor = Monitor::subscribe(tx).unwrap();
    unsafe {
        changed(
            SERVICE_NOTIFY_RUNNING.0,
            std::ptr::from_ref(&*monitor._sender).cast(),
        )
    }
    assert!(matches!(rx.try_recv(), Ok(Command::Resume)));
    drop(monitor);
}
