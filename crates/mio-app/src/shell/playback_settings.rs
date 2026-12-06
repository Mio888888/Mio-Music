//! The playback category of the settings page (`PlaybackSection.vue`): the play queue's
//! statistics, export, import and clearing (`PlaylistSettings.vue`) and the full-screen player's
//! performance switches. The background effect group lives in `background_settings.rs`; the
//! audio output devices are on the sound page (`output_settings.rs`).
use super::*;
use crate::playlist_file;
use gpui_kit::component::{WindowExt, notification::Notification, switch::Switch};

/// What the queue dialogs are for.
#[derive(Clone, Copy)]
enum QueueDialog {
    Export,
    Import,
}

struct PlaylistDialog {
    parent: WeakEntity<Mio>,
    colors: crate::skin::Colors,
    english: bool,
    kind: QueueDialog,
    /// The file chosen in the import dialog: display name and contents.
    file: Option<(String, Vec<u8>)>,
}

impl Mio {
    // ----- play queue ---------------------------------------------------------------------

    fn queue_items(&self) -> Vec<serde_json::Value> {
        let identity = None::<SessionIdentity>;
        self.player
            .queue
            .iter()
            .filter_map(|song| {
                if crate::local_music::is_local(song) {
                    self.local_music
                        .library
                        .as_ref()?
                        .tracks
                        .iter()
                        .find(|track| track.song.id == song.id)
                        .map(|track| track.playlist_item())
                } else if crate::online::is_online(song) {
                    self.online.as_ref()?.item_json(&song.id)
                } else {
                    let identity = identity.as_ref()?;
                    let quality = self.player.queue_qualities.get(&song.id).copied();
                    serde_json::from_str(&crate::library::saved_song_data(identity, song, quality))
                        .ok()
                }
            })
            .collect()
    }

    fn open_queue_dialog(
        &mut self,
        kind: QueueDialog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if window.has_active_dialog(cx) {
            return;
        }
        let parent = cx.weak_entity();
        let colors = self.ui_colors();
        let english = self.english;
        let content = cx.new(|_| PlaylistDialog {
            parent,
            colors,
            english,
            kind,
            file: None,
        });
        let wide = matches!(kind, QueueDialog::Import);
        window.open_dialog(cx, move |dialog, window, _| {
            let width = f32::from(window.viewport_size().width);
            let gutter = (width * 0.04).clamp(16., 24.);
            let limit = if wide { 700. } else { 500. };
            dialog
                .w(px((width - 2. * gutter).min(limit)))
                .margin_top(window.viewport_size().height * 0.15)
                .rounded(px(6.))
                .p(px(0.))
                .gap(px(0.))
                .bg(color(colors, "--td-bg-color-container"))
                .border_color(color(colors, "--td-border-level-1-color"))
                .overlay_tint(color(colors, "--td-mask-active"))
                .close_button(false)
                .on_ok(|_, _, _| false)
                .child(content.clone())
        });
    }

