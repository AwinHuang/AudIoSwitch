use super::*;

#[test]
#[ignore = "Times real GPUI OSD windows using a Keep Current profile"]
fn gpui_osd_timing_and_exception() -> anyhow::Result<()> {
    let _instance = platform::Instance::acquire()?.expect("close AudIoSwitch first");
    let dir = tempfile::tempdir()?;
    let (store, mut config) = Store::load(dir.path())?;
    config.profiles.push(Profile {
        name: "OSD 測試".into(),
        id: "safe".into(),
        icon: "meeting".into(),
        hotkey: None,
        output: Target::KeepCurrent,
        input: Target::KeepCurrent,
        include_in_switcher: true,
    });
    let done = Rc::new(Cell::new(false));
    let finished = done.clone();
    gpui_platform::application().run(move |cx:&mut App| {
        gpui_base::init(cx);
        let opening=cx.open_window(WindowOptions::default(),move |window,cx| {
            window.set_window_title("AudIoSwitch · OSD test");
            let view=cx.new(|cx| Desktop::new(store,config,false,false,window,cx));
            let app=view.clone();
            cx.spawn(async move |cx| {
                for ms in [500,500,500,1000,1000,1000] {
                    let start=Instant::now();
                    app.update(cx,|app,_|{
                        app.config.appearance.osd_duration_ms=ms;
                        app.select("safe");
                    });
                    let mut shown=None;
                    loop {
                        cx.background_executor().timer(Duration::from_millis(10)).await;
                        let visible=app.update(cx,|app,_|app.popup.is_some());
                        assert!(start.elapsed()<Duration::from_secs(3));
                        if visible && shown.is_none() {
                            shown=Some(start.elapsed());
                        }
                        if !visible && let Some(open)=shown {
                            let elapsed=start.elapsed()-open;
                            println!("OSD {ms}ms · request to handle {open:?} · visible handle {elapsed:?}");
                            assert!(elapsed.abs_diff(Duration::from_millis(ms)) < Duration::from_millis(150));
                            break;
                        }
                    }
                }
                app.update(cx,|app,cx|{
                    app.config.appearance.show_osd=false;
                    app.update_audio(Update{
                        generation:app.generation, snapshot:Err("模擬讀取失敗".into()),
                        errors:[None,None],applied:true,plan:None,elapsed:Duration::ZERO
                    },cx);
                });
                cx.background_executor().timer(Duration::from_millis(300)).await;
                app.update(cx,|app,cx|{
                    assert!(!app.confirmed && app.popup.is_some());
                    assert_eq!(app.state().0,"無法確認");
                    assert_eq!(app.config.selected().unwrap().id,"safe");
                    finished.set(true);
                    cx.quit();
                });
            }).detach();
            cx.new(|cx|gpui_base::Root::new(view,window,cx))
        });
        cx.spawn(async move |cx|{
            opening.await.unwrap();
            cx.background_executor().timer(Duration::from_secs(20)).await;
            cx.update(|cx|cx.quit());
        }).detach();
    });
    assert!(done.get());
    Ok(())
}
