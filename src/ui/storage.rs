use super::*;
use anyhow::{Context as _, Result, ensure};
use audioswitch::config::{Animation, Backup, Theme};
use windows::Win32::UI::WindowsAndMessaging::{IDNO, IDYES};

type PreferenceSwitch = (&'static str, bool, fn(&mut Config) -> &mut bool);
impl Desktop {
    pub(super) fn check_startup(&mut self) {
        self.startup_warning = match system::startup_matches(self.config.general.start_with_windows)
        {
            Ok(true) => None,
            Ok(false) => Some(tr("startup.warning").into()),
            Err(e) => Some(msg!("startup.check", error = e)),
        };
    }
    fn confirm_load(&self, config: &Config, action: &str) -> bool {
        let selection = config
            .selected()
            .map_or(tr("status.none"), |p| p.name.as_str());
        let summary = if self.confirmed {
            if let Some(p) = config.selected() {
                let diff = p
                    .targets()
                    .into_iter()
                    .zip(&self.snapshot)
                    .zip([tr("device.output"), tr("device.input")])
                    .filter(|((target, side), _)| {
                        matches!(
                            side.compare(target),
                            Decision::Change | Decision::Unavailable(_)
                        )
                    })
                    .map(|((target, side), label)| {
                        format!(
                            "{label} · {} → {}",
                            side.label(side.console.as_deref()),
                            target_text(target, side)
                        )
                    })
                    .collect::<Vec<_>>();
                if diff.is_empty() {
                    tr("storage.matches").into()
                } else {
                    diff.join("\n")
                }
            } else {
                tr("storage.keep").into()
            }
        } else {
            tr("status.pending").into()
        };

        system::ask(&msg!(
            "storage.confirm",
            action = action,
            count = config.profiles.len(),
            selection = selection,
            summary = summary,
            language = i18n::resolve_preference(&config.general.language).name()
        )) == IDYES
    }
    fn change_storage(
        &mut self,
        chosen: std::path::PathBuf,
        folder: bool,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let path = if folder {
            chosen.join("AudIoSwitch.toml")
        } else {
            chosen
        };
        ensure!(path.ends_with("AudIoSwitch.toml"), tr("storage.select"));
        if path == self.store.path
            || (path.try_exists()?
                && self.store.path.try_exists()?
                && path.canonicalize()? == self.store.path.canonicalize()?)
        {
            return Ok(());
        }
        let dir = system::exe_dir()?;
        let exists = path.try_exists()?;
        let mut expected = None;
        let copy = if folder && exists {
            expected = Some(std::fs::read_to_string(&path)?);
            match system::ask(tr("storage.existing")) {
                IDYES => false,
                IDNO => true,
                _ => return Ok(()),
            }
        } else {
            folder && !exists
        };
        let (store, config) = if copy {
            let new = self.store.copy_to(
                path.parent().context(tr("storage.bad_folder"))?,
                &self.config,
                expected.as_deref(),
            )?;
            (new, self.config.clone())
        } else {
            let (store, config) = Store::existing(path)?;
            if !self.confirm_load(&config, tr("storage.use")) {
                return Ok(());
            }
            (store, config)
        };
        store.point_to(&dir).context(tr("storage.save"))?;
        self.store = store;
        self.activate_config(config, copy, cx);
        Ok(())
    }
    pub(super) fn activate_config(&mut self, config: Config, copy: bool, cx: &mut Context<Self>) {
        self.recording = None;
        self.key(Key::Cancel, cx);
        self.dismiss(cx);
        self.key_error = None;
        self.notice = None;
        self.diagnostics_error = None;
        self.managing = false;
        i18n::activate(&config.general.language);
        self.config = config;
        self.prefs = self.config.clone();
        self.save_error = None;
        if !copy {
            self.images.clear();
            self.request(None);
            self.confirmed = false;
            self.hotkey = None;
            self.direct_keys.clear();
            self.register_shortcuts();
            theme::sync(&self.config.appearance, cx);
            self.close_editor();
        }
        self.check_startup();
        self.update_tray();
        self.settings = false;
        self.load_images(cx);
    }

    fn export_zip(&mut self, cx: &mut Context<Self>) {
        self.recording = None;
        self.key_error = None;
        self.notice = None;
        let store = self.store.clone();
        let config = self.config.clone();
        let path = cx.prompt_for_new_path(store.path.parent().unwrap(), Some("AudIoSwitch.zip"));
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let Some(mut path) = path.await?? else {
                        return Ok(None);
                    };
                    if path.extension().is_none() {
                        path.set_extension("zip");
                    }
                    ensure!(
                        path.extension()
                            .is_some_and(|s| s.eq_ignore_ascii_case("zip")),
                        tr("zip.extension")
                    );
                    store.export_zip(&config, &path)?;
                    Ok::<_, anyhow::Error>(Some(path))
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                match result {
                    Ok(Some(path)) => {
                        app.notice = Some(msg!("zip.exported", path = path.display()))
                    }
                    Ok(None) => (),
                    Err(e) => {
                        app.key_error = Some(msg!("zip.export_error", error = format!("{e:#}")))
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn restore_zip(&mut self, cx: &mut Context<Self>) {
        self.recording = None;
        self.key_error = None;
        self.notice = None;
        let original = self.store.path.clone();
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(tr("zip.choose").into()),
        });
        cx.spawn(async move |this, cx| {
            let preview = cx
                .background_spawn(async move {
                    let Some(path) = paths.await??.and_then(|mut paths| paths.pop()) else {
                        return Ok(None);
                    };
                    Backup::open(&path).map(Some)
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                let result = preview.and_then(|backup| {
                    let Some(mut backup) = backup else {
                        return Ok(());
                    };
                    ensure!(app.settings && app.store.path == original, tr("zip.stale"));
                    ensure!(app.save_error.is_none() && !app.busy, tr("zip.wait"));
                    if app.confirmed {
                        // Normalize known names before the single save, so the first
                        // refresh does not immediately rotate away the pre-restore .bak.
                        backup.update_names(&app.snapshot);
                    }
                    if app.confirm_load(backup.config(), &backup.summary(&app.config)) {
                        let config = backup.restore(&mut app.store, &app.config)?;
                        app.activate_config(config, false, cx);
                        app.notice = Some(tr("zip.restored").into());
                    }
                    Ok(())
                });
                if let Err(e) = result {
                    app.key_error = Some(msg!("zip.restore_error", error = format!("{e:#}")));
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn storage(&mut self, folder: bool, cx: &mut Context<Self>) {
        self.recording = None;
        self.key_error = None;
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: !folder,
            directories: folder,
            multiple: false,
            prompt: Some(
                if folder {
                    tr("storage.folder")
                } else {
                    tr("storage.file")
                }
                .into(),
            ),
        });
        cx.spawn(async move |this, cx| {
            let selection = paths.await.context(tr("storage.path")).and_then(|r| r);
            let _ = this.update(cx, |app, cx| {
                let result = selection.and_then(|paths| {
                    if let Some(path) = paths.and_then(|mut paths| paths.pop()) {
                        app.change_storage(path, folder, cx)?;
                    }
                    Ok(())
                });
                if let Err(e) = result {
                    app.key_error = Some(msg!("storage.unchanged", error = format!("{e:#}")));
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn diagnostic_summary(&self) -> String {
        let category = if !self.confirmed {
            tr("diagnostic.read")
        } else if self.error.is_some() {
            tr("diagnostic.apply")
        } else if self.save_error.is_some() {
            tr("diagnostic.save")
        } else if self.startup_warning.is_some() {
            tr("diagnostic.login")
        } else if self.diagnostics_error.is_some() {
            tr("diagnostic.log")
        } else if self.key_error.is_some() {
            tr("diagnostic.action")
        } else {
            tr("common.none")
        };
        let plan = self
            .config
            .selected()
            .filter(|_| self.confirmed)
            .map(|p| p.plan(&self.snapshot));
        msg!(
            "diagnostic.summary",
            version = system::version(),
            state = self.state().0,
            error = category,
            request = self.generation,
            profiles = self.config.profiles.len(),
            output = self.snapshot[0].devices.len(),
            input = self.snapshot[1].devices.len(),
            plan = format!("{plan:?}"),
            tray = self.tray.as_ref().is_some_and(|t| t.visible),
            overlay = format!("{:?}", self.frame_time)
        )
    }
    pub(super) fn extra_preferences(&self, cx: &mut Context<Self>) -> Div {
        let p = &self.prefs;
        let mut view = column();
        let switches: [PreferenceSwitch; 5] = [
            (tr("settings.login"), p.general.start_with_windows, |c| {
                &mut c.general.start_with_windows
            }),
            (tr("settings.hidden"), p.general.start_minimized, |c| {
                &mut c.general.start_minimized
            }),
            (tr("settings.osd"), p.appearance.show_osd, |c| {
                &mut c.appearance.show_osd
            }),
            (
                tr("settings.change"),
                p.notifications.profile_mismatch,
                |c| &mut c.notifications.profile_mismatch,
            ),
            (
                tr("settings.offline"),
                p.notifications.device_unavailable,
                |c| &mut c.notifications.device_unavailable,
            ),
        ];
        for (i, (label, enabled, get)) in switches.into_iter().enumerate() {
            if i == 2 {
                view = view.child(
                    text(tr("settings.appearance"), INK)
                        .mt_3()
                        .pt_3()
                        .border_t_1()
                        .border_color(color(MIST))
                        .font_weight(FontWeight::SEMIBOLD),
                );
            }
            view = view.child(
                row().child(text(label, INK).flex_1()).child(
                    button(
                        format!("toggle-{i}"),
                        if enabled {
                            tr("settings.on")
                        } else {
                            tr("settings.off")
                        },
                        enabled,
                    )
                    .on_click(cx.listener(move |app, _, _, cx| {
                        *get(&mut app.prefs) = !enabled;
                        cx.notify();
                    })),
                ),
            );
        }
        if self.startup_warning.is_some() {
            view = view.child(button("repair", tr("settings.repair"), false).on_click(
                cx.listener(|app, _, _, cx| {
                    let enabled = app.config.general.start_with_windows;
                    if system::ask(if enabled {
                        tr("settings.update")
                    } else {
                        tr("settings.remove")
                    }) == IDYES
                    {
                        if let Err(e) = system::register(enabled) {
                            app.startup_warning = Some(e.to_string());
                        } else {
                            app.check_startup();
                        }
                        cx.notify();
                    }
                }),
            ));
        }
        let appearance = &p.appearance;
        let style = match appearance.theme {
            Theme::System => tr("settings.system"),
            Theme::Dark => tr("settings.dark"),
            Theme::Light => tr("settings.light"),
        };
        let motion = appearance.animation == Animation::Reduced;
        let duration = button(
            "duration",
            format!("OSD  {} ms", appearance.osd_duration_ms),
            false,
        )
        .on_click(cx.listener(|app, _, _, cx| {
            let ms = &mut app.prefs.appearance.osd_duration_ms;
            *ms = match *ms {
                500 => 1000,
                1000 => 1500,
                1500 => 2000,
                2000 => 3000,
                _ => 500,
            };
            cx.notify();
        }));
        let theme = button("theme", msg!("settings.theme", style = style), false).on_click(
            cx.listener(|app, _, _, cx| {
                let theme = &mut app.prefs.appearance.theme;
                *theme = match *theme {
                    Theme::System => Theme::Light,
                    Theme::Light => Theme::Dark,
                    Theme::Dark => Theme::System,
                };
                cx.notify();
            }),
        );
        let animation = button(
            "motion",
            if motion {
                tr("settings.motion")
            } else {
                tr("settings.animation")
            },
            false,
        )
        .on_click(cx.listener(move |app, _, _, cx| {
            app.prefs.appearance.animation = if motion {
                Animation::System
            } else {
                Animation::Reduced
            };
            cx.notify();
        }));
        let data = row()
            .flex_wrap()
            .child(
                button("browse", tr("storage.change"), false)
                    .on_click(cx.listener(|app, _, _, cx| app.storage(true, cx))),
            )
            .child(
                button("load", tr("storage.load"), false)
                    .on_click(cx.listener(|app, _, _, cx| app.storage(false, cx))),
            )
            .child(
                button("open", tr("storage.open"), false).on_click(cx.listener(|app, _, _, cx| {
                    if let Some(dir) = app.store.path.parent() {
                        cx.open_with_system(dir);
                    }
                })),
            );
        let copy =
            button("info", tr("diagnostic.copy"), false).on_click(cx.listener(|app, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(app.diagnostic_summary()));
            }));
        let logging = button(
            "log",
            if p.general.debug_logging {
                tr("settings.log_on")
            } else {
                tr("settings.log_off")
            },
            p.general.debug_logging,
        )
        .on_click(cx.listener(|app, _, _, cx| {
            app.prefs.general.debug_logging = !app.prefs.general.debug_logging;
            cx.notify();
        }));
        view.child(
            row()
                .flex_wrap()
                .child(duration)
                .child(theme)
                .child(animation),
        )
        .child(
            text(tr("storage.about"), INK)
                .pt_3()
                .border_t_1()
                .border_color(color(MIST))
                .font_weight(FontWeight::SEMIBOLD)
                .mt_2(),
        )
        .child(data_text(self.store.path.display().to_string(), MUTED).text_sm())
        .child(text(tr("storage.hint"), MUTED).text_sm())
        .child(data)
        .child(
            row()
                .flex_wrap()
                .child(
                    button("export-zip", tr("zip.export"), false)
                        .on_click(cx.listener(|app, _, _, cx| app.export_zip(cx))),
                )
                .child(
                    button("restore-zip", tr("zip.restore"), false)
                        .on_click(cx.listener(|app, _, _, cx| app.restore_zip(cx))),
                ),
        )
        .child(text(tr("zip.help"), MUTED).text_sm())
        .child(text(system::version(), MUTED).text_sm())
        .child(row().flex_wrap().child(copy).child(logging))
    }
}
