use super::online_playlist::{ALBUM, DOWNLOAD, DURATION, INDEX, LIKED};
use super::*;
use gpui_kit::component::{WindowExt, notification::Notification};

impl Mio {
    fn show_search_tab(&mut self, playlists: bool, _: &mut Window, cx: &mut Context<Self>) {
        self.song_view.search_playlists = playlists;
        if self.song_view.search_online {
            if playlists {
                self.ensure_playlist_search(cx);
            } else if matches!(self.songs, Remote::Idle) {
                // A search issued on the playlist tab left songs unloaded.
                self.load_online_search(false, cx);
            }
        }
    }

    fn load_search_more(&mut self, cx: &mut Context<Self>) {
        if self.song_view.search_online {
            self.load_online_search(true, cx);
        }
        // Library (Subsonic) search paging is gone; online search handled above.
    }

    pub(super) fn search_page(
        &self,
        width: f32,
        rem: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mode = self.ui_colors();
        let songs = self.filtered_songs(cx);
        let unavailable = (self.song_view.search_playlists && !self.song_view.search_online)
            || (if self.song_view.search_online {
                self.online.is_none()
            } else {
                true
            });
        let info = if unavailable {
            String::new()
        } else if self.song_view.search_playlists {
            match &self.song_view.playlists.results {
                Remote::Ready(cards) => self
                    .t(if self.song_view.search_source.is_some() {
                        "music.search.foundPlaylists"
                    } else {
                        "music.search.foundAggregatePlaylists"
                    })
                    .replace(
                        "{count}",
                        &if self.song_view.search_source.is_some() {
                            self.song_view.playlists.total
                        } else {
                            cards.len()
                        }
                        .to_string(),
                    ),
                _ => String::new(),
            }
        } else {
            if self.song_view.search_online {
                format!("{} 首", self.online_total)
            } else {
                self.t("music.search.libraryLoaded")
                    .replace("{count}", &songs.len().to_string())
            }
        };
        let tabs = self.page_tabs(
            &self.pills.search,
            [
                ("search-tab-songs", "music.search.tabSongs"),
                ("search-tab-playlists", "music.search.tabPlaylists"),
            ],
            self.song_view.search_playlists,
            Self::show_search_tab,
            cx,
        );
        let mut page = div()
            .size_full()
            .min_w_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .p(px(20.))
            .bg(color(mode, "--search-bg"));
        let heading = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_between()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(28.))
                            .line_height(relative(1.3))
                            .font_weight(FontWeight::BOLD)
                            .text_color(color(mode, "--search-title-color"))
                            .child(self.song_view.search_query.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(6.))
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(color(mode, "--td-text-color-placeholder"))
                            .child(self.t("music.search.searchKeyword"))
                            .when(!info.is_empty(), |line| line.child("·").child(info)),
                    ),
            )
            .child(tabs);
        // "All" (aggregate) first, then one chip per source the plugin and this build both support,
        // The reference excludes Subsonic from this selector.
        let mut chips: Vec<(SharedString, String, bool, Option<String>)> = Vec::new();
        chips.push((
            "search-source-all".into(),
            self.t("music.search.allSources"),
            true,
            None,
        ));
        if let Some(online) = &self.online {
            for source in online.sources() {
                chips.push((
                    format!("search-source-{}", source.id).into(),
                    if source.name.is_empty() {
                        source.id.clone()
                    } else {
                        source.name.clone()
                    },
                    true,
                    Some(source.id.clone()),
                ));
            }
        }
        let sources = div()
            .id("search-source-filters")
            .flex()
            .min_w_0()
            .w_full()
            .flex_shrink_0()
            .flex_wrap()
            .gap(px(8.))
            .children(chips.into_iter().map(|(id, label, online, source)| {
                let selected = self.song_view.search_online == online
                    && self.song_view.search_source == source;
                gpui_kit::base::Button::new(id)
                    .aria_selected(selected)
                    .flex_shrink_0()
                    .accessibility_label(label.clone())
                    .h(px(30.))
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .text_size(px(13.))
                    .min_h(px(0.))
                    .border_1()
                    .border_color(crate::skin::glass::sheet(if selected {
                        0.62
                    } else {
                        0.14
                    }))
                    .bg(crate::skin::glass::sheet(if selected {
                        0.22
                    } else {
                        0.07
                    }))
                    .when(selected, |chip| chip.font_weight(FontWeight::SEMIBOLD))
                    .text_color(color(
                        mode,
                        if selected {
                            "--td-text-color-primary"
                        } else {
                            "--td-text-color-secondary"
                        },
                    ))
                    .hover(move |chip| {
                        chip.bg(crate::skin::glass::sheet(if selected {
                            0.24
                        } else {
                            0.13
                        }))
                    })
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.song_view.search_online != online
                            || this.song_view.search_source != source
                        {
                            this.song_view.search_online = online;
                            this.song_view.search_source = source.clone();
                            this.song_view
                                .search_scroll
                                .0
                                .borrow()
                                .base_handle
                                .set_offset(point(px(0.), px(0.)));
                            this.songs = Remote::Idle;
                            this.song_revision += 1;
                            this.song_view.search_loading_more = false;
                            this.song_view.search_has_more = false;
                            this.load_songs(None, cx);
                        }
                        cx.notify();
                    }))
            }));
        page = page.child(
            div()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .gap(px(12.))
                .mb(px(14.))
                .px(px(18.))
                .py(px(14.))
                .rounded(px(24.))
                .bg(crate::skin::glass::panel_fill(false))
                .shadow(crate::skin::glass::panel_shadow())
                .child(heading)
                .child(sources),
        );
        let mut content = super::song_view::song_panel(
            div()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .flex()
                .flex_col()
                .overflow_hidden(),
        );
        if !unavailable && self.song_view.search_playlists && self.song_view.search_online {
            content = content.child(self.playlist_search_content(width, rem, mode, cx));
        } else if unavailable {
            let title = self.t(if self.song_view.search_playlists {
                "music.search.playlistsUnavailable"
            } else {
                "music.search.noOnlineSources"
            });
            let description = self.t(
                if self.song_view.search_playlists && !self.song_view.search_online {
                    "music.search.playlistCapability"
                } else {
                    "music.search.onlineUnavailable"
                },
            );
            content = content.child(self.search_message(&title, &description, mode));
        } else if let Remote::Failed(error) = &self.songs {
            content = content
                .child(self.search_message(&self.t("music.search.searchFailed"), error, mode))
                .child(
                    div().flex().justify_center().pb(px(24.)).child(
                        Button::new("search-retry")
                            .label(self.t("common.retry"))
                            .on_click(cx.listener(|this, _, _, cx| this.load_songs(None, cx))),
                    ),
                );
        } else if matches!(self.songs, Remote::Loading | Remote::Idle) {
            let bar = move |width: f32, height: f32| {
                div()
                    .w(relative(width))
                    .h(px(height))
                    .rounded_full()
                    .bg(color(mode, "--theme-bg-tertiary"))
            };
            content = content.child(self.online_song_columns()).child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .children((0..10).map(move |_| {
                        div()
                            .h(px(56.))
                            .px(px(10.))
                            .flex()
                            .items_center()
                            .child(div().w(px(INDEX)).flex_shrink_0())
                            .child(
                                div()
                                    .ml(px(10.))
                                    .mr(px(8.))
                                    .size(px(40.))
                                    .flex_shrink_0()
                                    .rounded(px(8.))
                                    .bg(color(mode, "--theme-bg-tertiary")),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.))
                                    .child(bar(0.4, 12.))
                                    .child(bar(0.25, 10.)),
                            )
                    })),
            );
        } else if songs.is_empty() {
            content = content.child(self.search_message(
                &self.t("music.search.noSongResults"),
                &self.t("music.search.tryOther"),
                mode,
            ));
        } else {
            let count = songs.len();
            content = content.child(self.online_song_columns()).child(
                uniform_list(
                    "search-result-rows",
                    count,
                    cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                        range
                            .map(|index| this.search_result_row(&songs[index], index, cx))
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&self.song_view.search_scroll)
                .flex_1()
                .min_h_0()
                .on_scroll_wheel(cx.listener(|_, _, window, cx| {
                    cx.defer_in(window, |this, _, cx| {
                        let state = this.song_view.search_scroll.0.borrow();
                        let bottom =
                            -state.base_handle.offset().y + state.base_handle.bounds().size.height;
                        let full = state.base_handle.max_offset().y
                            + state.base_handle.bounds().size.height;
                        drop(state);
                        if bottom >= full - px(100.) {
                            this.load_search_more(cx);
                        }
                    });
                })),
            );
            if self.song_view.search_loading_more {
                content = content.child(
                    div()
                        .h(px(44.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(gpui_kit::component::spinner::Spinner::new()),
                );
            } else if let Some(error) = &self.song_view.search_page_error {
                content = content.child(
                    Button::new("search-page-retry")
                        .label(self.t("music.search.pageRetry").replace("{error}", error))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.song_view.search_page_error = None;
                            this.load_search_more(cx);
                        })),
                );
            }
        }
        page.child(content)
    }

    /// `restart_playlist_search` reached from inside `load_online_search`, which already notifies.
    fn restart_playlist_search_deferred(&mut self, cx: &mut Context<Self>) {
        self.restart_playlist_search(cx);
    }

    /// Online song IDs whose cached metadata must survive eviction: the queue, the active song and
    /// everything currently listed, because each can still be played or resumed.
    pub(super) fn online_keep_ids(&self) -> std::collections::HashSet<String> {
        let mut keep: std::collections::HashSet<String> = self
            .player
            .queue
            .iter()
            .chain(self.player.active_song.iter())
            .map(|s| s.id.clone())
            .collect();
        if let Some(song) = self.player.song() {
            keep.insert(song.id.clone());
        }
        if let Remote::Ready(songs) = &self.songs {
            keep.extend(songs.iter().map(|s| s.id.clone()));
        }
        if let Remote::Ready(songs) = &self.song_view.online_playlist.songs {
            keep.extend(songs.iter().map(|s| s.id.clone()));
        }
        if let Remote::Ready(songs) = &self.song_view.singer.songs {
            keep.extend(songs.iter().map(|s| s.id.clone()));
        }
        keep
    }

    pub(super) fn load_online_search(&mut self, more: bool, cx: &mut Context<Self>) {
        if self.online_busy
            || (more
                && (self.song_view.search_playlists
                    || self.song_view.search_loading_more
                    || !self.song_view.search_has_more
                    || self.song_view.search_page_error.is_some()))
        {
            return;
        }
        let Some(online) = self.online.clone() else {
            return;
        };
        // A replaced plugin may no longer offer the selected source; fall back to all sources.
        if let Some(source) = &self.song_view.search_source
            && !online.sources().iter().any(|s| &s.id == source)
        {
            self.song_view.search_source = None;
        }
        // Chips, tabs and queued restarts search what the page shows (the committed query), not
        // whatever has been typed into the box since. Entry points that mean "search the box"
        // commit it first.
        let committed = self.song_view.search_query.trim().to_string();
        let query = if committed.is_empty() {
            self.search.read(cx).value().trim().to_string()
        } else {
            committed
        };
        if query.is_empty() {
            return;
        }
        if !more {
            // Every new query or source invalidates the playlist tab too.
            self.song_view.search_query = query.clone();
            self.restart_playlist_search_deferred(cx);
        }
        if self.song_view.search_playlists && !more {
            // The playlist tab is showing: songs are fetched when their tab is opened.
            if let Some(cancel) = &self.online_search_cancel {
                cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            self.online_search_pending = None;
            self.song_revision += 1;
            self.songs = Remote::Idle;
            self.online_total = 0;
            self.song_view.search_offset = 0;
            self.song_view.search_has_more = false;
            self.song_view.search_loading_more = false;
            self.song_view.search_qualities.clear();
            self.song_view.search_page_error = None;
            cx.notify();
            return;
        }
        if self.online_search_busy {
            if !more {
                if let Some(cancel) = &self.online_search_cancel {
                    cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                self.online_search_pending = Some(false);
                self.song_revision += 1;
                self.songs = Remote::Loading;
                self.song_view.search_query = query;
                self.song_view.search_loading_more = false;
                cx.notify();
            }
            return;
        }
        if !more {
            self.song_revision += 1;
            self.songs = Remote::Loading;
            self.online_total = 0;
            self.song_view.search_query = query.clone();
            self.song_view.search_offset = 0;
            self.song_view.search_has_more = false;
            self.song_view.search_qualities.clear();
            self.song_view.search_page_error = None;
        }
        let revision = self.song_revision;
        let page = if more {
            self.song_view.search_offset + 1
        } else {
            1
        };
        let source = self.song_view.search_source.clone();
        let keep = self.online_keep_ids();
        self.song_view.search_loading_more = more;
        self.online_search_busy = true;
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.online_search_cancel = Some(cancel.clone());
        let task = cx.background_executor().spawn(async move {
            online.search(source.as_deref(), &query, page, more, &keep, cancel)
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.online_search_busy = false;
                this.online_search_cancel = None;
                if this.song_revision == revision && this.song_view.search_online {
                    this.song_view.search_loading_more = false;
                    match result {
                        Ok(result) => {
                            this.online_total = result.total;
                            if more && !result.replace {
                                if let Remote::Ready(songs) = &mut this.songs {
                                    let before = songs.len();
                                    let mut ids: std::collections::HashSet<_> =
                                        songs.iter().map(|s| s.id.clone()).collect();
                                    songs.extend(
                                        result
                                            .songs
                                            .into_iter()
                                            .filter(|s| ids.insert(s.id.clone())),
                                    );
                                    // A page that added nothing ends paging instead of looping.
                                    this.song_view.search_has_more =
                                        result.has_more && songs.len() > before;
                                }
                            } else {
                                this.song_view.search_has_more = result.has_more;
                                this.songs = Remote::Ready(result.songs);
                            }
                            this.song_view.search_offset = page;
                            this.song_revision += 1;
                        }
                        Err(error) => {
                            if more {
                                this.song_view.search_page_error = Some(error)
                            } else {
                                this.songs = Remote::Failed(error)
                            }
                        }
                    }
                }
                if this.online_search_pending.take().is_some() && this.song_view.search_online {
                    if this.navigation.current() == Page::Search {
                        this.load_online_search(false, cx);
                    } else if matches!(this.songs, Remote::Loading) {
                        this.songs = Remote::Idle;
                        this.song_view.search_loading_more = false;
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn import_online_url(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.online_busy {
            return;
        }
        let Some(store) = self.store.clone() else {
            return;
        };
        let url = self.plugin_url.read(cx).value().trim().to_string();
        if url.is_empty() {
            return;
        }
        self.plugin_url
            .update(cx, |field, cx| field.set_value("", window, cx));
        self.online_busy = true;
        self.online_error = None;
        cx.notify();
        let existing = self.online.clone();
        let task = cx
            .background_executor()
            .spawn(async move { crate::online::Online::import_url(store, &url, existing) });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.online_busy = false;
                match result {
                    Ok(online) => {
                        window.push_notification(
                            Notification::success(
                                this.t("settings.plugin.installSuccess")
                                    .replace("{name}", &online.plugin.name),
                            ),
                            cx,
                        );
                        this.refresh_installed_plugins();
                        this.online_error = None;
                    }
                    Err(error) => {
                        window.push_notification(
                            Notification::error(
                                this.t("settings.plugin.installFailed")
                                    .replace("{msg}", &error),
                            ),
                            cx,
                        );
                        this.online_error = Some(error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn import_online_plugin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.online_busy {
            return;
        }
        let Some(store) = self.store.clone() else {
            return;
        };
        let selection = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("导入在线音乐插件".into()),
        });
        self.online_busy = true;
        let existing = self.online.clone();
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result =
                match selection.await {
                    Ok(Ok(Some(files))) => match files.into_iter().next() {
                        Some(path) => Some(
                            cx.background_executor()
                                .spawn(async move {
                                    crate::online::Online::import(store, &path, existing)
                                })
                                .await,
                        ),
                        None => None,
                    },
                    Ok(Ok(None)) => None,
                    _ => Some(Err("无法选择插件文件".into())),
                };
            let _ = this.update_in(cx, |this, window, cx| {
                this.online_busy = false;
                match result {
                    Some(Ok(online)) => {
                        window.push_notification(
                            Notification::success(
                                this.t("settings.plugin.installSuccess")
                                    .replace("{name}", &online.plugin.name),
                            ),
                            cx,
                        );
                        this.refresh_installed_plugins();
                        this.online_error = None;
                    }
                    Some(Err(error)) => {
                        window.push_notification(
                            Notification::error(
                                this.t("settings.plugin.installFailed")
                                    .replace("{msg}", &error),
                            ),
                            cx,
                        );
                        this.online_error = Some(error);
                    }
                    None => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn search_message(
        &self,
        title: &str,
        description: &str,
        mode: crate::skin::Colors,
    ) -> impl IntoElement + use<> {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .p(px(20.))
            .child(
                div()
                    .text_size(px(16.))
                    .text_color(color(mode, "--search-empty-title"))
                    .child(title.to_owned()),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(color(mode, "--search-empty-text"))
                    .child(description.to_owned()),
            )
    }

    pub(super) fn search_result_row(
        &self,
        song: &Song,
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mode = self.ui_colors();
        let song = song.clone();
        let title = song.title.clone();
        let playing = self
            .player
            .song()
            .is_some_and(|active| active.id == song.id);
        let group = SharedString::from(format!("search-result-group-{index}"));
        let menu_song = song.clone();
        let download_song = song.clone();
        let like = self.favorite_button(
            SharedString::from(format!("search-result-like-{index}")),
            Some(&song),
            true,
            cx,
        );
        let download = control(
            SharedString::from(format!("search-result-download-{index}")),
            "Download",
            self.t("music.songList.download"),
            mode,
            cx,
        )
        .disabled(self.online.is_none())
        .on_click(cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            this.download_songs(vec![download_song.clone()], window, cx);
        }));
        let cell = |width: f32| div().w(px(width)).flex_shrink_0().flex().justify_center();
        let artist = self.song_artist_label(
            &song,
            SharedString::from(format!("search-result-singer-{index}")),
            cx,
        );
        let duration = if song.duration == 0 {
            "--:--".to_owned()
        } else {
            format!("{}:{:02}", song.duration / 60, song.duration % 60)
        };
        // The number gives way to a play glyph under the pointer.
        let number = div()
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
                        .child(format!("{:02}", index + 1)),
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
        gpui_kit::base::Button::new(SharedString::from(format!("search-result-{index}")))
            .accessibility_label(self.online_song_accessibility_label(&song))
            .w_full()
            .h(px(56.))
            .group(group.clone())
            .px(px(10.))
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
            .flex()
            .items_center()
            .text_left()
            .min_w_0()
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
            .child(number)
            .child(
                div()
                    .flex_shrink_0()
                    .pl(px(10.))
                    .child(self.song_row_thumbnail(&song)),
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
                            .child(title),
                    )
                    .child(
                        div()
                            .flex()
                            .min_w_0()
                            .overflow_hidden()
                            .text_size(px(12.))
                            .text_color(color(mode, "--theme-text-secondary"))
                            .items_center()
                            .gap(px(4.))
                            .child(self.online_song_badges(&song))
                            .child(artist),
                    ),
            )
            .child(
                div()
                    .w(self.album_column(ALBUM))
                    .flex_shrink_0()
                    .px(px(10.))
                    .truncate()
                    .text_size(px(12.))
                    .text_color(color(mode, "--song-list-album-color"))
                    .child(song.album.clone()),
            )
            .child(cell(LIKED).child(like))
            .child(cell(DOWNLOAD).child(download))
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
                if let Some(quality) = this.song_view.search_qualities.get(&song.id) {
                    this.player
                        .queue_qualities
                        .insert(song.id.clone(), *quality);
                }
                let index = this.enqueue_player_first(song.clone());
                this.play_index(index, cx);
            }))
            .into_any_element()
    }
}
