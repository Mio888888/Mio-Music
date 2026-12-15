//! The settings page: one page of the rail, with the appearance, playback, hotkey and storage
//! settings as sections of a single scroll and a strip of chips at the top that jumps to them.
//!
//! The original passes its settings search through a `TitleBarControls` slot that does not
//! exist, so the search box never appears in its window; none is drawn here either.
use super::*;
use gpui_kit::component::{
    IndexPath,
    input::{InlineToken, InputContent},
    searchable_list::DropdownStyle,
    select::{Select, SelectEvent, SelectItem, SelectState},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Category {
    Appearance,
    Playlist,
    Effects,
    Hotkeys,
    Plugins,
    Music,
    Storage,
    About,
}

impl Category {
    pub const ALL: [Category; 8] = [
        Self::Appearance,
        Self::Playlist,
        Self::Effects,
        Self::Hotkeys,
        Self::Plugins,
        Self::Music,
        Self::Storage,
        Self::About,
    ];
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|c| *c == self).unwrap_or(0)
    }
    fn label_key(self) -> &'static str {
        match self {
            Self::Appearance => "settings.musicSource.navAppearance",
            Self::Playlist => "settings.musicSource.navPlaylist",
            Self::Effects => "settings.musicSource.navEffects",
            Self::Hotkeys => "settings.musicSource.navHotkeys",
            Self::Plugins => "settings.musicSource.navPlugins",
            Self::Music => "settings.musicSource.navMusic",
            Self::Storage => "settings.musicSource.navStorage",
            Self::About => "settings.musicSource.navAbout",
        }
    }
}

/// One entry of a select; the value is its position.
#[derive(Clone)]
pub(super) struct Choice(pub usize, pub SharedString);
impl SelectItem for Choice {
    type Value = usize;
    fn title(&self) -> SharedString {
        self.1.clone()
    }
    fn value(&self) -> &usize {
        &self.0
    }
}

pub(super) const LANGUAGES: [&str; 3] = ["system", "zh-CN", "en-US"];
pub(super) const POSITIONS: [&str; 4] = ["left", "center", "right", "both"];
pub(super) const DESKTOP_WEIGHTS: [u32; 5] = [400, 500, 600, 700, 800];

pub(super) fn normalize_lyric_families(value: &str) -> String {
    let mut fonts = Vec::new();
    for font in value.split([',', '，']).map(str::trim) {
        if !font.is_empty() && !fonts.contains(&font) {
            fonts.push(font);
        }
    }
    fonts.join(", ")
}

pub(super) fn font_input_content(value: &str) -> InputContent {
    let value = normalize_lyric_families(value);
    // Each selected font owns its hidden separator, including the last one.
    // New keyboard input is a separate draft instead of extending that font.
    let text = value
        .split(", ")
        .filter(|font| !font.is_empty())
        .map(|font| format!("{font}, "))
        .collect::<String>();
    let mut content = InputContent::new(text.clone());
    let mut offset = 0;
    for part in text.split_inclusive(", ") {
        let font = part.trim_end_matches(", ");
        if !font.is_empty() {
            content = match content.with_token(
                offset..offset + part.len(),
                InlineToken::new(font.to_owned(), part.to_owned()).with_label(font.to_owned()),
            ) {
                Ok(content) => content,
                Err(_) => return InputContent::new(value),
            };
        }
        offset += part.len();
    }
    content
}

/// The sections of the settings page, in the order of its chips.
const SECTIONS: [Category; 4] = [
    Category::Appearance,
    Category::Playlist,
    Category::Storage,
    Category::Hotkeys,
];

/// The content width from which the cards of a section stand in two columns.
const TWO_COLUMNS_FROM: f32 = 900.;

