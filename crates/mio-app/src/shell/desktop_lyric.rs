//! The desktop lyric window (`desktop-lyric` of the original): a transparent, borderless,
//! always-on-top 600 × 180 window that shows the current lyric lines over everything else, with
//! hover controls and a lock that lets the pointer through.
//!
//! The original runs it as a second WebView fed by `desktop-lyric-*` events. Here both windows
//! belong to one process, so the window reads the main view's lyrics, clock and player directly.
use super::full_player::{LYRIC_DIM, LYRIC_LIT, word_highlight};
use super::*;
use gpui_kit::component::Root;
use serde::{Deserialize, Serialize};

const WINDOW_FILE: &str = "desktop_lyric_window.json";
const OPTION_FILE: &str = "desktop_lyric_option.json";
const WIDTH: f32 = 600.;
/// Room for the quick settings above the lyrics and the controls below them.
const HEIGHT: f32 = 220.;
/// `y = screen height - window height - 100` for the first opening.
const BOTTOM_MARGIN: f32 = 100.;
/// The main window's chrome opacity of lines other than the one being sung (`opacity: 0.5`).
const OTHER_LINE: f32 = 0.5;

/// `desktop_lyric_option.json`. A key that is missing takes the window's own default (what
/// `DeskTopLyric.vue` falls back to), which differs from the settings page's: 30 / 800 here, 36 /
/// 700 there; the settings page writes every key when it saves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LyricOption {
    pub font_size: f32,
    pub main_color: String,
    pub font_weight: u32,
    /// `left` | `center` | `right` | `both`: text alignment, and where the current line sits.
    pub position: String,
    pub always_show_play_info: bool,
    pub animation: bool,
    pub show_yrc: bool,
    pub show_tran: bool,
    pub is_double_line: bool,
    pub font_family: String,
}

impl Default for LyricOption {
    fn default() -> Self {
        Self {
            font_size: 30.,
            main_color: "rgba(255, 255, 255, 1)".into(),
            font_weight: 800,
            position: "center".into(),
            always_show_play_info: false,
            animation: true,
            show_yrc: true,
            show_tran: true,
            is_double_line: false,
            font_family: String::new(),
        }
    }
}

/// `desktop_lyric_window.json`: whether the window was open and where, in physical pixels.
#[derive(Default, Serialize, Deserialize)]
struct WindowState {
    #[serde(default)]
    is_open: bool,
    #[serde(default)]
    x: Option<i64>,
    #[serde(default)]
    y: Option<i64>,
}

/// `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb(r, g, b)` and `rgba(r, g, b, a)`.
fn parse_color(text: &str) -> Option<Hsla> {
    let text = text.trim();
    let channel = |value: &str| {
        value
            .trim()
            .parse::<f32>()
            .ok()
            .map(|v| (v / 255.).clamp(0., 1.))
    };
    if let Some(hex) = text.strip_prefix('#') {
        let digits: Vec<u8> = hex
            .chars()
            .map(|c| c.to_digit(16).map(|d| d as u8))
            .collect::<Option<_>>()?;
        let pair = |i: usize| (digits[i] * 16 + digits[i + 1]) as f32 / 255.;
        let (r, g, b, a) = match digits.len() {
            3 => (
                digits[0] as f32 * 17. / 255.,
                digits[1] as f32 * 17. / 255.,
                digits[2] as f32 * 17. / 255.,
                1.,
            ),
            6 => (pair(0), pair(2), pair(4), 1.),
            8 => (pair(0), pair(2), pair(4), pair(6)),
            _ => return None,
        };
        return Some(Hsla::from(Rgba { r, g, b, a }));
    }
    let inner = text
        .strip_prefix("rgba(")
        .or_else(|| text.strip_prefix("rgb("))?
        .strip_suffix(')')?;
    let parts: Vec<&str> = inner.split(',').collect();
    if parts.len() < 3 {
        return None;
    }
    let a = parts
        .get(3)
        .map_or(Some(1.), |v| v.trim().parse::<f32>().ok())?
        .clamp(0., 1.);
    Some(Hsla::from(Rgba {
        r: channel(parts[0])?,
        g: channel(parts[1])?,
        b: channel(parts[2])?,
        a,
    }))
}

/// A style colour for drawing a swatch; white when it cannot be read.
pub(super) fn style_color(text: &str) -> Hsla {
    parse_color(text).unwrap_or_else(white)
}

/// Whether a style colour can be drawn (`#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb()`, `rgba()`).
pub(super) fn color_is_valid(text: &str) -> bool {
    parse_color(text).is_some()
}