    /// Writes the queue to a `.cmpl` file (`exportPlaylistToFile`).
    fn export_queue_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let items = self.queue_items();
        self.export_song_items(items, window, cx);
    }

    pub(super) fn export_song_items(
        &mut self,
        items: Vec<serde_json::Value>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if items.is_empty() {
            window.push_notification(
                Notification::warning(self.t("settings.playlist.playlistEmpty")),
                cx,
            );
            return;
        }
        let Ok(text) = playlist_file::encrypt(&items) else {
            window.push_notification(
                Notification::error(self.t("settings.playlist.importFailedFormat")),
                cx,
            );
            return;
        };
        let Ok(bytes) = playlist_file::gzip(&text) else {
            return;
        };
        let directory = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .map(|home| home.join("Downloads"))
            .filter(|p| p.is_dir())
            .unwrap_or_else(std::env::temp_dir);
        let name = playlist_file::default_file_name();
        let selection = cx.prompt_for_new_path(&directory, Some(&name));
        let template = self.t("settings.playlist.exportSuccess");
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(path))) = selection.await else {
                return;
            };
            let file_name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let written = cx
                .background_executor()
                .spawn(async move { std::fs::write(path, bytes) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                let note = match written {
                    Ok(()) => Notification::success(template.replace("{name}", &file_name)),
                    Err(_) => Notification::error(this.t("settings.playlist.importFailedFormat")),
                };
                window.push_notification(note, cx);
            });
        })
        .detach();
    }

    /// Copies the encrypted queue text (`copyPlaylistToClipboard`).
    fn export_queue_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let items = self.queue_items();
        if items.is_empty() {
            window.push_notification(
                Notification::warning(self.t("settings.playlist.playlistEmptyCopy")),
                cx,
            );
            return;
        }
        match playlist_file::encrypt(&items) {
            Ok(text) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                window.push_notification(
                    Notification::success(self.t("settings.playlist.clipboardSuccess")),
                    cx,
                );
            }
            Err(_) => window.push_notification(
                Notification::error(self.t("settings.playlist.importFailedFormat")),
                cx,
            ),
        }
    }

    /// `mergePlaylist` plus `validateImportedPlaylist`: songs not yet in the queue are added.
    fn import_queue_items(
        &mut self,
        items: Vec<serde_json::Value>,
        clipboard: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let valid = !items.is_empty()
            && items.iter().all(|song| {
                let has = |key: &str| song.get(key).is_some_and(|v| !v.is_null());
                let text = |key: &str| song.get(key).is_some_and(serde_json::Value::is_string);
                has("songmid")
                    && song
                        .get("name")
                        .and_then(serde_json::Value::as_str)
                        .is_some_and(|s| !s.is_empty())
                    && text("img")
                    && text("singer")
                    && text("interval")
                    && text("source")
            });
        if !valid {
            let key = if clipboard {
                "settings.playlist.clipboardFormatError"
            } else {
                "settings.playlist.importFailedFormat"
            };
            window.push_notification(Notification::error(self.t(key)), cx);
            return false;
        }
        let total = items.len();
        let identity = None::<SessionIdentity>;
        let mut known: std::collections::HashSet<String> = self
            .player
            .queue
            .iter()
            .map(|song| song.id.clone())
            .collect();
        let mut add = Vec::new();
        let mut online_rows = Vec::new();
        for item in items {
            let raw = match item.get("songmid") {
                Some(serde_json::Value::String(s)) => s.clone(),
                Some(serde_json::Value::Number(n)) => n.to_string(),
                _ => continue,
            };
            let field = |key: &str| {
                item.get(key)
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("")
                    .to_owned()
            };
            let row = crate::library::song_from_saved(
                raw,
                field("name"),
                field("singer"),
                field("albumName"),
                &item.to_string(),
            );
            // Online ids carry the source; the same song is not queued twice.
            if !known.insert(row.song.id.clone()) {
                continue;
            }
            if let Some(online) = &row.online {
                if self.online.is_some() {
                    online_rows.push(online.clone());
                    add.push((row.song, row.quality));
                }
            } else if row.playable(identity.as_ref())
                && (!crate::local_music::is_local(&row.song)
                    || self
                        .local_music
                        .library
                        .as_ref()
                        .and_then(|l| l.path(&row.song.id))
                        .is_some())
            {
                add.push((row.song, row.quality));
            }
        }
        if !online_rows.is_empty()
            && let Some(online) = self.online.clone()
        {
            let keep = self.online_keep_ids();
            online.register(online_rows, &keep);
        }
        let songs: Vec<Song> = add.iter().map(|(song, _)| song.clone()).collect();
        if !songs.is_empty() {
            if songs.iter().any(|s| !crate::online::is_online(s))
                && self.player.queue.iter().all(crate::online::is_online)
            {
                self.online_queue_identity = identity;
            }
            self.player.append_to_queue(songs);
            for (song, quality) in add {
                if let Some(quality) = quality {
                    self.player.queue_qualities.insert(song.id, quality);
                }
            }
            self.save_session();
        }
        window.push_notification(
            Notification::success(
                self.t("settings.playlist.importPlaylistSuccess")
                    .replace("{count}", &total.to_string()),
            ),
            cx,
        );
        cx.notify();
        true
    }

    // ----- groups -------------------------------------------------------------------------

    pub(super) fn playback_groups(
        &mut self,
        columns: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if columns {
            // The background effects take the full width with their rows in two columns; the
            // two small cards under them stand side by side and stretch to one height.
            let queue = self.queue_group(cx);
            let background = self
                .setting_group("playback-background", None)
                .child(self.background_settings(true, cx))
                .into_any_element();
            let performance = self.performance_group(cx).flex_1().min_w_0();
            let dlna = self.dlna_group(cx).flex_1().min_w_0();
            let pair = div()
                .flex()
                .items_stretch()
                .gap(px(12.))
                .child(performance)
                .child(dlna)
                .into_any_element();
            return vec![queue, background, pair];
        }
        let dlna = self.dlna_group(cx).into_any_element();
        let performance = self.performance_group(cx).into_any_element();
        vec![
            self.queue_group(cx),
            dlna,
            self.setting_group("playback-background", None)
                .child(self.background_settings(false, cx))
                .into_any_element(),
            performance,
        ]
    }

    fn queue_group(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mode = self.ui_colors();
        // The title and the two actions share one line.
        self.setting_group("playback-playlist", None)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color(mode, "--td-text-color-primary"))
                            .child(self.t("settings.playback.playlistManagement")),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(
                                Button::new("queue-export")
                                    .label(self.t("settings.playlist.exportPlaylist"))
                                    .primary()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_queue_dialog(QueueDialog::Export, window, cx)
                                    })),
                            )
                            .child(
                                Button::new("queue-import")
                                    .label(self.t("settings.playlist.importPlaylist"))
                                    .primary()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_queue_dialog(QueueDialog::Import, window, cx)
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn performance_group(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        let item = |id: &'static str,
                    title_key: &str,
                    desc_key: &str,
                    checked: bool,
                    on_change: fn(&mut Mio, bool)| {
            let this = &*self;
            this.setting_item(
                id,
                this.t(title_key),
                Some(this.t(desc_key)),
                Switch::new(SharedString::from(format!("{id}-switch")))
                    .color(crate::skin::glass::switch_on())
                    .accessibility_label(this.t(title_key))
                    .checked(checked)
                    .on_click(cx.listener(move |mio, value: &bool, _, cx| {
                        on_change(mio, *value);
                        mio.save_preferences();
                        cx.notify();
                    }))
                    .into_any_element(),
            )
        };
        let app = self.app_settings.clone();
        self.setting_group(
            "playback-performance",
            Some(self.t("settings.playback.fullscreenPerformance")),
        )
        .child(item(
            "perf-jump-lyric",
            "settings.playback.jumpLyric",
            "settings.playback.jumpLyricDesc",
            app.jump_lyric,
            |mio, v| mio.app_settings.jump_lyric = v,
        ))
        .child(item(
            "perf-visualizer",
            "settings.playback.audioVisualizer",
            "settings.playback.audioVisualizerDesc",
            self.audio_visualization,
            |mio, v| mio.audio_visualization = v,
        ))
    }
}

