use super::*;

fn demo_profiles(app: &mut Desktop) {
    app.snapshot = Default::default();
    for (key, name, out, input) in [
        ("work", "工作", "桌面喇叭", "USB Mic"),
        ("meeting", "會議", "G733", "Yeti X"),
        ("game", "遊戲", "G733", "G733 Mic"),
        ("movie", "電影", "LG OLED", ""),
    ] {
        let mut target = |i: usize, label: &str| {
            if label.is_empty() {
                return Target::KeepCurrent;
            }
            let id = format!("demo-{i}-{label}");
            let side = &mut app.snapshot[i];
            if side.device(&id).is_none() {
                side.devices.push(Device {
                    id: id.clone(),
                    name: label.into(),
                    description: String::new(),
                    state: Availability::Active,
                });
            }
            if key == "work" {
                side.console = Some(id.clone());
                side.multimedia = Some(id.clone());
            }
            Target::Endpoint {
                endpoint_id: id,
                last_known_name: label.into(),
            }
        };
        app.config.profiles.push(Profile {
            id: key.into(),
            name: name.into(),
            icon: key.into(),
            include_in_switcher: true,
            hotkey: None,
            output: target(0, out),
            input: target(1, input),
        });
    }
    app.config.general.selected_profile = Some("work".into());
    app.confirmed = true;
}

#[test]
#[ignore = "Opens a native switcher with simulated devices on an interactive desktop"]
fn gpui_card_preview() {
    use gpui::AppContext;
    use std::{cell::Cell, rc::Rc};
    let dir = tempfile::tempdir().unwrap();
    let (store, mut config) = Store::load(dir.path()).unwrap();
    config.appearance.theme = audioswitch::config::Theme::Light;
    config.notifications.profile_mismatch = false;
    config.notifications.device_unavailable = false;
    let done = Rc::new(Cell::new(false));
    let finished = done.clone();
    gpui_platform::application().run(move |cx| {
        gpui_base::init(cx);
        let bounds = Bounds::centered(None, size(px(860.), px(710.)), cx);
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("AudIoSwitch · Card test");
                window.activate_window();
                let view = cx.new(|cx| Desktop::new(store, config, false, false, window, cx));
                let app = view.clone();
                cx.spawn(async move |cx| {
                    for step in 0..6 {
                        cx.background_executor()
                            .timer(Duration::from_millis(if step == 0 { 400 } else { 900 }))
                            .await;
                        app.update(cx, |app, cx| match step {
                            0 => {
                                demo_profiles(app);
                                cx.notify();
                            }
                            1 => {
                                app.key(Key::Next(false), cx);
                                app.key(Key::Show, cx);
                            }
                            2 => {
                                let popup = app.popup.unwrap();
                                let Overlay::Switcher {
                                    cards, selected, ..
                                } = popup.read(cx).unwrap()
                                else {
                                    panic!()
                                };
                                assert_eq!(*selected, 1);
                                assert_eq!(cards[0].badge, Some(("已套用", TEAL)));
                                assert_eq!(cards[1].devices[1].0, "Yeti X");
                                assert_eq!(cards[3].devices[1].0, "維持原狀");
                                app.key(Key::Move(1), cx);
                                app.config.appearance.theme = audioswitch::config::Theme::Dark;
                                theme::sync(&app.config.appearance, cx);
                                let mut snapshot = app.snapshot.clone();
                                snapshot[0].console = None;
                                snapshot[1].devices[2].state = Availability::Unplugged;
                                app.update_audio(
                                    Update {
                                        generation: 0,
                                        snapshot: Ok(snapshot),
                                        errors: [None, None],
                                        applied: false,
                                        plan: None,
                                        elapsed: Duration::ZERO,
                                    },
                                    cx,
                                );
                            }
                            3 => {
                                let Overlay::Switcher {
                                    cards, selected, ..
                                } = app.popup.unwrap().read(cx).unwrap()
                                else {
                                    panic!()
                                };
                                assert_eq!(*selected, 2);
                                assert_eq!(cards[0].badge, Some(("有差異", WARN)));
                                assert_eq!(cards[2].devices[1], ("未插入 · G733 Mic".into(), RED));
                                app.config.profiles[3].name =
                                    "電影院 · 客廳的超長裝置名稱測試".into();
                                app.config.profiles[0].output = Target::Endpoint {
                                    endpoint_id: "demo-missing".into(),
                                    last_known_name: String::new(),
                                };
                                app.update_audio(
                                    Update {
                                        generation: 0,
                                        snapshot: Ok(app.snapshot.clone()),
                                        errors: [None, None],
                                        applied: false,
                                        plan: None,
                                        elapsed: Duration::ZERO,
                                    },
                                    cx,
                                );
                            }
                            4 => {
                                let Overlay::Switcher { cards, .. } =
                                    app.popup.unwrap().read(cx).unwrap()
                                else {
                                    panic!()
                                };
                                assert_eq!(cards[0].badge, Some(("不可用", RED)));
                                assert_eq!(cards[0].devices[0].0, "離線 · 未命名裝置");
                                app.confirmed = false;
                                app.error = Some("讀取失敗".into());
                                assert_eq!(
                                    app.preview_cards(app.preview.as_ref().unwrap())[0].badge,
                                    Some(("無法確認", MUTED))
                                );
                                app.key(Key::Cancel, cx);
                                app.key(Key::Confirm, cx);
                            }
                            _ => {
                                assert!(app.popup.is_none());
                                assert_eq!(app.generation, 0);
                                assert_eq!(app.config.selected().unwrap().id, "work");
                                finished.set(true);
                                cx.quit();
                            }
                        });
                    }
                })
                .detach();
                cx.new(|cx| gpui_base::Root::new(view, window, cx))
            },
        );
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
}