pub(super) struct SettingsUi {
    /// The settings page scrolls as one; the other pages keep a position per category.
    pub page_scroll: ScrollHandle,
    /// The section the page shows, an index into `SECTIONS`.
    pub section: usize,
    /// One scroll position per page, kept while the page is open (`scrollPositions`).
    pub scrolls: [ScrollHandle; 8],
    pub language: Entity<SelectState<Vec<Choice>>>,
    pub lyric_family: Entity<InputState>,
    pub font_menu_open: bool,
    pub font_menu_cursor: Option<usize>,
    pub font_menu_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub font_menu_scroll: ScrollHandle,
    pub font_menu_context: Option<gpui_kit::base::DeferredPopover>,
    pub lyric_weight: Entity<SliderState>,
    pub lyric_weight_pressed: Rc<Cell<bool>>,
    pub desktop_weight: Entity<SelectState<Vec<Choice>>>,
    pub desktop_position: Entity<SelectState<Vec<Choice>>>,
    pub desktop_color: Entity<InputState>,
    pub filename: Entity<InputState>,
    /// What the desktop lyric controls show and write (see `settings_desktop_style`).
    pub desktop_style: crate::shell::desktop_lyric::LyricOption,
}

fn language_choices(english: bool) -> Vec<Choice> {
    ["languageSystem", "languageZhCN", "languageEnUS"]
        .iter()
        .enumerate()
        .map(|(i, key)| Choice(i, i18n::text(english, &format!("settings.{key}")).into()))
        .collect()
}
fn weight_choices(english: bool) -> Vec<Choice> {
    [
        "fontWeightThin",
        "fontWeightMedium",
        "fontWeightSemibold",
        "fontWeightBold",
        "fontWeightExtraBold",
    ]
    .iter()
    .enumerate()
    .map(|(i, key)| {
        Choice(
            i,
            i18n::text(english, &format!("settings.desktopLyric.{key}")).into(),
        )
    })
    .collect()
}
fn position_choices(english: bool) -> Vec<Choice> {
    [
        "positionLeft",
        "positionCenter",
        "positionRight",
        "positionBoth",
    ]
    .iter()
    .enumerate()
    .map(|(i, key)| {
        Choice(
            i,
            i18n::text(english, &format!("settings.desktopLyric.{key}")).into(),
        )
    })
    .collect()
}

