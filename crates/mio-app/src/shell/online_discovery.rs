//! Online discovery shares the existing playlist cards/details and playback host.
use super::*;
use crate::online::PlaylistCard;
use gpui_kit::component::{
    Sizable,
    menu::{DropdownMenu, PopupMenuItem},
    skeleton::Skeleton,
};

#[derive(Default)]
pub(super) struct OnlineDiscovery {
    pub subsonic: bool,
    key: Option<(String, usize)>,
    categories: Vec<mio_music_sdk::DiscoveryCategoryGroup>,
    hot: Vec<mio_music_sdk::DiscoveryCategory>,
    category_group: usize,
    pub(super) more_categories: bool,
    /// When an outside press last closed the panel, so the same press on the
    /// toggle button does not reopen it straight away.
    more_closed_at: Option<Instant>,
    hot_scroll: ScrollHandle,
    category: String,
    charts: bool,
    results: Option<Vec<PlaylistCard>>,
    play_counts: std::collections::HashMap<String, u64>,
    error: Option<String>,
    category_error: Option<String>,
    page: usize,
    has_more: bool,
    busy: bool,
    revision: u64,
    scroll: ScrollHandle,
}
impl OnlineDiscovery {
    pub(super) fn invalidate(&mut self) {
        let revision = self.revision.wrapping_add(1);
        let subsonic = self.subsonic;
        let busy = self.busy;
        *self = Self::default();
        self.busy = busy;
        self.revision = revision;
        self.subsonic = subsonic;
    }
}
/// A plugin's declared icon as a picture, when it is a PNG data URI or a web address.
pub(super) fn plugin_logo(icon: &str) -> Option<Img> {
    use base64::Engine;
    if let Some(encoded) = icon.strip_prefix("data:image/png;base64,") {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .ok()?;
        // Bound plugin image dimensions before handing it to the renderer.
        if bytes.len() < 24 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return None;
        }
        let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
        let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
        return ((1..=512).contains(&width) && (1..=512).contains(&height))
            .then(|| img(Arc::new(Image::from_bytes(ImageFormat::Png, bytes))));
    }
    let web = icon.len() <= 2048
        && reqwest::Url::parse(icon).is_ok_and(|url| {
            matches!(url.scheme(), "http" | "https")
                && url.host_str().is_some()
                && url.username().is_empty()
                && url.password().is_none()
        });
    web.then(|| img(icon.to_owned()))
}

/// Corner radius of a cover in the discovery grids.
const COVER_RADIUS: f32 = 18.;

