use super::*;
use audioswitch::config::{Animation, Appearance, Theme};
use std::cell::Cell;
use windows::Win32::{
    Graphics::Gdi::*,
    UI::{Accessibility::*, WindowsAndMessaging::*},
};

#[derive(Clone, Copy)]
enum Palette {
    Light,
    Dark,
    Contrast {
        bg: u32,
        fg: u32,
        accent: u32,
        on_accent: u32,
    },
}
thread_local! {
    static PALETTE:Cell<Palette>=const{Cell::new(Palette::Light)};
    static TRANSPARENT:Cell<bool>=const{Cell::new(false)};
    static ANIMATE:Cell<bool>=const{Cell::new(false)};
}
pub(super) fn dark() -> bool {
    matches!(PALETTE.get(), Palette::Dark)
}
pub(super) fn glass() -> bool {
    TRANSPARENT.get()
}

pub(super) fn contrast() -> bool {
    matches!(PALETTE.get(), Palette::Contrast { .. })
}

pub(super) fn animate() -> bool {
    ANIMATE.get()
}
pub(super) fn color(value: u32) -> gpui::Rgba {
    gpui::rgb(match PALETTE.get() {
        Palette::Light => value,
        Palette::Dark => match value {
            WHITE => 0x20292f,
            PAPER => 0x151d22,
            MIST | 0xd4e3e7 => 0x344650,
            INK => 0xf3f6f7,
            MUTED => 0xb4c7d0,
            TEAL | 0x00554e => 0x76ded0,
            WARN => 0xffc374,
            RED => 0xff9f98,
            _ => value,
        },
        Palette::Contrast { bg, fg, accent, .. } => match value {
            WHITE | PAPER | MIST | 0xd4e3e7 => bg,
            TEAL | 0x00554e => accent,
            _ => fg,
        },
    })
}
pub(super) fn on_accent() -> gpui::Rgba {
    match PALETTE.get() {
        Palette::Contrast { on_accent, .. } => gpui::rgb(on_accent),
        _ => color(WHITE),
    }
}

pub(super) fn sync(prefs: &Appearance, cx: &mut gpui::App) {
    let mut contrast = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    let mut motion = windows::core::BOOL(0);
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            Some((&raw mut contrast).cast()),
            Default::default(),
        );
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut motion).cast()),
            Default::default(),
        );
    }
    let system_color = |index| {
        let c = unsafe { GetSysColor(index) };
        (c & 255) << 16 | (c & 0xff00) | (c >> 16) & 255
    };
    let high = contrast.dwFlags.contains(HCF_HIGHCONTRASTON);
    TRANSPARENT.set(
        !high
            && windows_registry::CURRENT_USER
                .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
                .and_then(|k| k.get_u32("EnableTransparency"))
                .is_ok_and(|v| v != 0),
    );
    let dark = match prefs.theme {
        Theme::System => windows_registry::CURRENT_USER
            .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .and_then(|k| k.get_u32("AppsUseLightTheme"))
            .is_ok_and(|v| v == 0),
        Theme::Dark => true,
        Theme::Light => false,
    };
    PALETTE.set(if high {
        Palette::Contrast {
            bg: system_color(COLOR_WINDOW),
            fg: system_color(COLOR_WINDOWTEXT),
            accent: system_color(COLOR_HIGHLIGHT),
            on_accent: system_color(COLOR_HIGHLIGHTTEXT),
        }
    } else if dark {
        Palette::Dark
    } else {
        Palette::Light
    });
    ANIMATE.set(!high && motion.as_bool() && prefs.animation != Animation::Reduced);
    let theme = gpui_base::Theme::global_mut(cx);
    theme.appearance = if dark {
        gpui_base::ThemeAppearance::Dark
    } else {
        gpui_base::ThemeAppearance::Light
    };
    let mut colors = if dark {
        gpui_base::ColorTokens::dark()
    } else {
        gpui_base::ColorTokens::light()
    };
    colors.background = color(WHITE).into();
    colors.foreground = color(INK).into();
    colors.muted_foreground = color(MUTED).into();
    colors.surface = colors.background;
    colors.surface_foreground = colors.foreground;
    theme.tokens.colors = colors;
    cx.refresh_windows();
}