impl SettingsUi {
    pub fn new(
        preferences: &Preferences,
        window: &mut Window,
        cx: &mut Context<Mio>,
    ) -> (Self, Vec<Subscription>) {
        let english = preferences.english();
        let app = &preferences.app;
        let language_index = preferences
            .language
            .as_deref()
            .and_then(|l| LANGUAGES.iter().position(|v| *v == l))
            .unwrap_or(if preferences.english { 2 } else { 1 });
        let language = cx.new(|cx| {
            SelectState::new(
                language_choices(english),
                Some(IndexPath::default().row(language_index)),
                window,
                cx,
            )
        });
        let desktop_weight = cx.new(|cx| {
            SelectState::new(
                weight_choices(english),
                Some(IndexPath::default().row(3)),
                window,
                cx,
            )
        });
        let desktop_position = cx.new(|cx| {
            SelectState::new(
                position_choices(english),
                Some(IndexPath::default().row(1)),
                window,
                cx,
            )
        });
        let family = app.lyric_font_family.clone();
        let lyric_family = cx.new(|cx| {
            let mut state = InputState::new(window, cx)
                .placeholder(i18n::text(english, "settings.lyricFont.selectFont"));
            state.set_value(font_input_content(&family), window, cx);
            state
        });
        let weight = app.lyric_font_weight as f32;
        let lyric_weight = cx.new(|_| {
            SliderState::new()
                .min(100.)
                .max(900.)
                .step(100.)
                .default_value(weight)
        });
        let desktop_color = cx.new(|cx| InputState::new(window, cx));
        let template = app.filename_template.clone();
        let filename = cx.new(|cx| {
            let mut state = InputState::new(window, cx)
                .placeholder(i18n::text(english, "settings.storage.filenamePlaceholder"));
            state.set_value(template, window, cx);
            state
        });
        let mut subscriptions = Vec::new();
        subscriptions.push(
            cx.subscribe_in(&language, window, |this, _, event, window, cx| {
                if let SelectEvent::Confirm(Some(index)) = event {
                    this.set_language(LANGUAGES[(*index).min(2)], window, cx);
                }
            }),
        );
        subscriptions.push(cx.subscribe_in(
            &lyric_family,
            window,
            |this, state, event, window, cx| {
                match event {
                    InputEvent::PressEnter { .. } => {
                        let content = state.read(cx).content();
                        let mut values = content
                            .tokens()
                            .iter()
                            .map(|span| span.token().label().to_string())
                            .collect::<Vec<_>>();
                        // A draft may also be typed before or between atomic tags.
                        // Read the untagged ranges so it never merges into a font name.
                        let mut offset = 0;
                        for span in content.tokens() {
                            let range = span.range();
                            values.push(content.text()[offset..range.start].to_owned());
                            offset = range.end;
                        }
                        values.push(content.text()[offset..].to_owned());
                        this.set_lyric_families(&values.join(", "), window, cx);
                    }
                    InputEvent::Change => {
                        // Typing only changes the draft. Keyboard deletion of selected
                        // tokens does update the persisted selection, like TDesign.
                        let selected = state
                            .read(cx)
                            .tokens()
                            .iter()
                            .map(|span| span.token().label().as_ref())
                            .collect::<Vec<_>>()
                            .join(", ");
                        let selected = if selected.is_empty() {
                            "lyricfont".to_owned()
                        } else {
                            selected
                        };
                        if this.app_settings.lyric_font_family != selected {
                            this.app_settings.lyric_font_family = selected;
                            this.save_preferences();
                        }
                        this.set_font_menu_open(true, cx);
                        this.settings_ui.font_menu_cursor = None;
                        cx.notify();
                    }
                    InputEvent::Blur => {
                        this.set_font_menu_open(false, cx);
                        // Closing the original filter does not create its pending option.
                        let value = this.app_settings.lyric_font_family.clone();
                        state.update(cx, |state, cx| {
                            state.set_value(font_input_content(&value), window, cx);
                        });
                    }
                    _ => {}
                }
            },
        ));
        subscriptions.push(
            cx.subscribe_in(&lyric_weight, window, |this, _, event, _, cx| {
                let (value, release) = match event {
                    SliderEvent::Change(v) => (v.start(), false),
                    SliderEvent::Release(v) => (v.start(), true),
                };
                this.app_settings.lyric_font_weight =
                    ((value / 100.).round() as u32 * 100).clamp(100, 900);
                if release {
                    this.save_preferences();
                }
                cx.notify();
            }),
        );
        subscriptions.push(
            cx.subscribe_in(&desktop_weight, window, |this, _, event, _, cx| {
                if let SelectEvent::Confirm(Some(index)) = event {
                    let weight = DESKTOP_WEIGHTS[(*index).min(4)];
                    this.change_desktop_lyric_option(|o| o.font_weight = weight, cx);
                }
            }),
        );
        subscriptions.push(
            cx.subscribe_in(&desktop_position, window, |this, _, event, _, cx| {
                if let SelectEvent::Confirm(Some(index)) = event {
                    let position = POSITIONS[(*index).min(3)].to_string();
                    this.change_desktop_lyric_option(|o| o.position = position, cx);
                }
            }),
        );
        subscriptions.push(
            cx.subscribe_in(&desktop_color, window, |this, state, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = state.read(cx).value().trim().to_string();
                    if crate::shell::desktop_lyric::color_is_valid(&value) {
                        this.change_desktop_lyric_option(|o| o.main_color = value, cx);
                    }
                }
            }),
        );
        subscriptions.push(
            cx.subscribe_in(&filename, window, |this, state, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = state.read(cx).value().to_string();
                    this.app_settings.filename_template = if value.is_empty() {
                        "%t - %s".into()
                    } else {
                        value
                    };
                    if let Some(manager) = &this.song_view.downloads.manager {
                        manager.set_filename_template(&this.app_settings.filename_template);
                    }
                    this.save_preferences();
                    cx.notify();
                }
            }),
        );
        (
            Self {
                page_scroll: ScrollHandle::new(),
                section: 0,
                scrolls: std::array::from_fn(|_| ScrollHandle::new()),
                language,
                lyric_family,
                font_menu_open: false,
                font_menu_cursor: None,
                font_menu_bounds: Rc::new(Cell::new(Bounds::default())),
                font_menu_scroll: ScrollHandle::new(),
                font_menu_context: None,
                lyric_weight,
                lyric_weight_pressed: Rc::new(Cell::new(false)),
                desktop_weight,
                desktop_position,
                desktop_color,
                filename,
                desktop_style: Default::default(),
            },
            subscriptions,
        )
    }
}