impl Mio {
    pub(super) fn discovery_online_source(&self) -> Option<String> {
        let online = self.online.as_ref()?;
        let sources = online.sources();
        sources
            .iter()
            .find(|s| {
                s.id == self.app_settings.selected_source
                    && mio_music_sdk::capabilities(&s.id).discovery
            })
            .or_else(|| {
                sources
                    .iter()
                    .find(|s| mio_music_sdk::capabilities(&s.id).discovery)
            })
            .map(|s| s.id.clone())
    }
    pub(super) fn ensure_online_discovery(&mut self, cx: &mut Context<Self>) {
        let Some(source) = self.discovery_online_source() else {
            return;
        };
        let signature = self
            .online
            .as_ref()
            .map(|o| Arc::as_ptr(o) as usize)
            .unwrap_or_default();
        let key = (source, signature);
        if self.online_discovery.key.as_ref() != Some(&key) {
            let state = &mut self.online_discovery;
            state.key = Some(key);
            state.revision = state.revision.wrapping_add(1);
            state.categories.clear();
            state.hot.clear();
            state.more_categories = false;
            state.category.clear();
            state.results = None;
            state.play_counts.clear();
            state.error = None;
            state.category_error = None;
            state.page = 0;
            state.has_more = false;
            state.scroll.set_offset(point(px(0.), px(0.)));
        }
        if self.online_discovery.results.is_none()
            && self.online_discovery.error.is_none()
            && !self.online_discovery.busy
        {
            self.load_online_discovery(false, cx);
        }
    }
    fn reset_online_discovery(&mut self, cx: &mut Context<Self>) {
        let state = &mut self.online_discovery;
        state.revision = state.revision.wrapping_add(1);
        state.results = None;
        state.error = None;
        state.page = 0;
        state.has_more = false;
        state.scroll.set_offset(point(px(0.), px(0.)));
        self.ensure_online_discovery(cx);
        cx.notify();
    }
    fn load_online_discovery(&mut self, more: bool, cx: &mut Context<Self>) {
        let Some(source) = self.discovery_online_source() else {
            return;
        };
        let state = &mut self.online_discovery;
        if state.busy || (more && !state.has_more) {
            return;
        }
        state.busy = true;
        state.error = None;
        let revision = state.revision;
        let category = state.category.clone();
        let charts = state.charts;
        let categories = state.categories.is_empty();
        let page = if more { state.page + 1 } else { 1 };
        let key = state.key.clone();
        let task = cx.background_executor().spawn(async move {
            let groups = categories.then(|| mio_music_sdk::discovery_categories(&source));
            let cards = if charts {
                mio_music_sdk::discovery_charts(&source).map(|charts| {
                    (
                        charts
                            .into_iter()
                            .map(|c| PlaylistCard {
                                id: format!("__chart__:{}", c.id),
                                source: c.source,
                                title: c.name,
                                description: c.update_frequency,
                                cover: (!c.img.is_empty()).then_some(c.img),
                                author: String::new(),
                                song_count: None,
                                album: false,
                            })
                            .collect::<Vec<_>>(),
                        false,
                        std::collections::HashMap::new(),
                    )
                })
            } else {
                mio_music_sdk::discovery_playlists(&source, &category, page).map(|p| {
                    let mut play_counts = std::collections::HashMap::new();
                    let cards = p
                        .list
                        .into_iter()
                        .filter_map(|c| {
                            let id = match c.id {
                                serde_json::Value::String(v) => v,
                                serde_json::Value::Number(v) => v.to_string(),
                                _ => return None,
                            };
                            if id.is_empty() {
                                return None;
                            }
                            let count = c
                                .play_count
                                .as_u64()
                                .or_else(|| c.play_count.as_str().and_then(|v| v.parse().ok()));
                            if let Some(count) = count.filter(|n| *n > 0) {
                                play_counts.insert(id.clone(), count);
                            }
                            Some(PlaylistCard {
                                id,
                                source: c.source,
                                title: c.name,
                                description: c.desc,
                                cover: (!c.img.is_empty()).then_some(c.img),
                                author: c.author,
                                song_count: c.total.as_u64(),
                                album: false,
                            })
                        })
                        .collect::<Vec<_>>();
                    (cards, p.has_more, play_counts)
                })
            };
            (groups, cards)
        });
        cx.spawn(async move |this, cx| {
            let (groups, cards) = task.await;
            let _ = this.update(cx, |this, cx| {
                let current_source = this.discovery_online_source();
                let state = &mut this.online_discovery;
                state.busy = false;
                if state.revision == revision
                    && state.key == key
                    && current_source.as_deref() == key.as_ref().map(|k| k.0.as_str())
                {
                    if let Some(groups) = groups {
                        match groups {
                            Ok(c) => {
                                state.hot = c.hot;
                                state.categories = c.groups;
                                state.category_error = None;
                            }
                            Err(e) => state.category_error = Some(e),
                        }
                    }
                    match cards {
                        Ok((mut cards, has_more, play_counts)) => {
                            if !more {
                                state.play_counts.clear();
                            }
                            state.play_counts.extend(play_counts);
                            if more {
                                let current = state.results.get_or_insert_with(Vec::new);
                                cards.retain(|card| {
                                    !current
                                        .iter()
                                        .any(|old| old.id == card.id && old.source == card.source)
                                });
                                let added = !cards.is_empty();
                                current.extend(cards);
                                state.has_more = has_more && added;
                            } else {
                                state.results = Some(cards);
                                state.has_more = has_more;
                            }
                            state.page = page;
                        }
                        Err(error) => state.error = Some(error),
                    }
                }
                // Only one network job runs at a time. A changed source/category starts here.
                this.ensure_online_discovery(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn plugin_source_icon(id: &str, size: f32) -> AnyElement {
        let provider = mio_music_sdk::provider(id);
        if let Some(icon) = provider.as_ref().and_then(|p| p.icon()) {
            if let Some(logo) = plugin_logo(icon) {
                return logo.size(px(size)).into_any_element();
            }
            if icon.len() <= 32 && !icon.chars().any(char::is_control) {
                return div()
                    .text_size(px(size))
                    .child(icon.to_owned())
                    .into_any_element();
            }
        }
        glyph("liebiao").size(px(size)).into_any_element()
    }

    pub(super) fn discovery_source_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let online = self
            .online
            .as_ref()
            .map(|o| o.sources())
            .unwrap_or_default();
        let selected = online
            .iter()
            .find(|s| s.id == self.app_settings.selected_source)
            .or_else(|| online.first())
            .map(|s| s.id.clone());
        let label = selected
            .as_ref()
            .and_then(|id| online.iter().find(|s| &s.id == id))
            .map(|s| s.name.clone())
            .unwrap_or_else(|| {
                if self.english {
                    "Source".into()
                } else {
                    "音源".into()
                }
            });
        let entity = cx.entity().downgrade();
        Button::new("header-source-menu")
            .ghost()
            .accessibility_label(label)
            .child(Self::plugin_source_icon(
                selected.as_deref().unwrap_or(""),
                20.,
            ))
            .small()
            .dropdown_menu(move |mut menu, _, _| {
                for source in &online {
                    let id = source.id.clone();
                    let entity = entity.clone();
                    let name = source.name.clone();
                    let icon_id = id.clone();
                    menu = menu.item(
                        PopupMenuItem::element(move |_, _| {
                            div()
                                .id(SharedString::from(format!("source-menu-{icon_id}")))
                                .role(gpui_kit::Role::MenuItem)
                                .aria_label(name.clone())
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(Self::plugin_source_icon(&icon_id, 20.))
                                .child(name.clone())
                        })
                        .checked(selected.as_deref() == Some(&id))
                        .on_click(move |_, _, cx| {
                            let _ = entity.update(cx, |this, cx| {
                                this.online_discovery.subsonic = false;
                                this.select_music_source(&id, cx);
                                this.ensure_online_discovery(cx);
                                cx.notify();
                            });
                        }),
                    );
                }
                menu
            })
    }
    pub(super) fn online_discovery_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        self.ensure_online_discovery(cx);
        let width = f32::from(window.viewport_size().width);
        let mode = self.ui_colors();
        let state = &self.online_discovery;
        let rem = f32::from(window.rem_size());
        let gutter = 2. * rem;
        let primary = color(mode, "--td-text-color-primary");
        let secondary = color(mode, "--td-text-color-secondary");
        let tabs = self.page_tabs(
            &self.pills.discovery,
            [
                ("music.find.tabPlaylist", "music.find.tabPlaylist"),
                ("music.find.tabLeaderboard", "music.find.tabLeaderboard"),
            ],
            state.charts,
            |this, leaderboard, _, cx| {
                this.online_discovery.charts = leaderboard;
                this.reset_online_discovery(cx);
            },
            cx,
        );
        let mut body = div()
            .line_height(px(22.))
            .size_full()
            .flex()
            .flex_col()
            .child(div().flex_shrink_0().mx(px(gutter)).mb(px(12.)).child(tabs));
        if !state.charts {
            let chip = |id: SharedString, name: String, active: bool| {
                gpui_kit::base::Button::new(id)
                    .accessibility_label(name.clone())
                    .flex_shrink_0()
                    .h(px(28.))
                    .px(px(13.))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .border_1()
                    .border_color(crate::skin::glass::sheet(if active { 0.55 } else { 0.12 }))
                    .text_size(px(13.))
                    .text_color(if active { primary } else { secondary })
                    .when(active, |chip| chip.font_weight(FontWeight::SEMIBOLD))
                    .bg(crate::skin::glass::sheet(if active { 0.22 } else { 0.06 }))
                    .hover(move |s| {
                        s.bg(crate::skin::glass::sheet(if active { 0.24 } else { 0.13 }))
                    })
                    .child(name)
            };
            let mut categories = div()
                .id("discover-hot-tags")
                .flex()
                .w_full()
                .min_w_0()
                .overflow_x_scroll()
                .overflow_y_hidden()
                .restrict_scroll_to_axis()
                .track_scroll(&state.hot_scroll)
                .gap(px(8.))
                .child(
                    chip(
                        "discover-category-all".into(),
                        self.t("music.playlistCategory.hot"),
                        state.category.is_empty(),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.online_discovery.category.clear();
                        this.reset_online_discovery(cx);
                    })),
                );
            for (i, category) in state.hot.iter().enumerate() {
                let id = category.id.clone();
                categories = categories.child(
                    chip(
                        format!("discover-hot-{i}").into(),
                        category.name.clone(),
                        state.category == id,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.online_discovery.category = id.clone();
                        this.reset_online_discovery(cx);
                    })),
                );
            }
            let more = chip(
                "discover-more-categories".into(),
                format!("{} ▾", self.t("music.playlistCategory.moreCategory")),
                false,
            )
            .border_color(crate::skin::glass::sheet(0.30))
            .on_click(cx.listener(|this, _, _, cx| {
                let state = &mut this.online_discovery;
                let just_closed = state
                    .more_closed_at
                    .is_some_and(|at| at.elapsed() < std::time::Duration::from_millis(300));
                state.more_closed_at = None;
                if !just_closed {
                    state.more_categories = !state.more_categories;
                }
                cx.notify();
            }));
            // "More" is pinned at the end of the single row.
            let mut category_area = div()
                .relative()
                .mx(px(gutter))
                .mb(px(14.))
                .flex_shrink_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(categories.flex_1())
                        .child(more),
                );
            if state.more_categories {
                let mut panel = div()
                    .id("discover-more-panel")
                    .absolute()
                    .top(px(36.))
                    .left_0()
                    .right_0()
                    .p(px(16.))
                    .rounded(px(20.))
                    .bg(crate::skin::glass::overlay(mode.mode))
                    .border_1()
                    .border_color(crate::skin::glass::overlay_border())
                    .shadow(crate::skin::glass::overlay_shadow())
                    .occlude()
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.online_discovery.more_categories = false;
                        this.online_discovery.more_closed_at = Some(Instant::now());
                        cx.notify();
                    }));
                panel = panel.child(div().flex().flex_wrap().gap(px(8.)).children(
                    state.categories.iter().enumerate().map(|(i, group)| {
                        chip(
                            format!("discover-group-{i}").into(),
                            group.name.clone(),
                            state.category_group == i,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.online_discovery.category_group = i;
                            cx.notify();
                        }))
                    }),
                ));
                if let Some(group) = state.categories.get(state.category_group) {
                    panel = panel.child(
                        div()
                            .id("discover-group-tags")
                            .mt(px(12.))
                            .max_h(px(220.))
                            .overflow_y_scroll()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .children(group.list.iter().enumerate().map(|(i, category)| {
                                let id = category.id.clone();
                                chip(
                                    format!("discover-category-{i}").into(),
                                    category.name.clone(),
                                    state.category == id,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.online_discovery.category = id.clone();
                                        this.online_discovery.more_categories = false;
                                        this.reset_online_discovery(cx);
                                    },
                                ))
                            })),
                    );
                }
                category_area = category_area.child(deferred(panel).with_priority(80));
            }
            body = body.child(category_area);
            if let Some(error) = &state.category_error {
                body = body.child(
                    div()
                        .text_size(px(12.))
                        .text_color(color(mode, "--td-text-color-secondary"))
                        .child(format!(
                            "{}: {}",
                            if self.english {
                                "Categories unavailable"
                            } else {
                                "分类暂不可用"
                            },
                            error
                        )),
                );
            }
        }
        let mut content = div()
            .id("discover-online-cards")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&state.scroll)
            .on_scroll_wheel(cx.listener(|_, _, window, cx| {
                cx.defer_in(window, |this, _, cx| {
                    let state = &this.online_discovery;
                    if state.page > 0
                        && state.has_more
                        && !state.busy
                        && state.error.is_none()
                        && state.scroll.max_offset().y + state.scroll.offset().y <= px(100.)
                    {
                        this.load_online_discovery(true, cx);
                    }
                });
            }))
            .px(px(gutter))
            .pb(px(rem));
        let category_name = state
            .hot
            .iter()
            .chain(state.categories.iter().flat_map(|g| g.list.iter()))
            .find(|c| c.id == state.category)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| self.t("music.playlistCategory.hot"));
        content = content.child(
            div()
                .mb(px(12.))
                .text_size(px(17.))
                .font_weight(FontWeight::BOLD)
                .child(if state.charts {
                    self.t("music.leaderboard.title")
                } else {
                    self.t("music.playlistCategory.hotPlaylists")
                        .replace("{name}", &category_name)
                }),
        );
        // The page is the window less the rail.
        let available = (width - crate::skin::glass::SIDEBAR_WIDTH - 2. * gutter).max(1.);
        let card_gap = if state.charts { 20. } else { 18. };
        let cols = ((available + card_gap) / (if state.charts { 168. } else { 148. } + card_gap))
            .floor()
            .max(1.) as u16;
        let card_width = (available - card_gap * (cols - 1) as f32) / cols as f32;
        if let Some(cards) = &state.results {
            // Room for a hovered card to lift into.
            content = content.child(
                div()
                    .pt(px(3.))
                    .grid()
                    .grid_cols(cols)
                    .gap(px(card_gap))
                    .children(cards.iter().map(|card| {
                        if state.charts {
                            self.discovery_chart_card(card, card_width, mode, cx)
                                .into_any_element()
                        } else {
                            self.discovery_playlist_card(card, card_width, mode, cx)
                                .into_any_element()
                        }
                    })),
            );
            if cards.is_empty() {
                content = content.child(div().p(px(32.)).child(self.t("common.noData")));
            }
        }
        if state.busy {
            let loading_more = state
                .results
                .as_ref()
                .is_some_and(|cards| !cards.is_empty());
            content = content.child(
                div()
                    .when(loading_more, |grid| grid.mt(px(card_gap)))
                    .grid()
                    .grid_cols(cols)
                    .gap(px(card_gap))
                    .children(
                        (0..cols as usize * if loading_more { 1 } else { 3 }).map(|_| {
                            div()
                                .w(px(card_width))
                                .flex()
                                .flex_col()
                                .gap(px(8.))
                                .child(
                                    Skeleton::new()
                                        .w(px(card_width))
                                        .h(px(card_width))
                                        .flex_shrink_0()
                                        .rounded(px(COVER_RADIUS)),
                                )
                                .when(!state.charts, |card| {
                                    card.child(Skeleton::new().h(px(14.))).child(
                                        Skeleton::new().secondary().w(relative(0.6)).h(px(14.)),
                                    )
                                })
                        }),
                    ),
            );
        }
        if let Some(error) = &state.error {
            content = content.child(
                div().p(px(16.)).child(error.clone()).child(
                    Button::new("discover-retry")
                        .label(self.t("music.leaderboard.retry"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let more = this.online_discovery.page > 0;
                            this.load_online_discovery(more, cx);
                        })),
                ),
            );
        }
        body.child(content)
    }
    fn discovery_playlist_card(
        &self,
        card: &PlaylistCard,
        width: f32,
        mode: crate::skin::Colors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let selected = card.clone();
        let cover = card
            .cover
            .clone()
            .map(ImageSource::from)
            .unwrap_or_else(|| ImageSource::from("images/default-cover.png"));
        let badge = || {
            div()
                .flex()
                .items_center()
                .gap(px(3.))
                .px(px(8.))
                .rounded_full()
                .bg(black().opacity(0.60))
                .text_size(px(11.))
                .line_height(px(19.))
                .text_color(crate::skin::glass::lit())
        };
        let plays = self
            .online_discovery
            .play_counts
            .get(&card.id)
            .copied()
            .map(|count| {
                let label = if count >= 10000 {
                    format!(
                        "{:.1}{}",
                        count as f64 / 10000.,
                        if self.english { "w" } else { "万" }
                    )
                } else {
                    count.to_string()
                };
                badge()
                    .child(
                        icon("Play")
                            .size(px(11.))
                            .text_color(crate::skin::glass::lit()),
                    )
                    .child(label)
            });
        let songs = card.song_count.filter(|n| *n > 0).map(|count| {
            badge().child(if self.english {
                format!("{count} songs")
            } else {
                format!("{count} 首")
            })
        });
        let art = div()
            .relative()
            .size(px(width))
            .flex_shrink_0()
            .rounded(px(COVER_RADIUS))
            .shadow(crate::skin::glass::tile_shadow(false))
            .child(
                img(cover)
                    .size(px(width))
                    .rounded(px(COVER_RADIUS))
                    .object_fit(ObjectFit::Cover)
                    .with_fallback(|| {
                        img("images/default-cover.png")
                            .size_full()
                            .rounded(px(COVER_RADIUS))
                            .object_fit(ObjectFit::Cover)
                            .into_any_element()
                    }),
            )
            // The hairline that keeps dark and light covers apart from the page.
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(COVER_RADIUS))
                    .border_1()
                    .border_color(crate::skin::glass::sheet(0.28)),
            )
            .when(plays.is_some() || songs.is_some(), |art| {
                art.child(
                    div()
                        .absolute()
                        .left(px(8.))
                        .right(px(8.))
                        .bottom(px(8.))
                        .flex()
                        .justify_between()
                        .gap(px(4.))
                        .child(div().children(plays))
                        .children(songs),
                )
            });
        gpui_kit::base::Button::new(SharedString::from(format!(
            "discovery-playlist-{}-{}",
            card.source, card.id
        )))
        .accessibility_label(card.title.clone())
        .relative()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(8.))
        .w(px(width))
        .hover(|s| s.top(px(-3.)))
        .child(art)
        .child(
            div()
                .w_full()
                .px(px(2.))
                .text_left()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(px(18.))
                .min_h(px(36.))
                .overflow_hidden()
                .text_ellipsis()
                .line_clamp(2)
                .text_color(color(mode, "--td-text-color-primary"))
                .child(card.title.clone()),
        )
        .on_click(cx.listener(move |this, _, window, cx| {
            this.open_online_playlist(selected.clone(), window, cx)
        }))
    }
    fn discovery_chart_card(
        &self,
        card: &PlaylistCard,
        width: f32,
        mode: crate::skin::Colors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let selected = card.clone();
        let cover = card
            .cover
            .clone()
            .map(ImageSource::from)
            .unwrap_or_else(|| ImageSource::from("images/default-cover.png"));
        gpui_kit::base::Button::new(SharedString::from(format!(
            "discovery-chart-{}-{}",
            card.source, card.id
        )))
        .accessibility_label(card.title.clone())
        .relative()
        .size(px(width))
        .rounded(px(COVER_RADIUS))
        .overflow_hidden()
        .shadow(crate::skin::glass::tile_shadow(false))
        .bg(color(mode, "--td-bg-color-secondarycontainer"))
        .hover(|s| s.top(px(-4.)).shadow(crate::skin::glass::tile_shadow(true)))
        .child(
            img(cover)
                .size_full()
                .rounded(px(COVER_RADIUS))
                .object_fit(ObjectFit::Cover)
                .with_fallback(|| {
                    img("images/default-cover.png")
                        .size_full()
                        .rounded(px(COVER_RADIUS))
                        .object_fit(ObjectFit::Cover)
                        .into_any_element()
                }),
        )
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .rounded_b(px(COVER_RADIUS))
                .pt(px(40.))
                .px(px(12.))
                .pb(px(12.))
                .text_color(crate::skin::glass::lit())
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(transparent_black(), 0.),
                    linear_color_stop(black().opacity(0.7), 1.),
                ))
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .mb(px(4.))
                        .child(card.title.clone()),
                )
                .child(div().text_size(px(12.)).child(card.description.clone())),
        )
        .on_click(cx.listener(move |this, _, window, cx| {
            this.open_online_playlist(selected.clone(), window, cx)
        }))
    }
}
