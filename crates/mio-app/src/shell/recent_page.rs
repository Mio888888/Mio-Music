//! The reference recent.vue reverses LocalUserDetail.list (the playback queue), capped at 200.
//! Keep that behavior instead of inventing a second playback-history database.
use super::online_playlist::{ALBUM, DOWNLOAD, DURATION, INDEX, LIKED};
use super::*;

/// The newest songs of the queue that the page lists.
const LIMIT: usize = 200;

impl Mio {
    pub(super) fn recent_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.ui_colors();
        let total = self.player.queue.len();
        let content = if total == 0 {
            div().flex_shrink_0().child(self.recent_empty())
        } else {
            super::song_view::song_panel(div().flex_1().min_h_0().flex().flex_col())
                .child(self.recent_columns())
                .child(
                    uniform_list(
                        "recent-list",
                        total.min(LIMIT),
                        cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                            range
                                .filter_map(|number| {
                                    // Newest first: count back from the end of the queue.
                                    let index = this.player.queue.len().checked_sub(number + 1)?;
                                    Some(this.recent_row(number, index, cx))
                                })
                                .collect::<Vec<_>>()
                        }),
                    )
                    .flex_1()
                    .min_h_0()
                    .pt(px(4.)),
                )
        };
        div()
            .id("recent-page")
            .size_full()
            .min_w_0()
            .flex()
            .flex_col()
            .px(px(20.))
            .pt(px(4.))
            .pb(px(20.))
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .px(px(2.))
                    .mb(px(14.))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(24.))
                            .line_height(relative(1.3))
                            .font_weight(FontWeight::BOLD)
                            .child(self.t("music.recent.title")),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(color(mode, "--td-text-color-placeholder"))
                            .child(format!("{total} {}", self.t("common.unitSongs"))),
                    ),
            )
            .child(content)
    }

    fn recent_empty(&self) -> impl IntoElement {
        let mode = self.ui_colors();
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(16.))
            .py(px(56.))
            .px(px(20.))
            .rounded(px(24.))
            .bg(crate::skin::glass::panel_fill(false))
            .shadow(crate::skin::glass::panel_shadow())
            .child(
                div()
                    .size(px(64.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(crate::skin::glass::sheet(0.12))
                    .child(icon("TD-Time").size(px(26.))),
            )
            .child(
                div()
                    .text_size(px(14.))
                    .text_color(color(mode, "--td-text-color-secondary"))
                    .child(self.t("music.recent.empty")),
            )
    }

    fn recent_columns(&self) -> impl IntoElement {
        let mode = self.ui_colors();
        div()
            .w_full()
            .flex_shrink_0()
            .h(px(40.))
            .px(px(10.))
            .flex()
            .items_center()
            .overflow_hidden()
            .border_b_1()
            .border_color(color(mode, "--song-list-header-border"))
            .text_size(px(12.))
            .text_color(color(mode, "--song-list-header-text"))
            .child(div().w(px(INDEX)).flex_shrink_0().text_center().child("#"))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pl(px(10.))
                    .child(self.t("music.songList.title")),
            )
            .child(
                div()
                    .w(px(ALBUM))
                    .flex_shrink_0()
                    .px(px(10.))
                    .child(self.t("music.songList.album")),
            )
            .child(
                div()
                    .w(px(LIKED))
                    .flex_shrink_0()
                    .text_center()
                    .child(self.t("music.songList.liked")),
            )
            .child(div().w(px(DOWNLOAD)).flex_shrink_0())
            .child(
                div()
                    .w(px(DURATION))
                    .flex_shrink_0()
                    .text_center()
                    .child(self.t("music.songList.duration")),
            )
    }

    /// `number` is the place on this page, `index` the place in the queue.
    fn recent_row(&self, number: usize, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let mode = self.ui_colors();
        let song = &self.player.queue[index];
        let id = song.id.clone();
        let playing = self
            .player
            .song()
            .is_some_and(|active| active.id == song.id);
        let group = SharedString::from(format!("recent-group-{index}"));
        let duration = if song.duration > 0 {
            format!("{}:{:02}", song.duration / 60, song.duration % 60)
        } else {
            "--:--".into()
        };
        let menu_song = song.clone();
        let download_song = song.clone();
        let like = self.favorite_button(
            SharedString::from(format!("recent-like-{index}")),
            Some(song),
            true,
            cx,
        );
        // Only online songs can be downloaded; a local one is a file already.
        let download = crate::online::is_online(song).then(|| {
            control(
                SharedString::from(format!("recent-download-{index}")),
                "Download",
                self.t("music.songList.download"),
                mode,
                cx,
            )
            .disabled(self.online.is_none())
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.download_songs(vec![download_song.clone()], window, cx);
            }))
        });
        let cell = |width: f32| div().w(px(width)).flex_shrink_0().flex().justify_center();
        // The number gives way to a play glyph under the pointer.
        let position = div()
            .w(px(INDEX))
            .h(px(32.))
            .flex_shrink_0()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(13.))
            .text_color(color(mode, "--td-text-color-placeholder"))
            .when(!playing, |cell| {
                cell.child(
                    div()
                        .group_hover(group.clone(), |number| number.opacity(0.))
                        .child(format!("{:02}", number + 1)),
                )
            })
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(color(mode, "--td-brand-color"))
                    .when(!playing, |play| play.opacity(0.))
                    .group_hover(group.clone(), |play| play.opacity(1.))
                    .child(glyph("bofang").text_size(px(16.))),
            );
        gpui_kit::base::Button::new(SharedString::from(format!("recent-{index}")))
            .accessibility_label(format!("{} - {}", song.title, song.artist))
            .group(group.clone())
            .w_full()
            .h(px(56.))
            .px(px(10.))
            .flex()
            .items_center()
            .text_left()
            .min_w_0()
            .rounded(px(14.))
            .border_1()
            .border_color(if playing {
                crate::skin::glass::sheet(0.48)
            } else {
                transparent_black()
            })
            .bg(if playing {
                color(mode, "--song-list-item-playing")
            } else {
                transparent_black()
            })
            .hover(move |el| {
                el.bg(color(
                    mode,
                    if playing {
                        "--song-list-item-playing"
                    } else {
                        "--theme-hover-bg"
                    },
                ))
            })
            .child(position)
            .child(
                div()
                    .flex_shrink_0()
                    .pl(px(10.))
                    .child(self.song_row_thumbnail(song)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(color(mode, "--theme-text-primary"))
                            .child(song.title.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .min_w_0()
                            .overflow_hidden()
                            .text_size(px(12.))
                            .text_color(color(mode, "--theme-text-secondary"))
                            .child(self.online_song_badges(song))
                            .child(div().min_w_0().truncate().child(song.artist.clone())),
                    ),
            )
            .child(
                div()
                    .w(px(ALBUM))
                    .flex_shrink_0()
                    .px(px(10.))
                    .truncate()
                    .text_size(px(12.))
                    .text_color(color(mode, "--song-list-album-color"))
                    .child(song.album.clone()),
            )
            .child(cell(LIKED).child(like))
            .child(cell(DOWNLOAD).children(download))
            .child(
                div()
                    .w(px(DURATION))
                    .flex_shrink_0()
                    .text_center()
                    .text_size(px(12.))
                    .text_color(color(mode, "--theme-text-secondary"))
                    .child(duration),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.song_context_actions(menu_song.clone(), event.position, window, cx);
                }),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                // A queue edit after rendering must not select a different track.
                if let Some(index) = this.player.queue.iter().position(|s| s.id == id) {
                    this.play_index(index, cx);
                }
            }))
            .into_any_element()
    }
}
