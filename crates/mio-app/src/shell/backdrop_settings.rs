//! The "window background" card of the appearance settings: what the main window's background
//! shows, and for the user's own pictures and videos the list, the rotation interval and the
//! dimming. The full player's own background effect is `background_settings.rs`.
use super::*;
use gpui_kit::component::{
    IndexPath,
    select::{Select, SelectEvent, SelectItem, SelectState},
};
use mio_core::window_backdrop::{INTERVALS, Kind, MAX_MEDIA, WindowBackdrop, medium};

#[derive(Clone)]
pub(super) struct KindOption(Kind, SharedString);
impl SelectItem for KindOption {
    type Value = Kind;
    fn title(&self) -> SharedString {
        self.1.clone()
    }
    fn value(&self) -> &Kind {
        &self.0
    }
}

#[derive(Clone)]
pub(super) struct IntervalOption(u32, SharedString);
impl SelectItem for IntervalOption {
    type Value = u32;
    fn title(&self) -> SharedString {
        self.1.clone()
    }
    fn value(&self) -> &u32 {
        &self.0
    }
}

pub(super) struct Controls {
    kind: Entity<SelectState<Vec<KindOption>>>,
    interval: Entity<SelectState<Vec<IntervalOption>>>,
    dim: Entity<SliderState>,
    pressed: Rc<Cell<bool>>,
}

fn kind_options(english: bool) -> Vec<KindOption> {
    Kind::ALL
        .into_iter()
        .filter(|kind| kind.available())
        .map(|kind| {
            KindOption(
                kind,
                i18n::text(
                    english,
                    &format!("settings.windowBackdrop.kind.{}", kind.key()),
                )
                .into(),
            )
        })
        .collect()
}

fn interval_options(english: bool) -> Vec<IntervalOption> {
    INTERVALS
        .into_iter()
        .map(|seconds| {
            let label = if seconds < 60 {
                i18n::text(english, "settings.windowBackdrop.seconds")
                    .replace("{n}", &seconds.to_string())
            } else if seconds < 3600 {
                i18n::text(english, "settings.windowBackdrop.minutes")
                    .replace("{n}", &(seconds / 60).to_string())
            } else {
                i18n::text(english, "settings.windowBackdrop.hours")
                    .replace("{n}", &(seconds / 3600).to_string())
            };
            IntervalOption(seconds, label.into())
        })
        .collect()
}

/// The row of a value in the options; the nearest interval stands in for one that is not listed.
fn interval_row(seconds: u32) -> usize {
    INTERVALS
        .iter()
        .position(|candidate| *candidate >= seconds)
        .unwrap_or(INTERVALS.len() - 1)
}

impl Controls {
    pub(super) fn new(
        backdrop: &WindowBackdrop,
        english: bool,
        window: &mut Window,
        cx: &mut Context<Mio>,
    ) -> (Self, Vec<Subscription>) {
        let options = kind_options(english);
        let row = options
            .iter()
            .position(|option| option.0 == backdrop.kind)
            .unwrap_or(0);
        let kind =
            cx.new(|cx| SelectState::new(options, Some(IndexPath::default().row(row)), window, cx));
        let interval = cx.new(|cx| {
            SelectState::new(
                interval_options(english),
                Some(IndexPath::default().row(interval_row(backdrop.interval))),
                window,
                cx,
            )
        });
        let dim = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(0.8)
                .step(0.05)
                .default_value(backdrop.dim)
        });
        let subscriptions = vec![
            cx.subscribe_in(&kind, window, |this, _, event, _, cx| {
                if let SelectEvent::Confirm(Some(kind)) = event {
                    this.window_backdrop.kind = *kind;
                    this.backdrop_changed(cx);
                }
            }),
            cx.subscribe_in(&interval, window, |this, _, event, _, cx| {
                if let SelectEvent::Confirm(Some(seconds)) = event {
                    this.window_backdrop.interval = *seconds;
                    this.backdrop_changed(cx);
                }
            }),
            cx.subscribe_in(&dim, window, |this, _, event, _, cx| {
                let value = match event {
                    SliderEvent::Change(v) | SliderEvent::Release(v) => v.start(),
                };
                this.window_backdrop.dim = value;
                if matches!(event, SliderEvent::Release(_)) {
                    this.backdrop_changed(cx);
                } else {
                    cx.notify();
                }
            }),
        ];
        (
            Self {
                kind,
                interval,
                dim,
                pressed: Rc::new(Cell::new(false)),
            },
            subscriptions,
        )
    }
}

impl Mio {
    /// Re-fills the selects after the language changed.
    pub(super) fn sync_backdrop_controls(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let english = self.english;
        let kind = self.window_backdrop.kind;
        let interval = self.window_backdrop.interval;
        self.backdrop_controls.kind.update(cx, |state, cx| {
            state.set_items(kind_options(english), window, cx);
            state.set_selected_value(&kind, window, cx);
        });
        self.backdrop_controls.interval.update(cx, |state, cx| {
            state.set_items(interval_options(english), window, cx);
            state.set_selected_value(&INTERVALS[interval_row(interval)], window, cx);
        });
    }

    /// A change of the window background: validated, kept, and drawn.
    fn backdrop_changed(&mut self, cx: &mut Context<Self>) {
        self.window_backdrop = std::mem::take(&mut self.window_backdrop).validated();
        self.save_preferences();
        cx.notify();
    }

