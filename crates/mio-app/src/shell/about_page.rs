//! About as a page of its own, opened by the brand mark at the foot of the rail and laid
//! out as panes of glass, outside the settings page.
use super::*;
use crate::skin::glass;
use discover_setup::rise;
use settings_page::Category;
use settings_sections::{CURRENT_AUTHOR_QR, ORIGINAL_AUTHOR_QR};

/// Content narrower than this stacks what otherwise stands side by side.
const COLUMNS_FROM: f32 = 860.;
const QR: f32 = 92.;

fn pane(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .min_w_0()
        .px(px(22.))
        .py(px(18.))
        .flex()
        .flex_col()
        .rounded(px(18.))
        .border_1()
        .border_color(crate::skin::glass::glass_at(0.20))
        .bg(glass::panel_fill(false))
        .shadow(glass::panel_shadow())
}

fn heading(text: String) -> Div {
    div()
        .mb(px(8.))
        .text_size(px(15.))
        .line_height(relative(1.35))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

/// Running text under a heading.
fn prose(text: String, secondary: Hsla) -> Div {
    div()
        .text_size(px(13.))
        .line_height(relative(1.6))
        .text_color(secondary)
        .child(text)
}

/// A hairline between the parts of one pane.
fn rule(mode: crate::skin::Colors) -> Div {
    div()
        .w_full()
        .h(px(1.))
        .my(px(14.))
        .bg(color(mode, "--td-border-level-1-color"))
}

impl Mio {
    pub(super) fn open_about(&mut self, cx: &mut Context<Self>) {
        if self.navigation.current() != Page::About {
            // A fresh visit starts at the top.
            self.settings_ui.scrolls[Category::About.index()].set_offset(point(px(0.), px(0.)));
        }
        self.go(Page::About, cx);
    }

    pub(super) fn about_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let mode = self.ui_colors();
        let width = f32::from(window.viewport_size().width) - glass::SIDEBAR_WIDTH;
        let content = self.about_panes(width >= COLUMNS_FROM, cx);
        div()
            .id("about-page")
            .test_support()
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.settings_ui.scrolls[Category::About.index()])
            .px(px(28.))
            .pt(px(6.))
            .pb(px(20.))
            .text_size(px(14.))
            .line_height(relative(1.6))
            .text_color(color(mode, "--td-text-color-primary"))
            .child(content)
            .into_any_element()
    }

    fn about_panes(&mut self, columns: bool, cx: &mut Context<Self>) -> AnyElement {
        let mode = self.ui_colors();
        let secondary = color(mode, "--td-text-color-secondary");
        let still = cx.reduce_motion();
        let row = || {
            div()
                .flex()
                .gap(px(14.))
                .when(!columns, |row| row.flex_col())
        };

        // Who it is, whether it is current, and where it comes from: one pane.
        let hero = pane("about-header")
            .bg(glass::panel_fill(true))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(18.))
                    .child(img("images/icon.png").size(px(72.)).flex_shrink_0())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(
                                        div()
                                            .text_size(px(26.))
                                            .line_height(relative(1.25))
                                            .font_weight(FontWeight::EXTRA_BOLD)
                                            .child("Mio Music"),
                                    )
                                    .child(
                                        div()
                                            .px(px(9.))
                                            .py(px(1.))
                                            .rounded_full()
                                            .bg(crate::skin::glass::glass_at(0.14))
                                            .border_1()
                                            .border_color(crate::skin::glass::glass_at(0.30))
                                            .text_size(px(12.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
                                    ),
                            )
                            .child(
                                prose(self.t("settings.about.description"), secondary).mt(px(4.)),
                            ),
                    ),
            )
            .child(rule(mode))
            .child(self.update_section(cx))
            .child(rule(mode))
            .child(
                div()
                    .text_size(px(13.))
                    .line_height(relative(1.6))
                    .text_color(secondary)
                    .child(self.about_intro()),
            );

        // A sponsor: who and why on the left, the code on a white tile that scans.
        let support =
            |id: &'static str, title: &str, text: &str, qr: &'static str, caption: &str| {
                pane(id)
                    .when(columns, |pane| pane.flex_1())
                    .flex_row()
                    .gap(px(14.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(heading(self.t(title)))
                            .child(prose(self.t(text), secondary)),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .w(px(QR + 40.))
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_start()
                            .gap(px(8.))
                            .child(
                                div()
                                    .p(px(8.))
                                    .rounded(px(16.))
                                    .bg(crate::skin::glass::lit())
                                    .child(
                                        img(qr)
                                            .size(px(QR))
                                            .rounded(px(8.))
                                            .object_fit(ObjectFit::Contain),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .text_center()
                                    .text_size(px(12.))
                                    .line_height(relative(1.4))
                                    .text_color(secondary)
                                    .child(self.t(caption)),
                            ),
                    )
            };
        let supports = row()
            .child(support(
                "about-current-author",
                "settings.about.supportCurrentAuthorTitle",
                "settings.about.supportCurrentAuthorText",
                CURRENT_AUTHOR_QR,
                "settings.about.supportQrCaption",
            ))
            .child(support(
                "about-original-author",
                "settings.about.originalAuthorTitle",
                "settings.about.sponsorText",
                ORIGINAL_AUTHOR_QR,
                "settings.about.sponsorQrCaption",
            ));

        let legal = pane("about-legal")
            .child(heading(self.t("settings.about.legalNotice")))
            .child(
                row().gap(px(20.)).children(
                    [
                        ("dataResponsibility", "dataResponsibilityDesc"),
                        ("copyrightCompliance", "copyrightComplianceDesc"),
                        ("usageRestriction", "usageRestrictionDesc"),
                    ]
                    .map(|(title, text)| {
                        div()
                            .min_w_0()
                            .when(columns, |item| item.flex_1())
                            .child(
                                div()
                                    .mb(px(2.))
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(self.t(&format!("settings.about.{title}"))),
                            )
                            .child(prose(self.t(&format!("settings.about.{text}")), secondary))
                    }),
                ),
            );

        let column = div()
            .relative()
            .w_full()
            .max_w(px(1040.))
            .mx_auto()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(hero)
            .child(supports)
            .child(legal);
        rise("about-rise", column, still).into_any_element()
    }
}
