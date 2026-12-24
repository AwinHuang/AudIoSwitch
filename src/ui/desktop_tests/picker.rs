use super::*;

#[test]
#[ignore = "Opens an isolated GPUI editor on an interactive desktop"]
fn gpui_device_picker() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let (store, mut config) = Store::load(dir.path())?;
    config.general.minimize_to_tray = false;
    let done = Rc::new(Cell::new(false));
    let finished = done.clone();
    gpui_platform::application().run(move |cx: &mut App| {
        gpui_base::init(cx);
        let bounds = Bounds::centered(None, size(px(640.), px(480.)), cx);
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("AudIoSwitch · Picker test");
                let app = cx.new(|cx| Desktop::new(store, config, false, false, window, cx));
                let handle = window.window_handle();
                let view = app.clone();
                cx.spawn(async move |cx| {
                    for step in 0..5 {
                        cx.background_executor()
                            .timer(Duration::from_millis(300))
                            .await;
                        handle
                            .update(cx, |_, window, cx| {
                                view.update(cx, |app, cx| {
                                    if step == 0 {
                                        app.new_profile(window, cx);
                                        cx.notify();
                                        return;
                                    }
                                    for (i, id) in ["speaker", "mic"].iter().enumerate() {
                                        app.snapshot[i].devices = vec![Device {
                                            id: id.to_string(),
                                            name: "同名裝置".into(),
                                            description: String::new(),
                                            state: Availability::Active,
                                        }];
                                    }
                                    match step {
                                        1 => {
                                            app.editor.as_mut().unwrap().input =
                                                Target::KeepCurrent;
                                            app.open_picker(0, window, cx);
                                        }
                                        2 => {
                                            app.pick(0, Some("mic"), cx);
                                            assert_eq!(app.picking, Some(0));
                                            app.pick(0, Some("speaker"), cx);
                                            assert!(app.picking.is_none());
                                            let draft = app.editor.as_ref().unwrap();
                                            assert_eq!(draft.output.id(), Some("speaker"));
                                            assert_eq!(draft.input, Target::KeepCurrent);
                                            app.open_picker(1, window, cx);
                                        }
                                        3 => {
                                            app.pick(1, Some("speaker"), cx);
                                            assert_eq!(app.picking, Some(1));
                                            app.pick(1, Some("mic"), cx);
                                            assert!(app.picking.is_none());
                                            app.open_picker(0, window, cx);
                                        }
                                        _ => {
                                            window.dispatch_action(
                                                Box::new(gpui_base::actions::Cancel),
                                                cx,
                                            );
                                            let draft = app.editor.as_ref().unwrap();
                                            assert_eq!(draft.output.id(), Some("speaker"));
                                            assert_eq!(draft.input.id(), Some("mic"));
                                            assert!(app.config.profiles.is_empty());
                                            assert_eq!(app.generation, 0);
                                        }
                                    }
                                });
                            })
                            .unwrap();
                    }
                    cx.background_executor()
                        .timer(Duration::from_millis(100))
                        .await;
                    view.update(cx, |app, cx| {
                        assert!(app.picking.is_none());
                        let draft = app.editor.as_ref().unwrap();
                        assert_eq!(draft.output.id(), Some("speaker"));
                        assert_eq!(draft.input.id(), Some("mic"));
                        assert!(!app.store.path.exists());
                        finished.set(true);
                        cx.quit();
                    });
                })
                .detach();
                cx.new(|cx| gpui_base::Root::new(app, window, cx))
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
    Ok(())
}
