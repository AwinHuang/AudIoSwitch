use super::*;
use anyhow::{Context as _, Result, ensure};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Shortcut {
    Global,
    Profile,
}

fn name(value: &str) -> Result<String> {
    let value = value.trim();
    ensure!(!value.is_empty(), tr("profile.required"));
    ensure!(!value.chars().any(char::is_control), tr("profile.controls"));
    Ok(value.into())
}

// A global binding reserves both directions. Direct bindings only reserve
// the exact combination, so two profiles can differ by Shift.
fn check_assignment(config: &Config, owner: Option<&str>, combo: &str) -> Result<()> {
    if owner.is_some()
        && let Some(raw) = &config.hotkeys.switch_profile
        && let Ok(Some(global)) = platform::normalize(raw, false)
    {
        ensure!(
            combo.replace("Shift+", "") != global,
            msg!("shortcut.reserved", combo = combo)
        );
    }
    for p in &config.profiles {
        if owner != Some(p.id.as_str())
            && let Some(raw) = &p.hotkey
            && let Ok(Some(direct)) = platform::normalize(raw, true)
        {
            let conflict =
                direct == combo || (owner.is_none() && direct.replace("Shift+", "") == combo);
            ensure!(
                !conflict,
                msg!("shortcut.owner", combo = direct, name = p.name)
            );
        }
    }
    Ok(())
}

pub(super) fn field(input: &Entity<InputState>) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .bg(color(WHITE))
        .border_1()
        .border_color(color(if theme::contrast() { INK } else { 0x98afb6 }))
        .rounded(px(10.))
        .px_3()
        .py_2()
        .child(Input::new(input))
}

