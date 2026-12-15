//! The music source tab of the sources page: what is in use now, the source cards, the quality
//! of the selected source and the global quality; or, with no source yet, how to get one.
//!
//! The choice is kept the way the original keeps it: `selectSources` and `selectQuality`
//! (`AppSettings`) and one quality per source (`sourceQualityMap`, shared with the download
//! dialog's remembered quality). Playback and downloads read it through `quality::preference`.
use super::effects_settings::{SIDE_COLUMN, pane, section_title};
use super::settings_page::Choice;
use super::*;
use crate::skin::{glass, glyph};
use gpui_kit::component::{
    IndexPath,
    select::{Select, SelectEvent, SelectState},
};

/// `QUALITY_ORDER` of the page: low to high; unknown names last.
fn quality_rank(quality: &str) -> u32 {
    match quality {
        "128k" => 1,
        "320k" => 2,
        "flac" => 3,
        "flac24bit" => 4,
        "hires" => 5,
        "atmos" => 6,
        "master" => 7,
        _ => 999,
    }
}

fn sorted(qualities: &[String]) -> Vec<String> {
    let mut list = qualities.to_vec();
    list.sort_by_key(|q| quality_rank(q));
    list
}

#[derive(Clone, Copy, PartialEq)]
enum Tier {
    Standard,
    Lossless,
    HiRes,
}
fn tier(quality: &str) -> Tier {
    match quality {
        "flac" | "flac24bit" => Tier::Lossless,
        "hires" | "atmos" | "master" => Tier::HiRes,
        _ => Tier::Standard,
    }
}

/// The global quality select and what it lists.
pub(super) struct MusicSourceUi {
    global: Entity<SelectState<Vec<Choice>>>,
    options: Vec<String>,
    /// The option shown; defaults to the highest common quality.
    selected: Option<String>,
    signature: String,
    /// The sources page shows its music sources tab, which leads, rather than its plugins.
    pub(super) sources_tab: bool,
}

impl MusicSourceUi {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Mio>) -> (Self, Vec<Subscription>) {
        let global = cx.new(|cx| SelectState::new(Vec::<Choice>::new(), None, window, cx));
        let subscription = cx.subscribe_in(&global, window, |this, _, event, _, cx| {
            if let SelectEvent::Confirm(Some(index)) = event
                && let Some(quality) = this.music_source_ui.options.get(*index).cloned()
            {
                this.apply_global_quality(&quality, cx);
            }
        });
        (
            Self {
                global,
                options: Vec::new(),
                selected: None,
                signature: String::new(),
                sources_tab: true,
            },
            vec![subscription],
        )
    }
}

/// One selectable source as the plugin declares it.
struct SourceOption {
    id: String,
    name: String,
    qualities: Vec<String>,
}

/// The source's picture or own mark; the initial where there is only the stock note.
fn source_logo(id: &str, name: &str) -> AnyElement {
    let provider = mio_music_sdk::provider(id);
    match provider.as_ref().and_then(|p| p.icon()) {
        Some(icon) if icon != "🎵" => Mio::plugin_source_icon(id, 40.),
        _ => div()
            .text_size(px(17.))
            .font_weight(FontWeight::BOLD)
            .child(
                name.chars()
                    .take(1)
                    .flat_map(char::to_uppercase)
                    .collect::<String>(),
            )
            .into_any_element(),
    }
}

