//! The "选择下载线路" dialog of an update: GitHub is slow or out of reach on some networks, so
//! before the package is fetched GitHub and a few accelerators are measured and the fastest is
//! chosen for the download. The choice can be changed by hand and the measuring redone.
use super::*;
use crate::updater::{self, MIRRORS};
use gpui_kit::component::WindowExt;

#[derive(Clone, Copy, PartialEq)]
enum Probe {
    Testing,
    Ms(u64),
    Failed,
}

pub(super) struct MirrorDialog {
    parent: WeakEntity<Mio>,
    url: String,
    version: String,
    english: bool,
    colors: crate::skin::Colors,
    results: Vec<Probe>,
    selected: usize,
    /// The choice was made by hand, so a faster result no longer moves it.
    manual: bool,
    round: u64,
}

impl Mio {
    /// Opens the route dialog for the pending update; "开始下载" then starts the download.
    pub(super) fn open_update_mirrors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(update) = self.update_ui.update.clone() else {
            return;
        };
        let english = self.english;
        let colors = self.ui_colors();
        let parent = cx.weak_entity();
        let entity = cx.new(|cx| {
            let mut dialog = MirrorDialog {
                parent,
                url: update.url,
                version: update.version,
                english,
                colors,
                results: Vec::new(),
                selected: 0,
                manual: false,
                round: 0,
            };
            dialog.probe_all(cx);
            dialog
        });
        window.open_dialog(cx, move |dialog, window, _| {
            let width = f32::from(window.viewport_size().width);
            dialog
                .w(px((width - 32.).min(460.)))
                .margin_top(((window.viewport_size().height - px(480.)).max(px(24.))) / 2.)
                .rounded(px(22.))
                .p(px(24.))
                .gap(px(0.))
                .bg(glass_dialog_bg(colors))
                .border_color(glass_dialog_border(colors))
                .overlay_tint(black().opacity(0.45))
                .when(cfg!(target_os = "macos"), |dialog| {
                    dialog
                        .overlay_filter(8., 1.4)
                        .surface_filter(6.56, 1.8, px(22.))
                })
                .close_button(false)
                .on_ok(|_, _, _| false)
                .child(entity.clone())
        });
    }
}

