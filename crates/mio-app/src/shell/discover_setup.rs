//! The home page before any music source is configured: one pane with the action.
use super::*;
use crate::skin::glass;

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

        let ink = rgb(0x232a31);
        let disc = glass::disc().unwrap_or_else(|| crate::skin::glass::sheet(0.92));
        // The way in, as the page's only pane: the app's mark in rings of glass, what to do,
        // and the one button that does it.
        let ring = |inset: f32, fill: f32, edge: f32| {
            div()
                .absolute()
                .inset(px(inset))
                .rounded_full()
                .bg(glass::glass_at(fill))
                .border_1()
                .border_color(glass::glass_at(edge))
        };
        let banner = div()
            .id("guide")
            .test_support()
            .w_full()
            .max_w(px(720.))
            .mx_auto()
            .px(px(40.))
            .pt(px(36.))
            .pb(px(38.))
            .flex()
            .flex_col()
            .items_center()
            .text_center()
            .rounded(px(32.))
            .border_1()
            .border_color(glass::glass_at(0.34))
            .bg(glass::panel_fill(true))
            .shadow(glass::panel_shadow())
            .child(
                div()
                    .relative()
                    .size(px(168.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(ring(0., 0.05, 0.12))
                    .child(ring(16., 0.07, 0.17))
                    .child(ring(34., 0.10, 0.24))
                    .child(img("images/icon.png").size(px(72.)).flex_shrink_0()),
            )
            .child(
                div()
                    .id("title")
                    .test_support()
                    .mt(px(14.))
                    .text_size(rems(1.75))
                    .line_height(relative(1.3))
                    .font_weight(FontWeight::BOLD)
                    .child(self.t("music.find.setupTitle")),
            )
            .child(
                div()
                    .id("description")
                    .test_support()
                    .mt(px(8.))
                    .text_size(rems(0.95))
                    .line_height(relative(1.6))
                    .text_color(secondary)
                    .child(self.t("music.find.setupHint")),
            )
            .child(
                // The one pale disc of the page, with dark ink, as on the player's play button.
                div()
                    .id("music.find.goToPluginManage")
                    .mt(px(26.))
                    .h(px(46.))
                    .pl(px(28.))
                    .pr(px(22.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded_full()
                    .cursor_pointer()
                    .bg(disc)
                    .border_1()
                    .border_color(crate::skin::glass::sheet(0.6))
                    .shadow(glass::dock_shadow(false))
                    .text_color(ink)
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .hover(|style| style.bg(crate::skin::glass::sheet(0.98)))
                    .active(|style| style.opacity(0.9))
                    .child(manage)
                    .child(icon("Right").size(px(16.)))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, _, cx| this.open_plugins(cx))),
            );

        let column = div().relative().w_full().flex_shrink_0().child(banner);

        div()
            .id("discover-setup")
            .size_full()
            .overflow_y_scroll()
            // The same edge as the search field above it.
            .px(rems(1.25))
            .pt(px(28.))
            .pb(px(16.))
            .child(rise("discover-setup-rise", column, still))
    }
}
