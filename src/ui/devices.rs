use super::*;

use std::sync::{Arc, OnceLock};

#[cfg(test)]
#[path = "profile_image_test.rs"]
mod profile_image_test;

struct Scenario {
    key: &'static str,
    fallback: &'static str,
    png: &'static [u8],
    decoded: OnceLock<Arc<gpui::RenderImage>>,
}

impl Scenario {
    const fn new(key: &'static str, fallback: &'static str, png: &'static [u8]) -> Self {
        Self {
            key,
            fallback,
            png,
            decoded: OnceLock::new(),
        }
    }

    fn image(&self, width: f32, cx: &gpui::App) -> gpui::Img {
        let decoded = self.decoded.get_or_init(|| {
            gpui::Image::from_bytes(gpui::ImageFormat::Png, self.png.to_vec())
                .to_image_data(cx.svg_renderer())
                .expect("embedded scenario PNG")
        });
        gpui::img(decoded.clone()).size(px(width)).flex_none()
    }
}

static ICONS: [Scenario; 8] = [
    Scenario::new(
        "monitor",
        "🖥",
        include_bytes!("../../assets/scenarios/monitor.png"),
    ),
    Scenario::new(
        "work",
        "💼",
        include_bytes!("../../assets/scenarios/work.png"),
    ),
    Scenario::new(
        "meeting",
        "📹",
        include_bytes!("../../assets/scenarios/meeting.png"),
    ),
    Scenario::new(
        "game",
        "🎮",
        include_bytes!("../../assets/scenarios/game.png"),
    ),
    Scenario::new(
        "movie",
        "🎬",
        include_bytes!("../../assets/scenarios/movie.png"),
    ),
    Scenario::new(
        "headset",
        "🎧",
        include_bytes!("../../assets/scenarios/headset.png"),
    ),
    Scenario::new(
        "music",
        "♫",
        include_bytes!("../../assets/scenarios/music.png"),
    ),
    Scenario::new("mic", "🎙", include_bytes!("../../assets/scenarios/mic.png")),
];

fn scenario(key: &str) -> &'static Scenario {
    ICONS
        .iter()
        .find(|item| item.key == key)
        .unwrap_or(&ICONS[0])
}

pub(super) fn icon(p: &Profile) -> &'static str {
    scenario(&p.icon).fallback
}

#[derive(Clone)]
pub(super) struct Artwork {
    pub(super) key: String,
    custom: Option<Arc<gpui::Image>>,
}

impl Artwork {
    pub(super) fn image(&self, width: f32, cx: &gpui::App) -> gpui::Img {
        match &self.custom {
            Some(image) => gpui::img(image.clone()).size(px(width)).flex_none(),
            None => scenario(&self.key).image(width, cx),
        }
    }
}

#[test]
fn unknown_scenario_icon_uses_monitor_without_rewriting_the_profile() {
    let profile = Profile {
        id: "unknown".into(),
        name: "未知圖示".into(),
        icon: "future".into(),
        include_in_switcher: true,
        hotkey: None,
        output: Target::KeepCurrent,
        input: Target::KeepCurrent,
    };
    assert_eq!(icon(&profile), "🖥");
    assert_eq!(profile.icon, "future");
}

fn picker_devices<'a>(side: &'a Side, query: &str) -> Vec<&'a Device> {
    let mut devices: Vec<_> = side.search(query).collect();
    devices.sort_by_key(|d| {
        (
            d.state != Availability::Active,
            side.console.as_ref() != Some(&d.id),
        )
    });
    devices
}

fn device_name(d: &Device, i: usize) -> String {
    if !d.name.is_empty() && d.name != d.id {
        d.name.clone()
    } else if !d.description.is_empty() {
        d.description.clone()
    } else {
        [tr("device.no_output_name"), tr("device.no_input_name")][i].into()
    }
}

#[test]
fn picker_lists_default_then_active_devices_before_unavailable_ones() {
    let mut side = Side::default();
    for (id, state) in [
        ("offline", Availability::Missing),
        ("usb", Availability::Active),
        ("default", Availability::Active),
    ] {
        side.devices.push(Device {
            id: id.into(),
            name: "同名裝置".into(),
            description: String::new(),
            state,
        });
    }
    side.console = Some("default".into());
    let ids = |query: &str| {
        picker_devices(&side, query)
            .into_iter()
            .map(|d| d.id.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(""), ["default", "usb", "offline"]);
    assert_eq!(ids("USB"), ["usb"]);
    assert!(ids("not found").is_empty());
    assert_eq!(side.devices[0].id, "offline");
}

#[derive(Clone)]
pub(super) struct Drag(pub String, String, Option<Arc<gpui::Image>>);
impl Render for Drag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        row()
            .when_some(self.2.clone(), |r, image| {
                r.child(gpui::img(image).size(px(28.)))
            })
            .child(text(self.1.clone(), INK))
            .p_2()
            .bg(color(WHITE))
            .rounded_md()
    }
}

