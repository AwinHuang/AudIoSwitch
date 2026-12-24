use super::*;
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::WindowsAndMessaging::{IsWindowVisible, PostMessageW, SC_MINIMIZE, WM_SYSCOMMAND},
};

#[test]
#[ignore = "Requires an interactive Windows desktop with Explorer"]
fn gpui_minimize_settings_to_tray_and_restore_draft() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let (store, mut config) = Store::load(dir.path())?;
    // The close button exits, but minimizing must still leave the app running.
    config.general.minimize_to_tray = false;
    let done = Rc::new(Cell::new(false));
    let finished = done.clone();
    gpui_platform::application().run(move |cx: &mut App| {
        gpui_base::init(cx);
        let opening = cx.open_window(WindowOptions::default(), move |window, cx| {
            window.set_window_title("AudIoSwitch · Tray test");
            let app = cx.new(|cx| Desktop::new(store, config, false, false, window, cx));
            let view = app.clone();
            let handle = window.window_handle();
            cx.spawn(async move |cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(300))
                    .await;
                let hwnd = handle
                    .update(cx, |_, window, cx| {
                        view.update(cx, |app, cx| {
                            app.open_settings(window, cx);
                            app.close_to_tray = true;
                            let tray = app.tray.as_ref().unwrap();
                            assert!(tray.visible);
                            tray.hwnd
                        })
                    })
                    .unwrap();
                assert!(unsafe { IsWindowVisible(hwnd) }.as_bool());
                unsafe {
                    PostMessageW(
                        Some(hwnd),
                        WM_SYSCOMMAND,
                        WPARAM(SC_MINIMIZE as usize),
                        LPARAM(0),
                    )
                    .unwrap();
                }
                for visible in [false, true] {
                    let start = Instant::now();
                    loop {
                        cx.background_executor()
                            .timer(Duration::from_millis(50))
                            .await;
                        if unsafe { IsWindowVisible(hwnd) }.as_bool() == visible {
                            break;
                        }
                        assert!(
                            start.elapsed() < Duration::from_secs(3),
                            "expected visible={visible}"
                        );
                    }
                    view.update(cx, |app, _| {
                        let tray = app.tray.as_ref().unwrap();
                        assert!(
                            app.settings
                                && app.close_to_tray
                                && !app.config.general.minimize_to_tray
                        );
                        assert!(tray.visible);
                        if visible {
                            assert!(!tray.is_minimized());
                        } else {
                            crate::tray::check_tray_icon(hwnd).unwrap();
                            tray.sender().try_send(Action::Restore).unwrap();
                        }
                    });
                }
                finished.set(true);
                cx.update(|cx| cx.quit());
            })
            .detach();
            cx.new(|cx| gpui_base::Root::new(app, window, cx))
        });
        cx.spawn(async move |cx| {
            opening.await.unwrap();
            cx.background_executor()
                .timer(Duration::from_secs(10))
                .await;
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    assert!(done.get());
    Ok(())
}
