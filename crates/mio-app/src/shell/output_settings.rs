//! The output half of the sound page (`AudioOutputSettings.vue`): the audio output devices
//! with their volume and test sound, and the A/B comparison of two of them.
use super::effects_settings::{SIDE_COLUMN, pane, section_title};
use super::settings_page::Choice;
use super::*;
use crate::audio_device::{self, Device};
use gpui_kit::component::{
    IndexPath, Sizable, WindowExt,
    notification::Notification,
    select::{Select, SelectEvent, SelectState},
    slider::{SliderEvent, SliderState},
};
use std::{cell::Cell, rc::Rc};

/// Output device state of the page (`useAudioOutputStore`).
pub(super) struct AudioOutput {
    devices: Vec<Device>,
    loading: bool,
    error: Option<String>,
    /// The device in use, as the system reports it.
    current: u32,
    /// `primaryDeviceId` / `secondaryDeviceId`: device ids as text.
    primary: String,
    secondary: String,
    /// `activeABChannel`: true while "A" is in use.
    channel_a: bool,
    select_a: Entity<SelectState<Vec<Choice>>>,
    select_b: Entity<SelectState<Vec<Choice>>>,
    volume: Entity<SliderState>,
    volume_pressed: Rc<Cell<bool>>,
    /// What the selects list, to refill them only on change.
    signature: String,
    /// Scan again the next time the devices are shown.
    pub dirty: bool,
}

impl AudioOutput {
    pub(super) fn new(
        primary: String,
        secondary: String,
        window: &mut Window,
        cx: &mut Context<Mio>,
    ) -> (Self, Vec<Subscription>) {
        let select_a = cx.new(|cx| SelectState::new(Vec::<Choice>::new(), None, window, cx));
        let select_b = cx.new(|cx| SelectState::new(Vec::<Choice>::new(), None, window, cx));
        let volume = cx.new(|_| SliderState::new().min(0.).max(100.).step(1.));
        let subscriptions = vec![
            cx.subscribe_in(&select_a, window, |this, _, event, _, cx| {
                if let SelectEvent::Confirm(Some(index)) = event
                    && let Some(id) = this.sorted_device_ids().get(*index).cloned()
                {
                    this.audio_output.primary = id;
                    this.persist_audio_output();
                    cx.notify();
                }
            }),
            cx.subscribe_in(&select_b, window, |this, _, event, _, cx| {
                if let SelectEvent::Confirm(Some(index)) = event
                    && let Some(id) = this.sorted_device_ids().get(*index).cloned()
                {
                    this.audio_output.secondary = id;
                    this.persist_audio_output();
                    cx.notify();
                }
            }),
            cx.subscribe_in(&volume, window, |this: &mut Mio, _, event, _, cx| {
                let value = match event {
                    SliderEvent::Change(v) | SliderEvent::Release(v) => v.start(),
                };
                let current = this.audio_output.current;
                let wanted = value / 100.;
                if let Some(device) = this
                    .audio_output
                    .devices
                    .iter_mut()
                    .find(|d| d.id == current)
                    && (device.volume - wanted).abs() > 0.004
                {
                    device.volume = wanted;
                    let _ = audio_device::set_volume(current, wanted);
                    cx.notify();
                }
            }),
        ];
        (
            Self {
                devices: Vec::new(),
                loading: false,
                error: None,
                current: 0,
                primary,
                secondary,
                channel_a: true,
                select_a,
                select_b,
                volume,
                volume_pressed: Rc::new(Cell::new(false)),
                signature: String::new(),
                dirty: true,
            },
            subscriptions,
        )
    }
}

impl Mio {
    // ----- audio output -------------------------------------------------------------------

    fn sorted_device_ids(&self) -> Vec<String> {
        let mut devices: Vec<&Device> = self.audio_output.devices.iter().collect();
        devices.sort_by_cached_key(|d| d.name.to_lowercase());
        devices.iter().map(|d| d.id.to_string()).collect()
    }

    pub(super) fn scan_audio_devices(&mut self, cx: &mut Context<Self>) {
        audio_device::listen();
        self.audio_output.loading = true;
        match audio_device::enumerate() {
            Ok(devices) => {
                if let Some(default) = devices.iter().find(|d| d.is_default) {
                    self.audio_output.current = default.id;
                }
                self.audio_output.devices = devices;
                self.audio_output.error = None;
            }
            Err(error) => {
                self.audio_output.devices.clear();
                self.audio_output.error = Some(error);
            }
        }
        self.audio_output.loading = false;
        cx.notify();
    }