impl Mio {
    pub(super) fn settings_select(
        &self,
        state: &Entity<SelectState<Vec<Choice>>>,
    ) -> Select<Vec<Choice>> {
        let mode = self.ui_colors();
        Select::new(state)
            .menu_style(self.settings_dropdown_style())
            .menu_max_h(px(300.))
            .bg(color(mode, "--td-bg-color-specialcomponent"))
            .border_color(color(mode, "--td-border-level-2-color"))
            .rounded(px(3.))
            .text_size(px(14.))
            .line_height(px(22.))
            .icon(
                icon("TD-Down")
                    .size(px(16.))
                    .text_color(color(mode, "--td-text-color-secondary")),
            )
    }

    pub(super) fn settings_dropdown_style(&self) -> DropdownStyle {
        let mode = self.ui_colors();
        let shadows = match mode.mode {
            Mode::Light => vec![
                BoxShadow::new(px(0.), px(3.), black().opacity(0.05))
                    .blur_radius(px(7.))
                    .spread_radius(px(2.)),
                BoxShadow::new(px(0.), px(8.), black().opacity(0.06))
                    .blur_radius(px(5.))
                    .spread_radius(px(1.)),
                BoxShadow::new(px(0.), px(5.), black().opacity(0.10))
                    .blur_radius(px(2.5))
                    .spread_radius(px(-3.)),
            ],
            Mode::Dark => vec![
                BoxShadow::new(px(0.), px(8.), black().opacity(0.12)).blur_radius(px(5.)),
                BoxShadow::new(px(0.), px(3.), black().opacity(0.10)).blur_radius(px(7.)),
                BoxShadow::new(px(0.), px(5.), black().opacity(0.16)).blur_radius(px(2.5)),
            ],
        };
        DropdownStyle {
            surface: div()
                .bg(color(mode, "--mobile-glass-bg-strong"))
                .rounded(px(6.))
                .shadow(shadows)
                .style()
                .clone(),
            item: div()
                .h(px(28.))
                .min_h(px(28.))
                .py(px(0.))
                .px(px(8.))
                .rounded(px(3.))
                .text_size(px(14.))
                .line_height(px(22.))
                .text_color(color(mode, "--td-text-color-primary"))
                .style()
                .clone(),
            selected: div()
                .bg(color(mode, "--td-brand-color-light"))
                .text_color(color(mode, "--td-brand-color"))
                .style()
                .clone(),
            hover: div()
                .bg(color(mode, "--td-bg-color-container-hover"))
                .style()
                .clone(),
            padding: px(6.),
            spacing: px(2.),
            offset: px(8.),
            show_check: false,
        }
    }

    /// The language select: `system` follows the operating system.
    pub(super) fn set_language(
        &mut self,
        language: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.language = language.to_string();
        self.english = match language {
            "en-US" => true,
            "zh-CN" => false,
            _ => crate::platform::system_is_english(),
        };
        // List plugins follow the interface language: tell them and refresh their texts.
        if let Some(store) = &self.store
            && let Err(error) = crate::list_plugins::apply_language(store, self.english)
        {
            eprintln!("list plugins: {error}");
        }
        self.refresh_installed_plugins();
        self.apply_language(window, cx);
    }

