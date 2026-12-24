use super::*;
use anyhow::{Result, ensure};
use audioswitch::config::{Icon, MissingDevice};
use std::sync::Arc;
use windows::Win32::UI::WindowsAndMessaging::IDYES;

const TYPES: [(&str, &str); 4] = [
    ("speaker", "喇叭"),
    ("headphones", "耳機"),
    ("microphone", "麥克風"),
    ("display", "螢幕"),
];

pub(super) fn choose_image(cx: &mut Context<Desktop>) -> gpui::Task<Result<Option<Icon>>> {
    let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some("選擇 PNG、JPEG、WebP 或 ICO".into()),
    });
    cx.background_spawn(async move {
        let Some(path) = paths.await??.and_then(|mut paths| paths.pop()) else {
            return Ok(None);
        };
        Icon::import(&path).map(Some)
    })
}

impl Desktop {
    pub(super) fn load_images(&mut self, cx: &mut Context<Self>) {
        self.image_revision += 1;
        let revision = self.image_revision;
        let paths: std::collections::BTreeSet<_> = self
            .config
            .icon_paths()
            .into_iter()
            .map(str::to_owned)
            .collect();
        self.images.retain(|key, _| paths.contains(key));
        if paths.is_empty() {
            return;
        }
        let store = self.store.clone();
        cx.spawn(async move |this, cx| {
            let images = cx
                .background_spawn(async move {
                    paths
                        .into_iter()
                        .filter_map(|name| {
                            let png = store.display_png(&name).ok()?;
                            Some((
                                name,
                                Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, png)),
                            ))
                        })
                        .collect()
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.image_revision == revision {
                    app.images = images;
                    app.refresh_preview_images(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn device_image(&self, i: usize, id: Option<&str>) -> Div {
        let icon = id.and_then(|id| self.config.device_icon(id));
        let frame = div()
            .size(px(22.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center();
        if let Some(image) = icon.and_then(|name| self.images.get(name)) {
            return frame.child(gpui::img(image.clone()).size_full());
        }
        let svg: &[u8] = match icon {
            Some("headphones") => include_bytes!("../../assets/tabler/headphones.svg"),
            Some("display") => include_bytes!("../../assets/tabler/device-desktop.svg"),
            Some("microphone") => include_bytes!("../../assets/tabler/microphone.svg"),
            Some("speaker") => include_bytes!("../../assets/tabler/volume-2.svg"),
            _ if i == 1 => include_bytes!("../../assets/tabler/microphone.svg"),
            _ => include_bytes!("../../assets/tabler/volume-2.svg"),
        };
        frame.child(symbol(svg, MUTED, 18.))
    }

    fn change_image(&mut self, id: &str, name: &str, cx: &mut Context<Self>) -> Result<()> {
        let mut next = self.config.clone();
        next.set_device_icon(id, name)?;
        self.commit(next)?;
        self.load_images(cx);
        Ok(())
    }

    fn import_image(&mut self, id: String, cx: &mut Context<Self>) {
        self.key_error = None;
        let revision = self.image_revision;
        let image = choose_image(cx);
        cx.spawn(async move |this, cx| {
            let result = image.await;
            let _ = this.update(cx, |app, cx| {
                let result = result.and_then(|icon| {
                    let Some(icon) = icon else { return Ok(()) };
                    ensure!(
                        app.managing && !app.settings && app.image_revision == revision,
                        "裝置圖片設定已變更，請重試"
                    );
                    let path = app.store.install_icon(&icon)?;
                    app.change_image(&id, path, cx)
                });
                app.key_error = result.err().map(|e| format!("匯入圖片失敗 · {e:#}"));
                cx.notify();
            });
        })
        .detach();
    }

    fn image_controls(&self, id: &str, cx: &mut Context<Self>) -> Div {
        let current = self.config.device_icon(id);
        let import = id.to_owned();
        let mut controls = row().flex_wrap().child(
            button(format!("photo-{id}"), "匯入圖片", false)
                .on_click(cx.listener(move |app, _, _, cx| app.import_image(import.clone(), cx))),
        );
        for (key, label) in TYPES.into_iter().chain([("", "恢復預設")]) {
            let id = id.to_owned();
            controls = controls.child(
                button(format!("builtin-{key}-{id}"), label, current == Some(key)).on_click(
                    cx.listener(move |app, _, _, cx| {
                        app.key_error = app
                            .change_image(&id, key, cx)
                            .err()
                            .map(|e| format!("{e:#}"));
                        cx.notify();
                    }),
                ),
            );
        }
        controls
    }

    fn confirm_remap(
        &mut self,
        item: &MissingDevice,
        new: &Device,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        ensure!(self.confirmed && !self.busy, "請先等待裝置讀取完成");
        let mut next = self.config.clone();
        next.remap(item, &new.id, &self.snapshot)?;
        if system::ask(&format!(
            "將「{}」改為「{}」？\n{}\n→ {}\n一起更新裝置圖片與這些 Profile · {}\n本次不切換音訊。若裝置只是暫時離線，請取消。",
            item.name,
            new.name,
            item.id,
            new.id,
            item.profiles.join("、")
        )) == IDYES
        {
            self.commit(next)?;
            self.request(None);
            self.remapping = None;
            self.load_images(cx);
            self.notice = Some(format!(
                "已更新 {} 個 Profile 的裝置對應。",
                item.profiles.len()
            ));
        }
        Ok(())
    }

    fn missing_row(&self, item: &MissingDevice, cx: &mut Context<Self>) -> Div {
        let id = item.id.clone();
        let open = self.remapping.as_ref() == Some(&id);
        let i = item.direction as usize;
        let mut view = panel(column())
            .p_4()
            .child(
                row()
                    .child(self.device_image(i, Some(&id)))
                    .child(
                        text(
                            inline_data(["輸出 · ", "輸入 · "][i], &item.name, " · 找不到裝置"),
                            WARN,
                        )
                        .flex_1()
                        .min_w_0(),
                    )
                    .child(
                        button(
                            format!("map-{id}"),
                            if open { "稍後處理" } else { "重新對應" },
                            false,
                        )
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.remapping = (!open).then(|| id.clone());
                            cx.notify();
                        })),
                    ),
            )
            .child(
                text(
                    format!("影響的 Profile · {}", item.profiles.join("、")),
                    MUTED,
                )
                .text_sm(),
            )
            .child(self.id_row(&item.id, format!("missing-{}", item.id), cx))
            .child(self.image_controls(&item.id, cx));
        if open {
            let candidates = item.candidates(&self.snapshot);
            view = view.child(
                text(
                    if candidates.is_empty() {
                        "這個方向目前沒有可用裝置"
                    } else {
                        "優先列出名稱相近的可用裝置，請核對 ID 再確認。"
                    },
                    MUTED,
                )
                .text_sm(),
            );
            for d in candidates {
                let missing = item.clone();
                let device = d.clone();
                view = view
                    .child(
                        row()
                            .border_t_1()
                            .border_color(color(MIST))
                            .pt_2()
                            .child(self.device_image(i, Some(&d.id)))
                            .child(
                                data_text(format!("{}  {}", d.name, d.description), INK)
                                    .text_sm()
                                    .flex_1()
                                    .min_w_0(),
                            )
                            .child(button(format!("replace-{}", d.id), "選擇", false).on_click(
                                cx.listener(move |app, _, _, cx| {
                                    app.key_error = app
                                        .confirm_remap(&missing, &device, cx)
                                        .err()
                                        .map(|e| format!("{e:#}"));
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(self.id_row(&d.id, format!("candidate-{}", d.id), cx));
            }
        }
        view
    }

    pub(super) fn device_management(&self, cx: &mut Context<Self>) -> Div {
        let help =
            "圖片會立即儲存，所有共用此裝置的 Profile 都會更新。情境圖示與音訊設定維持原狀。";
        let mut view = column().gap_3().child(text(help, MUTED).text_sm());
        if !self.confirmed {
            return view.child(text("尚未確認目前裝置，請重新讀取。", WARN));
        }
        let missing = self.config.missing_devices(&self.snapshot);
        for item in &missing {
            view = view.child(self.missing_row(item, cx));
        }
        for (i, side) in self.snapshot.iter().enumerate() {
            for d in &side.devices {
                if missing.iter().any(|item| item.id == d.id) {
                    continue;
                }
                let state = match d.state {
                    Availability::Active => "可用",
                    Availability::Disabled => "已停用",
                    Availability::Unplugged => "未插入",
                    Availability::Missing => "離線",
                };
                view = view.child(
                    panel(column())
                        .p_4()
                        .child(row().child(self.device_image(i, Some(&d.id))).child(text(
                            inline_data(["輸出 · ", "輸入 · "][i], &d.name, &format!(" · {state}")),
                            INK,
                        )))
                        .child(self.id_row(&d.id, format!("device-{}", d.id), cx))
                        .child(self.image_controls(&d.id, cx)),
                );
            }
        }
        for d in &self.config.devices {
            if !d.icon.is_empty()
                && !missing.iter().any(|m| m.id == d.endpoint_id)
                && self
                    .snapshot
                    .iter()
                    .all(|s| s.device(&d.endpoint_id).is_none())
            {
                view = view.child(
                    panel(column())
                        .p_4()
                        .child(text("未連線 · 保留的圖片設定", MUTED))
                        .child(self.id_row(&d.endpoint_id, format!("saved-{}", d.endpoint_id), cx))
                        .child(self.image_controls(&d.endpoint_id, cx)),
                );
            }
        }
        view
    }
}
