//! The home page before any music source is configured: one short banner
//! with the action, and the servers the built-in list plugins speak to as tiles under it.
use super::*;
use crate::skin::glass;

/// The built-in list plugins' servers, each with the tint of its initial.
const SERVERS: [(&str, u32); 6] = [
    ("Songloft", 0x7ee0b8),
    ("Subsonic", 0xffd28c),
    ("Navidrome", 0x9ec9ff),
    ("Jellyfin", 0xcbb6ff),
    ("Emby", 0x9be59f),
    ("Plex", 0xffc27a),
];

/// A page's content easing up into place as it appears.
pub(super) fn rise(id: &'static str, column: Div, still: bool) -> impl IntoElement {
    column.with_animation(
        id,
        Animation::new(std::time::Duration::from_millis(420)).with_easing(ease_out_quint()),
        move |column, delta| {
            let delta = if still { 1. } else { delta };
            column.opacity(delta).top(px((1. - delta) * 14.))
        },
    )
}

impl Mio {
    pub(super) fn discover(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.ui_colors();
        let secondary = color(mode, "--td-text-color-secondary");
        let still = cx.reduce_motion();
        let manage = self.t("music.find.goToPluginManage");

        let banner = div()
            .id("guide")
            .test_support()
            .w_full()
            .px(px(20.))
            .py(px(18.))
            .flex()
            .items_center()
            .gap(px(16.))
            .rounded(px(22.))
            .border_1()
            .border_color(white().opacity(0.28))
            .bg(glass::panel_fill(true))
            .shadow(glass::panel_shadow())
            .child(img("images/icon.png").size(px(60.)).flex_shrink_0())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .id("title")
                            .test_support()
                            .text_size(rems(1.25))
                            .line_height(relative(1.4))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("music.find.setupTitle")),
                    )
                    .child(
                        div()
                            .id("description")
                            .test_support()
                            .text_size(rems(0.85))
                            .line_height(relative(1.6))
                            .text_color(secondary)
                            .child(self.t("music.find.setupHint")),
                    ),
            )
            .child(
                Button::new("music.find.goToPluginManage")
                    .label(manage.clone())
                    .child(icon("Right").size(px(16.)))
                    .primary()
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex_shrink_0()
                    .rounded(px(20.))
                    .h(px(40.))
                    .px(px(20.))
                    .on_click(cx.listener(|this, _, _, cx| this.open_plugins(cx))),
            );

        // Every server is set up in the same place, so each tile leads there.
        let servers = div()
            .id("cards")
            .test_support()
            .w_full()
            .grid()
            .grid_cols(3)
            .gap(px(12.))
            .children(SERVERS.map(|(name, tint)| {
                let tip = manage.clone();
                gpui_kit::base::Button::new(SharedString::from(format!("discover-server-{name}")))
                    .accessibility_label(name)
                    .tooltip(move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
                    })
                    .w_full()
                    .h(px(64.))
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .rounded(px(18.))
                    .border_1()
                    .border_color(white().opacity(0.18))
                    .bg(color(mode, "--td-bg-color-container"))
                    .hover(|tile| {
                        tile.bg(white().opacity(0.22))
                            .border_color(white().opacity(0.40))
                    })
                    .cursor_pointer()
                    .child(
                        div()
                            .size(px(34.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(rgb(tint))
                            .text_color(rgb(0x1d2a36))
                            .font_weight(FontWeight::BOLD)
                            .child(&name[..1]),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_left()
                            .font_weight(FontWeight::MEDIUM)
                            .child(name),
                    )
                    .child(icon("Right").size(px(16.)).text_color(white().opacity(0.6)))
                    .on_click(cx.listener(|this, _, _, cx| this.open_plugins(cx)))
            }));

        let column = div()
            .relative()
            .w_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(banner)
            .child(servers);

        div()
            .id("discover-setup")
            .size_full()
            .overflow_y_scroll()
            // The same edge as the search field above it.
            .px(rems(1.25))
            .pt(px(4.))
            .pb(px(16.))
            .child(rise("discover-setup-rise", column, still))
    }
}
