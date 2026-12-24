use super::*;
use audioswitch::config::{Backup, Icon};
use std::fs;

#[test]
#[ignore = "Uses a real GPUI event loop with isolated storage and no audio writes"]
fn gpui_restore_and_device_management() -> anyhow::Result<()> {
    let _instance = platform::Instance::acquire()?.expect("close AudIoSwitch first");
    let dir = tempfile::tempdir()?;
    let (mut store, mut config) = Store::load(dir.path())?;
    store.save(&config)?;
    let previous = fs::read(&store.path)?;
    let src = tempfile::tempdir()?;
    let (source, mut incoming) = Store::load(src.path())?;
    let png = src.path().join("sample.png");
    image::RgbaImage::from_pixel(16, 16, image::Rgba([48, 188, 140, 255])).save(&png)?;
    incoming.set_device_icon("missing", source.install_icon(&Icon::import(&png)?)?)?;
    incoming.profiles.push(Profile {
        name: "測試還原".into(),
        id: "x".into(),
        icon: "unknown".into(),
        hotkey: None,
        output: Target::Endpoint {
            endpoint_id: "missing".into(),
            last_known_name: "離線測試".into(),
        },
        input: Target::KeepCurrent,
        include_in_switcher: true,
    });
    incoming.select("x");
    let path = src.path().join("settings.zip");
    source.export_zip(&incoming, &path)?;
    let backup = Backup::open(&path)?;
    drop(src);
    config.general.debug_logging = true;
    let complete = Rc::new(Cell::new(false));
    let finished = complete.clone();
    gpui_platform::application().run(move |cx: &mut App| {
        gpui_base::init(cx);
        let opening = cx.open_window(WindowOptions::default(), move |window, cx| {
            window.set_window_title("AudIoSwitch · ZIP test");
            let app = cx.new(|cx| Desktop::new(store, config, false, false, window, cx));
            let handle = window.window_handle();
            let view = app.clone();
            let mut preview = Some(backup);
            cx.spawn(async move |cx| {
                for step in 0..6 {
                    cx.background_executor()
                        .timer(Duration::from_millis(350))
                        .await;
                    handle
                        .update(cx, |_, window, cx| {
                            view.update(cx, |app, cx| {
                                match step {
                                    0 => {
                                        assert!(app.confirmed && !app.busy);
                                        app.open_settings(window, cx);
                                    }
                                    1 => {
                                        assert_eq!(app.generation, 0);
                                        let restored = preview
                                            .take()
                                            .unwrap()
                                            .restore(&mut app.store, &app.config)
                                            .unwrap();
                                        app.activate_config(restored, false, cx);
                                        assert!(!app.busy && !app.settings);
                                    }
                                    2 => {
                                        assert!(app.confirmed && !app.busy);
                                        assert_eq!(app.images.len(), 1);
                                        assert_eq!(app.state().0, "裝置不可用");
                                        assert_eq!(
                                            app.config.missing_devices(&app.snapshot).len(),
                                            1
                                        );
                                        app.managing = true;
                                        app.remapping = Some("missing".into());
                                    }
                                    3 => {
                                        app.managing = false;
                                        app.key(Key::Next(false), cx);
                                        app.key(Key::Show, cx);
                                    }
                                    4 => {
                                        assert!(app.popup.is_some());
                                        app.key(Key::Cancel, cx);
                                        app.key(Key::Confirm, cx);
                                    }
                                    _ => {
                                        assert_eq!(app.generation, 1);
                                        assert!(app.popup.is_none() && !app.busy);
                                        assert_eq!(app.config.general.recent, ["x"]);
                                        finished.set(true);
                                        cx.quit();
                                    }
                                }
                                cx.notify();
                            })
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
    let (store, saved) = Store::load(dir.path())?;
    assert_eq!(saved.selected().unwrap().id, "x");
    assert_eq!(fs::read(store.path.with_extension("toml.bak"))?, previous);
    Ok(())
}