impl Desktop {
    pub(super) fn artwork(&self, key: &str) -> Artwork {
        Artwork {
            key: key.into(),
            custom: self.images.get(key).cloned(),
        }
    }

    fn import_profile_image(&mut self, cx: &mut Context<Self>) {
        self.key_error = None;
        self.recording = None;
        let image = management::choose_image(cx);
        // The editor owns the task. Closing it or selecting a preset cancels a late result.
        self.profile_import = Some(cx.spawn(async move |this, cx| {
            let result = image.await;
            let _ = this.update(cx, |app, cx| {
                app.profile_import = None;
                match result {
                    Ok(Some(image)) => app.stage_profile_image(image),
                    Ok(None) => {}
                    Err(error) => {
                        app.key_error = Some(msg!("image.error", error = format!("{error:#}")))
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn stage_profile_image(&mut self, image: audioswitch::config::Icon) {
        let preview = gpui::Image::from_bytes(gpui::ImageFormat::Png, image.png().to_vec());
        self.draft_image = Some((image, Arc::new(preview)));
    }

    fn select_scenario(&mut self, key: &str, cx: &mut Context<Self>) {
        self.profile_import = None;
        self.draft_image = None;
        if let Some(draft) = &mut self.editor {
            draft.icon = key.into();
        }
        cx.notify();
    }

    pub(super) fn drag_handle(&self, p: &Profile) -> impl IntoElement {
        let custom = self.images.get(&p.icon).cloned();
        let label = if custom.is_some() {
            p.name.clone()
        } else {
            format!("{}  {}", icon(p), p.name)
        };
        div()
            .child(symbol(
                include_bytes!("../../assets/tabler/grip-vertical.svg"),
                MUTED,
                18.,
            ))
            .id(format!("drag-{}", p.id))
            .cursor_pointer()
            .p_2()
            .on_drag(Drag(p.id.clone(), label, custom), |d, _, _, cx| {
                cx.new(|_| d.clone())
            })
    }
    fn scenario_picker(&self, draft: &Profile, cx: &mut Context<Self>) -> Div {
        let mut art = self.artwork(&draft.icon);
        if let Some((_, preview)) = &self.draft_image {
            art.custom = Some(preview.clone());
        }
        let custom = self.draft_image.is_some() || draft.icon.starts_with("icons/");
        let caption = if self.profile_import.is_some() {
            tr("image.loading")
        } else if custom && art.custom.is_none() {
            tr("image.broken")
        } else if self.draft_image.is_some() {
            tr("image.pending")
        } else {
            "PNG、JPEG、WebP、ICO"
        };
        let label = if custom {
            tr("image.custom")
        } else {
            tr("image.builtin")
        };
        let action = if custom {
            tr("image.replace")
        } else {
            tr("image.import")
        };
        let tint = if custom && art.custom.is_none() {
            WARN
        } else {
            MUTED
        };
        column()
            .child(
                row()
                    .flex_wrap()
                    .child(text(tr("image.profile"), MUTED).w(px(86.)))
                    .child(
                        div()
                            .p_1()
                            .rounded(px(12.))
                            .bg(color(PAPER))
                            .child(art.image(48., cx)),
                    )
                    .child(
                        column()
                            .gap_1()
                            .flex_1()
                            .min_w_0()
                            .child(text(label, INK).text_sm().font_weight(FontWeight::SEMIBOLD))
                            .child(text(caption, tint).text_xs()),
                    )
                    .child(
                        button("import-profile-icon", action, false)
                            .on_click(cx.listener(|app, _, _, cx| app.import_profile_image(cx))),
                    )
                    .when(custom, |r| {
                        r.child(
                            button("reset-profile-icon", tr("common.reset"), false).on_click(
                                cx.listener(|app, _, _, cx| app.select_scenario("monitor", cx)),
                            ),
                        )
                    }),
            )
            .child(
                row()
                    .flex_wrap()
                    .pl(px(94.))
                    .children(ICONS.iter().map(|item| {
                        let name = item.key;
                        div()
                            .id(name)
                            .tab_index(0)
                            .cursor_pointer()
                            .rounded(px(10.))
                            .p_1()
                            .border_2()
                            .border_color(color(if !custom && scenario(&draft.icon).key == name {
                                TEAL
                            } else {
                                WHITE
                            }))
                            .hover(|s| s.bg(color(MIST)))
                            .focus(|s| s.border_color(color(INK)))
                            .child(item.image(34., cx))
                            .on_click(cx.listener(move |app, _, _, cx| {
                                app.select_scenario(name, cx);
                            }))
                    })),
            )
    }

    pub(super) fn device_fields(&self, draft: &Profile, cx: &mut Context<Self>) -> Div {
        let mut panel = column().child(self.scenario_picker(draft, cx));
        for (i, t) in draft.targets().into_iter().enumerate() {
            let side = &self.snapshot[i];
            panel = panel.child(
                row()
                    .child(text([tr("device.output"), tr("device.input")][i], MUTED).w(px(86.)))
                    .child(self.device_image(i, t.id()))
                    .child(
                        data_text(target_text(t, side), INK)
                            .min_w_0()
                            .flex_1()
                            .truncate(),
                    )
                    .child(
                        button(format!("device-{i}"), tr("device.choose"), false).on_click(
                            cx.listener(move |app, _, window, cx| {
                                app.open_picker(i, window, cx);
                            }),
                        ),
                    ),
            );
        }
        panel
    }

    pub(super) fn open_picker(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.recording = None;
        self.picking = Some(i);
        self.picker_details = false;
        self.full_id = None;
        self.search
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.picker_focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn device_picker(
        &self,
        i: usize,
        draft: &Profile,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_base::Dialog {
        let side = &self.snapshot[i];
        let selected = draft.targets()[i].id();
        let title = [tr("device.choose_output"), tr("device.choose_input")][i];
        let query = self.search.read(cx).value();
        let devices = picker_devices(side, if self.picker_details { &query } else { "" });
        let viewport = window.viewport_size();
        let mut card = column()
            .occlude()
            .w(px(564.).min(viewport.width - px(40.)))
            .max_h(viewport.height - px(40.))
            .p_5()
            .gap_3()
            .rounded(px(16.))
            .shadow_lg()
            .bg(color(WHITE))
            .text_color(color(INK))
            .child(
                row()
                    .flex_none()
                    .child(text(title, INK).text_xl().font_weight(FontWeight::SEMIBOLD))
                    .child(div().flex_1())
                    .child(
                        button("picker-cancel", tr("common.cancel"), false)
                            .on_click(cx.listener(|app, _, _, cx| app.close_picker(cx))),
                    ),
            );
        if self.picker_details {
            card = card.child(
                row()
                    .flex_none()
                    .child(settings::field(&self.search).font_family(DATA_FONT)),
            );
        }
        let mut list = column()
            .id(format!("devices-{i}"))
            .min_h_0()
            .max_h(px(380.))
            .overflow_y_scroll();
        if devices.is_empty() {
            let message = if self.picker_details && !query.trim().is_empty() {
                tr("device.no_match")
            } else if !self.confirmed {
                tr("device.reload")
            } else {
                [tr("device.no_output"), tr("device.no_input")][i]
            };
            list = list.child(text(message, MUTED).py_4());
        }
        let mut unavailable = false;
        for d in devices {
            if !unavailable && d.state != Availability::Active {
                unavailable = true;
                list = list.child(text(tr("device.unavailable"), MUTED).text_sm().mt_2());
            }
            list = list.child(self.picker_choice(i, d, selected == Some(d.id.as_str()), cx));
            if self.picker_details {
                list = list.child(
                    self.id_row(&d.id, format!("result-{i}-{}", d.id), cx)
                        .flex_none(),
                );
            }
        }
        if self.picker_details
            && let Some(id) = selected
            && side.device(id).is_none()
        {
            list = list
                .child(text(tr("device.original"), MUTED).text_sm())
                .child(self.id_row(id, format!("missing-{i}"), cx).flex_none());
        }
        card = card.child(list).child(
            row()
                .flex_none()
                .border_t_1()
                .border_color(color(MIST))
                .pt_3()
                .child(
                    button(
                        "keep",
                        if selected.is_none() {
                            tr("profile.keep_selected")
                        } else {
                            tr("profile.keep")
                        },
                        selected.is_none(),
                    )
                    .on_click(cx.listener(move |app, _, _, cx| app.pick(i, None, cx))),
                )
                .child(div().flex_1())
                .child(
                    button("picker-refresh", tr("common.refresh"), false).on_click(cx.listener(
                        |app, _, _, _| {
                            let _ = app.worker.tx.send(Command::Refresh);
                        },
                    )),
                )
                .child(
                    button(
                        "picker-details",
                        if self.picker_details {
                            tr("device.less")
                        } else {
                            tr("device.more")
                        },
                        false,
                    )
                    .on_click(cx.listener(|app, _, window, cx| {
                        app.picker_details = !app.picker_details;
                        if app.picker_details {
                            app.search.update(cx, |s, cx| s.focus(window, cx));
                        } else {
                            app.picker_focus.focus(window, cx);
                        }
                        cx.notify();
                    })),
                ),
        );
        gpui_base::Dialog::new(cx)
            .accessibility_label(title)
            .focus_handle(self.picker_focus.clone())
            .backdrop(
                div()
                    .absolute()
                    .inset_0()
                    .bg(gpui::rgba(0x10212c70))
                    .occlude()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(|app, _, _, cx| {
                            cx.stop_propagation();
                            app.close_picker(cx);
                        }),
                    ),
            )
            .popup(card)
            .on_ok(|_, _, _| false)
            .on_close(cx.listener(|app, _, _, cx| app.close_picker(cx)))
    }

    fn picker_choice(
        &self,
        i: usize,
        d: &Device,
        chosen: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let side = &self.snapshot[i];
        let status = match d.state {
            Availability::Active if side.console.as_ref() == Some(&d.id) => tr("device.default"),
            Availability::Active => "",
            Availability::Disabled => tr("status.disabled"),
            Availability::Unplugged => tr("status.unplugged"),
            Availability::Missing => tr("status.offline"),
        };
        let id = d.id.clone();
        let mut info = column()
            .flex_1()
            .min_w_0()
            .gap_1()
            .child(data_text(device_name(d, i), INK).font_weight(FontWeight::MEDIUM));
        if self.snapshot[1 - i]
            .devices
            .iter()
            .any(|other| other.name == d.name)
        {
            info = info
                .child(text([tr("device.playback"), tr("device.recording")][i], TEAL).text_sm());
        }
        if !d.description.is_empty()
            && d.description != d.name
            && (self.picker_details
                || side.devices.iter().any(|other| {
                    other.name == d.name
                        && other.description != d.description
                        && other.state == d.state
                }))
        {
            info = info.child(data_text(d.description.clone(), MUTED).text_sm());
        }
        let mut choice = row()
            .id(format!("choose-{i}-{id}"))
            .tab_index(0)
            .cursor_pointer()
            .flex_none()
            .rounded_md()
            .border_1()
            .border_color(color(if chosen { TEAL } else { MIST }))
            .bg(color(if chosen { MIST } else { WHITE }))
            .hover(|s| s.bg(color(MIST)).border_color(color(TEAL)))
            .focus(|s| s.border_2().border_color(color(INK)))
            .px_3()
            .py_3()
            .child(self.device_image(i, Some(&d.id)))
            .child(info)
            .on_click(cx.listener(move |app, _, _, cx| app.pick(i, Some(&id), cx)));
        if !status.is_empty() {
            choice = choice.child(text(status, MUTED).text_sm().flex_none());
        }
        if chosen {
            choice = choice.child(text(tr("device.selected"), TEAL).text_sm().flex_none());
        }
        choice
    }

    fn close_picker(&mut self, cx: &mut Context<Self>) {
        self.picking = None;
        self.full_id = None;
        cx.notify();
    }

    pub(super) fn pick(&mut self, i: usize, id: Option<&str>, cx: &mut Context<Self>) {
        if self.picking != Some(i) {
            return;
        }
        if let Some(draft) = &mut self.editor {
            let target = match id {
                Some(id) => {
                    let Some(d) = self.snapshot[i].device(id) else {
                        return;
                    };
                    Target::Endpoint {
                        endpoint_id: d.id.clone(),
                        last_known_name: device_name(d, i),
                    }
                }
                None => Target::KeepCurrent,
            };
            if i == 0 {
                draft.output = target;
            } else {
                draft.input = target;
            }
        }
        self.close_picker(cx);
    }

    pub(super) fn id_row(&self, id: &str, key: String, cx: &mut Context<Self>) -> Div {
        let copy = id.to_owned();
        let value = copy.clone();
        let expanded = self.full_id.as_deref() == Some(id);
        let label = if expanded {
            // Give the line breaker opportunities without modifying the copied ID.
            id.chars()
                .collect::<Vec<_>>()
                .chunks(32)
                .map(|line| line.iter().collect::<String>())
                .collect::<Vec<_>>()
                .join("\n")
        } else if id.chars().count() > 34 {
            let prefix: String = id.chars().take(15).collect();
            let suffix: String = id.chars().skip(id.chars().count() - 15).collect();
            format!("{prefix}…{suffix}")
        } else {
            id.into()
        };
        row()
            .child(data_text(label, MUTED).text_xs().min_w_0().flex_1())
            .child(
                button(
                    format!("view-{key}"),
                    if expanded {
                        tr("device.collapse")
                    } else {
                        tr("device.id")
                    },
                    false,
                )
                .on_click(cx.listener(move |app, _, _, cx| {
                    app.full_id = (!expanded).then(|| value.clone());
                    cx.notify();
                })),
            )
            .child(
                button(format!("copy-{key}"), tr("device.copy"), false).on_click(
                    move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copy.clone())),
                ),
            )
    }
}