    fn set_output_device(&mut self, id: u32, window: &mut Window, cx: &mut Context<Self>) {
        if id == self.audio_output.current {
            return;
        }
        match audio_device::set_default(id) {
            Ok(()) => {
                self.audio_output.current = id;
                for device in &mut self.audio_output.devices {
                    device.is_default = device.id == id;
                }
                if self.audio_output.channel_a {
                    self.audio_output.primary = id.to_string();
                } else {
                    self.audio_output.secondary = id.to_string();
                }
                self.persist_audio_output();
                let name = self
                    .audio_output
                    .devices
                    .iter()
                    .find(|d| d.id == id)
                    .map(|d| d.name.clone())
                    .unwrap_or_else(|| id.to_string());
                window.push_notification(
                    Notification::success(
                        self.t("settings.audioOutput.switchedTo")
                            .replace("{name}", &name),
                    ),
                    cx,
                );
            }
            Err(_) => {
                self.audio_output.error = Some(self.t("settings.audioOutput.switchFailed"));
                window.push_notification(
                    Notification::error(self.t("settings.audioOutput.switchFailed")),
                    cx,
                );
            }
        }
        cx.notify();
    }

    fn persist_audio_output(&mut self) {
        self.app_settings.audio_primary = self.audio_output.primary.clone();
        self.app_settings.audio_secondary = self.audio_output.secondary.clone();
        self.save_preferences();
    }

