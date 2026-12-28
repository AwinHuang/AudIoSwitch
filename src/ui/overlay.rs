use super::*;

const CARD: f32 = 176.;
const GAP: f32 = 12.;
const PADDING: f32 = 22.;

pub(super) struct Grid {
    pub(super) columns: usize,
    rows: usize,
}

impl Grid {
    pub(super) fn for_display(count: usize, cx: &gpui::App) -> Self {
        let available = cx
            .find_display(platform::display())
            .or_else(|| cx.primary_display())
            .map(|d| d.visible_bounds().size)
            .unwrap_or(size(px(640.), px(480.)));
        Self::fit(count, available.width.into(), available.height.into())
    }

    fn fit(count: usize, width: f32, height: f32) -> Self {
        let capacity =
            |length: f32| (((length - 2. * PADDING + GAP) / (CARD + GAP)) as usize).max(1);
        let max_columns = capacity(width).min(4);
        // Balance a short last row (e.g. five items form 3 + 2).
        let rows = count.div_ceil(max_columns).max(1);
        Self {
            columns: count.div_ceil(rows).max(1),
            rows: rows.min(capacity(height)).min(3),
        }
    }

    fn dimensions(&self) -> gpui::Size<gpui::Pixels> {
        let span = |n| px(2. * PADDING + n as f32 * (CARD + GAP) - GAP);
        size(span(self.columns), span(self.rows))
    }

    fn first_row(&self, selected: usize, count: usize) -> usize {
        (selected / self.columns)
            .saturating_sub(self.rows / 2)
            .min(count.div_ceil(self.columns).saturating_sub(self.rows))
    }
}

pub(super) struct Card {
    name: String,
    icon: devices::Artwork,
    badge: Option<(&'static str, u32)>,
    devices: [(String, u32); 2],
}

pub(super) enum Overlay {
    Osd {
        title: String,
        details: String,
        color: u32,
        icon: devices::Artwork,
    },
    Switcher {
        cards: Vec<Card>,
        selected: usize,
        grid: Grid,
        focus: FocusHandle,
        tx: async_channel::Sender<Key>,
    },
}

impl Desktop {
    pub(super) fn refresh_preview_images(&self, cx: &mut Context<Self>) {
        if let Some(popup) = self.popup {
            let _ = popup.update(cx, |view, _, cx| {
                match view {
                    Overlay::Switcher { cards, .. } => {
                        if let Some(preview) = &self.preview {
                            *cards = self.preview_cards(preview);
                        }
                    }
                    Overlay::Osd { icon, .. } => {
                        *icon = self.artwork(&icon.key);
                    }
                }
                cx.notify();
            });
        }
    }

    pub(super) fn preview_cards(&self, preview: &Preview) -> Vec<Card> {
        let profiles: HashMap<_, _> = self.config.profiles.iter().map(|p| (&p.id, p)).collect();
        let state = if self.confirmed && !self.busy {
            match status(self.config.selected(), &self.snapshot) {
                Status::OutOfSync => (tr("overlay.diff"), WARN),
                Status::Unavailable => (tr("overlay.missing"), RED),
                _ => self.state(),
            }
        } else {
            self.state()
        };
        preview
            .ids
            .iter()
            .filter_map(|id| {
                let p = profiles.get(id)?;
                Some(Card {
                    name: p.name.clone(),
                    icon: self.artwork(&p.icon),
                    badge: (self.config.general.selected_profile.as_ref() == Some(id))
                        .then_some(state),
                    devices: std::array::from_fn(|i| {
                        let target = p.targets()[i];
                        let side = &self.snapshot[i];
                        let unavailable = self.confirmed
                            && matches!(side.compare(target), Decision::Unavailable(_));
                        let label = if !self.confirmed && target.id().is_some() {
                            tr("status.pending").to_owned()
                        } else {
                            target_text(target, side)
                        };
                        (label, if unavailable { RED } else { MUTED })
                    }),
                })
            })
            .collect()
    }

