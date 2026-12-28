use super::*;
use std::{cell::Cell, rc::Rc};

#[test]
#[ignore = "Run alone on an interactive Windows desktop. Uses isolated settings and Keep Current."]
fn gpui_language_switch() {
    let dir = tempfile::tempdir().unwrap();
    let (store, mut config) = Store::load(dir.path()).unwrap();
    config.notifications.profile_mismatch = false;
    config.notifications.device_unavailable = false;
    for id in ["work", "meeting", "game", "movie"] {
        config.profiles.push(Profile {
            name: format!("Profile {id}"),
            id: id.into(),
            icon: id.into(),
            hotkey: None,
            include_in_switcher: true,
            output: Target::KeepCurrent,
            input: Target::KeepCurrent,
        });
    }
    config.select("work");
    let done = Rc::new(Cell::new(false));
    let finished = done.clone();
    gpui_platform::application().run(move |cx| {
        gpui_base::init(cx);
        let bounds = Bounds::centered(None, size(px(640.), px(480.)), cx);
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("AudIoSwitch · Language test");
                let view = cx.new(|cx| Desktop::new(store, config, true, false, window, cx));
                let handle = window.window_handle();
                let app = view.clone();
                cx.spawn(async move |cx| {
                    for tag in i18n::LANGUAGES.map(|l| l.tag()).into_iter().chain(["auto"]) {
                        cx.background_executor()
                            .timer(Duration::from_millis(400))
                            .await;
                        handle
                            .update(cx, |_, window, cx| {
                                app.update(cx, |app, cx| {
                                    let previous = i18n::current();
                                    if tag == "en" {
                                        app.search.update(cx, |s, cx| {
                                            s.set_value("Profile {id}", window, cx)
                                        });
                                        app.open_settings(window, cx);
                                        app.prefs.general.language = tag.into();
                                        assert!(app.unsaved_preferences(cx));
                                        app.cancel_settings();
                                        assert_eq!(i18n::current(), previous);
                                        assert!(!app.store.path.exists());
                                        app.open_settings(window, cx);
                                        assert_eq!(app.prefs.general.language, "auto");
                                        app.prefs.general.language = tag.into();
                                        app.global_input
                                            .update(cx, |s, cx| s.set_value("Invalid", window, cx));
                                        assert!(app.save_settings(cx).is_err());
                                        assert_eq!(i18n::current(), previous);
                                        app.global_input
                                            .update(cx, |s, cx| s.set_value("", window, cx));
                                        let original = app.store.path.clone();
                                        app.store.path =
                                            original.with_file_name("missing").join("test.toml");
                                        assert!(app.save_settings(cx).is_err());
                                        app.store.path = original;
                                        assert_eq!(app.config.general.language, "auto");
                                        assert_eq!(i18n::current(), previous);
                                        app.key(Key::Next(false), cx);
                                        app.key(Key::Show, cx);
                                    }
                                    app.open_settings(window, cx);
                                    app.prefs.general.language = tag.into();
                                    cx.notify();
                                })
                            })
                            .unwrap();
                        cx.background_executor()
                            .timer(Duration::from_millis(350))
                            .await;
                        app.update(cx, |app, cx| {
                            let recent = app.config.general.recent.clone();
                            app.save_settings(cx).unwrap();
                            assert_eq!(i18n::current(), i18n::resolve_preference(tag));
                            assert_eq!(app.generation, 0);
                            assert_eq!(app.config.general.recent, recent);
                            assert_eq!(app.config.selected().unwrap().name, "Profile work");
                            assert_eq!(app.search.read(cx).value().as_ref(), "Profile {id}");
                            assert_eq!(
                                Store::load(app.store.path.parent().unwrap())
                                    .unwrap()
                                    .1
                                    .general
                                    .language,
                                tag
                            );
                            let Overlay::Switcher {
                                cards, selected, ..
                            } = app.popup.unwrap().read(cx).unwrap()
                            else {
                                panic!()
                            };
                            assert_eq!(*selected, 1);
                            assert_eq!(cards[3].devices[1].0, tr("profile.keep"));
                            assert_eq!(cards[0].badge, Some((tr("status.applied"), TEAL)));
                        });
                    }
                    app.update(cx, |app, cx| {
                        app.key(Key::Cancel, cx);
                        assert_eq!(app.generation, 0);
                        let mut other = app.config.clone();
                        other.general.language = "de".into();
                        app.activate_config(other, false, cx);
                        assert_eq!(i18n::current(), i18n::Locale::De);
                        assert!(!app.busy);
                        finished.set(true);
                        cx.quit();
                    });
                })
                .detach();
                cx.new(|cx| gpui_base::Root::new(view, window, cx))
            },
        );
        cx.spawn(async move |cx| {
            opening.await.unwrap();
            cx.background_executor()
                .timer(Duration::from_secs(20))
                .await;
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    assert!(done.get());
}

#[test]
#[ignore = "Run alone on an interactive Windows desktop. Captures apply requests in a test channel."]
fn gpui_first_switch_in_six_languages() {
    use audioswitch::config::Theme;
    let dir = tempfile::tempdir().unwrap();
    let (store, mut config) = Store::load(dir.path()).unwrap();
    config.appearance.show_osd = false;
    let done = Rc::new(Cell::new(false));
    let finished = done.clone();
    gpui_platform::application().run(move |cx| {
        gpui_base::init(cx);
        let bounds = Bounds::centered(None, size(px(960.), px(760.)), cx);
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("AudIoSwitch · Simulated profiles");
                let view = cx.new(|cx| Desktop::new(store, config, true, false, window, cx));
                let handle = window.window_handle();
                let app = view.clone();
                let (tx, commands) = std::sync::mpsc::channel();
                view.update(cx, |app, _| {
                    // Disconnect the real worker before creating any test profile.
                    app.worker.tx.send(Command::Stop).unwrap();
                    app.worker.tx = tx;
                    app.generation = 1; // Ignore any initial read still in flight.
                    for (i, ids) in [["speakers", "headset"], ["usb", "mic"]]
                        .into_iter()
                        .enumerate()
                    {
                        let side = &mut app.snapshot[i];
                        for id in ids {
                            side.devices.push(Device {
                                id: id.into(),
                                name: id.into(),
                                description: String::new(),
                                state: Availability::Active,
                            });
                        }
                        side.console = Some(ids[0].into());
                        side.multimedia = side.console.clone();
                    }
                    app.confirmed = true;
                });
                cx.spawn(async move |cx| {
                    for (lang, [work, meeting]) in i18n::LANGUAGES.into_iter().zip([
                        ["Work", "Meeting"],
                        ["工作", "會議"],
                        ["仕事", "会議"],
                        ["Arbeit", "Besprechung"],
                        ["Travail", "Réunion"],
                        ["Trabajo", "Reunión"],
                    ]) {
                        for step in 0..6 {
                            cx.background_executor()
                                .timer(Duration::from_millis(160))
                                .await;
                            handle
                                .update(cx, |_, window, cx| {
                                    app.update(cx, |app, cx| {
                                        match step {
                                            0 => {
                                                app.config.profiles.clear();
                                                app.config.general.selected_profile = None;
                                                app.config.general.recent.clear();
                                                app.open_settings(window, cx);
                                                app.prefs.general.language = lang.tag().into();
                                                app.prefs.appearance.theme = if matches!(
                                                    lang,
                                                    i18n::Locale::En
                                                        | i18n::Locale::Ja
                                                        | i18n::Locale::Fr
                                                ) {
                                                    Theme::Light
                                                } else {
                                                    Theme::Dark
                                                };
                                                app.save_settings(cx).unwrap();
                                                assert_eq!(i18n::current(), lang);
                                                app.new_profile(window, cx);
                                                app.name_input.update(cx, |s, cx| {
                                                    s.set_value(work, window, cx)
                                                });
                                            }
                                            1 => {
                                                app.save_profile(cx).unwrap();
                                                let copy = app.config.profiles[0]
                                                    .duplicate("meeting".into());
                                                app.begin_edit(copy, window, cx);
                                                app.name_input.update(cx, |s, cx| {
                                                    s.set_value(meeting, window, cx)
                                                });
                                                app.open_picker(0, window, cx);
                                            }
                                            2 => {
                                                app.pick(0, Some("headset"), cx);
                                                app.open_picker(1, window, cx);
                                            }
                                            3 => {
                                                app.pick(1, Some("mic"), cx);
                                                app.save_profile(cx).unwrap();
                                                app.key(Key::Next(false), cx);
                                                app.key(Key::Cancel, cx);
                                                assert!(app.config.selected().is_none());
                                            }
                                            _ => {
                                                let (index, name, ids) = if step == 4 {
                                                    (1, meeting, ["headset", "mic"])
                                                } else {
                                                    (0, work, ["speakers", "usb"])
                                                };
                                                app.select(&app.config.profiles[index].id.clone());
                                                let Command::Select(generation, Some(profile)) =
                                                    commands.try_recv().unwrap()
                                                else {
                                                    panic!()
                                                };
                                                assert_eq!(profile.name, name);
                                                assert_eq!(
                                                    profile.targets().map(|t| t.id().unwrap()),
                                                    ids
                                                );
                                                let mut snapshot = app.snapshot.clone();
                                                for (side, id) in snapshot.iter_mut().zip(ids) {
                                                    side.console = Some(id.into());
                                                    side.multimedia = side.console.clone();
                                                }
                                                app.update_audio(
                                                    Update {
                                                        generation,
                                                        snapshot: Ok(snapshot),
                                                        errors: [None, None],
                                                        applied: true,
                                                        plan: Some(profile.plan(&app.snapshot)),
                                                        elapsed: Duration::ZERO,
                                                    },
                                                    cx,
                                                );
                                                assert_eq!(
                                                    app.state().0,
                                                    lang.text("status.applied")
                                                );
                                            }
                                        }
                                        assert!(commands.try_recv().is_err());
                                        cx.notify();
                                    })
                                })
                                .unwrap();
                        }
                    }
                    finished.set(true);
                    cx.update(|cx| cx.quit());
                })
                .detach();
                cx.new(|cx| gpui_base::Root::new(view, window, cx))
            },
        );
        cx.spawn(async move |cx| {
            opening.await.unwrap();
            cx.background_executor()
                .timer(Duration::from_secs(20))
                .await;
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    assert!(done.get());
}