    /// Refreshes everything that holds translated text of its own.
    pub(super) fn apply_language(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_background_controls(window, cx);
        self.sync_backdrop_controls(window, cx);
        self.save_preferences();
        let placeholder = self.t("common.searchMusicArtist");
        self.search.update(cx, |state, cx| {
            state.set_placeholder(placeholder, window, cx);
        });
        let task_placeholder = self.t("download.searchTask");
        self.song_view.downloads.search.update(cx, |state, cx| {
            state.set_placeholder(task_placeholder, window, cx);
        });
        let english = self.english;
        let ui = &self.settings_ui;
        ui.language.update(cx, |state, cx| {
            state.set_items(language_choices(english), window, cx)
        });
        ui.desktop_weight.update(cx, |state, cx| {
            state.set_items(weight_choices(english), window, cx)
        });
        ui.desktop_position.update(cx, |state, cx| {
            state.set_items(position_choices(english), window, cx)
        });
        let font_placeholder = i18n::text(english, "settings.lyricFont.selectFont");
        ui.lyric_family.update(cx, |state, cx| {
            state.set_placeholder(font_placeholder, window, cx)
        });
        let name_placeholder = i18n::text(english, "settings.storage.filenamePlaceholder");
        ui.filename.update(cx, |state, cx| {
            state.set_placeholder(name_placeholder, window, cx)
        });
        cx.notify();
    }

