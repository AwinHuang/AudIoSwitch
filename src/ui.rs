use crate::{
    platform::{self, DirectKey, Hotkey, Key},
    tray::{Action, Tray},
    worker::{Command, Update, Worker},
};
use audioswitch::{
    config::{Config, Store},
    profile::*,
};
use audioswitch::{i18n, i18n::tr, msg};
use gpui::Entity;
use gpui::{
    Bounds, ClipboardItem, Context, Div, FocusHandle, FontWeight, SharedString, Stateful, Window,
    WindowBounds, WindowHandle, WindowKind, WindowOptions, div, prelude::*, px, size,
};
use gpui_base::input::{Input, InputState};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

#[cfg(test)]
mod desktop_tests;
mod devices;
mod management;
mod overlay;
use overlay::Overlay;
mod settings;
mod storage;
mod theme;
use crate::{diagnostics, system};
use gpui::AnimationExt;
use theme::color;

const INK: u32 = 0x182c37;
const MUTED: u32 = 0x526874;
const TEAL: u32 = 0x006c64;
const WARN: u32 = 0x9a4900;
const RED: u32 = 0xa13229;
const MIST: u32 = 0xe7eff1;
const PAPER: u32 = 0xf5f8f9;
const WHITE: u32 = 0xffffff;
const DATA_FONT: &str = "Consolas";

fn row() -> Div {
    div().flex().items_center().gap_2()
}
fn column() -> Div {
    div().flex().flex_col().gap_2()
}
fn text(label: impl IntoElement, color: u32) -> Div {
    div().text_color(theme::color(color)).child(label)
}
fn data_text(label: impl IntoElement, color: u32) -> Div {
    text(label, color).font_family(DATA_FONT)
}

fn data_spans(label: String, spans: &[std::ops::Range<usize>]) -> gpui::StyledText {
    gpui::StyledText::new(label)
        // GPUI applies font overrides to complete runs, so split at both boundaries.
        .with_highlights(spans.iter().map(|r| (r.clone(), Default::default())))
        .with_font_family_overrides(spans.iter().map(|r| (r.clone(), DATA_FONT.into())))
}

fn inline_data(prefix: &str, value: &str, suffix: &str) -> gpui::StyledText {
    let label = format!("{prefix}{value}{suffix}");
    let range = prefix.len()..prefix.len() + value.len();
    if range.is_empty() {
        return gpui::StyledText::new(label);
    }
    data_spans(label, std::slice::from_ref(&range))
}

// Notifications and validation errors can include a Windows path or a shortcut.
fn message_text(message: &str, tint: u32) -> Div {
    if message.contains(":\\") || message.contains("\\\\") {
        return data_text(message.to_owned(), tint);
    }
    let mut keys = Vec::new();
    let mut start = 0;
    let separator = |c: char| !c.is_ascii_alphanumeric() && c != '+';
    for part in message.split_inclusive(separator) {
        let token = part.trim_end_matches(separator);
        if matches!(
            token.split('+').next(),
            Some("Ctrl" | "Alt" | "Shift" | "Esc")
        ) {
            keys.push(start..start + token.len());
        }
        start += part.len();
    }
    text(data_spans(message.to_owned(), &keys), tint)
}

fn symbol(data: &'static [u8], tint: u32, width: f32) -> gpui::Svg {
    gpui::svg()
        .data(data)
        .size(px(width))
        .flex_none()
        .text_color(color(tint))
}

fn panel(view: Div) -> Div {
    view.rounded(px(16.))
        .bg(color(WHITE))
        .when(theme::contrast(), |v| v.border_1().border_color(color(INK)))
        .when(!theme::contrast(), |v| {
            v.shadow(vec![
                gpui::BoxShadow::new(px(0.), px(3.), gpui::rgba(0x182c3710).into())
                    .blur_radius(px(10.)),
            ])
        })
}

fn button(id: impl Into<SharedString>, label: impl IntoElement, primary: bool) -> Stateful<Div> {
    div()
        .id(id.into())
        .tab_index(0)
        .focus(|s| s.border_2().border_color(color(INK)))
        .px_3()
        .py(px(6.))
        .rounded(px(10.))
        .border_2()
        .border_color(gpui::transparent_black())
        .when(theme::contrast(), |s| s.border_color(color(INK)))
        .cursor_pointer()
        .flex_none()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .bg(color(if primary { TEAL } else { MIST }))
        .text_color(if primary {
            theme::on_accent()
        } else {
            color(INK)
        })
        .hover(move |style| style.bg(color(if primary { 0x00554e } else { 0xd4e3e7 })))
        .child(label)
}
fn should_notify(
    previous: Option<Status>,
    s: Status,
    external: bool,
    n: &audioswitch::config::Notifications,
) -> bool {
    if !external || previous.is_none() || previous == Some(s) {
        return false;
    }
    match s {
        Status::OutOfSync => n.profile_mismatch,
        Status::Unavailable => n.device_unavailable,
        _ => false,
    }
}
fn side_result(decision: Decision, failed: bool) -> &'static str {
    if failed {
        return tr("status.failed");
    }
    match decision {
        Decision::Keep => tr("profile.keep"),
        Decision::Matched => tr("status.applied"),
        Decision::Change => tr("status.different"),
        Decision::Unavailable(_) => tr("status.unavailable"),
    }
}

