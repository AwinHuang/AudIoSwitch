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
            Ok(false) => Some("登入啟動項目與目前位置或設定不同，可在設定中修復。".into()),
            Err(e) => Some(format!("無法檢查登入啟動 · {e}")),
        };
    }
    fn confirm_load(&self, config: &Config, action: &str) -> bool {
        let selection = config.selected().map_or("尚未選擇", |p| p.name.as_str());
        let summary = if self.confirmed {
            if let Some(p) = config.selected() {
                let diff = p
                    .targets()
                    .into_iter()
                    .zip(&self.snapshot)
                    .zip(["輸出", "輸入"])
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
                    "符合目前裝置".into()
                } else {
                    diff.join("\n")
                }
            } else {
                "維持目前裝置".into()
            }
        } else {
            "尚未確認".into()
        };

        system::ask(&format!(
            "{action}\n載入 {} 個 Profile · {selection} · {summary}\n確認載入並重新註冊快捷鍵？本次不切換裝置，下次啟動會套用保留的選擇。",
            config.profiles.len()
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
        ensure!(
            path.ends_with("AudIoSwitch.toml"),
            "請選擇 AudIoSwitch.toml"
        );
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
            match system::ask(
                "目標已有設定。\n是：使用目標設定\n否：備份目標並搬入目前設定，保留來源\n取消：不變更",
            ) {
                IDYES => false,
                IDNO => true,
                _ => return Ok(()),
            }
        } else {
            folder && !exists
        };
        let (store, config) = if copy {
            let new = self.store.copy_to(
                path.parent().context("目錄錯誤")?,
                &self.config,
                expected.as_deref(),
            )?;
            (new, self.config.clone())
        } else {
            let (store, config) = Store::existing(path)?;
            if !self.confirm_load(&config, "改用選取的設定檔") {
                return Ok(());
            }
            (store, config)
        };
        store.point_to(&dir).context("無法保存資料位置")?;
        self.store = store;
        self.activate_config(config, copy, cx);
        Ok(())
    }
    pub(super) fn activate_config(&mut self, config: Config, copy: bool, cx: &mut Context<Self>) {
        self.recording = None;
        self.key(Key::Cancel, cx);
        self.dismiss(cx);
        self.key_error = None;
        self.diagnostics_error = None;
        self.managing = false;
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
                        "請使用 .zip 副檔名"
                    );
                    store.export_zip(&config, &path)?;
                    Ok::<_, anyhow::Error>(Some(path))
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                match result {
                    Ok(Some(path)) => app.notice = Some(format!("已匯出 {}", path.display())),
                    Ok(None) => (),
                    Err(e) => app.key_error = Some(format!("匯出失敗 · {e:#}")),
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
            prompt: Some("選擇設定 ZIP".into()),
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
                    ensure!(
                        app.settings && app.store.path == original,
                        "資料位置或畫面已變更"
                    );
                    ensure!(
                        app.save_error.is_none() && !app.busy,
                        "請先完成套用並確認設定已儲存"
                    );
                    if app.confirmed {
                        // Normalize known names before the single save, so the first
                        // refresh does not immediately rotate away the pre-restore .bak.
                        backup.update_names(&app.snapshot);
                    }
                    if app.confirm_load(backup.config(), &backup.summary(&app.config)) {
                        let config = backup.restore(&mut app.store, &app.config)?;
                        app.activate_config(config, false, cx);
                        app.notice =
                            Some("已還原設定。可在「裝置管理」檢查需要重新對應的裝置。".into());
                    }
                    Ok(())
                });
                if let Err(e) = result {
                    app.key_error = Some(format!("還原失敗 · {e:#}"));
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
                    "選擇資料目錄"
                } else {
                    "選擇 AudIoSwitch.toml"
                }
                .into(),
            ),
        });
        cx.spawn(async move |this, cx| {
            let selection = paths.await.context("無法取得路徑").and_then(|r| r);
            let _ = this.update(cx, |app, cx| {
                let result = selection.and_then(|paths| {
                    if let Some(path) = paths.and_then(|mut paths| paths.pop()) {
                        app.change_storage(path, folder, cx)?;
                    }
                    Ok(())
                });
                if let Err(e) = result {
                    app.key_error = Some(format!("資料位置未變更 · {e:#}"));
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn diagnostic_summary(&self) -> String {
        let category = if !self.confirmed {
            "讀取未確認"
        } else if self.error.is_some() {
            "套用錯誤"
        } else if self.save_error.is_some() {
            "儲存錯誤"
        } else if self.startup_warning.is_some() {
            "登入項目未同步"
        } else if self.diagnostics_error.is_some() {
            "無法寫入 Log"
        } else if self.key_error.is_some() {
            "操作錯誤"
        } else {
            "無"
        };
        let plan = self
            .config
            .selected()
            .filter(|_| self.confirmed)
            .map(|p| p.plan(&self.snapshot));
        format!(
            "{}\n狀態 {} · 錯誤 {} · 要求 #{}\nProfile 數 {} · Output {} · Input {}\n方向比對 {plan:?}\nTray {} · Overlay {:?}",
            system::version(),
            self.state().0,
            category,
            self.generation,
            self.config.profiles.len(),
            self.snapshot[0].devices.len(),
            self.snapshot[1].devices.len(),
            self.tray.as_ref().is_some_and(|t| t.visible),
            self.frame_time
        )
    }
    pub(super) fn extra_preferences(&self, cx: &mut Context<Self>) -> Div {
        let p = &self.prefs;
        let mut view = column();
        let switches: [PreferenceSwitch; 5] = [
            (
                "登入 Windows 時啟動",
                p.general.start_with_windows,
                |c| &mut c.general.start_with_windows,
            ),
            ("登入時隱藏主視窗", p.general.start_minimized, |c| {
                &mut c.general.start_minimized
            }),
            ("成功 OSD", p.appearance.show_osd, |c| {
                &mut c.appearance.show_osd
            }),
            (
                "預設裝置變更通知",
                p.notifications.profile_mismatch,
                |c| &mut c.notifications.profile_mismatch,
            ),
            (
                "裝置不可用通知",
                p.notifications.device_unavailable,
                |c| &mut c.notifications.device_unavailable,
            ),
        ];
        for (i, (label, enabled, get)) in switches.into_iter().enumerate() {
            if i == 2 {
                view = view.child(
                    text("外觀與通知", INK)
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
                        if enabled { "開啟" } else { "關閉" },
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
            view = view.child(
                button("repair", "依已保存的設定修復登入啟動項目", false).on_click(cx.listener(
                    |app, _, _, cx| {
                        let enabled = app.config.general.start_with_windows;
                        if system::ask(if enabled {
                            "更新 Windows 登入啟動路徑至目前 EXE？"
                        } else {
                            "移除 AudIoSwitch 登入啟動項目？"
                        }) == IDYES
                        {
                            if let Err(e) = system::register(enabled) {
                                app.startup_warning = Some(e.to_string());
                            } else {
                                app.check_startup();
                            }
                            cx.notify();
                        }
                    },
                )),
            );
        }
        let appearance = &p.appearance;
        let style = match appearance.theme {
            Theme::System => "跟隨系統",
            Theme::Dark => "深色",
            Theme::Light => "淺色",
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
        let theme = button("theme", format!("主題 · {style}"), false).on_click(cx.listener(
            |app, _, _, cx| {
                let theme = &mut app.prefs.appearance.theme;
                *theme = match *theme {
                    Theme::System => Theme::Light,
                    Theme::Light => Theme::Dark,
                    Theme::Dark => Theme::System,
                };
                cx.notify();
            },
        ));
        let animation = button(
            "motion",
            if motion {
                "減少動畫"
            } else {
                "動畫 · 跟隨系統"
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
            .child(
                button("browse", "變更資料目錄", false)
                    .on_click(cx.listener(|app, _, _, cx| app.storage(true, cx))),
            )
            .child(
                button("load", "載入既有設定", false)
                    .on_click(cx.listener(|app, _, _, cx| app.storage(false, cx))),
            )
            .child(
                button("open", "開啟目錄", false).on_click(cx.listener(|app, _, _, cx| {
                    if let Some(dir) = app.store.path.parent() {
                        cx.open_with_system(dir);
                    }
                })),
            );
        let copy = button("info", "複製診斷資訊", false).on_click(cx.listener(|app, _, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(app.diagnostic_summary()));
        }));
        let logging = button(
            "log",
            if p.general.debug_logging {
                "Debug Log · 開啟"
            } else {
                "Debug Log · 關閉"
            },
            p.general.debug_logging,
        )
        .on_click(cx.listener(|app, _, _, cx| {
            app.prefs.general.debug_logging = !app.prefs.general.debug_logging;
            cx.notify();
        }));
        view.child(row().child(duration).child(theme).child(animation))
            .child(
                text("資料位置與關於", INK)
                    .pt_3()
                    .border_t_1()
                    .border_color(color(MIST))
                    .font_weight(FontWeight::SEMIBOLD)
                    .mt_2(),
            )
            .child(data_text(self.store.path.display().to_string(), MUTED).text_sm())
            .child(text("變更資料位置前，請先儲存其他設定。", MUTED).text_sm())
            .child(data)
            .child(
                row()
                    .child(
                        button("export-zip", "匯出 ZIP", false)
                            .on_click(cx.listener(|app, _, _, cx| app.export_zip(cx))),
                    )
                    .child(
                        button("restore-zip", "從 ZIP 還原", false)
                            .on_click(cx.listener(|app, _, _, cx| app.restore_zip(cx))),
                    ),
            )
            .child(
                text(
                    "ZIP 只包含已保存的設定與圖片。還原前可預覽，確認後會取代目前設定。",
                    MUTED,
                )
                .text_sm(),
            )
            .child(text(system::version(), MUTED).text_sm())
            .child(row().child(copy).child(logging))
    }
}
