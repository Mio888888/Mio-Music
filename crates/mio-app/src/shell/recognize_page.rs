use super::*;
use crate::recognition::{Match, Progress};
use crate::skin::glass;
use discover_setup::rise;
use std::sync::atomic::{AtomicBool, Ordering};

pub(super) struct RecognitionState {
    pub(super) busy: bool,
    status: String,
    results: Vec<Match>,
    history: Vec<Match>,
    cancel: Option<Arc<AtomicBool>>,
    progress: Arc<Progress>,
    generation: u64,
    microphone: bool,
    resume_playback: bool,
    resume_identity: Option<(u64, String)>,
    history_error: Option<String>,
    scroll: ScrollHandle,
}
impl RecognitionState {
    pub(super) fn load(store: Option<&Storage>) -> Self {
        let loaded = store
            .map(|store| {
                mio_core::recognition_history::Snapshot::read(store)
                    .and_then(|snapshot| snapshot.rows().map(<[Match]>::to_vec))
                    .map_err(|_| "无法读取识别历史，原文件已保留；清空后可重新保存".to_owned())
            })
            .unwrap_or_else(|| Ok(Vec::new()));
        let (history, history_error) = match loaded {
            Ok(rows) => (rows, None),
            Err(error) => (Vec::new(), Some(error)),
        };
        Self {
            busy: false,
            status: String::new(),
            results: Vec::new(),
            history,
            cancel: None,
            progress: Arc::default(),
            generation: 0,
            microphone: false,
            resume_playback: false,
            resume_identity: None,
            history_error,
            scroll: ScrollHandle::new(),
        }
    }
}
impl Drop for RecognitionState {
    fn drop(&mut self) {
        if let Some(cancel) = &self.cancel {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}
impl Mio {
    pub(super) fn cancel_recognition(&mut self, cx: &mut Context<Self>) {
        if let Some(cancel) = &self.recognition.cancel {
            cancel.store(true, Ordering::Relaxed);
            self.recognition.status = if self.english {
                "Stopping...".into()
            } else {
                "正在停止...".into()
            };
        }
        self.recognition.progress.level.store(0, Ordering::Relaxed);
        // Remain busy until the worker releases its resources and acknowledges cancellation.
        cx.notify();
    }
    pub(super) fn suppress_recognition_resume(&mut self) {
        self.recognition.resume_playback = false;
    }
    fn resume_after_recognition(&mut self, cx: &mut Context<Self>) {
        let same_song = self
            .recognition
            .resume_identity
            .take()
            .is_some_and(|(generation, id)| {
                generation == self.player.generation
                    && self.player.song().is_some_and(|song| song.id == id)
            });
        if std::mem::take(&mut self.recognition.resume_playback)
            && same_song
            && self.player.status == Status::Paused
        {
            self.toggle_play(cx);
        }
    }
    fn begin_recognition(&mut self, file: Option<std::path::PathBuf>, cx: &mut Context<Self>) {
        if self.recognition.busy {
            return;
        }
        let microphone = file.is_none();
        if microphone && self.player.status == Status::Playing {
            self.toggle_play(cx);
            self.recognition.resume_playback = true;
            self.recognition.resume_identity = self
                .player
                .song()
                .map(|song| (self.player.generation, song.id.clone()));
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(Progress::default());
        self.recognition.cancel = Some(cancelled.clone());
        self.recognition.progress = progress.clone();
        self.recognition.busy = true;
        self.recognition.microphone = microphone;
        self.recognition.results.clear();
        self.recognition.status = self.t("music.recognize.recognizing");
        self.recognition.generation = self.recognition.generation.wrapping_add(1);
        let generation = self.recognition.generation;
        let task = cx.background_executor().spawn(async move {
            if let Some(file) = file {
                crate::recognition::recognize_file(&file, &cancelled)
            } else {
                crate::recognition::recognize_microphone(cancelled, progress)
            }
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.recognition.generation != generation {
                    return;
                }
                this.recognition.busy = false;
                let cancelled = this
                    .recognition
                    .cancel
                    .take()
                    .is_some_and(|cancel| cancel.load(Ordering::Relaxed));
                let result = if cancelled {
                    Err(if this.english {
                        "Recognition cancelled".into()
                    } else {
                        "识别已取消".into()
                    })
                } else {
                    result
                };
                match result {
                    Ok(results) => {
                        this.recognition.results = results.clone();
                        this.recognition.history.splice(0..0, results);
                        this.recognition.history.truncate(20);
                        this.recognition.status = if this.english {
                            "Songs recognized".into()
                        } else {
                            "已识别到歌曲".into()
                        };
                        if this.recognition.history_error.is_none()
                            && let Some(store) = &this.store
                            && store
                                .save("recognition-history.json", &this.recognition.history)
                                .is_err()
                        {
                            this.recognition.history_error =
                                Some("无法保存识别历史；原文件已保留".into());
                        }
                    }
                    Err(error) => this.recognition.status = error,
                }
                this.resume_after_recognition(cx);
                cx.notify();
            });
        })
        .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let active = this
                    .update(cx, |this, cx| {
                        if !this.recognition.busy || this.recognition.generation != generation {
                            return false;
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !active {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }
    fn pick_recognition_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.recognition.busy {
            return;
        }
        let selection = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(self.t("music.recognize.orUpload").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = selection.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| {
                    this.begin_recognition(Some(path), cx);
                });
            }
        })
        .detach();
    }
    fn play_recognition(
        &mut self,
        item: mio_music_sdk::MusicItem,
        start_time_ms: u64,
        cx: &mut Context<Self>,
    ) {
        let Some(online) = self.online.clone() else {
            self.recognition.status = "请先在设置中启用支持该歌曲来源的音乐源".into();
            cx.notify();
            return;
        };
        if !online
            .sources()
            .iter()
            .any(|source| source.id == item.source)
        {
            self.recognition.status = "当前音乐源不支持该歌曲，可使用搜索".into();
            cx.notify();
            return;
        }
        let keep = self
            .player
            .queue
            .iter()
            .map(|song| song.id.clone())
            .collect();
        let Ok(row) = serde_json::to_value(&item) else {
            return;
        };
        if !online.register(vec![row], &keep) {
            self.recognition.status = "无法保存歌曲信息".into();
            cx.notify();
            return;
        }
        let raw = item
            .songmid
            .as_str()
            .map(str::to_owned)
            .or_else(|| item.songmid.as_u64().map(|v| v.to_string()))
            .unwrap_or_default();
        let song = Song {
            id: crate::online::song_id(&item.source, &raw),
            title: item.name,
            artist: item.singer,
            album: item.album_name,
            duration: 0,
            cover_art: (!item.img.is_empty()).then_some(item.img),
        };
        let index = self.enqueue_player_first(song);
        self.play_index(index, cx);
        if start_time_ms > 0 {
            self.player.seek(start_time_ms as f64 / 1000.);
        }
    }
    pub(super) fn recognize_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.ui_colors();
        let primary = color(mode, "--td-text-color-primary");
        let secondary = color(mode, "--td-text-color-secondary");
        let busy = self.recognition.busy;
        let listening = busy && self.recognition.microphone;
        let still = cx.reduce_motion();
        let seconds = self.recognition.progress.seconds.load(Ordering::Relaxed);
        let level = self
            .recognition
            .progress
            .level
            .load(Ordering::Relaxed)
            .min(100) as f32;
        let has_results = !self.recognition.results.is_empty();

        // The stage: the orb, with the room listening around it; at rest it needs less room.
        let room = if listening { STAGE } else { ORB + 56. };
        let stage = div()
            .relative()
            .size(px(room))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .when(listening, |stage| {
                // Two ripples leave the orb in turn; the ring between follows the sound.
                let ripple = |id: &'static str, phase: f32| {
                    div()
                        .absolute()
                        .inset(px(0.))
                        .rounded_full()
                        .border_1()
                        .border_color(glass::glass_at(0.5))
                        .with_animation(
                            id,
                            Animation::new(Duration::from_millis(2600)).repeat(),
                            move |ring, delta| {
                                let delta = if still { 0.5 } else { (delta + phase) % 1. };
                                let inset = (room - ORB) / 2. * (1. - delta);
                                ring.inset(px(inset)).opacity((1. - delta) * 0.7)
                            },
                        )
                };
                stage
                    .child(ripple("recognize-ripple-a", 0.))
                    .child(ripple("recognize-ripple-b", 0.5))
                    .child(
                        div()
                            .absolute()
                            .inset(px((room - ORB) / 2. - 8. - level * 0.16))
                            .rounded_full()
                            .bg(glass::glass_at(0.10))
                            .border_1()
                            .border_color(glass::glass_at(0.32)),
                    )
            })
            // At rest the orb sits in a still halo.
            .when(!listening, |stage| {
                stage.child(
                    div()
                        .absolute()
                        .inset(px((room - ORB) / 2. - 14.))
                        .rounded_full()
                        .bg(glass::glass_at(0.07))
                        .border_1()
                        .border_color(glass::glass_at(0.16)),
                )
            })
            .child(
                gpui_kit::base::Button::new("recognize-center")
                    .accessibility_label(self.t(if busy {
                        "music.recognize.stopRecognize"
                    } else {
                        "music.recognize.startRecognize"
                    }))
                    .size(px(ORB))
                    .rounded_full()
                    // The one pale disc of the page, with dark ink, as on the player's play button.
                    .bg(glass::disc().unwrap_or_else(|| crate::skin::glass::sheet(0.92)))
                    .text_color(rgb(0x232a31))
                    .border_1()
                    .border_color(crate::skin::glass::sheet(0.6))
                    .shadow(glass::dock_shadow(true))
                    .disabled(busy && !self.recognition.microphone)
                    .child(if busy {
                        icon("TD-StopCircle").size(px(46.)).into_any_element()
                    } else {
                        icon("TD-Microphone").size(px(46.)).into_any_element()
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if busy {
                            this.cancel_recognition(cx);
                        } else {
                            this.begin_recognition(None, cx);
                        }
                    })),
            );

        let hero = pane("recognize-hero")
            .bg(glass::panel_fill(true))
            .px(px(28.))
            .py(px(26.))
            .flex()
            .flex_col()
            .items_center()
            .child(stage)
            .when(busy, |hero| {
                hero.child(
                    div()
                        .text_size(px(22.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("music.recognize.recognizing")),
                )
                .child(
                    div()
                        .mt(px(6.))
                        .text_size(px(13.))
                        .text_color(secondary)
                        .child(self.t("music.recognize.recognizingTip")),
                )
                .child(
                    div()
                        .w(px(260.))
                        .h(px(6.))
                        .mt(px(16.))
                        .rounded_full()
                        .bg(glass::glass_at(0.18))
                        .child(
                            div()
                                .w(px(260. * (seconds as f32 / 15.).clamp(0., 1.)))
                                .h_full()
                                .rounded_full()
                                .bg(glass::disc()
                                    .unwrap_or_else(|| crate::skin::glass::sheet(0.92))),
                        ),
                )
                .child(
                    div()
                        .mt(px(8.))
                        .text_size(px(12.))
                        .text_color(secondary)
                        .child(format!("{seconds}s / 15s")),
                )
            })
            .when(!busy && !has_results, |hero| {
                hero.child(
                    div()
                        .text_size(px(24.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.t("music.recognize.tapToStart")),
                )
                .child(
                    div()
                        .mt(px(6.))
                        .text_size(px(14.))
                        .text_color(secondary)
                        .child(self.t("music.recognize.recordTip")),
                )
                .child(
                    pill(
                        "recognize-upload",
                        self.t("music.recognize.orUpload"),
                        Some("TD-Audio"),
                    )
                    .mt(px(18.))
                    .on_click(
                        cx.listener(|this, _, window, cx| this.pick_recognition_file(window, cx)),
                    ),
                )
            })
            .when(!busy && has_results, |hero| {
                hero.child(
                    pill(
                        "recognize-continue",
                        self.t("music.recognize.continueRecognize"),
                        Some("TD-Microphone"),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.recognition.results.clear();
                        this.recognition.status.clear();
                        cx.notify();
                    })),
                )
            })
            .when(!self.recognition.status.is_empty() && !busy, |hero| {
                hero.child(
                    div()
                        .mt(px(14.))
                        .text_size(px(13.))
                        .text_color(secondary)
                        .child(self.recognition.status.clone()),
                )
            });

        let mut column = div()
            .relative()
            .w_full()
            .max_w(px(760.))
            .mx_auto()
            .flex()
            .flex_col()
            .gap(px(18.))
            .child(hero);

        if has_results {
            column = column.child(
                pane("recognize-results")
                    .bg(glass::panel_fill(true))
                    .p(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children(
                        self.recognition
                            .results
                            .iter()
                            .enumerate()
                            .map(|(i, row)| self.recognition_row("result", i, row, cx)),
                    ),
            );
        }

        if !self.recognition.history.is_empty() || self.recognition.history_error.is_some() {
            column = column
                .child(
                    div()
                        .px(px(6.))
                        .flex()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(icon("History").size(px(18.)))
                                .child(self.t("music.recognize.history")),
                        )
                        .child(
                            pill(
                                "recognize-clear",
                                self.t("music.recognize.clearHistory"),
                                Some("TD-Delete"),
                            )
                            .h(px(28.))
                            .px(px(14.))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(store) = &this.store
                                    && store
                                        .save("recognition-history.json", &Vec::<Match>::new())
                                        .is_err()
                                {
                                    this.recognition.status = "无法清除识别历史".into();
                                    cx.notify();
                                    return;
                                }
                                this.recognition.history.clear();
                                this.recognition.history_error = None;
                                cx.notify();
                            })),
                        ),
                )
                .when_some(self.recognition.history_error.clone(), |column, error| {
                    column.child(
                        div()
                            .px(px(8.))
                            .text_size(px(12.))
                            .text_color(secondary)
                            .child(error),
                    )
                })
                .when(!self.recognition.history.is_empty(), |column| {
                    column.child(
                        pane("recognize-history")
                            .p(px(8.))
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .children(
                                self.recognition
                                    .history
                                    .iter()
                                    .enumerate()
                                    .map(|(i, row)| self.recognition_row("history", i, row, cx)),
                            ),
                    )
                });
        }

        div()
            .id("recognize-page")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.recognition.scroll)
            .px(px(28.))
            .pt(px(6.))
            .pb(px(24.))
            .text_color(primary)
            .child(rise("recognize-rise", column, still))
    }
    fn recognition_row(
        &self,
        group: &'static str,
        index: usize,
        row: &Match,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mode = self.ui_colors();
        let secondary = color(mode, "--td-text-color-secondary");
        let item = row.item.clone();
        let result = group == "result";
        let start_time_ms = if result { row.start_time_ms } else { 0 };
        let query = format!("{} {}", item.name, item.singer);
        let timestamp = chrono::DateTime::from_timestamp_millis(row.timestamp)
            .map(|d| {
                d.with_timezone(&chrono::Local)
                    .format("%m/%d %H:%M")
                    .to_string()
            })
            .unwrap_or_default();
        let cover = if item.img.starts_with("https://") {
            ImageSource::from(item.img.clone())
        } else {
            ImageSource::from("images/default-cover.png")
        };
        let segment = (result && start_time_ms > 0).then(|| {
            let total = start_time_ms / 1000;
            self.t("music.recognize.segment")
                .replace("{time}", &format!("{}:{:02}", total / 60, total % 60))
        });
        let history_item = item.clone();
        div()
            .id((group, index))
            .flex()
            .items_center()
            .gap(px(14.))
            .px(px(10.))
            .py(px(9.))
            .rounded(px(16.))
            .when(!result, |el| {
                el.cursor_pointer()
                    .hover(|style| style.bg(glass::glass_at(0.12)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.play_recognition(history_item.clone(), 0, cx)
                    }))
            })
            .child(
                div()
                    .flex_shrink_0()
                    .size(px(52.))
                    .rounded(px(12.))
                    .shadow(glass::tile_shadow(false))
                    .child(
                        img(cover)
                            .size(px(52.))
                            .rounded(px(12.))
                            .object_fit(ObjectFit::Cover)
                            .with_fallback(|| {
                                img(ImageSource::from("images/default-cover.png"))
                                    .size(px(52.))
                                    .rounded(px(12.))
                                    .object_fit(ObjectFit::Cover)
                                    .into_any_element()
                            }),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(item.name.clone()),
                    )
                    .child(
                        div()
                            .mt(px(1.))
                            .text_size(px(12.))
                            .text_color(secondary)
                            .truncate()
                            .child(if item.album_name.is_empty() {
                                item.singer.clone()
                            } else {
                                format!("{} · {}", item.singer, item.album_name)
                            }),
                    )
                    .children(segment.map(|segment| {
                        div()
                            .mt(px(3.))
                            .text_size(px(11.))
                            .text_color(secondary)
                            .child(segment)
                    })),
            )
            .when(!result, |el| {
                el.child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(11.))
                        .text_color(secondary)
                        .child(timestamp),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_color(secondary)
                        .child(icon("TD-PlayCircle").size(px(22.))),
                )
            })
            .when(result, |el| {
                el.child(
                    pill(
                        SharedString::from(format!("{group}-play-{index}")),
                        self.t("common.play"),
                        Some("TD-PlayCircle"),
                    )
                    .primary()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.play_recognition(item.clone(), start_time_ms, cx)
                    })),
                )
                .child(
                    pill(
                        SharedString::from(format!("{group}-search-{index}")),
                        self.t("common.search"),
                        None,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.search
                            .update(cx, |input, cx| input.set_value(query.clone(), window, cx));
                        this.song_view.search_online = true;
                        this.song_view.search_playlists = false;
                        this.search(cx);
                    })),
                )
            })
            .into_any_element()
    }
}