    /// The window's traffic lights, at the top-left of every wide desktop window. They are the
    /// only window buttons everywhere but on Windows, which has [`Self::caption_buttons`].
    pub(super) fn traffic_lights(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        if cfg!(target_os = "windows") {
            return self.caption_buttons(window, cx);
        }
        let light =
            |id: &'static str, label: String, base: u32, hover: u32| -> gpui_kit::base::Button {
                gpui_kit::base::Button::new(id)
                    .accessibility_label(label)
                    .size(px(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .group(id)
                    .child(
                        div()
                            .size(px(12.))
                            .rounded_full()
                            .bg(rgb(base))
                            .group_hover(id, move |style| style.bg(rgb(hover))),
                    )
            };
        div()
            .id("traffic-lights")
            .test_support()
            .absolute()
            // Centred over the 80px rail, above the destinations.
            .top(px(12.))
            .left(px(10.))
            .flex()
            // The window drag handles underneath must not see these presses.
            .occlude()
            .child(
                light("close", self.t("common.titleBar.close"), 0xff5f57, 0xff3b30)
                    .on_click(cx.listener(|this, _, window, cx| this.request_close(window, cx))),
            )
            .child(
                light(
                    "minimize",
                    self.t("common.titleBar.minimize"),
                    0xffbd2e,
                    0xff9500,
                )
                .on_click(|_, window, _| window.minimize_window()),
            )
            .child(
                light(
                    "maximize",
                    self.t("common.titleBar.maximize"),
                    0x28ca42,
                    0x30d158,
                )
                .on_click(|_, window, _| window.zoom_window()),
            )
            .into_any_element()
    }

    /// Windows' minimize, maximize and close buttons, at the top-right of the window in line
    /// with the header's tools (the header leaves the room, see `platform::caption_reserve`).
    fn caption_buttons(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let mode = self.ui_colors();
        let maximized = window.is_maximized();
        let button = |id: &'static str,
                      label: String,
                      glyph: &'static str,
                      hover: Hsla,
                      hover_text: Option<Hsla>| {
            gpui_kit::base::Button::new(id)
                .accessibility_label(label)
                .w(px(40.))
                .h(px(32.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .cursor_pointer()
                .text_color(color(mode, "--td-text-color-secondary"))
                .hover(move |style| {
                    style
                        .bg(hover)
                        .text_color(hover_text.unwrap_or(color(mode, "--td-text-color-primary")))
                })
                .child(icon(glyph).size(px(16.)))
        };
        div()
            .id("caption-buttons")
            .test_support()
            .absolute()
            // In line with the header's tools: 70px high, 32px buttons.
            .top(px(19.))
            .right(px(crate::platform::WINDOWS_CAPTION_MARGIN))
            .flex()
            .gap(px(2.))
            // The window drag handles underneath must not see these presses.
            .occlude()
            .child(
                button(
                    "minimize",
                    self.t("common.titleBar.minimize"),
                    "WindowMinimize",
                    rgba(0x7d7d7d2e).into(),
                    None,
                )
                .on_click(|_, window, _| window.minimize_window()),
            )
            .child(
                button(
                    "maximize",
                    self.t("common.titleBar.maximize"),
                    if maximized {
                        "WindowRestore"
                    } else {
                        "WindowMaximize"
                    },
                    rgba(0x7d7d7d2e).into(),
                    None,
                )
                .on_click(|_, window, _| crate::platform::toggle_maximize(window)),
            )
            .child(
                button(
                    "close",
                    self.t("common.titleBar.close"),
                    "WindowClose",
                    rgb(0xe81123).into(),
                    Some(crate::skin::glass::lit()),
                )
                .on_click(cx.listener(|this, _, window, cx| this.request_close(window, cx))),
            )
            .into_any_element()
    }

    /// The settings page: a strip of chips, one per section, and the section that is picked.
    /// On a wide window the cards of a section stand side by side.
    pub(super) fn settings_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mode = self.ui_colors();
        let content_width =
            f32::from(window.viewport_size().width) - crate::skin::glass::SIDEBAR_WIDTH;
        let columns = content_width >= TWO_COLUMNS_FROM;
        // The shortcut cards stand one under the other; their rows need more room to stand two
        // to a line.
        let wide = content_width >= 1080.;
        let active = self.settings_ui.section.min(SECTIONS.len() - 1);
        let mut chips = div()
            .relative()
            .flex()
            .flex_shrink_0()
            .gap(px(2.))
            .p(px(3.))
            .rounded_full()
            .bg(crate::skin::glass::sheet(0.07))
            .border_1()
            .border_color(crate::skin::glass::sheet(0.14))
            .child(self.pills.settings.slider(999.));
        for (index, category) in SECTIONS.into_iter().enumerate() {
            let selected = index == active;
            chips = chips.child(
                gpui_kit::base::Button::new(SharedString::from(format!("settings-jump-{index}")))
                    .accessibility_label(self.t(category.label_key()))
                    .relative()
                    .h(px(26.))
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color(
                        mode,
                        if selected {
                            "--td-text-color-primary"
                        } else {
                            "--td-text-color-secondary"
                        },
                    ))
                    .when(selected, |chip| chip.child(self.pills.settings.mark()))
                    .child(self.t(category.label_key()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.settings_ui.section != index {
                            this.set_font_menu_open(false, cx);
                            this.settings_ui.section = index;
                            // Each section starts at its top.
                            this.settings_ui
                                .page_scroll
                                .set_offset(point(px(0.), px(0.)));
                        }
                        cx.notify();
                    })),
            );
        }
        // Only the picked section is built.
        let groups = match SECTIONS[active] {
            Category::Appearance => self.appearance_groups(columns, cx),
            Category::Playlist => self.playback_groups(columns, cx),
            Category::Storage => self.storage_groups(columns, window, cx),
            _ => self.hotkey_groups(wide, cx),
        };
        div()
            .id("settings-page")
            .test_support()
            .size_full()
            .min_w_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .px(px(28.))
            .pt(px(10.))
            .text_size(px(14.))
            .line_height(relative(1.6))
            .text_color(color(mode, "--td-text-color-primary"))
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .mb(px(10.))
                    .child(
                        div()
                            .text_size(px(22.))
                            .line_height(relative(1.3))
                            .font_weight(FontWeight::BOLD)
                            .child(self.t("settings.title")),
                    )
                    .child(chips),
            )
            .child(
                div()
                    .id("settings-scroll")
                    .flex_1()
                    .min_h_0()
                    // The scroll area reaches out over the page margin, so the shadows of the
                    // cards are not cut off along the cards' own edges.
                    .mx(px(-28.))
                    .overflow_y_scroll()
                    .track_scroll(&self.settings_ui.page_scroll)
                    .child(
                        div()
                            .id(("settings-section", active))
                            .w_full()
                            .px(px(28.))
                            .pb(px(16.))
                            .children(groups),
                    ),
            )
            .into_any_element()
    }
}