    pub(super) fn preview_overlay(&self, cx: &gpui::App) -> Overlay {
        let preview = self.preview.as_ref().unwrap();
        Overlay::Switcher {
            cards: self.preview_cards(preview),
            selected: preview.index,
            grid: Grid::for_display(preview.ids.len(), cx),
            focus: self.focus.clone(),
            tx: self.key_tx.clone(),
        }
    }
    pub(super) fn overlay(&mut self, overlay: Overlay, cx: &mut Context<Self>) {
        self.dismiss(cx);
        let session = self.session;
        let osd = matches!(overlay, Overlay::Osd { .. });
        self.previous = (!osd).then(platform::Foreground::capture);
        let duration = if matches!(overlay, Overlay::Osd { color: TEAL, .. }) {
            self.config.appearance.osd_duration_ms.clamp(250, 10000)
        } else {
            3000
        };
        let started = Instant::now();
        let main = cx.weak_entity();
        let display_id = Some(platform::display());
        let dimensions = match &overlay {
            Overlay::Osd { .. } => size(px(540.), px(168.)),
            Overlay::Switcher { grid, .. } => grid.dimensions(),
        };
        let bounds = Bounds::centered(display_id, dimensions, cx);
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                display_id,
                window_background: if theme::glass() {
                    gpui::WindowBackgroundAppearance::Blurred
                } else {
                    gpui::WindowBackgroundAppearance::Opaque
                },
                kind: WindowKind::PopUp,
                titlebar: None,
                focus: !osd,
                is_resizable: false,
                is_minimizable: false,
                ..Default::default()
            },
            move |window, cx| {
                if let Overlay::Switcher { focus, tx, .. } = &overlay {
                    focus.focus(window, cx);
                    let tx = tx.clone();
                    window.on_window_should_close(cx, move |_, _| {
                        let _ = tx.try_send(Key::Cancel);
                        true
                    });
                }
                window.on_next_frame(move |_, cx| {
                    if !osd {
                        let elapsed = started.elapsed();
                        let _ = main.update(cx, |app, cx| {
                            app.frame_time = Some(elapsed);
                            if app.show_roles {
                                cx.notify();
                            }
                        });
                    }
                });
                cx.new(|cx| {
                    if !osd {
                        cx.observe_window_activation(window, |view: &mut Overlay, window, _| {
                            if !window.is_window_active()
                                && let Overlay::Switcher { tx, .. } = view
                            {
                                let _ = tx.try_send(Key::Cancel);
                            }
                        })
                        .detach();
                    }
                    overlay
                })
            },
        );
        cx.spawn(async move |this, cx| match opening.await {
            Ok(popup) => {
                let _ = this.update(cx, |app, cx| {
                    if app.session == session {
                        app.popup = Some(popup);
                        if !osd && let Some(preview) = &app.preview {
                            let _ = popup.update(cx, |v, _, cx| {
                                if let Overlay::Switcher {
                                    selected, cards, ..
                                } = v
                                {
                                    *selected = preview.index;
                                    *cards = app.preview_cards(preview);
                                    cx.notify()
                                }
                            });
                        }
                    } else {
                        let _ = popup.update(cx, |_, w, _| w.remove_window());
                    }
                });
                if osd {
                    cx.background_executor()
                        .timer(Duration::from_millis(duration))
                        .await;
                    let _ = this.update(cx, |app, cx| {
                        if app.session == session {
                            app.dismiss(cx)
                        }
                    });
                }
            }
            Err(e) => {
                let _ = this.update(cx, |app, cx| {
                    app.key_error = Some(msg!("overlay.error", error = e));
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

impl Card {
    fn render(&self, focused: bool, cx: &gpui::App) -> Div {
        let mut header = row()
            .items_start()
            .h(px(58.))
            .flex_none()
            .justify_between()
            .child(self.icon.image(58., cx));
        if let Some((label, tint)) = self.badge {
            header = header.child(
                row()
                    .gap_1()
                    .when(tint == TEAL, |r| {
                        r.child(
                            div()
                                .rounded_full()
                                .size(px(17.))
                                .flex()
                                .justify_center()
                                .items_center()
                                .bg(color(TEAL).opacity(0.12))
                                .child(symbol(
                                    include_bytes!("../../assets/tabler/check.svg"),
                                    tint,
                                    13.,
                                )),
                        )
                    })
                    .child(
                        text(label, tint)
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD),
                    ),
            );
        }
        let mut card = column()
            .size(px(CARD))
            .gap_0()
            .rounded(px(16.))
            .bg(color(WHITE))
            .when(!theme::contrast(), |card| card.shadow_md())
            .when(theme::dark(), |card| {
                card.border_1()
                    .border_color(color(INK).opacity(0.18))
                    .p(px(15.))
            })
            .when(!theme::dark(), |card| card.p(px(16.)))
            .when(!theme::contrast(), |v| v.hover(|v| v.shadow_lg()))
            .child(header)
            .child(
                text(self.name.clone(), INK)
                    .min_w_0()
                    .truncate()
                    .text_size(px(21.))
                    .line_height(px(30.))
                    .font_weight(FontWeight::BOLD),
            )
            .child(div().flex_1());
        for (i, (label, tint)) in self.devices.iter().enumerate() {
            let svg: &[u8] = if i == 0 {
                include_bytes!("../../assets/tabler/volume-2.svg")
            } else {
                include_bytes!("../../assets/tabler/microphone.svg")
            };
            card = card.child(
                row()
                    .h(px(26.))
                    .flex_none()
                    .child(symbol(svg, *tint, 18.))
                    .child(
                        data_text(label.clone(), *tint)
                            .text_size(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    ),
            );
        }
        // Paint the ring outside the layout box to keep every card anchored.
        div()
            .size(px(CARD))
            .flex_none()
            .relative()
            .when(focused, |v| {
                v.child(
                    div()
                        .absolute()
                        .inset(px(-5.))
                        .rounded(px(21.))
                        .bg(color(WHITE))
                        .child(
                            div()
                                .absolute()
                                .inset(px(2.))
                                .rounded(px(19.))
                                .border_2()
                                .border_color(color(TEAL)),
                        ),
                )
            })
            .when(!focused && theme::contrast(), |v| {
                v.child(
                    div()
                        .absolute()
                        .inset(px(-1.))
                        .rounded(px(17.))
                        .bg(color(INK)),
                )
            })
            .child(card)
    }
}

impl Overlay {
    pub(super) fn columns(&self) -> Option<usize> {
        match self {
            Self::Switcher { grid, .. } => Some(grid.columns),
            _ => None,
        }
    }
}

impl Render for Overlay {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut view = column()
            .font_family("Segoe UI")
            .size_full()
            .items_center()
            .justify_center()
            .bg(if theme::glass() {
                if theme::dark() {
                    gpui::rgba(0x06101899)
                } else {
                    color(PAPER).opacity(0.42)
                }
            } else {
                color(PAPER)
            })
            .rounded(px(12.))
            .border_1()
            .border_color(if theme::contrast() {
                color(INK)
            } else {
                color(if theme::dark() { MUTED } else { WHITE }).opacity(0.55)
            })
            .gap(px(GAP));
        match self {
            Self::Osd {
                title,
                details,
                color: tint,
                icon,
            } => {
                view = view.p_3().child(
                    panel(column())
                        .size_full()
                        .p_4()
                        .justify_center()
                        .child(
                            row().child(icon.image(34., cx)).child(
                                text(title.clone(), *tint)
                                    .font_weight(FontWeight::BOLD)
                                    .text_lg()
                                    .truncate()
                                    .min_w_0(),
                            ),
                        )
                        .children(
                            details
                                .lines()
                                .map(|s| data_text(s.to_string(), INK).text_sm().truncate()),
                        ),
                );
            }
            Self::Switcher {
                cards,
                selected,
                grid,
                focus,
                tx,
            } => {
                let wheel = tx.clone();
                let keys = tx.clone();
                view = view
                    .on_scroll(move |ev, _, _| {
                        let dy = ev.delta.pixel_delta(px(25.)).y;
                        if dy != px(0.) {
                            let _ = wheel.try_send(Key::Move(if dy > px(0.) { -1 } else { 1 }));
                        }
                    })
                    .track_focus(focus)
                    .on_key_down(move |event, _, _| {
                        if event.is_held {
                            return;
                        }
                        let key = match event.keystroke.key.as_str() {
                            "escape" => Key::Cancel,
                            "enter" => Key::Confirm,
                            "left" => Key::Move(-1),
                            "right" => Key::Move(1),
                            "up" => Key::Vertical(false),
                            "down" => Key::Vertical(true),
                            _ => return,
                        };
                        let _ = keys.try_send(key);
                    });

                let first = grid.first_row(*selected, cards.len());
                for (r, chunk) in cards
                    .chunks(grid.columns)
                    .enumerate()
                    .skip(first)
                    .take(grid.rows)
                {
                    let items = chunk.iter().enumerate().map(|(col, card)| {
                        let i = r * grid.columns + col;
                        let step = i as isize - *selected as isize;
                        let tx = tx.clone();
                        card.render(step == 0, cx).id(i).cursor_pointer().on_click(
                            move |_, _, cx| {
                                let _ = tx.try_send(Key::Move(step));
                                let _ = tx.try_send(Key::Confirm);
                                cx.stop_propagation();
                            },
                        )
                    });
                    view = view.child(
                        row()
                            .gap(px(GAP))
                            .flex_none()
                            .w(grid.dimensions().width - px(2. * PADDING))
                            .children(items),
                    );
                }
            }
        }
        if theme::animate() {
            view.with_animation(
                "appear",
                gpui::Animation::new(Duration::from_millis(110)),
                |v, t| v.opacity(0.6 + t * 0.4),
            )
            .into_any_element()
        } else {
            view.into_any_element()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn focus_is_visible_and_vertical_motion_uses_rendered_columns() {
        for (width, height) in [(420., 260.), (640., 480.), (1280., 720.), (1920., 1080.)] {
            for count in 1..=32 {
                let grid = Grid::fit(count, width, height);
                assert!(grid.dimensions().width <= px(width));
                assert!(grid.dimensions().height <= px(height));
                let mut preview = Preview {
                    ids: (0..count).map(|n| n.to_string()).collect(),
                    index: 0,
                };
                for i in 0..count {
                    let first = grid.first_row(i, count);
                    assert!((first..first + grid.rows).contains(&(i / grid.columns)));
                    preview.index = i;
                    preview.vertical_in(true, grid.columns);
                    assert!(preview.index < count);
                    if i + grid.columns < count {
                        assert_eq!(preview.index, i + grid.columns);
                        preview.vertical_in(false, grid.columns);
                        assert_eq!(preview.index, i);
                    }
                }
            }
        }
        assert_eq!(Grid::fit(4, 1024., 768.).columns, 4);
        assert_eq!(Grid::fit(5, 1024., 768.).columns, 3);
    }

    #[test]
    fn missing_endpoint_id_stays_private() {
        let target = Target::Endpoint {
            endpoint_id: "secret-device-id".into(),
            last_known_name: String::new(),
        };
        assert_eq!(target_text(&target, &Side::default()), "離線 · 未命名裝置");
    }
}

#[cfg(test)]
#[path = "overlay_test.rs"]
mod native;

#[cfg(test)]
#[path = "language_test.rs"]
mod language_test;

#[cfg(test)]
#[path = "readme_capture.rs"]
mod readme_capture;