impl Mio {
    fn source_options(&self) -> Vec<SourceOption> {
        self.online
            .as_ref()
            .map(|online| {
                online
                    .sources()
                    .iter()
                    .map(|s| SourceOption {
                        id: s.id.clone(),
                        name: s.name.clone(),
                        qualities: s.qualities.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The selected source (the first one while nothing valid is chosen) and its quality
    /// (`userSource`): the source's entry in the map, else `selectQuality`, else the shared playback default.
    fn selection(&self, options: &[SourceOption]) -> Option<(usize, Option<String>)> {
        let index = options
            .iter()
            .position(|s| s.id == self.app_settings.selected_source)
            .or(if options.is_empty() { None } else { Some(0) })?;
        let source = &options[index];
        let quality = self
            .song_view
            .downloads
            .preferred
            .get(&source.id)
            .filter(|q| source.qualities.contains(q))
            .or(Some(&self.app_settings.selected_quality).filter(|q| source.qualities.contains(q)))
            .or_else(|| crate::quality::default_quality(&source.qualities))
            .cloned();
        Some((index, quality))
    }

    /// `userSource.quality`: the selected source's quality, as the settings page shows it.
    pub(super) fn selected_music_quality(&self) -> Option<String> {
        let options = self.source_options();
        self.selection(&options).and_then(|(_, quality)| quality)
    }

    /// Pushes the choice to where playback reads it; called whenever preferences are saved.
    pub(super) fn sync_quality_preference(&self) {
        crate::quality::set_preference(crate::quality::Preference {
            per_source: self
                .song_view
                .downloads
                .preferred
                .clone()
                .into_iter()
                .collect(),
            selected_source: Some(self.app_settings.selected_source.clone())
                .filter(|s| !s.is_empty()),
            selected_quality: Some(self.app_settings.selected_quality.clone())
                .filter(|s| !s.is_empty()),
        });
    }

    /// `selectSource`: the source's saved quality if it is still declared, else the shared playback default.
    pub(super) fn select_music_source(&mut self, id: &str, cx: &mut Context<Self>) {
        let options = self.source_options();
        let Some(source) = options.iter().find(|s| s.id == id) else {
            return;
        };
        self.app_settings.selected_source = id.to_owned();
        if !source.qualities.is_empty() {
            let saved = self
                .song_view
                .downloads
                .preferred
                .get(id)
                .filter(|q| source.qualities.contains(q))
                .cloned();
            let quality = saved.unwrap_or_else(|| {
                crate::quality::default_quality(&source.qualities)
                    .cloned()
                    .unwrap_or_default()
            });
            self.song_view
                .downloads
                .preferred
                .insert(id.to_owned(), quality.clone());
            self.app_settings.selected_quality = quality;
        }
        self.save_preferences();
        cx.notify();
    }

    /// `selectQualityTag`.
    fn select_music_quality(&mut self, quality: &str, cx: &mut Context<Self>) {
        let options = self.source_options();
        let Some((index, _)) = self.selection(&options) else {
            return;
        };
        let id = options[index].id.clone();
        self.app_settings.selected_source = id.clone();
        self.app_settings.selected_quality = quality.to_owned();
        self.song_view
            .downloads
            .preferred
            .insert(id, quality.to_owned());
        self.save_preferences();
        cx.notify();
    }

    /// `applyGlobalQuality`: every source that offers it gets it.
    fn apply_global_quality(&mut self, quality: &str, cx: &mut Context<Self>) {
        let options = self.source_options();
        let current = self.selection(&options).map(|(index, _)| index);
        for source in &options {
            if source.qualities.iter().any(|q| q == quality) {
                self.song_view
                    .downloads
                    .preferred
                    .insert(source.id.clone(), quality.to_owned());
            }
        }
        if let Some(index) = current
            && options[index].qualities.iter().any(|q| q == quality)
        {
            self.app_settings.selected_source = options[index].id.clone();
            self.app_settings.selected_quality = quality.to_owned();
        }
        self.music_source_ui.selected = Some(quality.to_owned());
        self.save_preferences();
        cx.notify();
    }

    fn quality_name(&self, quality: &str) -> String {
        let key = match quality {
            "128k" => "settings.musicSource.quality128k",
            "320k" => "settings.musicSource.quality320k",
            "flac" => "settings.musicSource.qualityFlac",
            "flac24bit" => "settings.musicSource.qualityFlac24bit",
            "hires" => "settings.musicSource.qualityHires",
            "atmos" => "settings.musicSource.qualityAtmos",
            "master" => "settings.musicSource.qualityMaster",
            _ => return quality.to_owned(),
        };
        self.t(key)
    }

    fn quality_description(&self, quality: &str) -> String {
        let key = match quality {
            "128k" => "settings.musicSource.quality128kDesc",
            "320k" => "settings.musicSource.quality320kDesc",
            "flac" => "settings.musicSource.qualityFlacDesc",
            "flac24bit" => "settings.musicSource.qualityFlac24bitDesc",
            "hires" => "settings.musicSource.qualityHiresDesc",
            "atmos" => "settings.musicSource.qualityAtmosDesc",
            "master" => "settings.musicSource.qualityMasterDesc",
            _ => "settings.musicSource.qualityCustomDesc",
        };
        self.t(key)
    }

    /// Refills the global quality select when what it lists changed.
    fn sync_music_source_controls(
        &mut self,
        options: &[SourceOption],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Qualities every source offers, low to high.
        let common: Vec<String> = match options.split_first() {
            Some((first, rest)) => sorted(
                &first
                    .qualities
                    .iter()
                    .filter(|q| rest.iter().all(|s| s.qualities.contains(q)))
                    .cloned()
                    .collect::<Vec<_>>(),
            ),
            None => Vec::new(),
        };
        if self
            .music_source_ui
            .selected
            .as_ref()
            .is_none_or(|selected| !common.contains(selected))
        {
            self.music_source_ui.selected = common.last().cloned();
        }
        let signature = format!("{}|{}", common.join(","), self.english);
        if self.music_source_ui.signature != signature || self.music_source_ui.options != common {
            self.music_source_ui.signature = signature;
            self.music_source_ui.options = common.clone();
            let items: Vec<Choice> = common
                .iter()
                .enumerate()
                .map(|(i, q)| Choice(i, self.quality_name(q).into()))
                .collect();
            let position = self
                .music_source_ui
                .selected
                .as_ref()
                .and_then(|s| common.iter().position(|q| q == s));
            self.music_source_ui.global.update(cx, |state, cx| {
                state.set_items(items, window, cx);
                state.set_selected_index(position.map(|i| IndexPath::default().row(i)), window, cx);
            });
        }
    }

    /// With nothing to choose from yet: what to do about it, in three steps.
    fn music_source_empty(&self, height: f32, cx: &mut Context<Self>) -> AnyElement {
        let secondary = color(self.ui_colors(), "--td-text-color-secondary");
        let en = self.english;
        let tr = move |zh: &str, en_text: &str| if en { en_text } else { zh }.to_string();
        let step = |number: &'static str, title: String, text: String| {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.))
                .p(px(16.))
                .rounded(px(18.))
                .border_1()
                .border_color(crate::skin::glass::sheet(0.14))
                .bg(crate::skin::glass::sheet(0.06))
                .text_center()
                .child(
                    div()
                        .size(px(28.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .border_1()
                        .border_color(crate::skin::glass::sheet(0.30))
                        .bg(crate::skin::glass::sheet(0.14))
                        .text_size(px(13.))
                        .font_weight(FontWeight::BOLD)
                        .child(number),
                )
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(secondary)
                        .child(text),
                )
        };
        pane("music-source")
            .items_center()
            .justify_center()
            .gap(px(20.))
            .min_h(px(height))
            .p(px(28.))
            .child(
                div()
                    .size(px(72.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_1()
                    .border_color(crate::skin::glass::sheet(0.28))
                    .bg(crate::skin::glass::sheet(0.10))
                    .child(glyph("chajian").size(px(34.))),
            )
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("settings.musicSource.noPluginTitle")),
            )
            .child(
                div()
                    .w_full()
                    .max_w(px(720.))
                    .flex()
                    .items_stretch()
                    .gap(px(12.))
                    .child(step(
                        "1",
                        tr("启用插件", "Turn a plugin on"),
                        tr(
                            "启用或安装一个列表插件",
                            "Enable or install a music list plugin",
                        ),
                    ))
                    .child(step(
                        "2",
                        tr("完成配置", "Set it up"),
                        tr(
                            "服务器插件填写地址和账号",
                            "Server plugins need an address and account",
                        ),
                    ))
                    .child(step(
                        "3",
                        tr("回到这里", "Come back"),
                        tr("选择音乐源和音质", "Pick a source and quality"),
                    )),
            )
            .child(
                Button::new("music-go-plugins")
                    .label(self.t("settings.musicSource.goToPlugin"))
                    .primary()
                    .h(px(36.))
                    .px(px(22.))
                    .on_click(cx.listener(|this, _, _, cx| this.show_sources_tab(false, cx))),
            )
            .into_any_element()
    }

    pub(super) fn music_groups(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mode = self.ui_colors();
        let secondary = color(mode, "--td-text-color-secondary");
        let success = color(mode, "--td-success-color");
        let viewport = window.viewport_size();
        let options = self.source_options();
        if self.online.is_none() || options.is_empty() {
            // Fills what the tabs and the player leave of the window.
            let height = (f32::from(viewport.height) - 250.).clamp(380., 640.);
            return vec![self.music_source_empty(height, cx)];
        }
        self.sync_music_source_controls(&options, window, cx);
        let Some((selected_index, selected_quality)) = self.selection(&options) else {
            return Vec::new();
        };
        let selected_id = options[selected_index].id.clone();
        let selected_name = options[selected_index].name.clone();
        let plugin_name = self
            .online
            .as_ref()
            .map(|o| o.plugin.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| self.t("settings.musicSource.unknownPlugin"));
        let width = f32::from(viewport.width) - glass::SIDEBAR_WIDTH;
        let two_columns = width >= 800.;

        // The configuration as it stands: the plugin in use, the source and its quality.
        let stat = |label: String, value: String| {
            div()
                .flex_shrink_0()
                .min_w(px(112.))
                .flex()
                .flex_col()
                .px(px(14.))
                .border_l_1()
                .border_color(crate::skin::glass::sheet(0.14))
                .child(div().text_size(px(12.)).text_color(secondary).child(label))
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(value),
                )
        };
        let summary = pane("music-status")
            .flex_row()
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .pr(px(10.))
                    .child(
                        div()
                            .size(px(9.))
                            .flex_shrink_0()
                            .rounded_full()
                            .bg(success),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(
                                self.t("settings.musicSource.currentConfig")
                                    .replace("{name}", &plugin_name),
                            ),
                    )
                    .child(
                        plugin_manager::chip(self.t("settings.musicSource.enabled"), success)
                            .flex_shrink_0(),
                    ),
            )
            .child(stat(
                self.t("settings.musicSource.musicSourceLabel"),
                selected_name.clone(),
            ))
            .child(stat(
                self.t("settings.musicSource.qualityLabel"),
                selected_quality
                    .as_deref()
                    .map(|q| self.quality_name(q))
                    .unwrap_or_default(),
            ));

        // Source cards, as many abreast as the column holds.
        let mut cards = div().flex().flex_wrap().gap(px(10.));
        for source in &options {
            let active = source.id == selected_id;
            let id = source.id.clone();
            let own_quality = self
                .song_view
                .downloads
                .preferred
                .get(&source.id)
                .cloned()
                .or_else(|| active.then(|| selected_quality.clone()).flatten());
            let tag = own_quality.map(|quality| {
                let fg: Hsla = match tier(&quality) {
                    Tier::Standard => secondary,
                    Tier::Lossless => crate::skin::glass::lit(),
                    Tier::HiRes => rgb(0xffd28c).into(),
                };
                plugin_manager::chip(self.quality_name(&quality), fg)
            });
            cards = cards.child(
                div()
                    .id(SharedString::from(format!("source-card-{id}")))
                    .flex_grow(1.)
                    .flex_basis(px(200.))
                    .max_w(px(320.))
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .p(px(12.))
                    .rounded(px(18.))
                    .border_1()
                    .border_color(crate::skin::glass::sheet(if active { 0.60 } else { 0.16 }))
                    .bg(crate::skin::glass::sheet(if active { 0.18 } else { 0.06 }))
                    .cursor_pointer()
                    .hover(move |card| {
                        card.bg(crate::skin::glass::sheet(if active { 0.20 } else { 0.11 }))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.select_music_source(&id, cx)))
                    .child(
                        div()
                            .size(px(40.))
                            .flex_shrink_0()
                            .rounded(px(13.))
                            .overflow_hidden()
                            .bg(crate::skin::glass::sheet(0.12))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(source_logo(&source.id, &source.name)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(source.name.clone()),
                            )
                            .child(div().flex().mt(px(2.)).children(tag)),
                    )
                    .child(
                        div()
                            .size(px(20.))
                            .flex_shrink_0()
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .border_1()
                            .border_color(crate::skin::glass::sheet(if active { 1. } else { 0.30 }))
                            .when(active, |mark| {
                                mark.bg(crate::skin::glass::lit())
                                    .text_color(color(mode, "--td-text-color-anti"))
                                    .text_size(px(12.))
                                    .child("✓")
                            }),
                    ),
            );
        }
        let sources = pane("music-source")
            .gap(px(12.))
            .child(section_title(
                self.t("settings.musicSource.musicSourceSelect"),
            ))
            .child(cards);

        // Quality of the selected source, one row each.
        let declared = sorted(&options[selected_index].qualities);
        let quality = (!declared.is_empty()).then(|| {
            let mut rows = div().flex().flex_col().gap(px(4.));
            for quality in &declared {
                let active = selected_quality.as_deref() == Some(quality.as_str());
                let value = quality.clone();
                rows =
                    rows.child(
                        div()
                            .id(SharedString::from(format!("quality-tag-{quality}")))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .px(px(14.))
                            .py(px(6.))
                            .rounded_full()
                            .border_1()
                            .border_color(crate::skin::glass::sheet(if active { 0.50 } else { 0. }))
                            .when(active, |row| {
                                row.bg(crate::skin::glass::sheet(0.18))
                                    .font_weight(FontWeight::SEMIBOLD)
                            })
                            .cursor_pointer()
                            .hover(move |row| {
                                row.bg(crate::skin::glass::sheet(if active { 0.20 } else { 0.10 }))
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.select_music_quality(&value, cx)
                            }))
                            .child(div().min_w_0().truncate().child(self.quality_name(quality)))
                            .when(active, |row| row.child("✓")),
                    );
            }
            pane("music-quality")
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(8.))
                        .child(section_title(self.t("settings.musicSource.qualitySelect")))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(13.))
                                .text_color(secondary)
                                .child(selected_name),
                        ),
                )
                .child(rows)
                .when_some(selected_quality.clone(), |group, quality| {
                    group.child(
                        div()
                            .px(px(4.))
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(secondary)
                            .child(self.quality_description(&quality)),
                    )
                })
        });

        // Global quality: what every source offers.
        let global = (!self.music_source_ui.options.is_empty()).then(|| {
            pane("music-global-quality")
                .gap(px(10.))
                .child(section_title(self.t("settings.musicSource.globalQuality")))
                .child(Select::new(&self.music_source_ui.global).w_full())
        });

        let side = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .map(|side| {
                if two_columns {
                    side.w(px(SIDE_COLUMN)).flex_shrink_0()
                } else {
                    side.w_full()
                }
            })
            .children(quality)
            .children(global);
        let columns = div()
            .flex()
            .gap(px(12.))
            .map(|row| {
                if two_columns {
                    row.items_stretch().child(sources.flex_1())
                } else {
                    row.flex_col().child(sources)
                }
            })
            .child(side);

        vec![
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .pb(px(20.))
                .child(summary)
                .child(columns)
                .into_any_element(),
        ]
    }
}