    /// `toggleAB`: between the two chosen devices, with Alt+O.
    pub(super) fn toggle_audio_ab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let out = &self.audio_output;
        if out.channel_a {
            if !out.secondary.is_empty()
                && out.secondary != out.primary
                && let Ok(id) = out.secondary.parse::<u32>()
            {
                self.audio_output.channel_a = false;
                self.set_output_device(id, window, cx);
                return;
            }
            window.push_notification(
                Notification::info(self.t("settings.audioOutput.setCompareDevice")),
                cx,
            );
        } else if let Ok(id) = out.primary.parse::<u32>() {
            self.audio_output.channel_a = true;
            self.set_output_device(id, window, cx);
        }
    }

    /// Keeps the A/B selects and the volume slider in line with the device list.
    pub(super) fn sync_audio_controls(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut sorted: Vec<&Device> = self.audio_output.devices.iter().collect();
        sorted.sort_by_cached_key(|d| d.name.to_lowercase());
        let ids: Vec<String> = sorted.iter().map(|d| d.id.to_string()).collect();
        let signature = format!(
            "{}|{}|{}",
            ids.join(","),
            self.audio_output.primary,
            self.audio_output.secondary
        );
        if self.audio_output.signature != signature {
            self.audio_output.signature = signature;
            let items: Vec<Choice> = sorted
                .iter()
                .enumerate()
                .map(|(i, d)| Choice(i, d.name.clone().into()))
                .collect();
            let position = |wanted: &str| ids.iter().position(|id| id == wanted);
            let a = position(&self.audio_output.primary);
            let b = position(&self.audio_output.secondary);
            self.audio_output.select_a.update(cx, |state, cx| {
                state.set_items(items.clone(), window, cx);
                state.set_selected_index(a.map(|i| IndexPath::default().row(i)), window, cx);
            });
            self.audio_output.select_b.update(cx, |state, cx| {
                state.set_items(items, window, cx);
                state.set_selected_index(b.map(|i| IndexPath::default().row(i)), window, cx);
            });
        }
        if let Some(device) = self
            .audio_output
            .devices
            .iter()
            .find(|d| d.id == self.audio_output.current)
        {
            let wanted = (device.volume * 100.).round();
            let slider = self.audio_output.volume.clone();
            if (slider.read(cx).value().start() - wanted).abs() > 0.5 {
                slider.update(cx, |state, cx| state.set_value(wanted, window, cx));
            }
        }
    }

    /// The device list beside the A/B comparison, or above it in a narrow window.
    pub(super) fn audio_output_panel(&mut self, columns: bool, cx: &mut Context<Self>) -> Div {
        let mode = self.ui_colors();
        let primary = color(mode, "--td-text-color-primary");
        let secondary = color(mode, "--td-text-color-secondary");
        let brand = color(mode, "--td-brand-color");
        let out = &self.audio_output;
        let mut sorted: Vec<&Device> = out.devices.iter().collect();
        sorted.sort_by_cached_key(|d| d.name.to_lowercase());
        let mut list = div().flex().flex_col().gap(px(10.));
        for device in sorted {
            let active = device.id == out.current;
            let id = device.id;
            let rate = if device.sample_rate >= 1000. {
                format!("{:.1}kHz", device.sample_rate / 1000.)
            } else {
                format!("{}Hz", device.sample_rate)
            };
            let tag = |text: String| {
                div()
                    .px(px(8.))
                    .py(px(1.))
                    .rounded_full()
                    .text_size(px(12.))
                    .bg(crate::skin::glass::sheet(0.10))
                    .text_color(secondary)
                    .child(text)
            };
            let mut item = div()
                .id(SharedString::from(format!("audio-device-{id}")))
                .flex()
                .flex_col()
                .gap(px(8.))
                .px(px(14.))
                .py(px(10.))
                .rounded(px(16.))
                .border_1()
                .border_color(crate::skin::glass::sheet(if active { 0.55 } else { 0.16 }))
                .bg(crate::skin::glass::sheet(if active { 0.16 } else { 0.06 }))
                .when(!active, |item| {
                    item.hover(|item| item.bg(crate::skin::glass::sheet(0.11)))
                })
                .cursor_pointer()
                .on_click(
                    cx.listener(move |this, _, window, cx| this.set_output_device(id, window, cx)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .flex_wrap()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .text_size(px(14.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(primary)
                                        .child(device.name.clone()),
                                )
                                .when(device.is_default, |row| {
                                    row.child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(brand)
                                            .child(self.t("settings.audioOutput.currentUsing")),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(6.))
                                .when(device.sample_rate > 0., |row| row.child(tag(rate)))
                                .when(device.channels > 0, |row| {
                                    row.child(tag(self
                                        .t("settings.audioOutput.channel")
                                        .replace("{count}", &device.channels.to_string())))
                                }),
                        ),
                );
            if active && device.volume_supported {
                item = item.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(div().text_size(px(14.)).child("🔊"))
                        .child(div().flex_1().child(crate::skin::colored_playback_slider(
                            &out.volume,
                            &out.volume_pressed,
                            false,
                            mode,
                            cx,
                            None,
                        )))
                        .child(
                            div()
                                .w(px(40.))
                                .text_size(px(12.))
                                .text_color(secondary)
                                .child(format!("{}%", (device.volume * 100.).round() as i32)),
                        ),
                );
            }
            if active {
                item = item.child(
                    div().flex().justify_end().child(
                        Button::new(SharedString::from(format!("audio-test-{id}")))
                            .label(self.t("settings.audioOutput.playTestSound"))
                            .outline()
                            .small()
                            .on_click(cx.listener(|this, _, window, cx| {
                                if audio_device::play_test_sound().is_err() {
                                    window.push_notification(
                                        Notification::error(
                                            this.t("settings.audioOutput.testPlayFailed"),
                                        ),
                                        cx,
                                    );
                                }
                            })),
                    ),
                );
            }
            list = list.child(item);
        }
        if let Some(error) = &out.error {
            list = list.child(
                div()
                    .text_size(px(13.))
                    .text_color(color(mode, "--td-error-color"))
                    .child(error.clone()),
            );
        }
        if out.devices.is_empty() && !out.loading {
            list = list.child(
                div()
                    .py(px(12.))
                    .text_size(px(13.))
                    .text_color(secondary)
                    .child(self.t("settings.audioOutput.noAudioDevice")),
            );
        }
        let channel = if out.channel_a { "A" } else { "B" };
        let select =
            |label: String, state: &Entity<SelectState<Vec<Choice>>>, placeholder: String| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(div().text_size(px(12.)).text_color(secondary).child(label))
                    .child(Select::new(state).placeholder(placeholder).small().w_full())
            };
        let ab = pane("audio-output-compare")
            .gap(px(12.))
            .child(section_title(self.t("settings.audioOutput.abCompareMode")))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(secondary)
                    .child(self.t("settings.audioOutput.abCompareTip")),
            )
            .child(select(
                self.t("settings.audioOutput.deviceAPrimary"),
                &out.select_a,
                self.t("settings.audioOutput.selectDeviceA"),
            ))
            .child(select(
                self.t("settings.audioOutput.deviceBSecondary"),
                &out.select_b,
                self.t("settings.audioOutput.selectDeviceB"),
            ))
            .child(
                Button::new("audio-ab-toggle")
                    .label(format!(
                        "{}  Alt+O",
                        self.t("settings.audioOutput.switchAB")
                            .replace("{channel}", channel)
                    ))
                    .primary()
                    .outline()
                    .small()
                    .w_full()
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_audio_ab(window, cx))),
            );
        let devices = pane("playback-audio-output")
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(section_title(self.t("settings.playback.audioOutput")))
                    .child(
                        Button::new("audio-refresh")
                            .label(if self.audio_output.loading {
                                "…"
                            } else {
                                "↻"
                            })
                            .ghost()
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| this.scan_audio_devices(cx))),
                    ),
            )
            .child(list);

        if columns {
            div()
                .flex()
                .items_stretch()
                .gap(px(14.))
                .child(devices.flex_1())
                .child(ab.w(px(SIDE_COLUMN)).flex_shrink_0())
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(devices)
                .child(ab)
        }
    }
}