impl Mio {
    pub(super) fn desktop_lyric_open(&self) -> bool {
        self.desktop_lyric.is_some()
    }

    /// Reads the saved style; keys that are missing keep the window's defaults.
    pub(super) fn load_desktop_lyric_option(&mut self) {
        if let Some(Ok(Some(option))) = self
            .store
            .as_ref()
            .map(|store| store.load::<LyricOption>(OPTION_FILE))
        {
            self.desktop_lyric_option = option;
        }
    }

    /// Changes the style from the settings page: the file is written whole (as the original's
    /// `set-desktop-lyric-option` does) and an open window picks it up at once.
    pub(super) fn change_desktop_lyric_option(
        &mut self,
        change: impl FnOnce(&mut LyricOption),
        cx: &mut Context<Self>,
    ) {
        change(&mut self.settings_ui.desktop_style);
        self.desktop_lyric_option = self.settings_ui.desktop_style.clone();
        if let Some(store) = &self.store {
            let _ = store.save(OPTION_FILE, &self.desktop_lyric_option);
        }
        cx.notify();
    }

    /// A change from the window's own quick settings. It starts from the style the window is
    /// drawing (whose defaults differ from the settings page's), so a missing key in the file
    /// does not jump to the page's value when the whole file is written.
    fn change_lyric_quick(
        &mut self,
        change: impl FnOnce(&mut LyricOption),
        cx: &mut Context<Self>,
    ) {
        self.settings_ui.desktop_style = self.desktop_lyric_option.clone();
        self.change_desktop_lyric_option(change, cx);
    }

    /// The style the settings page shows: the saved keys over the page's own defaults (36 /
    /// 700 / white), which are not the window's.
    pub(super) fn settings_desktop_style(&self) -> LyricOption {
        let mut style = LyricOption {
            font_size: 36.,
            main_color: "#ffffff".into(),
            font_weight: 700,
            font_family: "lyricfont".into(),
            ..LyricOption::default()
        };
        let saved: Option<serde_json::Value> = self
            .store
            .as_ref()
            .and_then(|store| store.load(OPTION_FILE).ok().flatten());
        if let Some(serde_json::Value::Object(map)) = saved {
            if let Some(v) = map.get("fontSize").and_then(|v| v.as_f64()) {
                style.font_size = v as f32;
            }
            if let Some(v) = map.get("mainColor").and_then(|v| v.as_str()) {
                style.main_color = v.to_string();
            }
            if let Some(v) = map.get("fontWeight").and_then(|v| v.as_u64()) {
                style.font_weight = v as u32;
            }
            if let Some(v) = map.get("position").and_then(|v| v.as_str()) {
                style.position = v.to_string();
            }
            if let Some(v) = map.get("alwaysShowPlayInfo").and_then(|v| v.as_bool()) {
                style.always_show_play_info = v;
            }
            if let Some(v) = map.get("animation").and_then(|v| v.as_bool()) {
                style.animation = v;
            }
            if let Some(v) = map.get("showYrc").and_then(|v| v.as_bool()) {
                style.show_yrc = v;
            }
            if let Some(v) = map.get("showTran").and_then(|v| v.as_bool()) {
                style.show_tran = v;
            }
            if let Some(v) = map.get("isDoubleLine").and_then(|v| v.as_bool()) {
                style.is_double_line = v;
            }
            if let Some(v) = map.get("fontFamily").and_then(|v| v.as_str()) {
                style.font_family = v.to_string();
            }
        }
        style
    }

    fn save_desktop_lyric_state(&self, open: bool) {
        let (x, y) = self.desktop_lyric_position.unzip();
        if let Some(store) = &self.store {
            let _ = store.save(
                WINDOW_FILE,
                &WindowState {
                    is_open: open,
                    x,
                    y,
                },
            );
        }
    }

    /// Opens the window again when it was open at the last exit.
    pub(super) fn restore_desktop_lyric(&mut self, scale: f32, cx: &mut Context<Self>) {
        let was_open = self
            .store
            .as_ref()
            .and_then(|store| store.load::<WindowState>(WINDOW_FILE).ok().flatten())
            .is_some_and(|state| state.is_open);
        if was_open {
            self.open_desktop_lyric(scale, cx);
        }
    }

    /// The player bar button: opens the window; when it is open and locked, unlocks it; when
    /// open and unlocked, closes it.
    pub(super) fn toggle_desktop_lyric(&mut self, scale: f32, cx: &mut Context<Self>) {
        if self.desktop_lyric_opening {
            return;
        }
        if self.desktop_lyric.is_none() {
            self.open_desktop_lyric(scale, cx);
        } else if self.desktop_lyric_locked {
            self.set_desktop_lyric_locked(false, cx);
        } else {
            self.close_desktop_lyric(cx);
        }
    }