fn target_text(target: &Target, side: &Side) -> String {
    let mut name = target.name(side);
    if name.trim().is_empty() || target.id() == Some(name.as_str()) {
        name = tr("device.unnamed").into();
    }
    match side.compare(target) {
        Decision::Unavailable(state) => format!(
            "{} · {name}",
            match state {
                Availability::Disabled => tr("status.disabled"),
                Availability::Unplugged => tr("status.unplugged"),
                _ => tr("status.offline"),
            }
        ),
        _ => name,
    }
}

// The preview owns one round. Enter, a click and modifier release can all
// arrive for that round, but only the first terminal event consumes it.
fn advance(preview: &mut Option<Preview>, key: Key, config: &Config) -> Option<String> {
    match key {
        Key::Next(reverse) => {
            if let Some(p) = preview {
                p.step(if reverse { -1 } else { 1 });
            } else {
                *preview = Preview::start(
                    &config.profiles,
                    config.general.selected_profile.as_deref(),
                    &config.general.recent,
                    config.hotkeys.order,
                    reverse,
                );
            }
        }
        Key::Move(step) => {
            if let Some(p) = preview {
                p.step(step);
            }
        }
        Key::Cancel => *preview = None,
        Key::Confirm => return preview.take().map(|p| p.id().to_owned()),
        Key::Show | Key::Vertical(_) => {}
    }
    None
}

enum AudioIssue {
    Stopped,
    Read(String),
    Apply([Option<String>; 2]),
}

impl From<&str> for AudioIssue {
    fn from(reason: &str) -> Self {
        Self::Read(reason.into())
    }
}

impl AudioIssue {
    fn message(&self) -> String {
        match self {
            Self::Stopped => tr("audio.worker").into(),
            Self::Read(reason) => msg!("audio.read", error = reason),
            Self::Apply(errors) => errors
                .iter()
                .zip(["device.output", "device.input"])
                .filter_map(|(e, key)| e.as_ref().map(|reason| format!("{} · {reason}", tr(key))))
                .collect::<Vec<_>>()
                .join("  "),
        }
    }
}

pub struct Desktop {
    managing: bool,
    remapping: Option<String>,
    images: HashMap<String, std::sync::Arc<gpui::Image>>,
    draft_image: Option<(audioswitch::config::Icon, std::sync::Arc<gpui::Image>)>,
    profile_import: Option<gpui::Task<()>>,
    image_revision: u64,
    notice: Option<String>,
    input_locale: i18n::Locale,
    prefs: Config,
    search: Entity<InputState>,
    picking: Option<usize>,
    picker_focus: FocusHandle,
    picker_details: bool,
    full_id: Option<String>,
    last_difference: Option<Status>,
    toast: Option<windows::UI::Notifications::ToastNotification>,
    startup_warning: Option<String>,
    diagnostics_error: Option<String>,
    store: Store,
    config: Config,
    worker: Worker,
    generation: u64,
    snapshot: Snapshot,
    confirmed: bool,
    busy: bool,
    error: Option<AudioIssue>,
    save_error: Option<String>,
    key_error: Option<String>,
    key_tx: async_channel::Sender<Key>,
    hotkey: Option<Hotkey>,
    direct_keys: HashMap<String, DirectKey>,
    tray: Option<Tray>,
    settings: bool,
    close_to_tray: bool,
    global_input: Entity<InputState>,
    name_input: Entity<InputState>,
    direct_input: Entity<InputState>,
    recording: Option<settings::Shortcut>,
    record_focus: FocusHandle,
    preview: Option<Preview>,
    popup: Option<WindowHandle<Overlay>>,
    previous: Option<platform::Foreground>,
    focus: FocusHandle,
    session: u64,
    editor: Option<Profile>,
    show_roles: bool,
    frame_time: Option<Duration>,
}