/// The orb's width, and the stage it breathes in.
const ORB: f32 = 124.;
const STAGE: f32 = 272.;

fn pane(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .min_w_0()
        .rounded(px(24.))
        .border_1()
        .border_color(glass::glass_at(0.20))
        .bg(glass::panel_fill(false))
        .shadow(glass::panel_shadow())
}

/// A capsule button of glass; `primary` makes it the pale disc with dark ink.
fn pill(id: impl Into<ElementId>, label: String, glyph: Option<&'static str>) -> Pill {
    Pill {
        id: id.into(),
        label,
        glyph,
        primary: false,
        margin_top: px(0.),
        height: px(32.),
        padding: px(16.),
    }
}

struct Pill {
    id: ElementId,
    label: String,
    glyph: Option<&'static str>,
    primary: bool,
    margin_top: Pixels,
    height: Pixels,
    padding: Pixels,
}

impl Pill {
    fn primary(mut self) -> Self {
        self.primary = true;
        self
    }
    fn mt(mut self, margin: Pixels) -> Self {
        self.margin_top = margin;
        self
    }
    fn h(mut self, height: Pixels) -> Self {
        self.height = height;
        self
    }
    fn px(mut self, padding: Pixels) -> Self {
        self.padding = padding;
        self
    }
    fn on_click(
        self,
        listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let primary = self.primary;
        div()
            .id(self.id)
            .flex_shrink_0()
            .mt(self.margin_top)
            .h(self.height)
            .px(self.padding)
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .rounded_full()
            .cursor_pointer()
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .border_1()
            .when(primary, |pill| {
                pill.bg(glass::disc().unwrap_or_else(|| crate::skin::glass::sheet(0.92)))
                    .border_color(crate::skin::glass::sheet(0.6))
                    .text_color(rgb(0x232a31))
                    .hover(|style| style.bg(crate::skin::glass::sheet(0.98)))
            })
            .when(!primary, |pill| {
                pill.bg(glass::glass_at(0.14))
                    .border_color(glass::glass_at(0.3))
                    .text_color(crate::skin::glass::sheet(0.9))
                    .hover(|style| {
                        style
                            .bg(glass::glass_at(0.26))
                            .text_color(crate::skin::glass::lit())
                    })
            })
            .active(|style| style.opacity(0.88))
            .when_some(self.glyph, |pill, glyph| {
                pill.child(icon(glyph).size(px(16.)))
            })
            .child(self.label)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(listener)
    }
}