    pub(super) fn open_desktop_lyric(&mut self, scale: f32, cx: &mut Context<Self>) {
        if self.desktop_lyric.is_some() || self.desktop_lyric_opening {
            return;
        }
        self.load_desktop_lyric_option();
        let saved = self
            .store
            .as_ref()
            .and_then(|store| store.load::<WindowState>(WINDOW_FILE).ok().flatten());
        let scale = scale.max(1.);
        let origin = match saved.and_then(|s| s.x.zip(s.y)) {
            Some((x, y)) => point(px(x as f32 / scale), px(y as f32 / scale)),
            None => {
                let screen = cx
                    .primary_display()
                    .map(|display| display.bounds().size)
                    .unwrap_or_else(|| size(px(1440.), px(900.)));
                point(
                    (screen.width - px(WIDTH)) / 2.,
                    screen.height - px(HEIGHT + BOTTOM_MARGIN),
                )
            }
        };
        // What the file will say until the window reports a move: where it opens.
        self.desktop_lyric_position = Some((
            (f32::from(origin.x) * scale).round() as i64,
            (f32::from(origin.y) * scale).round() as i64,
        ));
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                origin,
                size(px(WIDTH), px(HEIGHT)),
            ))),
            titlebar: Some(TitlebarOptions {
                title: None,
                appears_transparent: true,
                traffic_light_position: None,
            }),
            kind: WindowKind::Floating,
            focus: false,
            is_movable: true,
            app_owns_titlebar_drag: true,
            is_resizable: false,
            is_minimizable: false,
            window_background: WindowBackgroundAppearance::Transparent,
            app_id: Some("com.vant.Mio.Music.GPUI".into()),
            ..Default::default()
        };
        // Opened from the executor, outside this view's update: the new window draws at once
        // and reads this view, which must not still be leased by the click that asked for it.
        let main = cx.entity();
        self.desktop_lyric_opening = true;
        cx.spawn(async move |this, cx| {
            let opened = cx.update(|cx| {
                cx.open_window(options, move |window, cx| {
                    if let Err(error) = crate::platform::configure_overlay(window) {
                        eprintln!("Unable to configure the desktop lyric window: {error}");
                    }
                    let view = cx.new(|cx| DesktopLyric::new(main, window, cx));
                    // The component Root paints the theme background; this window is clear.
                    cx.new(|cx| Root::new(view, window, cx).bg(transparent_black()))
                })
            });
            let _ = this.update(cx, |this, cx| {
                this.desktop_lyric_opening = false;
                match opened {
                    Ok(handle) => {
                        this.desktop_lyric = Some(handle.into());
                        this.desktop_lyric_locked = false;
                        this.save_desktop_lyric_state(true);
                        // Lyrics are otherwise only fetched for the full player.
                        if matches!(this.lyrics, Remote::Idle | Remote::Loading)
                            && this.player.song().is_some()
                        {
                            this.lyrics = Remote::Loading;
                            this.load_lyrics(cx);
                        }
                    }
                    Err(_) => eprintln!("Unable to open the desktop lyric window"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Closes the window from the main window's side and remembers it was closed.
    pub(super) fn close_desktop_lyric(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.desktop_lyric.take() {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        }
        self.desktop_lyric_locked = false;
        self.save_desktop_lyric_state(false);
        cx.notify();
    }

    /// The window closed itself (its close button): only the state is left to update.
    fn desktop_lyric_closed(&mut self, cx: &mut Context<Self>) {
        self.desktop_lyric = None;
        self.desktop_lyric_locked = false;
        self.save_desktop_lyric_state(false);
        cx.notify();
    }

    /// Lock and unlock from the main window; the window's own button sets the native state
    /// itself and only records the flag through [`Mio::desktop_lyric_lock_changed`].
    pub(super) fn set_desktop_lyric_locked(&mut self, locked: bool, cx: &mut Context<Self>) {
        if let Some(handle) = self.desktop_lyric {
            let _ = handle.update(cx, |_, window, _| {
                if let Err(error) = crate::platform::set_click_through(window, locked) {
                    eprintln!("Unable to change the desktop lyric lock: {error}");
                }
            });
        }
        self.desktop_lyric_locked = locked;
        cx.notify();
    }

    fn desktop_lyric_lock_changed(&mut self, locked: bool, cx: &mut Context<Self>) {
        self.desktop_lyric_locked = locked;
        cx.notify();
    }

    fn desktop_lyric_moved(&mut self, x: i64, y: i64) {
        if self.desktop_lyric_position != Some((x, y)) {
            self.desktop_lyric_position = Some((x, y));
            self.save_desktop_lyric_state(true);
        }
    }
}

/// How often a locked window looks for the pointer.
const CURSOR_POLL: Duration = Duration::from_millis(60);
/// The unlock capsule of a locked window, centred at the top.
const UNLOCK_WIDTH: f32 = 116.;
const UNLOCK_HEIGHT: f32 = 36.;

fn unlock_origin(width: f32) -> (f32, f32) {
    ((width - UNLOCK_WIDTH) * 0.5, 12.)
}

pub struct DesktopLyric {
    main: Entity<Mio>,
    hovering: bool,
    /// Locked, with the pointer over the window: the unlock capsule shows.
    peek: bool,
    /// Whether the locked window currently lets the pointer through, as last set from here.
    passing: Option<bool>,
    _subscriptions: Vec<Subscription>,
    /// The main-view state last shown; other main-view redraws leave this window alone.
    shown: Option<ShownKey>,
}

#[derive(PartialEq)]
struct ShownKey {
    song: Option<(String, String, String)>,
    lyrics: (u64, Option<usize>),
    active: Option<usize>,
    playing: bool,
    buffering: bool,
    locked: bool,
    option: LyricOption,
}

impl DesktopLyric {
    fn new(main: Entity<Mio>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Whatever the main view shows changes (song, lyrics, lock, playback state): redraw.
        let follow = cx.observe(&main, |this: &mut Self, main, cx| {
            let key = main.read(cx).desktop_lyric_key();
            if this.shown.as_ref() != Some(&key) {
                this.shown = Some(key);
                cx.notify();
            }
        });
        let tracker = main.clone();
        let moved = cx.observe_window_bounds(window, move |_, window, cx| {
            let bounds = window.bounds();
            let scale = window.scale_factor();
            let (x, y) = (
                (f32::from(bounds.origin.x) * scale).round() as i64,
                (f32::from(bounds.origin.y) * scale).round() as i64,
            );
            tracker.update(cx, |main, _| main.desktop_lyric_moved(x, y));
        });
        // A locked window sees no pointer events, so it asks where the pointer is.
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(CURSOR_POLL).await;
                let alive = this.update_in(cx, |this, window, cx| this.follow_cursor(window, cx));
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
        Self {
            main,
            hovering: false,
            peek: false,
            passing: None,
            _subscriptions: vec![follow, moved],
            shown: None,
        }
    }

    /// While locked: shows the unlock capsule when the pointer is over the window, and takes
    /// pointer events only while it is over the capsule itself, so everything else still falls
    /// through to the windows behind.
    fn follow_cursor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.main.read(cx).desktop_lyric_locked {
            if self.peek || self.passing.is_some() {
                self.peek = false;
                self.passing = None;
                cx.notify();
            }
            return;
        }
        let size = window.bounds().size;
        let (width, height) = (f32::from(size.width), f32::from(size.height));
        let at = crate::platform::cursor_in_window(window);
        let inside = at.is_some_and(|(x, y)| x >= 0. && y >= 0. && x <= width && y <= height);
        let (left, top) = unlock_origin(width);
        let over = at.is_some_and(|(x, y)| {
            x >= left && x <= left + UNLOCK_WIDTH && y >= top && y <= top + UNLOCK_HEIGHT
        });
        if self.peek != inside {
            self.peek = inside;
            cx.notify();
        }
        let pass = !over;
        if self.passing != Some(pass) && crate::platform::set_click_through(window, pass).is_ok() {
            self.passing = Some(pass);
        }
    }

    /// A small pill of the quick settings; lit while its option is on.
    fn chip(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        active: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut LyricOption) + 'static,
    ) -> impl IntoElement {
        let glass = crate::skin::glass::glass_at;
        div()
            .id(id.into())
            .h(px(26.))
            .min_w(px(26.))
            .px(px(7.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .when(active, |chip| {
                chip.bg(glass(0.34))
                    .border_1()
                    .border_color(glass(0.5))
                    .text_color(white())
            })
            .when(!active, |chip| {
                chip.text_color(white().opacity(0.72))
                    .hover(move |style| style.bg(glass(0.18)).text_color(white()))
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.main
                    .update(cx, |main, cx| main.change_lyric_quick(|o| action(o), cx))
            }))
            .child(label.into())
    }

    fn control(
        id: &'static str,
        icon: &'static str,
        label: String,
        primary: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        let glass = crate::skin::glass::glass_at;
        div()
            .id(id)
            .size(px(if primary { 36. } else { 30. }))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            // The play button is the one pale disc of the bar, with dark ink, as on the player.
            .when(primary, |button| {
                button
                    .bg(crate::skin::glass::disc().unwrap_or_else(|| white().opacity(0.9)))
                    .text_color(rgb(0x232a31))
                    .hover(|style| style.bg(white().opacity(0.98)))
            })
            .when(!primary, |button| {
                button
                    .text_color(white().opacity(0.86))
                    .hover(move |style| style.text_color(white()).bg(glass(0.24)))
            })
            .active(|style| style.opacity(0.88))
            .tooltip(move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(label.clone()).build(window, cx)
            })
            .child(super::icon(icon).size(px(if primary { 20. } else { 19. })))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, window, cx| action(this, window, cx)))
    }
}

impl Mio {
    /// The synced line at `position`, as the desktop lyric window highlights it.
    fn desktop_lyric_active(&self, position: f64) -> Option<usize> {
        match &self.lyrics {
            Remote::Ready(tracks) => {
                tracks
                    .first()
                    .filter(|lyrics| lyrics.synced)
                    .and_then(|lyrics| {
                        lyrics.lines.iter().rposition(|line| {
                            (line.start.unwrap_or(0) as f64 - lyrics.offset as f64) / 1000.
                                <= position
                        })
                    })
            }
            _ => None,
        }
    }

    fn desktop_lyric_key(&self) -> ShownKey {
        ShownKey {
            song: self
                .player
                .song()
                .map(|song| (song.id.clone(), song.title.clone(), song.artist.clone())),
            lyrics: (
                self.lyrics_revision,
                match &self.lyrics {
                    Remote::Ready(tracks) => Some(tracks.first().map_or(0, |l| l.lines.len())),
                    _ => None,
                },
            ),
            active: self.desktop_lyric_active(self.lyric_position()),
            playing: self.player.status == Status::Playing,
            buffering: self.player.buffering,
            locked: self.desktop_lyric_locked,
            option: self.desktop_lyric_option.clone(),
        }
    }

    /// Word-timed lyrics are being sung: the desktop window needs frame-rate redraws.
    pub(super) fn lyrics_playing_words(&self) -> bool {
        self.player.status == Status::Playing
            && !self.player.buffering
            && matches!(&self.lyrics, Remote::Ready(tracks)
                if tracks.first().is_some_and(|lyrics| lyrics.word_timed))
    }
}

impl Render for DesktopLyric {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A window of its own, dark glass: the main window's white ground does not reach it.
        crate::skin::glass::set_paper(false);
        // Everything the window shows, read from the main view in one go.
        let (option, locked, playing, position, title, show, active) = {
            let main = self.main.read(cx);
            if main.lyrics_playing_words() && main.desktop_lyric_option.show_yrc {
                window.request_animation_frame();
            }
            let option = main.desktop_lyric_option.clone();
            let position = main.lyric_position();
            let song = main.player.song();
            let title = song
                .map(|song| format!("{} - {}", song.title, song.artist))
                .unwrap_or_default();
            let active = main.desktop_lyric_active(position);
            // Previous, current and next line; before the first line the window shows the
            // first two. Only those are copied out of the main view.
            let first = active.map_or(0, |index| index.saturating_sub(1));
            let show: Vec<(usize, crate::lyrics::Line)> = match &main.lyrics {
                Remote::Ready(tracks) => tracks
                    .first()
                    .map(|lyrics| {
                        lyrics
                            .lines
                            .iter()
                            .enumerate()
                            .skip(first)
                            .take(if active.is_some() { 3 } else { 2 })
                            .map(|(index, line)| (index, line.clone()))
                            .collect()
                    })
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            (
                option,
                main.desktop_lyric_locked,
                main.player.status == Status::Playing,
                position,
                title,
                show,
                active,
            )
        };
        let now_ms = (position * 1000.).max(0.) as u64;
        let color = parse_color(&option.main_color).unwrap_or_else(white);
        let family: Option<SharedString> = match option.font_family.trim() {
            "" => None,
            // The bundled lyric font is registered under its own family name.
            "lyricfont" => Some("Alimama FangYuanTi VF".into()),
            other => Some(other.to_string().into()),
        };
        let weight = FontWeight(option.font_weight.clamp(100, 900) as f32);
        let size_px = option.font_size.clamp(12., 96.);
        // `position` anchors the current line vertically (left 20 %, centre 50 %, right 80 %)
        // and aligns the text the same way.
        let (anchor, align) = match option.position.as_str() {
            "left" => (0.2, 0),
            "right" => (0.8, 2),
            _ => (0.5, 1),
        };

        let body = if show.is_empty() {
            // No lyrics: the song, or the app's name.
            let placeholder = if title.trim().is_empty() || title == " - " {
                "Mio Desktop Lyric".to_string()
            } else {
                title.clone()
            };
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(size_px))
                .font_weight(weight)
                .text_color(color)
                .child(placeholder)
                .into_any_element()
        } else {
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(div().flex_grow(anchor))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .when(align == 0, |column| column.items_start())
                        .when(align == 1, |column| column.items_center())
                        .when(align == 2, |column| column.items_end())
                        .px(px(24.))
                        .children(show.into_iter().map(|(index, line)| {
                            let current = active == Some(index);
                            let words = option.show_yrc && !line.words.is_empty();
                            let body: AnyElement = if current && words {
                                word_highlight(&line, now_ms, color, LYRIC_DIM, LYRIC_LIT)
                                    .into_any_element()
                            } else {
                                line.text.clone().into_any_element()
                            };
                            let alpha = if current {
                                if words { LYRIC_DIM } else { 1. }
                            } else {
                                OTHER_LINE
                            };
                            div()
                                .w_full()
                                .py(px(2.))
                                .flex()
                                .flex_col()
                                .when(align == 0, |l| l.items_start().text_left())
                                .when(align == 1, |l| l.items_center().text_center())
                                .when(align == 2, |l| l.items_end().text_right())
                                .text_size(px(if current {
                                    size_px * 1.2
                                } else {
                                    size_px * 0.85
                                }))
                                .font_weight(weight)
                                .text_color(Hsla {
                                    a: color.a * alpha,
                                    ..color
                                })
                                .child(body)
                                .children(
                                    [&line.translation, &line.romanization]
                                        .into_iter()
                                        .flatten()
                                        .map(|sub| {
                                            div()
                                                .text_size(px(size_px * 0.5))
                                                .text_color(Hsla {
                                                    a: color.a * if current { 0.85 } else { 0.4 },
                                                    ..color
                                                })
                                                .child(sub.clone())
                                        }),
                                )
                        })),
                )
                .child(div().flex_grow(1. - anchor))
                .into_any_element()
        };

        let controls = (self.hovering && !locked).then(|| {
            let play_icon = if playing { "dl-pause" } else { "dl-play" };
            let english = self.main.read(cx).english;
            let label = |zh: &'static str, en: &'static str| {
                if english {
                    en.to_string()
                } else {
                    zh.to_string()
                }
            };
            div()
                .absolute()
                .bottom(px(14.))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .pl(px(16.))
                        .pr(px(8.))
                        .py(px(6.))
                        .rounded_full()
                        // A capsule of glass over the lit window: the deep fill keeps the white
                        // ink readable on any desktop, the rim and the gradient make it glass.
                        .bg(crate::skin::glass::cast(0.62))
                        .border_1()
                        .border_color(crate::skin::glass::glass_at(0.36))
                        .shadow(crate::skin::glass::dock_shadow(true))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .when(!title.trim().is_empty() && title != " - ", |bar| {
                            bar.child(
                                div()
                                    .max_w(px(250.))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(12.))
                                    .text_color(white().opacity(0.88))
                                    .child(title.clone()),
                            )
                            .child(div().w(px(1.)).h(px(16.)).bg(white().opacity(0.2)))
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .child(Self::control(
                                    "desktop-lyric-prev",
                                    "dl-prev",
                                    label("上一首", "Previous"),
                                    false,
                                    cx,
                                    |this, _, cx| {
                                        this.main.update(cx, |main, cx| main.step_track(false, cx))
                                    },
                                ))
                                .child(Self::control(
                                    "desktop-lyric-toggle",
                                    play_icon,
                                    if playing {
                                        label("暂停", "Pause")
                                    } else {
                                        label("播放", "Play")
                                    },
                                    true,
                                    cx,
                                    |this, _, cx| {
                                        this.main.update(cx, |main, cx| main.toggle_play(cx))
                                    },
                                ))
                                .child(Self::control(
                                    "desktop-lyric-next",
                                    "dl-next",
                                    label("下一首", "Next"),
                                    false,
                                    cx,
                                    |this, _, cx| {
                                        this.main.update(cx, |main, cx| main.step_track(true, cx))
                                    },
                                ))
                                .child(Self::control(
                                    "desktop-lyric-lock",
                                    "dl-unlock",
                                    label("锁定", "Lock"),
                                    false,
                                    cx,
                                    |this, window, cx| {
                                        // Locking is the window's own native state; the lock
                                        // button is only ever shown while unlocked.
                                        if crate::platform::set_click_through(window, true).is_ok()
                                        {
                                            this.hovering = false;
                                            this.main.update(cx, |main, cx| {
                                                main.desktop_lyric_lock_changed(true, cx)
                                            });
                                        }
                                    },
                                ))
                                .child(Self::control(
                                    "desktop-lyric-close",
                                    "dl-close",
                                    label("关闭", "Close"),
                                    false,
                                    cx,
                                    |this, window, cx| {
                                        window.remove_window();
                                        this.main
                                            .update(cx, |main, cx| main.desktop_lyric_closed(cx));
                                    },
                                )),
                        ),
                )
        });

        // The quick settings: size, alignment, translation, word by word, colour.
        let quick = (self.hovering && !locked).then(|| {
            let english = self.main.read(cx).english;
            let text = |zh: &'static str, en: &'static str| if english { en } else { zh };
            let divider = || {
                div()
                    .w(px(1.))
                    .h(px(14.))
                    .mx(px(4.))
                    .bg(white().opacity(0.2))
            };
            const SWATCHES: [(&str, u32); 5] = [
                ("#ffffff", 0xffffff),
                ("#ffe27a", 0xffe27a),
                ("#7fe4ff", 0x7fe4ff),
                ("#ff9ec7", 0xff9ec7),
                ("#9dffb0", 0x9dffb0),
            ];
            let size = option.font_size.round() as i32;
            div()
                .absolute()
                .top(px(12.))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .px(px(8.))
                        .py(px(4.))
                        .rounded_full()
                        .bg(crate::skin::glass::cast(0.62))
                        .border_1()
                        .border_color(crate::skin::glass::glass_at(0.36))
                        .shadow(crate::skin::glass::dock_shadow(true))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(Self::chip("quick-size-down", "A−", false, cx, |o| {
                            o.font_size = (o.font_size - 2.).max(16.)
                        }))
                        .child(
                            div()
                                .w(px(26.))
                                .flex()
                                .justify_center()
                                .text_size(px(12.))
                                .text_color(white().opacity(0.9))
                                .child(size.to_string()),
                        )
                        .child(Self::chip("quick-size-up", "A+", false, cx, |o| {
                            o.font_size = (o.font_size + 2.).min(80.)
                        }))
                        .child(divider())
                        .child(Self::chip(
                            "quick-align-left",
                            text("左", "L"),
                            option.position == "left",
                            cx,
                            |o| o.position = "left".into(),
                        ))
                        .child(Self::chip(
                            "quick-align-center",
                            text("中", "C"),
                            option.position != "left" && option.position != "right",
                            cx,
                            |o| o.position = "center".into(),
                        ))
                        .child(Self::chip(
                            "quick-align-right",
                            text("右", "R"),
                            option.position == "right",
                            cx,
                            |o| o.position = "right".into(),
                        ))
                        .child(divider())
                        .child(Self::chip(
                            "quick-translation",
                            text("译", "Tr"),
                            option.show_tran,
                            cx,
                            |o| o.show_tran = !o.show_tran,
                        ))
                        .child(Self::chip(
                            "quick-word",
                            text("逐字", "Word"),
                            option.show_yrc,
                            cx,
                            |o| o.show_yrc = !o.show_yrc,
                        ))
                        .child(divider())
                        .children(SWATCHES.into_iter().map(|(value, hex)| {
                            let swatch = Hsla::from(rgb(hex));
                            let current = parse_color(&option.main_color).is_some_and(|c| {
                                (c.l - swatch.l).abs() < 0.01
                                    && (c.h - swatch.h).abs() < 0.01
                                    && (c.s - swatch.s).abs() < 0.01
                            });
                            div()
                                .id(SharedString::from(format!("quick-color-{hex:06x}")))
                                .size(px(22.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .cursor_pointer()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.main.update(cx, |main, cx| {
                                        main.change_lyric_quick(
                                            |o| o.main_color = value.to_string(),
                                            cx,
                                        )
                                    })
                                }))
                                .child(
                                    div()
                                        .size(px(if current { 18. } else { 14. }))
                                        .rounded_full()
                                        .bg(swatch)
                                        .border_1()
                                        .border_color(white().opacity(if current {
                                            0.95
                                        } else {
                                            0.45
                                        })),
                                )
                        })),
                )
        });

        // Locked, with the pointer over the window: the way back.
        let unlock = (locked && self.peek).then(|| {
            let english = self.main.read(cx).english;
            let (left, top) = unlock_origin(f32::from(window.bounds().size.width));
            div()
                .id("desktop-lyric-unlock")
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(UNLOCK_WIDTH))
                .h(px(UNLOCK_HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .rounded_full()
                .cursor_pointer()
                .bg(crate::skin::glass::cast(0.62))
                .border_1()
                .border_color(crate::skin::glass::glass_at(0.36))
                .shadow(crate::skin::glass::dock_shadow(true))
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(white().opacity(0.9))
                .hover(|style| style.bg(crate::skin::glass::cast(0.78)).text_color(white()))
                .active(|style| style.opacity(0.88))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, _, window, cx| {
                    // The window's own native state, as with its lock button.
                    if crate::platform::set_click_through(window, false).is_ok() {
                        this.peek = false;
                        this.passing = None;
                        this.main
                            .update(cx, |main, cx| main.desktop_lyric_lock_changed(false, cx));
                    }
                }))
                .child(super::icon("dl-lock").size(px(16.)))
                .child(if english { "Unlock" } else { "解锁" })
        });

        div()
            .id("desktop-lyric")
            .size_full()
            .relative()
            .overflow_hidden()
            .font_family(family.unwrap_or_else(|| ".SystemUIFont".into()))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if this.hovering != *hovered {
                    this.hovering = *hovered;
                    cx.notify();
                }
            }))
            // The whole window drags while it is unlocked (`data-tauri-drag-region`).
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, window, _| crate::platform::titlebar_mouse_down(window, 1)),
            )
            // While the pointer is over an unlocked window it is a lit pane of glass, so the
            // window can be seen and grabbed; otherwise only the lyrics are drawn.
            .when(self.hovering && !locked, |window| {
                window.child(
                    div()
                        .absolute()
                        .size_full()
                        .rounded(px(24.))
                        .bg(crate::skin::glass::cast(0.26))
                        .border_1()
                        .border_color(crate::skin::glass::glass_at(0.4))
                        .shadow(crate::skin::glass::dock_shadow(true))
                        .child(
                            div()
                                .size_full()
                                .rounded(px(23.))
                                .bg(crate::skin::glass::panel_fill(true)),
                        ),
                )
            })
            .child(body)
            .children(quick)
            .children(controls)
            .children(unlock)
    }
}