// Building blocks shared by the categories.
impl Mio {
    /// `.setting-group`: a bordered card; `title` is its `h3`.
    pub(super) fn setting_group(&self, id: &'static str, title: Option<String>) -> Stateful<Div> {
        let mode = self.ui_colors();
        div()
            .id(id)
            .w_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .px(px(18.))
            .py(px(12.))
            .mb(px(10.))
            .rounded(px(16.))
            .border_1()
            .border_color(color(mode, "--settings-group-border"))
            .bg(crate::skin::glass::panel_fill(false))
            .shadow(crate::skin::glass::panel_shadow())
            .when_some(title, |group, title| {
                group.child(
                    div()
                        .mb(px(4.))
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(relative(1.35))
                        .text_color(color(mode, "--td-text-color-primary"))
                        .child(title),
                )
            })
    }

    /// `t-card` with a title (the appearance section's cards).
    pub(super) fn setting_card(&self, id: &'static str, title: String) -> Stateful<Div> {
        let mode = self.ui_colors();
        div()
            .id(id)
            .w_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .rounded(px(16.))
            .border_1()
            .border_color(color(mode, "--settings-group-border"))
            .bg(crate::skin::glass::panel_fill(false))
            .shadow(crate::skin::glass::panel_shadow())
            .child(
                div()
                    .px(px(18.))
                    .pt(px(12.))
                    .pb(px(4.))
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(22.))
                    .text_color(color(mode, "--td-text-color-primary"))
                    .child(title),
            )
    }

    /// `.setting-item`: title and description on the left, the control on the right.
    pub(super) fn setting_item(
        &self,
        id: impl Into<ElementId>,
        title: String,
        description: Option<String>,
        control: AnyElement,
    ) -> Stateful<Div> {
        let mode = self.ui_colors();
        div()
            .id(id)
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.))
            .py(px(9.))
            .border_t_1()
            .border_color(color(mode, "--td-border-level-1-color"))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(relative(1.25))
                            .text_color(color(mode, "--settings-text-primary"))
                            .child(title),
                    )
                    .when_some(description, |info, description| {
                        info.child(
                            div()
                                .text_size(px(11.5))
                                .line_height(relative(1.3))
                                .text_color(color(mode, "--settings-text-secondary"))
                                .child(description),
                        )
                    }),
            )
            .child(div().flex_shrink_0().child(control))
    }
}

impl Mio {
    /// Fills the desktop lyric controls from the saved style; once at startup.
    pub(super) fn sync_desktop_lyric_controls(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let style = self.settings_desktop_style();
        let weight = DESKTOP_WEIGHTS
            .iter()
            .position(|w| *w == style.font_weight)
            .unwrap_or(3);
        let position = POSITIONS
            .iter()
            .position(|p| *p == style.position)
            .unwrap_or(1);
        let color_text = style.main_color.clone();
        self.settings_ui.desktop_style = style;
        let ui = &self.settings_ui;
        ui.desktop_weight.update(cx, |state, cx| {
            state.set_selected_index(Some(IndexPath::default().row(weight)), window, cx)
        });
        ui.desktop_position.update(cx, |state, cx| {
            state.set_selected_index(Some(IndexPath::default().row(position)), window, cx)
        });
        ui.desktop_color
            .update(cx, |state, cx| state.set_value(color_text, window, cx));
    }
}