impl Desktop {
    pub(super) fn action(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tray) = &mut self.tray else { return };
        match action {
            Action::Minimized => {
                // A restore may already have overtaken the queued WM_SIZE.
                if tray.visible && tray.is_minimized() {
                    tray.hide();
                    self.recording = None;
                    self.key(Key::Cancel, cx);
                }
            }
            Action::Restore => platform::show(tray.hwnd),
            Action::Show | Action::Settings => {
                platform::show(tray.hwnd);
                if matches!(action, Action::Settings) {
                    if !self.settings {
                        self.open_settings(window, cx);
                    }
                } else {
                    self.settings = false;
                    self.managing = false;
                    self.recording = None;
                }
            }
            Action::Select(id) => self.select(&id),
            Action::Hotkey(id) => {
                if let Some((profile, _)) = self.direct_keys.iter().find(|(_, key)| key.id == id) {
                    if self.recording.is_some() {
                        self.key_error = Some(tr("shortcut.bound").into());
                    } else {
                        self.select(&profile.clone());
                    }
                }
            }
            Action::Clear => {
                self.config.general.selected_profile = None;
                self.request(None);
                self.save();
            }
            Action::Reapply => {
                if let Some(id) = self.config.general.selected_profile.clone() {
                    self.select(&id);
                }
            }
            Action::Resume => {
                let _ = self.worker.tx.send(Command::Resume);
            }
            Action::Appearance => theme::sync(&self.config.appearance, cx),
            Action::Restart => tray.add(),
            Action::Sound => {
                if let Err(e) = tray.open_sound() {
                    self.key_error = Some(e.to_string());
                }
            }
            Action::Exit => cx.quit(),
        }
        cx.notify();
    }

    fn reserve_direct(&self, combo: &str) -> Result<DirectKey> {
        let hwnd = self.tray.as_ref().context(tr("shortcut.window"))?.hwnd;
        let id = (0x2000..0xc000)
            .find(|&id| self.direct_keys.values().all(|reg| reg.id != id))
            .context(tr("shortcut.limit"))?;
        DirectKey::register(hwnd, id, combo).with_context(|| msg!("shortcut.failed", combo = combo))
    }
    pub(super) fn register_shortcuts(&mut self) {
        let mut errors = vec![];
        if let Some(combo) = &self.config.hotkeys.switch_profile {
            match Hotkey::register(combo, self.key_tx.clone()) {
                Ok(reg) => self.hotkey = Some(reg),
                Err(e) => errors.push(msg!("shortcut.error", combo = combo, error = e)),
            }
        }
        for p in &self.config.profiles {
            if let Some(combo) = &p.hotkey {
                match self.reserve_direct(combo) {
                    Ok(reg) => {
                        self.direct_keys.insert(p.id.clone(), reg);
                    }
                    Err(e) => errors.push(format!("{} · {e}", p.name)),
                }
            }
        }
        if !errors.is_empty() {
            self.key_error = Some(errors.join("\n"));
        }
    }

    pub(super) fn unsaved_preferences(&self, cx: &gpui::App) -> bool {
        let general = &self.config.general;
        self.close_to_tray != general.minimize_to_tray
            || self.prefs.general.language != general.language
            || self.prefs.general.start_with_windows != general.start_with_windows
            || self.prefs.general.start_minimized != general.start_minimized
            || self.prefs.general.debug_logging != general.debug_logging
            || self.prefs.appearance != self.config.appearance
            || self.prefs.notifications != self.config.notifications
            || self.global_input.read(cx).value().as_ref()
                != self
                    .config
                    .hotkeys
                    .switch_profile
                    .as_deref()
                    .unwrap_or_default()
    }

    pub(super) fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.picking = None;
        self.recording = None;
        self.settings = true;
        self.prefs = self.config.clone();
        self.check_startup();
        self.close_to_tray = self.config.general.minimize_to_tray;
        let current = self
            .config
            .hotkeys
            .switch_profile
            .clone()
            .unwrap_or_default();
        self.global_input
            .update(cx, |s, cx| s.set_value(current, window, cx));
        cx.notify();
    }
    pub(super) fn close_editor(&mut self) -> Option<Profile> {
        self.profile_import = None;
        self.draft_image = None;
        self.recording = None;
        self.editor.take()
    }

    pub(super) fn begin_edit(&mut self, p: Profile, window: &mut Window, cx: &mut Context<Self>) {
        self.close_editor();
        self.settings = false;
        self.name_input.update(cx, |s, cx| {
            s.set_value(p.name.clone(), window, cx);
            s.focus(window, cx);
            s.select_all(window, cx);
        });
        self.direct_input.update(cx, |s, cx| {
            s.set_value(p.hotkey.clone().unwrap_or_default(), window, cx)
        });
        self.picking = None;
        self.editor = Some(p);
        cx.notify();
    }
    pub(super) fn commit(&mut self, config: Config) -> Result<()> {
        self.store.save(&config).context(tr("config.unsaved"))?;
        if config.general.language != self.config.general.language {
            i18n::activate(&config.general.language);
        }
        self.config = config;
        self.save_error = None;
        self.update_tray();
        Ok(())
    }
    pub(super) fn save_settings(&mut self, cx: &mut Context<Self>) -> Result<()> {
        let combo = platform::normalize(&self.global_input.read(cx).value(), false)?;
        let old = self
            .config
            .hotkeys
            .switch_profile
            .as_deref()
            .and_then(|s| platform::normalize(s, false).ok())
            .flatten();
        let changing_language = self.prefs.general.language != self.config.general.language;
        let replace = combo != old || (!changing_language && self.hotkey.is_none());
        // Reserve both directions before releasing the working binding.
        let registration = if replace && let Some(key) = &combo {
            check_assignment(&self.config, None, key)?;
            Some(
                Hotkey::register(key, self.key_tx.clone())
                    .with_context(|| msg!("shortcut.reverse", key = key))?,
            )
        } else {
            None
        };
        let mut next = self.config.clone();
        if !changing_language || combo != old {
            next.hotkeys.switch_profile = combo;
        }
        next.general
            .language
            .clone_from(&self.prefs.general.language);
        next.general.minimize_to_tray = self.close_to_tray;
        next.appearance = self.prefs.appearance.clone();
        next.notifications = self.prefs.notifications.clone();
        next.general.debug_logging = self.prefs.general.debug_logging;
        next.general.start_minimized = self.prefs.general.start_minimized;
        let login = self.prefs.general.start_with_windows;
        let change = login != self.config.general.start_with_windows;
        next.general.start_with_windows = login;
        self.commit(next)?;
        if changing_language {
            self.check_startup();
            self.notice = None;
            self.refresh_preview_images(cx);
            cx.notify();
        }
        theme::sync(&self.config.appearance, cx);
        if !self.config.general.debug_logging {
            self.diagnostics_error = None;
        }
        if change {
            if let Err(e) = system::register(login) {
                self.startup_warning = Some(msg!("startup.sync", error = e));
            } else {
                self.check_startup();
            }
        }
        self.recording = None;
        if replace {
            self.key(Key::Cancel, cx);
            self.hotkey = registration;
        }
        self.settings = false;
        Ok(())
    }
    pub(super) fn save_profile(&mut self, cx: &mut Context<Self>) -> Result<()> {
        ensure!(self.profile_import.is_none(), tr("image.busy"));
        let mut p = self.editor.clone().context(tr("profile.no_editor"))?;
        p.name = name(&self.name_input.read(cx).value())?;
        p.hotkey = platform::normalize(&self.direct_input.read(cx).value(), true)?;
        let current = self
            .direct_keys
            .get(&p.id)
            .and_then(|r| platform::normalize(&r.shortcut, true).ok())
            .flatten();
        let replace = current != p.hotkey;
        let registration = if replace && let Some(key) = &p.hotkey {
            check_assignment(&self.config, Some(&p.id), key)?;
            Some(self.reserve_direct(key)?)
        } else {
            None
        };
        let imported = if let Some((image, preview)) = &self.draft_image {
            p.icon = self.store.install_icon(image)?.to_owned();
            Some((p.icon.clone(), preview.clone()))
        } else {
            None
        };
        let id = p.id.clone();
        let mut next = self.config.clone();
        if let Some(old) = next.profiles.iter_mut().find(|old| old.id == id) {
            *old = p;
        } else {
            next.profiles.push(p);
        }
        self.commit(next)?;
        if let Some((path, preview)) = imported {
            self.load_images(cx);
            self.images.insert(path, preview);
        }
        if self.config.general.selected_profile.as_ref() == Some(&id) {
            self.request(None);
        }
        if replace {
            self.direct_keys.remove(&id);
            if let Some(key) = registration {
                self.direct_keys.insert(id, key);
            }
        }
        self.close_editor();
        Ok(())
    }

    pub(super) fn record_key(
        &mut self,
        ev: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(which) = self.recording else { return };
        if !self.record_focus.is_focused(window) {
            self.recording = None;
            cx.notify();
            return;
        }
        window.prevent_default();
        cx.stop_propagation();
        if ev.is_held {
            return;
        }
        let stroke = &ev.keystroke;
        if stroke.key == "escape" {
            self.recording = None;
            self.key_error = None;
            cx.notify();
            return;
        }
        let m = stroke.modifiers;
        let mut key = String::new();
        if m.control {
            key.push_str("Ctrl+");
        }
        if m.alt {
            key.push_str("Alt+");
        }
        if m.shift {
            key.push_str("Shift+");
        }
        if m.platform {
            key.push_str("Win+");
        }
        key.push_str(&stroke.key);
        match platform::normalize(&key, which == Shortcut::Profile) {
            Ok(Some(combo)) => {
                let input = if which == Shortcut::Global {
                    &self.global_input
                } else {
                    &self.direct_input
                };
                input.update(cx, |s, cx| s.set_value(combo, window, cx));
                self.key_error = None;
                self.recording = None;
            }
            Err(e) => self.key_error = Some(e.to_string()),
            _ => {}
        }
        cx.notify();
    }

    fn shortcut_row(&self, which: Shortcut, cx: &mut Context<Self>) -> Div {
        let (label, input) = match which {
            Shortcut::Global => (tr("shortcut.global"), &self.global_input),
            Shortcut::Profile => (tr("shortcut.direct"), &self.direct_input),
        };
        let active = self.recording == Some(which);
        row()
            .child(text(label, MUTED).text_sm().w(px(112.)))
            .child(if active {
                div()
                    .flex_1()
                    .text_sm()
                    .text_color(color(TEAL))
                    .child(inline_data(
                        tr("shortcut.press"),
                        "Esc",
                        tr("shortcut.cancel"),
                    ))
            } else {
                field(input).font_family(DATA_FONT)
            })
            .child(
                button(
                    "record",
                    if active {
                        tr("shortcut.stop")
                    } else {
                        tr("shortcut.record")
                    },
                    false,
                )
                .on_click(cx.listener(move |app, _, window, cx| {
                    app.recording = (!active).then_some(which);
                    app.key_error = None;
                    app.record_focus.focus(window, cx);
                    cx.notify();
                })),
            )
            .child(
                button("clear-key", tr("shortcut.clear"), false).on_click(cx.listener(
                    move |app, _, window, cx| {
                        app.recording = None;
                        let input = if which == Shortcut::Global {
                            &app.global_input
                        } else {
                            &app.direct_input
                        };
                        input.update(cx, |s, cx| s.set_value("", window, cx));
                        app.key_error = None;
                        cx.notify();
                    },
                )),
            )
    }

    pub(super) fn profile_fields(&self, cx: &mut Context<Self>) -> Div {
        column()
            .child(
                row()
                    .child(text(tr("profile.name"), MUTED).text_sm().w(px(112.)))
                    .child(field(&self.name_input)),
            )
            .child(self.shortcut_row(Shortcut::Profile, cx))
            .child(text(tr("profile.help"), MUTED).text_sm())
    }

    fn language_options(&self, cx: &mut Context<Self>) -> Div {
        let mut choices = row().flex_wrap();
        let options = std::iter::once(("auto", tr("common.auto")))
            .chain(i18n::LANGUAGES.map(|l| (l.tag(), l.name())));
        for (tag, label) in options {
            let selected = self.prefs.general.language.eq_ignore_ascii_case(tag);
            choices = choices.child(button(format!("language-{tag}"), label, selected).on_click(
                cx.listener(move |app, _, _, cx| {
                    app.prefs.general.language = tag.into();
                    cx.notify();
                }),
            ));
        }
        column()
            .child(text(tr("settings.general"), INK).font_weight(FontWeight::SEMIBOLD))
            .child(text(tr("settings.language"), MUTED).text_sm())
            .child(choices)
    }

    pub(super) fn preferences(&self, cx: &mut Context<Self>) -> Div {
        let policy = if self.close_to_tray {
            tr("settings.minimize")
        } else {
            tr("settings.quit")
        };
        let toggle =
            button("close-policy", policy, false).on_click(cx.listener(|app, _, _, cx| {
                app.close_to_tray = !app.close_to_tray;
                cx.notify();
            }));
        let help = tr("shortcut.help");
        let tray_help = tr("settings.tray");
        panel(column())
            .p_5()
            .gap_3()
            .child(
                text(tr("settings.title"), INK)
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(self.language_options(cx))
            .child(self.shortcut_row(Shortcut::Global, cx))
            .child(message_text(help, MUTED).text_sm())
            .child(
                row()
                    .child(text(tr("settings.close"), INK))
                    .child(div().flex_1())
                    .child(toggle),
            )
            .child(text(tray_help, MUTED).text_sm())
            .child(self.extra_preferences(cx))
    }

    pub(super) fn cancel_settings(&mut self) {
        self.settings = false;
        self.recording = None;
        self.key_error = None;
    }

    pub(super) fn preference_actions(&self, cx: &mut Context<Self>) -> Div {
        let save = button("save-settings", tr("settings.save"), true).on_click(cx.listener(
            |app, _, _, cx| {
                app.key_error = app.save_settings(cx).err().map(|e| format!("{e:#}"));
                cx.notify();
            },
        ));
        let cancel = button("cancel-settings", tr("common.cancel"), false).on_click(cx.listener(
            |app, _, _, cx| {
                app.cancel_settings();
                cx.notify();
            },
        ));
        let exit = button("exit", tr("tray.exit"), false).on_click(|_, _, cx| cx.quit());
        div().flex_none().px_5().pb_4().pt_1().child(
            panel(row().flex_wrap())
                .px_4()
                .py_2()
                .child(save)
                .child(cancel)
                .child(div().flex_1())
                .child(exit),
        )
    }
}

#[test]
fn rejects_blank_names_and_keeps_unicode() {
    assert!(name("　 ").is_err());
    assert!(name("a\0b").is_err());
    assert_eq!(name(" 會議 🎧 ").unwrap(), "會議 🎧");
}

#[test]
fn assignments_reserve_both_global_directions_and_skip_the_current_profile() {
    let c: Config = toml::from_str(
        r#"
        schema_version = 1
        [hotkeys]
        switch_profile = "Alt+Ctrl+j"
        [[profiles]]
        id = "work"
        name = "工作"
        hotkey = "shift+alt+7"
        output = { mode = "keep_current" }
        input = { mode = "keep_current" }
    "#,
    )
    .unwrap();
    assert!(check_assignment(&c, None, "Alt+7").is_err());
    assert!(check_assignment(&c, Some("work"), "Ctrl+Alt+J").is_err());
    assert!(check_assignment(&c, Some("work"), "Ctrl+Alt+Shift+J").is_err());
    assert!(check_assignment(&c, Some("work"), "Alt+Shift+7").is_ok());
    assert!(check_assignment(&c, Some("other"), "Alt+Shift+7").is_err());
    assert!(check_assignment(&c, Some("other"), "Alt+7").is_ok());
}