impl MirrorDialog {
    fn tr(&self, zh: &'static str, en: &'static str) -> &'static str {
        if self.english { en } else { zh }
    }

    fn mirror_name(&self, index: usize) -> String {
        match (index, self.english) {
            (0, true) => "GitHub (direct)".into(),
            (0, false) => "GitHub 直连".into(),
            _ => MIRRORS[index].name.into(),
        }
    }

    /// The index of the quickest answer so far.
    fn fastest(&self) -> Option<usize> {
        self.results
            .iter()
            .enumerate()
            .filter_map(|(index, probe)| match probe {
                Probe::Ms(ms) => Some((index, *ms)),
                _ => None,
            })
            .min_by_key(|(_, ms)| *ms)
            .map(|(index, _)| index)
    }

    fn testing(&self) -> bool {
        self.results.contains(&Probe::Testing)
    }

    /// Measures every route at once; answers of an older round are dropped.
    fn probe_all(&mut self, cx: &mut Context<Self>) {
        self.round += 1;
        let round = self.round;
        self.results = vec![Probe::Testing; MIRRORS.len()];
        for (index, mirror) in MIRRORS.iter().enumerate() {
            let url = self.url.clone();
            cx.spawn(async move |this, cx| {
                let ms = cx
                    .background_executor()
                    .spawn(async move { updater::probe(&url, mirror.prefix) })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if this.round != round {
                        return;
                    }
                    this.results[index] = ms.map_or(Probe::Failed, Probe::Ms);
                    if !this.manual
                        && let Some(best) = this.fastest()
                    {
                        this.selected = best;
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }

    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prefix = MIRRORS[self.selected].prefix.to_owned();
        window.close_dialog(cx);
        let _ = self
            .parent
            .update(cx, |mio, cx| mio.download_and_install(prefix, cx));
    }
}

impl Render for MirrorDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = self.colors;
        let primary = color(colors, "--td-text-color-primary");
        let secondary = color(colors, "--td-text-color-secondary");
        let brand = color(colors, "--td-brand-color");
        let fastest = self.fastest();
        let usable = self.results.get(self.selected) != Some(&Probe::Failed);
        let rows = (0..MIRRORS.len()).map(|index| {
            let active = self.selected == index;
            let probe = self.results.get(index).copied().unwrap_or(Probe::Testing);
            let speed = match probe {
                Probe::Testing => self.tr("测速中…", "Testing…").to_owned(),
                Probe::Ms(ms) => format!("{ms} ms"),
                Probe::Failed => self.tr("不可用", "Failed").to_owned(),
            };
            gpui_kit::base::Button::new(SharedString::from(format!("update-route-{index}")))
                .accessibility_label(self.mirror_name(index))
                .aria_selected(active)
                .w_full()
                .flex()
                .items_center()
                .gap(px(12.))
                .px(px(14.))
                .py(px(11.))
                .rounded(px(12.))
                .border_1()
                .border_color(if active {
                    brand.opacity(0.55)
                } else {
                    primary.opacity(0.08)
                })
                .bg(if active {
                    brand.opacity(0.12)
                } else {
                    primary.opacity(0.03)
                })
                .child(
                    div()
                        .size(px(14.))
                        .flex_shrink_0()
                        .rounded_full()
                        .border_1()
                        .border_color(if active { brand } else { primary.opacity(0.3) })
                        .when(active, |dot| dot.bg(brand)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.))
                        .text_color(primary)
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(self.mirror_name(index)),
                )
                .when(fastest == Some(index), |row| {
                    row.child(
                        div()
                            .text_size(px(11.))
                            .text_color(color(colors, "--td-success-color"))
                            .child(self.tr("最快", "Fastest")),
                    )
                })
                .child(
                    div()
                        .w(px(72.))
                        .text_size(px(12.))
                        .text_color(if matches!(probe, Probe::Ms(_)) {
                            primary.opacity(0.8)
                        } else {
                            secondary
                        })
                        .child(speed),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected = index;
                    this.manual = true;
                    cx.notify();
                }))
        });
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(primary)
                    .child(self.tr("选择下载线路", "Choose a download route")),
            )
            .child(
                div()
                    .mt(px(4.))
                    .text_size(px(12.))
                    .text_color(secondary)
                    .child(format!("v{}", self.version)),
            )
            .child(
                div()
                    .mt(px(10.))
                    .mb(px(14.))
                    .text_size(px(12.5))
                    .line_height(relative(1.5))
                    .text_color(secondary)
                    .child(self.tr(
                        "GitHub 较慢时可选延迟最低的加速地址；安装包有签名校验，经加速地址下载同样安全。",
                        "If GitHub is slow, pick the lowest-latency mirror. The package is signature-checked, so a mirror is just as safe.",
                    )),
            )
            .child(div().flex().flex_col().gap(px(8.)).children(rows))
            .child(
                div()
                    .mt(px(18.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        Button::new("update-route-retest")
                            .label(self.tr("重新测速", "Test again"))
                            .ghost()
                            .disabled(self.testing())
                            .on_click(cx.listener(|this, _, _, cx| this.probe_all(cx))),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(
                                Button::new("update-route-cancel")
                                    .label(self.tr("取消", "Cancel"))
                                    .ghost()
                                    .on_click(|_, window, cx| window.close_dialog(cx)),
                            )
                            .child(
                                Button::new("update-route-start")
                                    .label(self.tr("开始下载", "Download"))
                                    .primary()
                                    .disabled(!usable)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.start(window, cx)
                                    })),
                            ),
                    ),
            )
    }
}
