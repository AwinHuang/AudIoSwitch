use super::*;
use audioswitch::config::Icon;
use gpui::AppContext;
use std::{cell::Cell, rc::Rc};

#[test]
#[ignore = "Select an image in the Windows dialog on an interactive desktop"]
fn gpui_profile_image_picker() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let (store, mut config) = Store::load(dir.path())?;
    let profile = Profile {
        id: "test".into(),
        name: "自訂情境".into(),
        icon: "work".into(),
        include_in_switcher: true,
        hotkey: None,
        output: Target::KeepCurrent,
        input: Target::KeepCurrent,
    };
    config.profiles.push(profile.clone());
    let done = Rc::new(Cell::new(false));
    let finished = done.clone();
    gpui_platform::application().run(move |cx| {
        gpui_base::init(cx);
        let bounds = Bounds::centered(None, size(px(960.), px(700.)), cx);
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("AudIoSwitch · Profile image test");
                let view = cx.new(|cx| Desktop::new(store, config, false, false, window, cx));
                let app = view.clone();
                let handle = window.window_handle();
                cx.spawn(async move |cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(350))
                        .await;
                    handle
                        .update(cx, |_, window, cx| {
                            app.update(cx, |app, cx| {
                                app.begin_edit(profile.clone(), window, cx);
                                let icon = Icon::import(std::path::Path::new(
                                    "assets/scenarios/music.png",
                                ))
                                .unwrap();
                                app.stage_profile_image(icon);
                                app.close_editor();
                                assert!(app.draft_image.is_none());
                                assert!(!app.store.path.parent().unwrap().join("icons").exists());
                                app.begin_edit(profile, window, cx);
                                app.import_profile_image(cx);
                            })
                        })
                        .unwrap();
                    while app.update(cx, |app, _| app.profile_import.is_some()) {
                        cx.background_executor()
                            .timer(Duration::from_millis(50))
                            .await;
                    }
                    for step in 0..4 {
                        cx.background_executor()
                            .timer(Duration::from_millis(750))
                            .await;
                        handle
                            .update(cx, |_, window, cx| {
                                app.update(cx, |app, cx| match step {
                                    0 => {
                                        assert!(app.draft_image.is_some(), "{:?}", app.key_error);
                                        assert_eq!(app.config.profiles[0].icon, "work");
                                        assert!(
                                            !app.store
                                                .path
                                                .parent()
                                                .unwrap()
                                                .join("icons")
                                                .exists()
                                        );
                                        app.save_profile(cx).unwrap();
                                        cx.notify();
                                    }
                                    1 => {
                                        let p = &app.config.profiles[0];
                                        assert!(p.icon.starts_with("icons/"));
                                        assert!(app.artwork(&p.icon).custom.is_some());
                                        assert_eq!(
                                            Store::existing(app.store.path.clone())
                                                .unwrap()
                                                .1
                                                .profiles[0]
                                                .icon,
                                            p.icon
                                        );
                                        app.key(Key::Next(false), cx);
                                        app.key(Key::Show, cx);
                                    }
                                    2 => {
                                        assert!(app.popup.is_some());
                                        app.key(Key::Cancel, cx);
                                        app.begin_edit(app.config.profiles[0].clone(), window, cx);
                                        app.select_scenario("monitor", cx);
                                        app.save_profile(cx).unwrap();
                                        cx.notify();
                                    }
                                    _ => {
                                        assert_eq!(app.config.profiles[0].icon, "monitor");
                                        assert!(app.config.icon_paths().is_empty());
                                        assert_eq!(app.generation, 0);
                                        finished.set(true);
                                        cx.quit();
                                    }
                                })
                            })
                            .unwrap();
                    }
                })
                .detach();
                cx.new(|cx| gpui_base::Root::new(view, window, cx))
            },
        );
        cx.spawn(async move |cx| {
            opening.await.unwrap();
            cx.background_executor()
                .timer(Duration::from_secs(60))
                .await;
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    assert!(done.get());
    Ok(())
}
