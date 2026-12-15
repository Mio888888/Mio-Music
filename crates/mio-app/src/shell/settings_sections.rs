//! What each category of the settings page holds (`views/settings/sections/*.vue`). Groups of
//! features the app does not have yet are drawn with their original title and a note instead of
//! controls that would do nothing.
use super::*;
use gpui_kit::base::{ElementExt as _, StyledExt as _};
use gpui_kit::component::switch::Switch;

/// The two sponsor codes About shows.
pub(super) const CURRENT_AUTHOR_QR: &str = "images/current-author-sponsor-qr.jpg";
pub(super) const ORIGINAL_AUTHOR_QR: &str = "https://oss.shiqianjiang.cn/storage/default/20250907/image-2025082711173bb1bba3608ef15d0e1fb485f80f29c728186.png";

/// The settings preview of `formatMusicInfo`: source `navidrome`, quality `master` and a fixed
/// date stand in for the fields a song would have.
pub(super) fn format_music_info(template: &str, title: &str, artist: &str, album: &str) -> String {
    crate::download::format_template(
        template,
        title,
        artist,
        album,
        "navidrome",
        "master",
        "2026-01-01",
    )
}

impl Mio {
    /// A circular "-" / "+" stepper with the current value between them.
    fn stepper(
        &self,
        id: &'static str,
        value: String,
        can_decrease: bool,
        can_increase: bool,
        on_change: impl Fn(&mut Mio, i32, &mut Context<Mio>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mode = self.ui_colors();
        let on_change = Rc::new(on_change);
        let button = |label: &'static str, delta: i32, enabled: bool, cx: &mut Context<Self>| {
            let on_change = on_change.clone();
            gpui_kit::base::Button::new(SharedString::from(format!("{id}-{label}")))
                .accessibility_label(label)
                .w(px(32.))
                .h(px(32.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(999.))
                .border_1()
                .border_color(color(mode, "--td-border-level-2-color"))
                .bg(color(mode, "--td-bg-color-specialcomponent"))
                .text_size(px(16.))
                .text_color(color(mode, "--td-text-color-primary"))
                .hover(|style| style.bg(color(mode, "--td-bg-color-component-hover")))
                .when(!enabled, |button| button.opacity(0.4))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if enabled {
                        on_change(this, delta, cx);
                    }
                }))
        };
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(button("-", -1, can_decrease, cx))
            .child(
                div()
                    .min_w(px(48.))
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(999.))
                    .border_1()
                    .border_color(color(mode, "--td-border-level-2-color"))
                    .bg(color(mode, "--td-bg-color-specialcomponent"))
                    .text_size(px(14.))
                    .child(value),
            )
            .child(button("+", 1, can_increase, cx))
            .into_any_element()
    }

    /// `.setting-item` of `LyricFontSettings`: rem padding, 22px lines, page-coloured box. The
    /// control keeps its own width, or takes the row (`wide`) and squeezes the text like the
    /// original's select does.
    pub(super) fn lyric_font_item(
        &self,
        id: &'static str,
        title: String,
        description: Option<String>,
        control: AnyElement,
        wide: bool,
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
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .min_w_0()
                    // The original multi-select leaves this label column before
                    // filling the rest of the desktop row with its popup anchor.
                    .when(wide, |info| info.min_w(px(220.)))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(20.))
                            .text_color(color(mode, "--td-text-color-primary"))
                            .child(title),
                    )
                    .when_some(description, |info, description| {
                        info.child(
                            div()
                                .text_size(px(11.5))
                                .line_height(px(18.))
                                .text_color(color(mode, "--td-text-color-secondary"))
                                .child(description),
                        )
                    }),
            )
            .child(
                div()
                    .when(wide, |slot| slot.w_full().min_w_0())
                    .when(!wide, |slot| slot.flex_shrink_0())
                    .child(control),
            )
    }

    fn lyric_font_selector(&self, cx: &mut Context<Self>) -> AnyElement {
        let mode = self.ui_colors();
        let owner = cx.entity().downgrade();
        let english = self.english;
        let input_state = self.settings_ui.lyric_family.downgrade();
        let input = Input::new(&self.settings_ui.lyric_family)
            .px(px(4.))
            .py(px(3.))
            .on_token_click(move |_, window, cx| {
                // Selected fonts behave as select tags, not replaceable rich-text objects.
                let _ = input_state.update(cx, |state, cx| {
                    let end = state.value().len();
                    state.set_selected_range(end..end, cx);
                    state.focus(window, cx);
                });
            })
            .token(move |token, _, _| {
                let font = token.token().label().to_string();
                let owner = owner.clone();
                let tag = div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(8.))
                    .h(px(24.))
                    .rounded(px(3.))
                    .bg(color(mode, "--td-bg-color-component"))
                    .text_size(px(12.))
                    .line_height(px(20.))
                    .child(font.clone())
                    .child(
                        gpui_kit::base::Button::new("remove-font")
                            .accessibility_label(format!(
                                "{}: {font}",
                                i18n::text(english, "common.delete")
                            ))
                            .size(px(14.))
                            .child(
                                icon("TD-Close")
                                    .size(px(14.))
                                    .text_color(color(mode, "--td-text-color-secondary")),
                            )
                            .on_click(move |_, window, cx| {
                                let _ = owner.update(cx, |this, cx| {
                                    let value = &this.app_settings.lyric_font_family;
                                    let next = value
                                        .split(',')
                                        .map(str::trim)
                                        .filter(|name| *name != font)
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    this.set_lyric_families(&next, window, cx);
                                });
                                cx.stop_propagation();
                            }),
                    );
                // TDesign keeps tags at the first 24px row even in a 44px touch target.
                div().h(px(24.)).child(tag.flex_shrink_0())
            })
            .suffix(
                gpui_kit::base::Button::new("open-font-options")
                    .focusable(false)
                    .accessibility_label(self.t("settings.lyricFont.selectFont"))
                    .size(px(16.))
                    .child(
                        icon("TD-Down")
                            .size(px(16.))
                            .text_color(color(mode, "--td-text-color-secondary")),
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.set_font_menu_open(!this.settings_ui.font_menu_open, cx);
                        this.settings_ui
                            .lyric_family
                            .update(cx, |state, cx| state.focus(window, cx));
                    })),
            )
            .bg(color(mode, "--td-bg-color-specialcomponent"))
            .border_color(color(mode, "--td-border-level-2-color"))
            .focus_bordered(false)
            .when(self.settings_ui.font_menu_open, |input| {
                input
                    .border_color(color(mode, "--td-brand-color"))
                    .shadow(vec![
                        BoxShadow::new(px(0.), px(0.), color(mode, "--td-brand-color-focus"))
                            .spread_radius(px(2.)),
                    ])
            })
            .text_size(px(14.))
            .line_height(px(24.))
            .id("lyric-font-family-input")
            .h(px(32.))
            .rounded(px(3.))
            .aria_label(self.t("settings.lyricFont.lyricFont"));
        let bounds = self.settings_ui.font_menu_bounds.clone();
        div()
            .id("lyric-font-selector")
            .relative()
            .w_full()
            .on_prepaint(move |rect, _, _| bounds.set(rect))
            .on_click(cx.listener(|this, _, _, cx| this.set_font_menu_open(true, cx)))
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                if matches!(key, "up" | "down") {
                    this.set_font_menu_open(true, cx);
                    let count = this.font_menu_options(cx).len();
                    if count > 0 {
                        let cursor = match (this.settings_ui.font_menu_cursor, key) {
                            (None, _) => 0,
                            (Some(0), "up") => count - 1,
                            (Some(i), "up") => i.min(count) - 1,
                            (Some(i), _) => (i + 1) % count,
                        };
                        this.settings_ui.font_menu_cursor = Some(cursor);
                        let top = cursor as f32 * 30.;
                        let offset = -f32::from(this.settings_ui.font_menu_scroll.offset().y);
                        if top < offset || top + 28. > offset + 288. {
                            let next = if top < offset { top } else { top + 28. - 288. };
                            this.settings_ui
                                .font_menu_scroll
                                .set_offset(point(px(0.), px(-next)));
                        }
                    }
                    cx.stop_propagation();
                    cx.notify();
                } else if this.settings_ui.font_menu_open && key == "enter" {
                    if let Some(font) = this
                        .settings_ui
                        .font_menu_cursor
                        .and_then(|i| this.font_menu_options(cx).get(i).cloned())
                    {
                        this.toggle_menu_font(&font, window, cx);
                        cx.stop_propagation();
                    }
                } else if this.settings_ui.font_menu_open && matches!(key, "escape" | "tab") {
                    this.set_font_menu_open(false, cx);
                    let value = this.app_settings.lyric_font_family.clone();
                    this.settings_ui.lyric_family.update(cx, |state, cx| {
                        state.set_value(settings_page::font_input_content(&value), window, cx);
                    });
                    if key == "escape" {
                        cx.stop_propagation();
                    }
                }
            }))
            .child(input)
            .when(self.settings_ui.font_menu_open, |root| {
                let style = self.settings_dropdown_style();
                let bounds = self.settings_ui.font_menu_bounds.get();
                let fonts = self.font_menu_options(cx);
                root.child(
                    deferred(
                        gpui_kit::base::Positioner::side(bounds)
                            .placement(gpui_kit::base::Placement::Bottom)
                            .align(gpui_kit::base::Align::Start)
                            .offset(style.offset)
                            .margin(px(8.))
                            .child(
                                div()
                                    .id("lyric-font-menu")
                                    .occlude()
                                    .w(bounds.size.width)
                                    .max_h(px(300.))
                                    .refine_style(&style.surface)
                                    .p(style.padding)
                                    .child(
                                        div()
                                            .id("lyric-font-options-list")
                                            .flex()
                                            .flex_col()
                                            .gap(style.spacing)
                                            .max_h(px(288.))
                                            .overflow_y_scroll()
                                            .track_scroll(&self.settings_ui.font_menu_scroll)
                                            .children(fonts.into_iter().enumerate().map(
                                                |(index, font)| {
                                                    let selected = self
                                                        .app_settings
                                                        .lyric_font_family
                                                        .split(',')
                                                        .any(|f| f.trim() == font);
                                                    let hovered = self.settings_ui.font_menu_cursor
                                                        == Some(index);
                                                    let hover_style = style.hover.clone();
                                                    gpui_kit::base::Button::new((
                                                        "font-option",
                                                        index,
                                                    ))
                                                    .focusable(false)
                                                    .w_full()
                                                    .flex()
                                                    .items_center()
                                                    .justify_start()
                                                    .gap(px(8.))
                                                    .refine_style(&style.item)
                                                    .when(selected, |row| {
                                                        row.refine_style(&style.selected)
                                                    })
                                                    .when(!selected && hovered, |row| {
                                                        row.refine_style(&style.hover)
                                                    })
                                                    .hover(move |row| {
                                                        if selected {
                                                            row
                                                        } else {
                                                            row.refine_style(&hover_style)
                                                        }
                                                    })
                                                    .child(
                                                        div()
                                                            .size(px(16.))
                                                            .flex_shrink_0()
                                                            .rounded(px(3.))
                                                            .border_1()
                                                            .border_color(color(
                                                                mode,
                                                                if selected {
                                                                    "--td-brand-color"
                                                                } else {
                                                                    "--td-border-level-2-color"
                                                                },
                                                            ))
                                                            .when(selected, |box_| {
                                                                box_.bg(color(
                                                                    mode,
                                                                    "--td-brand-color",
                                                                ))
                                                                .child(
                                                                    icon("TD-Check")
                                                                        .size(px(14.))
                                                                        .text_color(
                                                                            crate::skin::glass::lit(
                                                                            ),
                                                                        ),
                                                                )
                                                            }),
                                                    )
                                                    .child(font.clone())
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        |_, window, _| window.prevent_default(),
                                                    )
                                                    .on_click(cx.listener(
                                                        move |this, _, window, cx| {
                                                            this.toggle_menu_font(
                                                                &font, window, cx,
                                                            );
                                                        },
                                                    ))
                                                },
                                            )),
                                    )
                                    .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                                        this.set_font_menu_open(false, cx);
                                        let value = this.app_settings.lyric_font_family.clone();
                                        this.settings_ui.lyric_family.update(cx, |state, cx| {
                                            state.set_value(
                                                settings_page::font_input_content(&value),
                                                window,
                                                cx,
                                            )
                                        });
                                    })),
                            ),
                    )
                    .with_priority(gpui_kit::base::POPUP_PRIORITY),
                )
            })
            .into_any_element()
    }

    pub(super) fn set_font_menu_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.settings_ui.font_menu_open != open {
            self.settings_ui.font_menu_open = open;
            self.settings_ui.font_menu_cursor = None;
            self.settings_ui
                .font_menu_scroll
                .set_offset(point(px(0.), px(0.)));
            self.settings_ui.font_menu_context =
                open.then(|| gpui_kit::base::GlobalState::register_deferred_popover(cx));
            cx.notify();
        }
    }

    fn font_menu_options(&self, cx: &App) -> Vec<String> {
        let content = self.settings_ui.lyric_family.read(cx).content();
        let mut query = String::new();
        let mut offset = 0;
        for span in content.tokens() {
            let range = span.range();
            query.push_str(&content.text()[offset..range.start]);
            offset = range.end;
        }
        query.push_str(&content.text()[offset..]);
        let query = query.trim();
        let mut fonts = [
            "lyricfont",
            "PingFang SC",
            "Helvetica Neue",
            "Arial",
            "Microsoft YaHei",
            "SimHei",
            "SimSun",
            "KaiTi",
            "FangSong",
            "STHeiti",
            "STKaiti",
            "STSong",
            "STFangsong",
        ]
        .into_iter()
        .filter(|f| f.to_lowercase().contains(&query.to_lowercase()))
        .map(str::to_owned)
        .collect::<Vec<_>>();
        if !query.is_empty() && !fonts.iter().any(|f| f == query) {
            fonts.insert(0, query.to_owned());
        }
        fonts
    }

    fn toggle_menu_font(&mut self, font: &str, window: &mut Window, cx: &mut Context<Self>) {
        let mut fonts = self
            .app_settings
            .lyric_font_family
            .split(',')
            .map(str::trim)
            .filter(|f| !f.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        if fonts.iter().any(|f| f == font) {
            fonts.retain(|f| f != font);
        } else {
            fonts.push(font.to_owned());
        }
        self.set_lyric_families(&fonts.join(", "), window, cx);
        self.settings_ui
            .lyric_family
            .update(cx, |state, cx| state.focus(window, cx));
    }

    pub(super) fn set_lyric_families(
        &mut self,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = settings_page::normalize_lyric_families(value);
        let value = if value.is_empty() {
            "lyricfont".to_owned()
        } else {
            value
        };
        self.settings_ui.lyric_family.update(cx, |state, cx| {
            state.set_value(settings_page::font_input_content(&value), window, cx);
        });
        self.app_settings.lyric_font_family = value;
        self.save_preferences();
        cx.notify();
    }

    pub(super) fn appearance_groups(
        &mut self,
        columns: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mode = self.ui_colors();
        let language = div()
            .w(px(200.))
            .child(
                self.settings_select(&self.settings_ui.language)
                    .h(px(32.))
                    .accessibility_label(self.t("settings.language"))
                    .menu_width(px(200.))
                    .w_full(),
            )
            .into_any_element();
        let cover_switch = Switch::new("cover-dynamic-theme")
            .color(crate::skin::glass::switch_on())
            .accessibility_label(self.t("settings.appearance.coverDynamicTheme"))
            .checked(self.app_settings.cover_dynamic_theme)
            .on_click(cx.listener(|this, enabled: &bool, _, cx| {
                this.set_cover_dynamic_theme(*enabled, cx)
            }));
        // While the cover's colours are on, they can be kept as the theme colour.
        let keep_cover = self.app_settings.cover_dynamic_theme && self.ui_colors().song.is_some();
        let cover_theme = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.))
            .child(cover_switch)
            .when(keep_cover, |row| {
                let label = if self.english {
                    "Keep as theme colour"
                } else {
                    "保存为主题色"
                };
                row.child(
                    div()
                        .id("cover-theme-keep")
                        .h(px(26.))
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
                        .on_click(cx.listener(|this, _, _, cx| this.save_cover_as_theme_color(cx))),
                )
            })
            .into_any_element();
        let close_behavior = self.close_behavior_control(cx);
        let basic = self.setting_card("appearance-card", self.t("settings.appearance.title"));
        let basic = if columns {
            // On a wide window the three settings stand side by side, each with its control
            // under the text, so the card is a single band and the cards below pair up.
            let cell = |id: &'static str,
                        title: String,
                        description: String,
                        control: AnyElement,
                        first: bool,
                        last: bool| {
                div()
                    .id(id)
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .py(px(9.))
                    .when(!first, |cell| {
                        cell.pl(px(18.))
                            .border_l_1()
                            .border_color(color(mode, "--td-border-level-1-color"))
                    })
                    .when(!last, |cell| cell.pr(px(18.)))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(20.))
                            .text_color(color(mode, "--td-text-color-primary"))
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .line_height(px(18.))
                            .text_color(color(mode, "--td-text-color-secondary"))
                            .child(description),
                    )
                    .child(div().mt(px(10.)).child(control))
                    .into_any_element()
            };
            basic.child(
                div()
                    .px(px(18.))
                    .pb(px(6.))
                    .pt(px(0.))
                    .flex()
                    .border_t_1()
                    .border_color(color(mode, "--td-border-level-1-color"))
                    .child(cell(
                        "appearance-language",
                        self.t("settings.language"),
                        self.t("settings.languageDesc"),
                        language,
                        true,
                        false,
                    ))
                    .child(cell(
                        "appearance-cover-theme",
                        self.t("settings.appearance.coverDynamicTheme"),
                        self.t("settings.appearance.coverDynamicThemeDesc"),
                        cover_theme,
                        false,
                        false,
                    ))
                    .child(cell(
                        "appearance-close-behavior",
                        self.t("settings.appearance.closeBehavior"),
                        self.t("settings.appearance.closeBehaviorDesc"),
                        close_behavior,
                        false,
                        true,
                    )),
            )
        } else {
            basic.child(
                div()
                    .px(px(18.))
                    .pb(px(4.))
                    .pt(px(0.))
                    .child(
                        self.lyric_font_item(
                            "appearance-language",
                            self.t("settings.language"),
                            Some(self.t("settings.languageDesc")),
                            language,
                            false,
                        )
                        .test_support(),
                    )
                    .child(self.lyric_font_item(
                        "appearance-cover-theme",
                        self.t("settings.appearance.coverDynamicTheme"),
                        Some(self.t("settings.appearance.coverDynamicThemeDesc")),
                        cover_theme,
                        false,
                    ))
                    .child(
                        self.lyric_font_item(
                            "appearance-close-behavior",
                            self.t("settings.appearance.closeBehavior"),
                            Some(self.t("settings.appearance.closeBehaviorDesc")),
                            close_behavior,
                            false,
                        )
                        .test_support(),
                    ),
            )
        }
        .test_support();
        // The colour of switches that are on.
        let basic = {
            let english = self.english;
            let tr = move |zh: &'static str, en: &'static str| if english { en } else { zh };
            let current = self.theme_color.clone();
            let names = [
                tr("绿", "Green"),
                tr("蓝", "Blue"),
                tr("青", "Cyan"),
                tr("紫", "Purple"),
                tr("粉", "Pink"),
                tr("橙", "Orange"),
                tr("黄", "Yellow"),
                tr("白", "White"),
            ];
            let mut colours: Vec<(&'static str, u32, &'static str)> =
                crate::skin::glass::THEME_COLORS
                    .into_iter()
                    .zip(names)
                    .map(|((id, hex), name)| (id, hex, name))
                    .collect();
            // The colour kept from a cover.
            if let Some(hex) = self.theme_custom {
                colours.push(("custom", hex, tr("来自封面", "From a cover")));
            }
            let swatches = colours.into_iter().map(|(id, hex, name)| {
                let selected = current == id;
                div()
                    .id(SharedString::from(format!("theme-color-{id}")))
                    .size(px(28.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .bg(rgb(hex))
                    .border_2()
                    .border_color(if selected {
                        crate::skin::glass::sheet(0.95)
                    } else {
                        crate::skin::glass::sheet(0.22)
                    })
                    .when(selected, |swatch| {
                        swatch.child(icon("TD-Check").size(px(14.)).text_color(rgb(0x232a31)))
                    })
                    .hover(|swatch| swatch.border_color(crate::skin::glass::sheet(0.7)))
                    .tooltip(move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(name).build(window, cx)
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.set_theme_color(id, cx)))
            });
            basic.child(
                    div()
                        .id("appearance-theme-color")
                        .mx(px(18.))
                        .py(px(12.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(16.))
                        .border_t_1()
                        .border_color(color(mode, "--td-border-level-1-color"))
                        .child(
                            div()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(px(13.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .line_height(px(20.))
                                        .text_color(color(mode, "--td-text-color-primary"))
                                        .child(tr("主题色", "Theme colour")),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .line_height(px(18.))
                                        .text_color(color(mode, "--td-text-color-secondary"))
                                        .child(tr(
                                            "固定的主题色，作用于所有页面，与封面取色动态主题互斥",
                                            "A fixed colour for every page; it excludes the cover-colour theme",
                                        )),
                                ),
                        )
                        .child(div().flex().items_center().gap(px(10.)).children(swatches)),
                )
        };
        let rate = self.app_settings.lyric_font_rate;
        let weight = self.app_settings.lyric_font_weight;
        let family = self.app_settings.lyric_font_family.clone();
        let preview_family: SharedString = match family
            .split(',')
            .map(str::trim)
            .find(|f| !f.is_empty())
            .unwrap_or("lyricfont")
        {
            "lyricfont" => "Alimama FangYuanTi VF".into(),
            other => other.to_string().into(),
        };
        let lyric_font = self
            .setting_card("appearance-lyric-font", self.t("settings.lyricFont.title"))
            .test_support()
            .child(
                div()
                    .px(px(18.))
                    .pb(px(4.))
                    .pt(px(0.))
                    .flex()
                    .flex_col()
                    .child(
                        self.lyric_font_item(
                            "lyric-font-family",
                            self.t("settings.lyricFont.lyricFont"),
                            Some(self.t("settings.lyricFont.lyricFontDesc")),
                            div()
                                .w_full()
                                .child(self.lyric_font_selector(cx))
                                .into_any_element(),
                            true,
                        )
                        .mt(px(0.))
                        .test_support(),
                    )
                    .child(
                        self.lyric_font_item(
                            "lyric-font-rate",
                            self.t("settings.lyricFont.fontRate"),
                            Some(format!("{rate:.1}x")),
                            self.stepper(
                                "lyric-rate",
                                format!("{rate:.1}"),
                                rate > 0.1 + 1e-3,
                                rate < 2. - 1e-3,
                                |this, delta, cx| {
                                    let next = (this.app_settings.lyric_font_rate * 10.).round()
                                        / 10.
                                        + delta as f32 * 0.1;
                                    this.app_settings.lyric_font_rate =
                                        ((next * 10.).round() / 10.).clamp(0.1, 2.);
                                    this.save_preferences();
                                    cx.notify();
                                },
                                cx,
                            ),
                            false,
                        )
                        .test_support(),
                    )
                    .child(
                        self.lyric_font_item(
                            "lyric-font-weight",
                            self.t("settings.lyricFont.fontWeight"),
                            Some(weight.to_string()),
                            div()
                                .w(px(200.))
                                .child(playback_slider(
                                    &self.settings_ui.lyric_weight,
                                    &self.settings_ui.lyric_weight_pressed,
                                    false,
                                    mode,
                                    cx,
                                ))
                                .into_any_element(),
                            false,
                        )
                        .test_support(),
                    )
                    .child(
                        div()
                            .id("lyric-font-preview")
                            .test_support()
                            .mt(px(8.))
                            .mb(px(6.))
                            .p(px(10.))
                            .rounded(px(12.))
                            .border_1()
                            .border_color(color(mode, "--td-border-level-1-color"))
                            .bg(color(mode, "--td-bg-color-page"))
                            .flex()
                            .flex_col()
                            .items_center()
                            .child(
                                div()
                                    .mb(rems(0.5))
                                    .text_size(rems(0.75))
                                    .line_height(px(22.))
                                    .text_color(color(mode, "--td-text-color-secondary"))
                                    .child(self.t("settings.lyricFont.fontPreview")),
                            )
                            .child(
                                div()
                                    .text_color(color(mode, "--td-text-color-primary"))
                                    .font_family(preview_family)
                                    .font_weight(FontWeight(weight as f32))
                                    .text_size(px((36. * rate).round()))
                                    .line_height(px((36. * rate).round() * 1.4 - 0.9))
                                    .child(self.t("settings.lyricFont.fontPreviewText")),
                            ),
                    ),
            );
        let style = self.settings_ui.desktop_style.clone();
        let desktop_lyric = self
            .setting_card(
                "appearance-desktop-lyric",
                self.t("settings.desktopLyric.title"),
            )
            .test_support()
            .child(
                div()
                    .px(px(18.))
                    .pb(px(4.))
                    .pt(px(0.))
                    .flex()
                    .flex_col()
                    .child(
                        self.lyric_font_item(
                            "desktop-lyric-size",
                            self.t("settings.desktopLyric.fontSize"),
                            Some(format!("{}px", style.font_size.round() as i32)),
                            self.stepper(
                                "desktop-lyric-size-step",
                                (style.font_size.round() as i32).to_string(),
                                style.font_size > 12.,
                                style.font_size < 96.,
                                |this, delta, cx| {
                                    this.change_desktop_lyric_option(
                                        |o| {
                                            o.font_size =
                                                (o.font_size.round() + delta as f32).clamp(12., 96.)
                                        },
                                        cx,
                                    );
                                },
                                cx,
                            ),
                            false,
                        )
                        .mt(px(0.))
                        .test_support(),
                    )
                    .child(
                        self.lyric_font_item(
                            "desktop-lyric-weight",
                            self.t("settings.desktopLyric.fontWeight"),
                            None,
                            div()
                                .w(px(120.))
                                .child(
                                    self.settings_select(&self.settings_ui.desktop_weight)
                                        .h(px(32.))
                                        .accessibility_label(
                                            self.t("settings.desktopLyric.fontWeight"),
                                        )
                                        .menu_width(px(120.))
                                        .w_full(),
                                )
                                .into_any_element(),
                            false,
                        )
                        .test_support(),
                    )
                    .child(
                        self.lyric_font_item(
                            "desktop-lyric-color",
                            self.t("settings.desktopLyric.lyricColor"),
                            None,
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .size(px(24.))
                                        .rounded(px(4.))
                                        .border_1()
                                        .border_color(color(mode, "--td-border-level-2-color"))
                                        .bg(crate::shell::desktop_lyric::style_color(
                                            &style.main_color,
                                        )),
                                )
                                .child(
                                    div().w(px(140.)).child(
                                        Input::new(&self.settings_ui.desktop_color)
                                            .bg(color(mode, "--td-bg-color-specialcomponent"))
                                            .border_color(color(mode, "--td-border-level-2-color"))
                                            .text_size(px(14.))
                                            .line_height(px(22.))
                                            .id("desktop-lyric-color-input")
                                            .h(px(32.))
                                            .rounded(px(3.))
                                            .aria_label(self.t("settings.desktopLyric.lyricColor")),
                                    ),
                                )
                                .into_any_element(),
                            false,
                        )
                        .test_support(),
                    )
                    .child(
                        self.lyric_font_item(
                            "desktop-lyric-position",
                            self.t("settings.desktopLyric.lyricPosition"),
                            None,
                            div()
                                .w(px(120.))
                                .child(
                                    self.settings_select(&self.settings_ui.desktop_position)
                                        .h(px(32.))
                                        .accessibility_label(
                                            self.t("settings.desktopLyric.lyricPosition"),
                                        )
                                        .menu_width(px(120.))
                                        .w_full(),
                                )
                                .into_any_element(),
                            false,
                        )
                        .test_support(),
                    )
                    .child(
                        self.lyric_font_item(
                            "desktop-lyric-yrc",
                            self.t("settings.desktopLyric.showYrc"),
                            Some(self.t("settings.desktopLyric.showYrcDesc")),
                            Switch::new("desktop-lyric-show-yrc")
                                .color(crate::skin::glass::switch_on())
                                .accessibility_label(self.t("settings.desktopLyric.showYrc"))
                                .checked(style.show_yrc)
                                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                    let checked = *checked;
                                    this.change_desktop_lyric_option(|o| o.show_yrc = checked, cx);
                                }))
                                .into_any_element(),
                            false,
                        )
                        .test_support(),
                    )
                    .child(
                        self.lyric_font_item(
                            "desktop-lyric-tran",
                            self.t("settings.desktopLyric.showTran"),
                            None,
                            Switch::new("desktop-lyric-show-tran")
                                .color(crate::skin::glass::switch_on())
                                .accessibility_label(self.t("settings.desktopLyric.showTran"))
                                .checked(style.show_tran)
                                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                    let checked = *checked;
                                    this.change_desktop_lyric_option(|o| o.show_tran = checked, cx);
                                }))
                                .into_any_element(),
                            false,
                        )
                        .test_support(),
                    ),
            );
        let backdrop = self.backdrop_group(cx);
        // The cards are observed under the `parity` feature, which changes their type.
        fn gap<E: Styled + IntoElement>(content: E, margin: f32) -> AnyElement {
            content.mb(px(margin)).into_any_element()
        }
        if columns {
            // Font and desktop lyric stand side by side and stretch to one height.
            let pair = div()
                .flex()
                .items_stretch()
                .gap(px(12.))
                .mb(px(10.))
                .child(lyric_font.flex_1().min_w_0())
                .child(desktop_lyric.flex_1().min_w_0());
            vec![gap(basic, 10.), gap(backdrop, 10.), pair.into_any_element()]
        } else {
            vec![
                gap(basic, 10.),
                gap(backdrop, 10.),
                gap(lyric_font, 10.),
                gap(desktop_lyric, 10.),
            ]
        }
    }

    pub(super) fn storage_groups(
        &mut self,
        columns: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mode = self.ui_colors();
        let template = self.settings_ui.filename.read(cx).value().to_string();
        let preview = format_music_info(
            &template,
            &self.t("settings.storage.templateSongName"),
            &self.t("settings.storage.templateSinger"),
            &self.t("settings.storage.templateAlbum"),
        );
        let tag = |text: &str| {
            div()
                .px(px(8.))
                .py(px(2.))
                .rounded(px(3.))
                .bg(color(mode, "--td-bg-color-secondarycontainer"))
                .border_1()
                .border_color(color(mode, "--td-border-level-1-color"))
                .text_size(px(12.))
                .child(text.to_string())
        };
        let template_tips = div().flex().flex_wrap().gap(px(12.)).mb(px(12.)).children(
            [
                ("%t", "settings.storage.templateSongName"),
                ("%s", "settings.storage.templateSinger"),
                ("%a", "settings.storage.templateAlbum"),
                ("%u", "settings.storage.templatePlatform"),
                ("%q", "settings.storage.templateQuality"),
                ("%d", "settings.storage.templateDate"),
            ]
            .map(|(token, key)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .child(tag(token))
                    .child(self.t(key))
            }),
        );
        let [directory, cache, strategy, scan, import]: [Stateful<Div>; 5] = self
            .storage_directory_groups(cx)
            .try_into()
            .unwrap_or_else(|_| unreachable!("five directory groups"));
        let filename = self
            .setting_group(
                "storage-filename",
                Some(self.t("settings.storage.filenameFormat")),
            )
            .child(
                div()
                    .mb(px(12.))
                    .text_size(px(13.))
                    .text_color(color(mode, "--td-text-color-secondary"))
                    .child(self.t("settings.storage.filenameFormatDesc")),
            )
            .child(template_tips)
            .child(
                Input::new(&self.settings_ui.filename)
                    .h(px(32.))
                    .rounded(px(3.)),
            )
            .child(
                div()
                    .mt(px(12.))
                    .p(px(12.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(color(mode, "--settings-preview-border"))
                    .bg(color(mode, "--settings-preview-bg"))
                    .text_size(px(13.))
                    .child(div().child(self.t("settings.storage.preview")))
                    .child(div().child(preview)),
            );
        let tags = self.tag_settings(cx);
        if columns {
            // Both sides of a band are half the width, whatever their padding (a flex basis of
            // zero would leave a card wider than a bare column).
            // Two bands of two: the directories beside the cache cards, the tags beside the
            // import and the file name. A column ends with the card that stretches to its mate.
            let stack = |cards: Vec<AnyElement>| {
                div()
                    .w(relative(0.5))
                    .flex_shrink(1.)
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .children(cards)
                    .into_any_element()
            };
            let band = |left: AnyElement, right: AnyElement| {
                div()
                    .flex()
                    .items_stretch()
                    .gap(px(12.))
                    .child(left)
                    .child(right)
                    .into_any_element()
            };
            return vec![
                band(
                    directory
                        .w(relative(0.5))
                        .flex_shrink(1.)
                        .min_w_0()
                        .into_any_element(),
                    stack(vec![
                        cache.into_any_element(),
                        strategy.into_any_element(),
                        scan.flex_1().into_any_element(),
                    ]),
                ),
                band(
                    stack(vec![
                        import.into_any_element(),
                        filename.flex_1().into_any_element(),
                    ]),
                    tags.w(relative(0.5))
                        .flex_shrink(1.)
                        .min_w_0()
                        .into_any_element(),
                ),
            ];
        }
        vec![
            directory.into_any_element(),
            cache.into_any_element(),
            strategy.into_any_element(),
            scan.into_any_element(),
            import.into_any_element(),
            filename.into_any_element(),
            tags.into_any_element(),
        ]
    }

    /// The "about us" sentence with its two links, underlined: the link colour alone does not
    /// stand out from the text.
    pub(super) fn about_intro(&self) -> InteractiveText {
        let mode = self.ui_colors();
        let intro_template = self.t("settings.about.aboutIntro");
        let link = "CeruMusic";
        let author = "时迁酱";
        let mut text = String::new();
        let mut links: Vec<(std::ops::Range<usize>, &'static str)> = Vec::new();
        let mut rest = intro_template.as_str();
        let urls = [
            Some("https://github.com/timeshiftsauce/CeruMusic"),
            None,
            Some("https://ceru.docs.shiqianjiang.cn/"),
        ];
        let values = [link, author, link];
        for (index, (value, url)) in values.into_iter().zip(urls).enumerate() {
            let marker = format!("{{{index}}}");
            if let Some(at) = rest.find(&marker) {
                text.push_str(&rest[..at]);
                let start = text.len();
                text.push_str(value);
                if let Some(url) = url {
                    links.push((start..text.len(), url));
                }
                rest = &rest[at + marker.len()..];
            }
        }
        text.push_str(rest);
        let highlights: Vec<(std::ops::Range<usize>, HighlightStyle)> = links
            .iter()
            .map(|(range, _)| {
                (
                    range.clone(),
                    HighlightStyle {
                        color: Some(color(mode, "--td-brand-color")),
                        underline: Some(UnderlineStyle {
                            thickness: px(1.),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                )
            })
            .collect();
        let click_ranges: Vec<std::ops::Range<usize>> =
            links.iter().map(|(range, _)| range.clone()).collect();
        let urls: Vec<&'static str> = links.iter().map(|(_, url)| *url).collect();
        InteractiveText::new(
            "about-intro",
            StyledText::new(text).with_highlights(highlights),
        )
        .on_click(click_ranges, move |index, _, cx| {
            if let Some(url) = urls.get(index) {
                cx.open_url(url);
            }
        })
    }
}
