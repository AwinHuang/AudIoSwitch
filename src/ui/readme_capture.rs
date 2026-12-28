//! Capture the running GPUI windows locally. Review target/readme before publishing.
use super::*;
use audioswitch::config::Theme;
use image::{
    Delay, Frame, RgbaImage,
    codecs::gif::{GifEncoder, Repeat},
};
use raw_window_handle::RawWindowHandle;
use std::{cell::Cell, fs, path::Path, rc::Rc};
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::{GetClientRect, WindowFromPoint},
};

fn client(window: &Window) -> (HWND, RECT) {
    let RawWindowHandle::Win32(raw) = raw_window_handle::HasWindowHandle::window_handle(window)
        .unwrap()
        .as_raw()
    else {
        unreachable!()
    };
    let hwnd = HWND(raw.hwnd.get() as _);
    let mut origin = POINT::default();
    let mut area = RECT::default();
    unsafe {
        GetClientRect(hwnd, &mut area).unwrap();
        ClientToScreen(hwnd, &mut origin).ok().unwrap();
    }
    area.left = origin.x;
    area.top = origin.y;
    area.right += origin.x;
    area.bottom += origin.y;
    (hwnd, area)
}

// The OSD and Switcher have different sizes. Keep the same viewport for the GIF.
// Refuse a capture if another window covers the demo.
fn capture(area: RECT, main: HWND, popup: HWND) -> RgbaImage {
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    assert!(w > 0 && h > 0);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    unsafe {
        for y in (area.top + 4..area.bottom).step_by(16) {
            for x in (area.left + 4..area.right).step_by(16) {
                let hit = WindowFromPoint(POINT { x, y });
                assert!(hit == main || hit == popup, "Demo window obscured");
            }
        }
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(dc, bitmap.into());
        let result = BitBlt(dc, 0, 0, w, h, Some(screen), area.left, area.top, SRCCOPY);
        let _ = SelectObject(dc, old);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let lines = GetDIBits(
            dc,
            bitmap,
            0,
            h as u32,
            Some(pixels.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        let _ = ReleaseDC(None, screen);
        result.unwrap();
        assert_eq!(lines, h);
    }
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    RgbaImage::from_raw(w as u32, h as u32, pixels).unwrap()
}

fn examples(app: &mut Desktop, lang: i18n::Locale) {
    use i18n::Locale::*;
    let [work, meeting, game, movie, speakers, mic] = match lang {
        En => [
            "Work",
            "Meeting",
            "Gaming",
            "Movies",
            "Desk speakers",
            "USB mic",
        ],
        ZhTw => ["工作", "會議", "遊戲", "電影", "桌面喇叭", "USB 麥克風"],
        Ja => ["仕事", "会議", "ゲーム", "映画", "スピーカー", "USB マイク"],
        De => [
            "Arbeit",
            "Besprechung",
            "Spiel",
            "Film",
            "Lautsprecher",
            "USB-Mikrofon",
        ],
        Fr => [
            "Travail",
            "Réunion",
            "Jeu",
            "Film",
            "Enceintes",
            "Micro USB",
        ],
        Es => [
            "Trabajo",
            "Reunión",
            "Juego",
            "Película",
            "Altavoces",
            "Micrófono USB",
        ],
    };
    app.config.profiles.clear();
    app.config.general.recent.clear();
    app.snapshot = Default::default();
    for (id, name, output, input) in [
        ("work", work, speakers, mic),
        ("meeting", meeting, "G733", "Yeti X"),
        ("game", game, "G733", "G733"),
        ("movie", movie, "LG OLED", ""),
    ] {
        let mut device = |i: usize, label: &str| {
            if label.is_empty() {
                return Target::KeepCurrent;
            }
            let side = &mut app.snapshot[i];
            let endpoint_id = format!("example-{i}-{label}");
            if side.device(&endpoint_id).is_none() {
                side.devices.push(Device {
                    id: endpoint_id.clone(),
                    name: label.into(),
                    description: String::new(),
                    state: Availability::Active,
                });
            }
            if id == "work" {
                side.console = Some(endpoint_id.clone());
                side.multimedia = side.console.clone();
            }
            Target::Endpoint {
                endpoint_id,
                last_known_name: label.into(),
            }
        };
        app.config.profiles.push(Profile {
            id: id.into(),
            name: name.into(),
            icon: id.into(),
            include_in_switcher: true,
            hotkey: None,
            output: device(0, output),
            input: device(1, input),
        });
    }
    app.config.general.selected_profile = Some("work".into());
    app.confirmed = true;
    app.startup_warning = None;
}

fn save_gif(dir: &Path, frames: Vec<RgbaImage>) {
    assert_eq!(frames.len(), 6);
    let mut gif =
        GifEncoder::new_with_speed(fs::File::create(dir.join("switcher.gif")).unwrap(), 5);
    gif.set_repeat(Repeat::Infinite).unwrap();
    for (frame, ms) in frames.into_iter().zip([1900, 1300, 1900, 1300, 1300, 1900]) {
        gif.encode_frame(Frame::from_parts(
            frame,
            0,
            0,
            Delay::from_numer_denom_ms(ms, 1),
        ))
        .unwrap();
    }
}

#[test]
#[ignore = "Run alone on a visible Windows desktop. Writes screenshots under target/readme."]
fn capture_localized_readmes() {
    let dir = tempfile::tempdir().unwrap();
    let (store, mut config) = Store::load(dir.path()).unwrap();
    config.appearance.theme = Theme::Light;
    config.appearance.osd_duration_ms = 3000;
    config.notifications.profile_mismatch = false;
    config.notifications.device_unavailable = false;
    let done = Rc::new(Cell::new(false));
    let finished = done.clone();
    gpui_platform::application().run(move |cx| {
        gpui_base::init(cx);
        let bounds = Bounds::centered(None, size(px(1210.), px(704.)), cx);
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("AudIoSwitch");
                window.activate_window();
                let view = cx.new(|cx| Desktop::new(store, config, true, false, window, cx));
                let handle = window.window_handle();
                let app = view.clone();
                let (tx, rx) = std::sync::mpsc::channel();
                app.update(cx, |app, _| {
                    app.worker.tx.send(Command::Stop).unwrap();
                    app.worker.tx = tx;
                    app.generation = 1;
                });
                cx.spawn(async move |cx| {
                    for lang in i18n::LANGUAGES {
                        let output = Path::new("target/readme").join(lang.tag());
                        fs::create_dir_all(&output).unwrap();
                        let mut frames = Vec::new();
                        let mut viewport = RECT::default();
                        for step in 0..=11 {
                            cx.background_executor()
                                .timer(Duration::from_millis(420))
                                .await;
                            handle
                                .update(cx, |_, window, cx| {
                                    app.update(cx, |app, cx| {
                                        let (main, rect) = client(window);
                                        if matches!(step, 4..=9 | 11) {
                                            let (popup, area) = app
                                                .popup
                                                .expect("Keep the Switcher focused")
                                                .update(cx, |_, w, _| client(w))
                                                .unwrap();
                                            if step == 4 {
                                                viewport = area;
                                            }
                                            let frame = capture(viewport, main, popup);
                                            if step == 4 {
                                                frame
                                                    .save(output.join("switcher-light.png"))
                                                    .unwrap();
                                            }
                                            if step == 11 {
                                                frame
                                                    .save(output.join("switcher-dark.png"))
                                                    .unwrap();
                                            } else {
                                                frames.push(frame);
                                            }
                                        }
                                        match step {
                                            0 => {
                                                i18n::activate(lang.tag());
                                                app.config.general.language = lang.tag().into();
                                                app.config.appearance.theme = Theme::Light;
                                                theme::sync(&app.config.appearance, cx);
                                                examples(app, lang);
                                                window.activate_window();
                                            }
                                            1 => {
                                                capture(rect, main, main)
                                                    .save(output.join("profiles.png"))
                                                    .unwrap();
                                                app.begin_edit(
                                                    app.config.profiles[1].clone(),
                                                    window,
                                                    cx,
                                                );
                                            }
                                            2 => {
                                                capture(rect, main, main)
                                                    .save(output.join("editor.png"))
                                                    .unwrap();
                                                app.close_editor();
                                            }
                                            3 | 6 | 10 => {
                                                app.key(Key::Next(step == 6), cx);
                                                app.key(Key::Show, cx);
                                            }
                                            4 | 7 => app.key(Key::Next(step == 7), cx),
                                            5 | 8 => {
                                                app.key(Key::Confirm, cx);
                                                let Command::Select(generation, Some(p)) =
                                                    rx.try_recv().unwrap()
                                                else {
                                                    panic!()
                                                };
                                                assert_eq!(
                                                    p.id,
                                                    if step == 5 { "game" } else { "work" }
                                                );
                                                let mut snapshot = app.snapshot.clone();
                                                for (side, target) in
                                                    snapshot.iter_mut().zip(p.targets())
                                                {
                                                    side.console =
                                                        Some(target.id().unwrap().into());
                                                    side.multimedia = side.console.clone();
                                                }
                                                app.update_audio(
                                                    Update {
                                                        generation,
                                                        snapshot: Ok(snapshot),
                                                        errors: [None, None],
                                                        applied: true,
                                                        plan: Some(p.plan(&app.snapshot)),
                                                        elapsed: Duration::ZERO,
                                                    },
                                                    cx,
                                                );
                                            }
                                            9 => {
                                                app.dismiss(cx);
                                                app.config.appearance.theme = Theme::Dark;
                                                theme::sync(&app.config.appearance, cx);
                                            }
                                            _ => app.key(Key::Cancel, cx),
                                        }
                                        cx.notify();
                                    })
                                })
                                .unwrap();
                        }
                        cx.background_executor()
                            .spawn(async move { save_gif(&output, frames) })
                            .await;
                        println!("Captured {}", lang.tag());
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
                .timer(Duration::from_secs(120))
                .await;
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    assert!(done.get());
}