impl PlaylistDialog {
    fn t(&self, key: &str) -> String {
        i18n::text(self.english, key)
    }

    fn choose_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selection = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(self.t("settings.playlist.selectFile").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = selection.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let extension = path
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            // Only `.cmpl` and `.cpl` are accepted, up to 64 MiB.
            if extension != "cmpl" && extension != "cpl" {
                return;
            }
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let bytes = cx
                .background_executor()
                .spawn(async move {
                    std::fs::read(&path)
                        .ok()
                        .filter(|b| b.len() <= 64 * 1024 * 1024)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.file = bytes.map(|b| (name, b));
                cx.notify();
            });
        })
        .detach();
    }

    fn import_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((name, bytes)) = self.file.clone() else {
            window.push_notification(
                Notification::warning(self.t("settings.playlist.selectFileFirst")),
                cx,
            );
            return;
        };
        let extension = name.rsplit('.').next().unwrap_or("").to_owned();
        let result = playlist_file::read_file(&bytes, &extension);
        let closed = self
            .parent
            .update(cx, |parent, cx| match result {
                Ok(items) => parent.import_queue_items(items, false, window, cx),
                Err(_) => {
                    window.push_notification(
                        Notification::error(parent.t("settings.playlist.importFailedFormat")),
                        cx,
                    );
                    false
                }
            })
            .unwrap_or(false);
        if closed {
            window.close_dialog(cx);
        }
    }

    fn import_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap_or_default();
        let result = playlist_file::decrypt(&text);
        let closed = self
            .parent
            .update(cx, |parent, cx| match result {
                Ok(items) => parent.import_queue_items(items, true, window, cx),
                Err(_) => {
                    window.push_notification(
                        Notification::error(parent.t("settings.playlist.importFailedFormat")),
                        cx,
                    );
                    false
                }
            })
            .unwrap_or(false);
        if closed {
            window.close_dialog(cx);
        }
    }
}

