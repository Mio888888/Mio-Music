//! Music sources and plugins as one page, opened from the rail: choosing a source and its quality
//! on the first tab (`music_source_settings.rs`), installing and managing plugins on the second
//! (`plugin_manager.rs`).
use super::settings_page::Category;
use super::*;

impl Mio {
    /// The plugin tab, from elsewhere in the app.
    pub(super) fn open_plugins(&mut self, cx: &mut Context<Self>) {
        self.go(Page::Sources, cx);
        self.show_sources_tab(false, cx);
    }

    pub(super) fn show_sources_tab(&mut self, sources: bool, cx: &mut Context<Self>) {
        self.music_source_ui.sources_tab = sources;
        cx.notify();
    }

    pub(super) fn sources_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let sources = self.music_source_ui.sources_tab;
        // As many plugin cards abreast as stay comfortably wide.
        let width = f32::from(window.viewport_size().width) - crate::skin::glass::SIDEBAR_WIDTH;
        let columns = if width >= 1300. {
            3
        } else if width >= 720. {
            2
        } else {
            1
        };
        // Each tab keeps its own scroll position while the page is open.
        let (category, groups) = if sources {
            (Category::Music, self.music_groups(window, cx))
        } else {
            (Category::Plugins, self.plugin_groups(columns, cx))
        };
        let tabs = self.page_tabs_marked(
            &self.pills.sources,
            [
                ("sources-tab-music", "settings.musicSource.navMusic"),
                ("sources-tab-plugins", "settings.musicSource.navPlugins"),
            ],
            [false, !self.plugin_updates().is_empty()],
            !sources,
            |this, plugins, _, cx| this.show_sources_tab(!plugins, cx),
            cx,
        );
        div()
            .id("sources-page")
            .test_support()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .px(px(28.))
            .text_size(px(14.))
            .line_height(relative(1.6))
            .text_color(color(self.ui_colors(), "--td-text-color-primary"))
            // The tabs stay put; what is under them scrolls.
            .child(tabs)
            .child(
                div()
                    .id(("sources-panel", category.index()))
                    .flex_1()
                    .min_h_0()
                    // The scroll area reaches out over the page margin, so the shadows of the
                    // cards are not cut off along the cards' own edges.
                    .mx(px(-28.))
                    .overflow_y_scroll()
                    .track_scroll(&self.settings_ui.scrolls[category.index()])
                    .child(
                        div()
                            .w_full()
                            .px(px(28.))
                            .pb(px(16.))
                            .flex()
                            .flex_col()
                            .children(groups),
                    ),
            )
            .into_any_element()
    }
}