#[cfg(test)]
mod tests {
    use super::{DesktopLyric, HEIGHT, Mio, Remote, Status, WIDTH};
    use gpui_kit::{AppContext, TestAppContext, px, size};

    #[gpui_kit::test]
    fn desktop_lyrics_follow_display_frames_only_for_playing_word_highlights(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_kit::init);
        let mut main = None;
        let handle = cx.open_window(size(px(WIDTH), px(HEIGHT)), |window, cx| {
            let view = cx.new(|cx| Mio::new_in(None, window, cx));
            main = Some(view.clone());
            DesktopLyric::new(view, window, cx)
        });
        let main = main.unwrap();
        cx.run_until_parked();
        main.update(cx, |this, cx| {
            this.player.status = Status::Playing;
            this.lyrics = Remote::Ready(vec![crate::lyrics::Lyrics {
                synced: true,
                offset: 0,
                word_timed: true,
                lines: vec![crate::lyrics::Line {
                    start: Some(0),
                    text: "Word".into(),
                    words: vec![crate::lyrics::Word {
                        start: 0,
                        end: 2000,
                        text: "Word".into(),
                        romanization: String::new(),
                    }],
                    ..Default::default()
                }],
            }]);
            cx.notify();
        });
        let next_frame = |cx: &mut TestAppContext| {
            let count = cx
                .update_window(handle.into(), |_, window, cx| {
                    window.simulate_next_frame(cx)
                })
                .unwrap();
            cx.run_until_parked();
            count
        };
        for _ in 0..3 {
            assert!(next_frame(cx) > 0);
        }
        for (status, buffering, show_yrc) in [
            (Status::Paused, false, true),
            (Status::Playing, true, true),
            (Status::Playing, false, false),
        ] {
            main.update(cx, |main, cx| {
                main.player.status = Status::Playing;
                main.player.buffering = false;
                main.desktop_lyric_option.show_yrc = true;
                cx.notify();
            });
            assert!(next_frame(cx) > 0);
            main.update(cx, |main, cx| {
                main.player.status = status;
                main.player.buffering = buffering;
                main.desktop_lyric_option.show_yrc = show_yrc;
                cx.notify();
            });
            assert!(next_frame(cx) > 0);
            assert_eq!(next_frame(cx), 0);
        }
        cx.update_window(handle.into(), |_, window, _| window.remove_window())
            .unwrap();
        drop(main);
        cx.run_until_parked();
    }
}
