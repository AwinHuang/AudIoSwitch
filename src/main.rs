#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#[cfg(windows)]
use audioswitch::{i18n, msg};

#[cfg(windows)]
mod diagnostics;
#[cfg(windows)]
mod platform;
#[cfg(windows)]
mod system;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod worker;

#[cfg(windows)]
fn main() {
    i18n::activate("auto");
    if let Err(error) = run() {
        platform::message(&msg!("startup.error", error = format!("{error:#}")));
    }
}

#[cfg(windows)]
fn run() -> anyhow::Result<()> {
    use gpui::{App, AppContext, Bounds, WindowBounds, WindowOptions, px, size};
    let Some(_instance) = platform::Instance::acquire()? else {
        return Ok(());
    };
    let exe = std::env::current_exe()?;
    let Some((store, config, recovered)) = system::load(exe.parent().unwrap())? else {
        return Ok(());
    };
    i18n::activate(&config.general.language);
    let hidden =
        !recovered && config.general.start_minimized && std::env::args_os().any(|a| a == "--login");
    gpui_platform::application().run(move |cx: &mut App| {
        gpui_base::init(cx);
        let bounds = Bounds::centered(Some(platform::display()), size(px(960.), px(760.)), cx);
        let opening = cx.open_window(
            WindowOptions {
                show: !hidden,
                focus: !hidden,
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(640.), px(480.))),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("AudIoSwitch");
                let app =
                    cx.new(|cx| ui::Desktop::new(store, config, recovered, hidden, window, cx));
                cx.new(|cx| gpui_base::Root::new(app, window, cx))
            },
        );
        cx.spawn(async move |cx| {
            if let Err(error) = opening.await {
                platform::message(&msg!("startup.error", error = format!("{error:#}")));
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("{}", audioswitch::i18n::Locale::En.text("startup.windows"));
}
