//! Real GPUI frames, isolated TOML and Keep Current on both sides.
//! Run this test alone because it starts and stops the Windows event loop.
use super::*;
use gpui::{App, AppContext};
use std::{cell::Cell, rc::Rc};
mod picker;
mod restore;
mod timing;
mod tray;

#[test]
#[ignore = "Requires an interactive Windows desktop and no running AudIoSwitch"]
fn gpui_profile_settings_and_preview() {
    let _instance = platform::Instance::acquire()
        .unwrap()
        .expect("close AudIoSwitch first");
    let dir = tempfile::tempdir().unwrap();
    let (store, mut config) = Store::load(dir.path()).unwrap();
    for n in 0..4 {
        config.profiles.push(Profile {
            id: n.to_string(),
            name: format!("測試 {n}"),
            icon: "monitor".into(),
            include_in_switcher: true,
            hotkey: None,
            output: Target::KeepCurrent,
            input: Target::KeepCurrent,
        });
    }
    let complete = Rc::new(Cell::new(false));
    let finished = complete.clone();
    gpui_platform::application().run(move |cx: &mut App| {
        gpui_base::init(cx);
        let opening = cx.open_window(WindowOptions::default(), move |window, cx| {
            window.set_window_title("AudIoSwitch · GPUI test");
            let app = cx.new(|cx| Desktop::new(store, config, false, false, window, cx));
            let handle = window.window_handle();
            let view = app.clone();
            cx.spawn(async move |cx| {
                for step in 0..9 {
                    cx.background_executor()
                        .timer(Duration::from_millis(250))
                        .await;
                    handle
                        .update(cx, |_, window, cx| {
                            view.update(cx, |app, cx| {
                                match step {
                                    0 => {
                                        let info = app.diagnostic_summary();
                                        assert!(info.contains("尚未選擇"));
                                        assert!(info.contains(env!("CARGO_PKG_VERSION")));
                                        assert!(!info.contains("build 未知"));
                                        for side in &app.snapshot {
                                            assert!(
                                                side.devices.iter().all(|d| !info.contains(&d.id))
                                            );
                                        }
                                        let copy = app.config.profiles[0].duplicate("copy".into());
                                        app.begin_edit(copy, window, cx);
                                        app.picking = Some(0);
                                    }
                                    1 => {
                                        app.save_profile(cx).unwrap();
                                        app.open_settings(window, cx);
                                    }
                                    2 => {
                                        app.prefs.appearance.theme =
                                            audioswitch::config::Theme::Dark;
                                        app.prefs.appearance.animation =
                                            audioswitch::config::Animation::Reduced;
                                        app.prefs.general.debug_logging = true;
                                        app.save_settings(cx).unwrap();
                                    }
                                    3 => {
                                        assert!(app.config.selected().is_none());
                                        assert_eq!(app.generation, 0);
                                        app.key(Key::Next(false), cx);
                                        app.key(Key::Show, cx);
                                    }
                                    4 => {
                                        assert!(app.popup.is_some());
                                        println!(
                                            "{} · 首次預覽至 GPUI frame callback {:?}",
                                            system::version(),
                                            app.frame_time
                                        );
                                        app.key(Key::Vertical(true), cx);
                                        assert_eq!(app.preview.as_ref().unwrap().id(), "3");
                                    }
                                    5 => {
                                        app.key(Key::Cancel, cx);
                                        app.key(Key::Confirm, cx);
                                        assert_eq!(app.generation, 0);
                                        app.select("copy");
                                    }
                                    6 => {
                                        assert!(app.confirmed && !app.busy);
                                        assert_eq!(app.state().0, "已套用");
                                        assert!(app.popup.is_some());
                                        let error = Update {
                                            generation: app.generation,
                                            snapshot: Ok(app.snapshot.clone()),
                                            errors: [Some("測試失敗".into()), None],
                                            applied: true,
                                            plan: None,
                                            elapsed: Duration::ZERO,
                                        };
                                        app.update_audio(error, cx);
                                        assert!(app.error.is_some());
                                        assert!(app.diagnostic_summary().contains("套用錯誤"));
                                        let refresh = Update {
                                            generation: app.generation,
                                            snapshot: Ok(app.snapshot.clone()),
                                            errors: [None, None],
                                            applied: false,
                                            plan: None,
                                            elapsed: Duration::ZERO,
                                        };
                                        app.update_audio(refresh, cx);
                                        assert!(app.error.is_none());
                                    }
                                    7 => {
                                        let stale = Update {
                                            generation: 0,
                                            snapshot: Err("過期".into()),
                                            errors: [None, None],
                                            applied: true,
                                            plan: None,
                                            elapsed: Duration::ZERO,
                                        };
                                        app.update_audio(stale, cx);
                                        assert!(app.confirmed && app.error.is_none());
                                        app.dismiss(cx);
                                        app.config.appearance.show_osd = false;
                                        app.select("copy");
                                    }
                                    _ => {
                                        assert!(app.confirmed && !app.busy && app.popup.is_none());
                                        finished.set(true);
                                        cx.quit();
                                    }
                                }
                                cx.notify();
                            });
                        })
                        .unwrap();
                }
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
    assert!(complete.get());
    let (store, saved) = Store::load(dir.path()).unwrap();
    assert_eq!(saved.selected().unwrap().id, "copy");
    assert_eq!(saved.profiles.len(), 5);
    assert_eq!(saved.appearance.theme, audioswitch::config::Theme::Dark);
    assert!(
        std::fs::read_to_string(store.path.with_extension("log"))
            .unwrap()
            .contains("Apply")
    );
}