    /// Asks for pictures and videos and adds them to the rotation.
    fn add_backdrop_media(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selection = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(self.t("settings.windowBackdrop.add").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = selection.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                for path in paths {
                    let Some(path) = path.to_str().map(str::to_owned) else {
                        continue;
                    };
                    if medium(std::path::Path::new(&path)).is_some()
                        && !this.window_backdrop.media.contains(&path)
                        && this.window_backdrop.media.len() < MAX_MEDIA
                    {
                        this.window_backdrop.media.push(path);
                    }
                }
                this.backdrop_changed(cx);
            });
        })
        .detach();
    }

    pub(super) fn backdrop_group(
        &self,
        cx: &mut Context<Self>,
    ) -> impl Styled + IntoElement + use<> {
        let mode = self.ui_colors();
        let t = |key: &str| self.t(&format!("settings.windowBackdrop.{key}"));
        let backdrop = &self.window_backdrop;
        let kind = backdrop.kind;
        let row = |id: &'static str, title: String, description: String, control: AnyElement| {
            self.lyric_font_item(id, title, Some(description), control, false)
        };
        let ghost = |id: &'static str, label: String| {
            gpui_kit::base::Button::new(id)
                .accessibility_label(label.clone())
                .h(px(28.))
                .px(px(12.))
                .flex()
                .items_center()
                .rounded_full()
                .cursor_pointer()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(crate::skin::glass::sheet(0.9))
                .bg(crate::skin::glass::glass_at(0.14))
                .border_1()
                .border_color(crate::skin::glass::glass_at(0.3))
                .hover(|style| style.bg(crate::skin::glass::glass_at(0.26)))
                .active(|style| style.opacity(0.88))
                .child(label)
        };
        let mut body = div().px(px(18.)).pb(px(4.)).flex().flex_col().child(row(
            "backdrop-kind",
            t("kindTitle"),
            t(&format!("kindDesc.{}", kind.key())),
            div()
                .w(px(200.))
                .child(
                    Select::new(&self.backdrop_controls.kind)
                        .accessibility_label(t("kindTitle"))
                        .menu_width(px(200.))
                        .w_full(),
                )
                .into_any_element(),
        ));
        if kind == Kind::Custom {
            let list = div().flex().flex_col().gap(px(4.)).children(
                backdrop.media.iter().enumerate().map(|(index, path)| {
                    let name = std::path::Path::new(path)
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.clone());
                    let video = medium(std::path::Path::new(path))
                        == Some(mio_core::window_backdrop::Medium::Video);
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .h(px(26.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(12.))
                                .text_color(color(mode, "--td-text-color-secondary"))
                                .child(format!("{} {name}", if video { "▶" } else { "▣" })),
                        )
                        .child(
                            gpui_kit::base::Button::new(SharedString::from(format!(
                                "backdrop-remove-{index}"
                            )))
                            .accessibility_label(t("remove"))
                            .size(px(22.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .cursor_pointer()
                            .text_color(color(mode, "--td-text-color-secondary"))
                            .hover(|style| style.bg(crate::skin::glass::glass_at(0.2)))
                            .child(icon("WindowClose").size(px(11.)))
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if index < this.window_backdrop.media.len() {
                                        this.window_backdrop.media.remove(index);
                                        this.backdrop_changed(cx);
                                    }
                                },
                            )),
                        )
                }),
            );
            body = body.child(
                div()
                    .id("backdrop-media")
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .py(px(9.))
                    .border_t_1()
                    .border_color(color(mode, "--td-border-level-1-color"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(16.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(px(13.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .line_height(px(20.))
                                            .text_color(color(mode, "--td-text-color-primary"))
                                            .child(t("media")),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .line_height(px(18.))
                                            .text_color(color(mode, "--td-text-color-secondary"))
                                            .child(t("mediaDesc")),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_shrink_0()
                                    .gap(px(8.))
                                    .child(ghost("backdrop-add", t("add")).on_click(cx.listener(
                                        |this, _, window, cx| this.add_backdrop_media(window, cx),
                                    )))
                                    .when(!backdrop.media.is_empty(), |buttons| {
                                        buttons.child(ghost("backdrop-clear", t("clear")).on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.window_backdrop.media.clear();
                                                this.backdrop_changed(cx);
                                            }),
                                        ))
                                    }),
                            ),
                    )
                    .child(if backdrop.media.is_empty() {
                        div()
                            .text_size(px(12.))
                            .text_color(color(mode, "--td-text-color-secondary"))
                            .child(t("empty"))
                            .into_any_element()
                    } else {
                        list.into_any_element()
                    }),
            );
            if backdrop.media.len() > 1 {
                body = body.child(row(
                    "backdrop-interval",
                    t("interval"),
                    t("intervalDesc"),
                    div()
                        .w(px(200.))
                        .child(
                            Select::new(&self.backdrop_controls.interval)
                                .accessibility_label(t("interval"))
                                .menu_width(px(200.))
                                .w_full(),
                        )
                        .into_any_element(),
                ));
            }
        }
        if matches!(kind, Kind::Song | Kind::Custom | Kind::Acrylic) {
            let key = if kind == Kind::Acrylic { "tint" } else { "dim" };
            body = body.child(row(
                "backdrop-dim",
                t(key),
                t(&format!("{key}Desc")).replace("{value}", &format!("{:.0}", backdrop.dim * 100.)),
                div()
                    .w(px(200.))
                    .child(playback_slider(
                        &self.backdrop_controls.dim,
                        &self.backdrop_controls.pressed,
                        false,
                        mode,
                        cx,
                    ))
                    .into_any_element(),
            ));
        }
        self.setting_card("appearance-window-backdrop", t("title"))
            .test_support()
            .child(body)
    }
}