impl Render for PlaylistDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let primary = color(self.colors, "--td-text-color-primary");
        let secondary = color(self.colors, "--td-text-color-secondary");
        let card = |title: String, description: String| {
            div()
                .p(px(16.))
                .rounded(px(8.))
                .border_1()
                .border_color(color(self.colors, "--td-border-level-1-color"))
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(primary)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(secondary)
                        .child(description),
                )
        };
        let mut body = div().flex().flex_col().gap(px(12.));
        let title = match self.kind {
            QueueDialog::Export => {
                body = body
                    .child(
                        div()
                            .text_color(secondary)
                            .child(self.t("settings.playlist.selectExportMethod")),
                    )
                    .child(
                        card(
                            self.t("settings.playlist.exportToFile"),
                            self.t("settings.playlist.exportToFileDesc"),
                        )
                        .id("queue-export-file")
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, window, cx| {
                            window.close_dialog(cx);
                            let _ = this
                                .parent
                                .update(cx, |p, cx| p.export_queue_file(window, cx));
                        })),
                    )
                    .child(
                        card(
                            self.t("settings.playlist.copyToClipboard"),
                            self.t("settings.playlist.copyToClipboardDesc"),
                        )
                        .id("queue-export-clipboard")
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, window, cx| {
                            window.close_dialog(cx);
                            let _ = this
                                .parent
                                .update(cx, |p, cx| p.export_queue_clipboard(window, cx));
                        })),
                    );
                self.t("settings.playlist.exportDialogTitle")
            }
            QueueDialog::Import => {
                let selected = self.file.as_ref().map(|(name, _)| name.clone());
                body = body
                    .child(
                        div()
                            .text_color(secondary)
                            .child(self.t("settings.playlist.selectImportMethod")),
                    )
                    .child(
                        card(
                            self.t("settings.playlist.importFromFile"),
                            self.t("settings.playlist.importFromFileDesc"),
                        )
                        .child(
                            div()
                                .mt(px(8.))
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .child(
                                    Button::new("queue-pick-file")
                                        .label(self.t("settings.playlist.selectFile"))
                                        .primary()
                                        .outline()
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.choose_file(window, cx)
                                        })),
                                )
                                .when_some(selected.clone(), |row, name| {
                                    row.child(
                                        div().text_size(px(13.)).text_color(secondary).child(
                                            self.t("settings.playlist.selected")
                                                .replace("{name}", &name),
                                        ),
                                    )
                                })
                                .child(
                                    Button::new("queue-import-file")
                                        .label(self.t("settings.playlist.doImport"))
                                        .primary()
                                        .disabled(selected.is_none())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.import_file(window, cx)
                                        })),
                                ),
                        ),
                    )
                    .child(
                        card(
                            self.t("settings.playlist.importFromClipboard"),
                            self.t("settings.playlist.importFromClipboardDesc"),
                        )
                        .child(
                            div().mt(px(8.)).child(
                                Button::new("queue-import-clipboard")
                                    .label(self.t("settings.playlist.fromClipboardImport"))
                                    .primary()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.import_clipboard(window, cx)
                                    })),
                            ),
                        ),
                    );
                self.t("settings.playlist.importDialogTitle")
            }
        };
        div()
            .p(px(32.))
            .text_size(px(14.))
            .text_color(primary)
            .child(
                div()
                    .text_size(px(16.))
                    .line_height(px(24.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(div().mt(px(16.)).child(body))
            .child(
                div().flex().justify_end().gap(px(8.)).pt(px(24.)).child(
                    Button::new("queue-dialog-cancel")
                        .label(self.t("common.cancel"))
                        .outline()
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                ),
            )
    }
}