impl Desktop {
    pub fn new(
        store: Store,
        config: Config,
        recovered: bool,
        hidden: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (tx, actions) = async_channel::unbounded();
        let tray = Tray::attach(window, tx)
            .map_err(|err| platform::message(&msg!("tray.create", error = err)))
            .ok();
        // GPUI hides windows asynchronously on drop. Deliver deactivation to
        // AccessKit while the UI thread's COM apartment and TLS are still live.
        cx.on_app_quit(|app, _| {
            if let Some(tray) = &app.tray {
                tray.hide();
            }
            std::future::ready(())
        })
        .detach();
        let main = window.window_handle();
        cx.spawn(async move |this, cx| {
            while let Ok(action) = actions.recv().await {
                if main
                    .update(cx, |_, window, cx| {
                        let _ = this.update(cx, |app, cx| app.action(action, window, cx));
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        cx.observe_window_activation(window, |app, window, cx| {
            if !window.is_window_active() && app.recording.take().is_some() {
                cx.notify();
            }
        })
        .detach();
        let this = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            let hidden = this
                .update(cx, |app, cx| {
                    if app.config.general.minimize_to_tray
                        && let Some(tray) = &app.tray
                        && tray.visible
                    {
                        tray.hide();
                        app.recording = None;
                        app.key(Key::Cancel, cx);
                        true
                    } else {
                        false
                    }
                })
                .unwrap_or(false);
            if !hidden {
                cx.quit();
            }
            !hidden
        });
        if hidden {
            if let Some(t) = &tray
                && t.visible
            {
                t.hide();
            } else {
                window.activate_window();
            }
        }
        theme::sync(&config.appearance, cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(tr("device.filter")));
        cx.subscribe(&search, |_, _, _: &gpui_base::input::InputEvent, cx| {
            cx.notify()
        })
        .detach();
        let busy = !recovered && config.selected().is_some();
        let (worker, updates) = Worker::start(
            if recovered {
                None
            } else {
                config.selected().cloned()
            },
            config.general.retry_startup_devices,
        );
        cx.spawn(async move |this, cx| {
            while let Ok(update) = updates.recv().await {
                if this
                    .update(cx, |app, cx| app.update_audio(update, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        let (key_tx, keys) = async_channel::unbounded();
        cx.spawn(async move |this, cx| {
            while let Ok(key) = keys.recv().await {
                if this.update(cx, |app, cx| app.key(key, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        let mut app = Self {
            managing: false,
            remapping: None,
            images: HashMap::new(),
            draft_image: None,
            profile_import: None,
            image_revision: 0,
            notice: None,
            input_locale: i18n::current(),
            prefs: config.clone(),
            search,
            picking: None,
            picker_focus: cx.focus_handle(),
            picker_details: false,
            full_id: None,
            last_difference: None,
            toast: None,
            startup_warning: None,
            diagnostics_error: None,
            store,
            config,
            worker,
            generation: 0,
            snapshot: Default::default(),
            confirmed: false,
            busy,
            error: None,
            save_error: None,
            key_error: None,
            key_tx,
            hotkey: None,
            direct_keys: HashMap::new(),
            tray,
            settings: false,
            close_to_tray: true,
            global_input: cx
                .new(|cx| InputState::new(window, cx).placeholder(tr("shortcut.example"))),
            name_input: cx
                .new(|cx| InputState::new(window, cx).placeholder(tr("profile.placeholder"))),
            direct_input: cx
                .new(|cx| InputState::new(window, cx).placeholder(tr("shortcut.optional"))),
            recording: None,
            record_focus: cx.focus_handle(),
            preview: None,
            popup: None,
            previous: None,
            focus: cx.focus_handle(),
            session: 0,
            editor: None,
            show_roles: false,
            frame_time: None,
        };
        app.check_startup();
        app.load_images(cx);
        app.register_shortcuts();
        app.update_tray();
        app
    }
    fn update_tray(&mut self) {
        if let Some(tray) = &mut self.tray {
            tray.update(&self.config, &self.snapshot, self.confirmed);
        }
    }
    fn save(&mut self) {
        self.update_tray();
        self.save_error = self
            .store
            .save(&self.config)
            .err()
            .map(|e| msg!("config.save_error", error = format!("{e:#}")));
    }
    fn request(&mut self, profile: Option<Profile>) {
        self.generation += 1;
        self.last_difference = None;
        self.busy = profile.is_some();
        self.error = None;
        if self
            .worker
            .tx
            .send(Command::Select(self.generation, profile.map(Box::new)))
            .is_err()
        {
            self.busy = false;
            self.error = Some(AudioIssue::Stopped);
        }
    }
    fn select(&mut self, id: &str) {
        if let Some(p) = self.config.select(id) {
            self.request(Some(p));
            self.save();
        }
    }
    fn update_audio(&mut self, result: Update, cx: &mut Context<Self>) {
        if result.generation != self.generation {
            return;
        }
        self.busy = false;
        if self.config.general.debug_logging {
            self.diagnostics_error =
                diagnostics::log(&self.store.path, &result, self.config.selected())
                    .err()
                    .map(|e| e.to_string());
        }
        let previously_confirmed = self.confirmed;
        match result.snapshot {
            Ok(snapshot) => {
                self.snapshot = snapshot;
                self.confirmed = true;
                self.error = (result.applied && result.errors.iter().any(Option::is_some))
                    .then(|| AudioIssue::Apply(result.errors.clone()));
                let mut changed = false;
                for p in &mut self.config.profiles {
                    changed |= p.update_names(&self.snapshot);
                }
                if let Some(p) = &mut self.editor {
                    p.update_names(&self.snapshot);
                }
                if changed {
                    self.save();
                }
                let current = status(self.config.selected(), &self.snapshot);
                let previous = self.last_difference.replace(current);
                if should_notify(
                    previous,
                    current,
                    previously_confirmed && !result.applied,
                    &self.config.notifications,
                ) && let Some(tray) = &self.tray
                {
                    match system::toast(current == Status::Unavailable, tray.sender()) {
                        Ok(notification) => self.toast = Some(notification),
                        Err(e) => self.key_error = Some(msg!("toast.error", error = e)),
                    }
                }
            }
            Err(e) => {
                self.confirmed = false;
                self.error = Some(AudioIssue::Read(e));
            }
        }
        self.update_tray();
        self.refresh_preview_images(cx);
        if result.applied && self.generation > 0 && self.preview.is_none() {
            let (label, color) = if self.confirmed && self.error.is_some() {
                (tr("status.apply_failed"), RED)
            } else {
                self.state()
            };
            if color == TEAL && !self.config.appearance.show_osd {
                cx.notify();
                return;
            }
            let name = self
                .config
                .selected()
                .map(|p| p.name.clone())
                .unwrap_or_default();
            let details = if self.confirmed {
                self.summary(&result.errors)
            } else {
                self.error
                    .as_ref()
                    .map(AudioIssue::message)
                    .unwrap_or_default()
            };
            self.overlay(
                Overlay::Osd {
                    title: format!("{name}   ·   {label}"),
                    details,
                    color,
                    icon: self.artwork(self.config.selected().map_or("", |p| &p.icon)),
                },
                cx,
            );
        }
        cx.notify();
    }

    fn summary(&self, errors: &[Option<String>; 2]) -> String {
        self.config
            .selected()
            .map(|p| {
                p.targets()
                    .iter()
                    .enumerate()
                    .map(|(i, t)| {
                        let side = &self.snapshot[i];
                        let label = [tr("device.output"), tr("device.input")][i];
                        let result = side_result(side.compare(t), errors[i].is_some());
                        let detail = if let Some(e) = &errors[i] {
                            e.clone()
                        } else if t.id().is_none() {
                            side.label(side.console.as_deref())
                        } else {
                            target_text(t, side)
                        };
                        format!("{label} · {result}  {detail}")
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default()
    }
    fn state(&self) -> (&'static str, u32) {
        if self.busy {
            return (tr("status.applying"), MUTED);
        }
        if !self.confirmed {
            return (
                if self.error.is_some() {
                    tr("status.unknown")
                } else {
                    tr("status.loading")
                },
                MUTED,
            );
        }

        match status(self.config.selected(), &self.snapshot) {
            Status::Unselected => (tr("status.none"), MUTED),
            Status::Applied => (tr("status.applied"), TEAL),
            Status::OutOfSync => (tr("status.different"), WARN),
            Status::Unavailable => (tr("status.device"), RED),
        }
    }
    fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.session += 1;
        let previous = self.previous.take();
        if let Some(popup) = self.popup.take() {
            cx.defer(move |cx| {
                let _ = popup.update(cx, |_, window, _| {
                    if window.is_window_active()
                        && let Some(previous) = previous
                    {
                        previous.restore();
                    }
                    window.remove_window();
                });
            });
        }
    }
    fn key(&mut self, key: Key, cx: &mut Context<Self>) {
        if self.recording.is_some() {
            if matches!(key, Key::Next(_)) {
                self.key_error = Some(tr("shortcut.busy").into());
                cx.notify();
            }
            return;
        }
        let was_open = self.preview.is_some();
        let confirmed = advance(&mut self.preview, key, &self.config);
        match key {
            Key::Next(_) if !was_open => {
                self.dismiss(cx);
                if self.preview.is_none() {
                    self.key_error = Some(tr("profile.empty").into());
                }
            }
            Key::Show => {
                if self.preview.is_some() {
                    let overlay = self.preview_overlay(cx);
                    self.overlay(overlay, cx);
                }
            }
            Key::Vertical(down) => {
                if let Some(preview) = &mut self.preview {
                    let columns = self
                        .popup
                        .and_then(|popup| popup.read(cx).ok())
                        .and_then(Overlay::columns)
                        .unwrap_or_else(|| {
                            overlay::Grid::for_display(preview.ids.len(), cx).columns
                        });
                    preview.vertical_in(down, columns);
                }
            }
            Key::Cancel | Key::Confirm if was_open => {
                self.dismiss(cx);
                if let Some(id) = confirmed {
                    self.select(&id);
                }
            }
            _ => {}
        }
        if let (Some(popup), Some(preview)) = (self.popup, &self.preview) {
            let _ = popup.update(cx, |view, _, cx| {
                if let Overlay::Switcher { selected, .. } = view {
                    *selected = preview.index;
                    cx.notify();
                }
            });
        }
        cx.notify();
    }
}

impl Desktop {
    fn new_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = windows::core::GUID::new().expect("GUID");
        let index = (1..)
            .find(|i| {
                !self
                    .config
                    .profiles
                    .iter()
                    .any(|p| p.name == msg!("profile.number", number = i))
            })
            .unwrap();
        self.begin_edit(
            Profile {
                id: format!("{id:?}"),
                name: msg!("profile.number", number = index),
                icon: "monitor".into(),
                include_in_switcher: true,
                hotkey: None,
                output: self.snapshot[0].current(),
                input: self.snapshot[1].current(),
            },
            window,
            cx,
        );
    }
    fn editor(&self, draft: &Profile, cx: &mut Context<Self>) -> Div {
        let panel = panel(column())
            .p_4()
            .gap_3()
            .child(self.profile_fields(cx))
            .child(self.device_fields(draft, cx));
        let mut actions = row()
            .flex_wrap()
            .child(
                button("save", tr("common.save"), true).on_click(cx.listener(|app, _, _, cx| {
                    app.key_error = app.save_profile(cx).err().map(|e| format!("{e:#}"));
                    cx.notify();
                })),
            )
            .child(
                button("cancel", tr("common.cancel"), false).on_click(cx.listener(
                    |app, _, _, cx| {
                        app.close_editor();
                        app.key_error = None;
                        cx.notify();
                    },
                )),
            )
            .child(
                button(
                    "include",
                    if draft.include_in_switcher {
                        tr("profile.included")
                    } else {
                        tr("profile.excluded")
                    },
                    false,
                )
                .on_click(cx.listener(|app, _, _, cx| {
                    if let Some(p) = &mut app.editor {
                        p.include_in_switcher = !p.include_in_switcher;
                    }
                    cx.notify();
                })),
            );
        if self.config.profiles.iter().any(|p| p.id == draft.id) {
            actions = actions.child(div().flex_1()).child(
                button("delete", tr("profile.delete"), false)
                    .text_color(color(RED))
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.key(Key::Cancel, cx);
                        if let Some(p) = app.close_editor() {
                            if Some(&p.id) == app.config.general.selected_profile.as_ref() {
                                app.request(None);
                            }
                            app.direct_keys.remove(&p.id);
                            app.key_error = None;
                            app.config.delete(&p.id);
                            app.save();
                        }
                        cx.notify();
                    })),
            );
        }
        panel.child(actions.mt_1())
    }
}

impl Render for Desktop {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.input_locale != i18n::current() {
            self.input_locale = i18n::current();
            for (input, key) in [
                (&self.search, "device.filter"),
                (&self.name_input, "profile.placeholder"),
                (&self.global_input, "shortcut.example"),
                (&self.direct_input, "shortcut.optional"),
            ] {
                input.update(cx, |state, cx| state.set_placeholder(tr(key), window, cx));
            }
        }
        let wide = window.viewport_size().width >= px(824.);
        let mut shell = div()
            .flex()
            .size_full()
            .bg(color(PAPER))
            .text_color(color(INK))
            .font_family("Segoe UI")
            .when(!wide, |s| s.flex_col())
            .track_focus(&self.record_focus)
            .capture_key_down(cx.listener(Self::record_key))
            .on_key_down(|ev, window, cx| {
                if ev.keystroke.key == "tab" {
                    if ev.keystroke.modifiers.shift {
                        window.focus_prev(cx)
                    } else {
                        window.focus_next(cx)
                    }
                    cx.stop_propagation();
                }
            });
        let active = if self.settings {
            2
        } else if self.managing {
            1
        } else {
            0
        };
        let mut nav = div()
            .flex()
            .flex_none()
            .gap_1()
            .bg(color(MIST))
            .when(wide, |v| v.flex_col().w(px(176.)).p_3().pt_6())
            .when(!wide, |v| v.items_center().px_4().py_2())
            .child(
                text("AudIoSwitch", INK)
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(19.))
                    .px_2()
                    .when(wide, |t| t.mb_5()),
            );
        let missing = if self.confirmed {
            self.config.missing_devices(&self.snapshot).len()
        } else {
            0
        };
        let links: [(&str, &[u8]); 3] = [
            (
                tr("nav.profiles"),
                include_bytes!("../assets/tabler/layout-grid.svg"),
            ),
            (
                tr("nav.devices"),
                include_bytes!("../assets/tabler/devices-pc.svg"),
            ),
            (
                tr("nav.settings"),
                include_bytes!("../assets/tabler/adjustments-horizontal.svg"),
            ),
        ];
        for (i, (name, svg)) in links.into_iter().enumerate() {
            if (wide && i == 2) || (!wide && i == 0) {
                nav = nav.child(div().flex_1());
            }
            let current = active == i;
            let tint = if current { TEAL } else { INK };
            nav = nav.child(
                row()
                    .id(("nav", i))
                    .tab_index(0)
                    .cursor_pointer()
                    .rounded(px(10.))
                    .px_3()
                    .py_2()
                    .border_2()
                    .border_color(gpui::transparent_black())
                    .when(current, |b| {
                        b.bg(color(WHITE)).font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!current, |b| b.hover(|s| s.bg(color(WHITE).opacity(0.55))))
                    .when(current && theme::contrast(), |b| b.border_color(color(INK)))
                    .focus(|s| s.border_color(color(TEAL)))
                    .child(symbol(svg, tint, 19.))
                    .child(text(name, tint).font_weight(FontWeight::MEDIUM).text_sm())
                    .when(i == 1 && missing > 0, |b| {
                        b.child(text(missing.to_string(), WARN).text_sm())
                    })
                    .on_click(cx.listener(move |app, _, window, cx| {
                        if current {
                            return;
                        }
                        if i == 2 {
                            app.open_settings(window, cx);
                            return;
                        }
                        if app.settings
                            && app.unsaved_preferences(cx)
                            && system::ask(tr("settings.discard"))
                                != windows::Win32::UI::WindowsAndMessaging::IDYES
                        {
                            return;
                        }
                        app.recording = None;
                        app.settings = false;
                        app.managing = i == 1;
                        app.remapping = None;
                        app.key_error = None;
                        cx.notify();
                    })),
            );
        }
        shell = shell.child(nav);
        shell.child(self.page(window, cx))
    }
}

impl Desktop {
    fn system_panel(&self, cx: &mut Context<Self>) -> Div {
        let selected = self.config.selected();
        let (label, state_color) = self.state();
        let title = selected.map_or(tr("device.defaults"), |p| p.name.as_str());
        let mut header = row()
            .flex_wrap()
            .when_some(selected, |h, p| {
                h.child(self.artwork(&p.icon).image(40., cx))
            })
            .child(
                text(title.to_owned(), INK)
                    .min_w_0()
                    .truncate()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                text(label, state_color)
                    .text_sm()
                    .flex_none()
                    .font_weight(FontWeight::MEDIUM),
            )
            .child(div().flex_1());
        if let Some(p) = selected {
            let id = p.id.clone();
            header = header
                .child(
                    button("reapply", tr("profile.reapply"), true).on_click(cx.listener(
                        move |app, _, _, cx| {
                            app.select(&id);
                            cx.notify();
                        },
                    )),
                )
                .child(
                    button("clear", tr("profile.clear"), false).on_click(cx.listener(
                        |app, _, _, cx| {
                            app.config.general.selected_profile = None;
                            app.request(None);
                            app.save();
                            cx.notify();
                        },
                    )),
                );
        }
        let mut system = panel(column()).px_5().py_3().gap_2().child(header);
        for (i, side) in self.snapshot.iter().enumerate() {
            let actual = side.label(side.console.as_deref());
            let mut info = column().gap_1().min_w_0().flex_1();
            let mut differs = false;
            if let Some(p) = selected {
                let target = p.targets()[i];
                if matches!(
                    side.compare(target),
                    Decision::Change | Decision::Unavailable(_)
                ) {
                    differs = true;
                    info = info.child(data_text(
                        target_text(target, side),
                        if side.compare(target) == Decision::Change {
                            WARN
                        } else {
                            RED
                        },
                    ));
                }
            }
            info = info.child(if self.confirmed {
                if differs {
                    text(inline_data(tr("device.current"), &actual, ""), MUTED).text_sm()
                } else {
                    data_text(actual, INK)
                }
            } else {
                text(tr("status.pending"), MUTED)
            });
            if self.show_roles {
                for (role, id) in [
                    ("eConsole", &side.console),
                    ("eMultimedia", &side.multimedia),
                    ("eCommunications", &side.communications),
                ] {
                    info = info.child(
                        data_text(format!("{role}     {}", side.label(id.as_deref())), MUTED)
                            .text_sm(),
                    );
                }
            }
            system = system.child(
                row()
                    .child(
                        text([tr("device.output"), tr("device.input")][i], MUTED)
                            .w(px(56.))
                            .text_sm(),
                    )
                    .child(self.device_image(i, side.console.as_deref()))
                    .child(info),
            );
        }
        if self.show_roles
            && let Some(elapsed) = self.frame_time
        {
            system = system.child(
                text(
                    format!(
                        "Switcher  ·  GPUI frame callback   {:.1} ms",
                        elapsed.as_secs_f64() * 1000.
                    ),
                    MUTED,
                )
                .text_sm(),
            );
        }
        system
    }

    fn page(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let selected = self.config.selected();
        let content = column().gap_0().flex_1().min_h_0().min_w_0();
        let title = if self.settings {
            tr("nav.settings")
        } else if self.managing {
            tr("nav.devices")
        } else {
            tr("nav.profiles")
        };
        let mut page = column()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .p_5()
            .gap_4()
            .id(if self.settings {
                "settings"
            } else if self.managing {
                "devices"
            } else if self.editor.is_some() {
                "editor"
            } else {
                "profiles"
            })
            .overflow_y_scroll()
            .child(
                row()
                    .flex_wrap()
                    .child(text(title, INK).text_2xl().font_weight(FontWeight::BOLD))
                    .child(div().flex_1())
                    .when(
                        !self.settings && !self.managing && self.editor.is_none(),
                        |r| {
                            r.child(
                                button(
                                    "roles",
                                    if self.show_roles {
                                        tr("device.hide_roles")
                                    } else {
                                        tr("device.show_roles")
                                    },
                                    false,
                                )
                                .on_click(cx.listener(
                                    |app, _, _, cx| {
                                        app.show_roles = !app.show_roles;
                                        cx.notify();
                                    },
                                )),
                            )
                        },
                    )
                    .when(!self.settings, |r| {
                        r.child(
                            row()
                                .id("refresh")
                                .tab_index(0)
                                .cursor_pointer()
                                .px_3()
                                .py_2()
                                .rounded(px(10.))
                                .bg(color(MIST))
                                .hover(|s| s.bg(color(0xd4e3e7)))
                                .focus(|s| s.border_2().border_color(color(TEAL)))
                                .child(symbol(
                                    include_bytes!("../assets/tabler/refresh.svg"),
                                    INK,
                                    16.,
                                ))
                                .child(
                                    text(tr("common.refresh"), INK)
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_sm(),
                                )
                                .on_click(cx.listener(|app, _, _, cx| {
                                    let _ = app.worker.tx.send(Command::Refresh);
                                    app.load_images(cx);
                                })),
                        )
                    }),
            )
            .when(
                !self.settings && !self.managing && self.editor.is_none(),
                |v| v.child(self.system_panel(cx)),
            );
        if let Some(notice) = &self.notice {
            page = page.child(
                row()
                    .child(message_text(notice, TEAL).text_sm().min_w_0().flex_1())
                    .child(
                        button("dismiss-notice", tr("common.close"), false).on_click(cx.listener(
                            |app, _, _, cx| {
                                app.notice = None;
                                cx.notify();
                            },
                        )),
                    ),
            );
        }
        for err in [
            &self.error.as_ref().map(AudioIssue::message),
            &self.save_error,
            &self.key_error,
            &self.startup_warning,
            &self
                .diagnostics_error
                .as_ref()
                .map(|e| msg!("diagnostic.write", error = e)),
        ]
        .into_iter()
        .flatten()
        {
            page = page.child(message_text(err, RED).text_sm());
        }
        if self.tray.as_ref().is_none_or(|t| !t.visible) {
            page = page.child(text(tr("tray.hidden"), RED).text_sm());
        }
        if self.settings {
            return content
                .child(page.child(self.preferences(cx)))
                .child(self.preference_actions(cx));
        }
        if self.managing {
            return content.child(page.child(self.device_management(cx)));
        }
        let mut section = row()
            .flex_wrap()
            .child(
                text(
                    if self.editor.is_some() {
                        tr("profile.title")
                    } else {
                        tr("profile.all")
                    },
                    INK,
                )
                .text_lg()
                .font_weight(FontWeight::SEMIBOLD),
            )
            .when(self.editor.is_none(), |r| {
                r.child(text(self.config.profiles.len().to_string(), MUTED))
            })
            .child(div().flex_1());
        if selected.is_none() && self.editor.is_none() {
            section = section.child(
                button("import", tr("storage.load"), false)
                    .on_click(cx.listener(|app, _, _, cx| app.storage(false, cx))),
            );
        }
        if self.confirmed && self.editor.is_none() {
            section = section.child(
                row()
                    .id("new")
                    .tab_index(0)
                    .cursor_pointer()
                    .px_3()
                    .py_2()
                    .rounded(px(10.))
                    .bg(color(TEAL))
                    .hover(|s| s.bg(color(0x00554e)))
                    .focus(|s| s.border_2().border_color(color(INK)))
                    .child(
                        symbol(include_bytes!("../assets/tabler/plus.svg"), WHITE, 16.)
                            .text_color(theme::on_accent()),
                    )
                    .child(
                        text(tr("profile.new"), WHITE)
                            .text_color(theme::on_accent())
                            .text_sm(),
                    )
                    .on_click(cx.listener(|app, _, window, cx| {
                        app.new_profile(window, cx);
                        cx.notify();
                    })),
            );
        }
        page = page.child(section);
        if let Some(draft) = &self.editor {
            page = page.child(self.editor(draft, cx));
            if let Some(i) = self.picking {
                page = page.child(self.device_picker(i, draft, window, cx));
            }
            return content.child(page);
        } else if self.config.profiles.is_empty() {
            page = page.child(
                panel(column())
                    .p_5()
                    .child(text(tr("profile.first"), INK).font_weight(FontWeight::SEMIBOLD))
                    .child(text(tr("profile.hint"), MUTED).text_sm()),
            );
        }
        let mut profiles = column().gap_2();
        for (i, p) in self.config.profiles.iter().enumerate() {
            let id = p.id.clone();
            let edit = id.clone();
            let by_name = id.clone();
            let destination = id.clone();
            let copy = id.clone();
            let current = selected == Some(p);
            let names = row().children(p.targets().into_iter().enumerate().map(|(i, target)| {
                row()
                    .gap_1()
                    .flex_1()
                    .min_w_0()
                    .child(self.device_image(i, target.id()))
                    .child(
                        data_text(
                            format!(
                                "{} · {}",
                                [tr("device.output"), tr("device.input")][i],
                                target_text(target, &self.snapshot[i])
                            ),
                            MUTED,
                        )
                        .text_sm()
                        .min_w_0()
                        .truncate(),
                    )
            }));
            let name = format!("{}{}", if current { "●  " } else { "" }, p.name);
            let title = match &p.hotkey {
                Some(key) => {
                    let status = if self.direct_keys.contains_key(&p.id) {
                        ""
                    } else {
                        tr("shortcut.inactive")
                    };
                    inline_data(&format!("{name}    ·    "), key, status)
                }
                None => gpui::StyledText::new(name),
            };
            profiles = profiles.child(
                panel(row())
                    .on_drop(cx.listener(move |app, drag: &devices::Drag, _, cx| {
                        let mut next = app.config.clone();
                        if next.reorder(&drag.0, &destination)
                            && let Err(e) = app.commit(next)
                        {
                            app.save_error = Some(format!("{e:#}"));
                        }
                        cx.notify();
                    }))
                    .child(self.drag_handle(p))
                    .py_2()
                    .pr_3()
                    .pl_1()
                    .child(self.artwork(&p.icon).image(46., cx))
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(
                                text(title, if current { TEAL } else { INK })
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .id(format!("edit-name-{i}"))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |app, _, window, cx| {
                                        if let Some(p) = app
                                            .config
                                            .profiles
                                            .iter()
                                            .find(|p| p.id == by_name)
                                            .cloned()
                                        {
                                            app.begin_edit(p, window, cx);
                                        }
                                    })),
                            )
                            .child(names),
                    )
                    .child(
                        button(format!("copy-profile-{i}"), tr("profile.copy"), false).on_click(
                            cx.listener(move |app, _, window, cx| {
                                if let Some(p) = app.config.profiles.iter().find(|p| p.id == copy) {
                                    match windows::core::GUID::new() {
                                        Ok(id) => app.begin_edit(
                                            p.duplicate(format!("{id:?}")),
                                            window,
                                            cx,
                                        ),
                                        Err(e) => app.key_error = Some(e.to_string()),
                                    }
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        button(format!("edit-{i}"), tr("profile.edit"), false).on_click(
                            cx.listener(move |app, _, window, cx| {
                                if let Some(p) =
                                    app.config.profiles.iter().find(|p| p.id == edit).cloned()
                                {
                                    app.begin_edit(p, window, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        button(
                            format!("apply-{i}"),
                            if current {
                                tr("profile.reapply")
                            } else {
                                tr("profile.apply")
                            },
                            !current,
                        )
                        .min_w(px(90.))
                        .flex()
                        .justify_center()
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.select(&id);
                            cx.notify();
                        })),
                    ),
            );
        }
        content
            .child(page.child(profiles))
            .child(self.quick_switch(cx))
    }

    fn quick_switch(&self, cx: &mut Context<Self>) -> Div {
        let shortcut = match &self.config.hotkeys.switch_profile {
            Some(s) if self.hotkey.is_some() => inline_data("", s, tr("shortcut.change")),
            Some(s) => inline_data("", s, tr("shortcut.inactive_change")),
            None => gpui::StyledText::new(tr("shortcut.setup")),
        };
        div().flex_none().px_5().pb_4().pt_1().child(
            panel(row())
                .px_4()
                .py_2()
                .flex_wrap()
                .child(text(tr("shortcut.global"), MUTED).text_sm())
                .child(div().flex_1())
                .child(
                    button("preview", tr("profile.preview"), false).on_click(cx.listener(
                        |app, _, _, cx| {
                            app.key(Key::Next(false), cx);
                            app.key(Key::Show, cx);
                        },
                    )),
                )
                .child(
                    button(
                        "order",
                        if self.config.hotkeys.order == Order::Mru {
                            tr("profile.recent")
                        } else {
                            tr("profile.fixed")
                        },
                        false,
                    )
                    .on_click(cx.listener(|app, _, _, cx| {
                        let order = &mut app.config.hotkeys.order;
                        *order = if *order == Order::Mru {
                            Order::Fixed
                        } else {
                            Order::Mru
                        };
                        app.save();
                        cx.notify();
                    })),
                )
                .child(
                    button("shortcut", shortcut, false)
                        .on_click(cx.listener(|app, _, w, cx| app.open_settings(w, cx))),
                ),
        )
    }
}

#[test]
fn reminders_only_on_new_external_differences() {
    let mut prefs = audioswitch::config::Notifications::default();
    let mut state = None;
    let series = std::iter::once((Status::Applied, false))
        .chain(std::iter::repeat_n((Status::OutOfSync, true), 20))
        .chain([
            (Status::Applied, true),
            (Status::OutOfSync, true),
            (Status::Unavailable, false),
            (Status::Unavailable, true),
            (Status::Unselected, true),
        ]);
    let mut count = 0;
    for (s, external) in series {
        count += usize::from(should_notify(state.replace(s), s, external, &prefs));
    }
    assert_eq!(count, 2);
    prefs.profile_mismatch = false;
    assert!(!should_notify(
        Some(Status::Applied),
        Status::OutOfSync,
        true,
        &prefs
    ));
    assert!(should_notify(
        Some(Status::Applied),
        Status::Unavailable,
        true,
        &prefs
    ));
    prefs.device_unavailable = false;
    assert!(!should_notify(
        Some(Status::Applied),
        Status::Unavailable,
        true,
        &prefs
    ));
    assert_eq!(side_result(Decision::Matched, true), "失敗");
    assert_eq!(side_result(Decision::Matched, false), "已套用");
}

#[test]
fn cancel_then_release_is_inert_and_enter_then_release_only_confirms_once() {
    let dir = tempfile::tempdir().unwrap();
    let (_, mut config) = Store::load(dir.path()).unwrap();
    for name in ["a", "b", "c"] {
        config.profiles.push(Profile {
            id: name.into(),
            name: name.into(),
            icon: String::new(),
            include_in_switcher: true,
            hotkey: None,
            output: Target::KeepCurrent,
            input: Target::KeepCurrent,
        });
    }
    config.select("a");
    let mut state = None;
    for event in [
        Key::Next(false),
        Key::Next(false),
        Key::Show,
        Key::Move(-1),
        Key::Cancel,
        Key::Confirm,
    ] {
        assert_eq!(advance(&mut state, event, &config), None);
    }
    assert!(state.is_none());
    assert_eq!(config.general.recent, ["a"]);
    advance(&mut state, Key::Next(true), &config);
    assert_eq!(
        advance(&mut state, Key::Confirm, &config).as_deref(),
        Some("c")
    );
    assert_eq!(advance(&mut state, Key::Confirm, &config), None);
}
