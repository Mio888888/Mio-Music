use gpui_kit::component::{
    Icon,
    button::{Button, ButtonCustomVariant, ButtonVariants},
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::{cell::Cell, rc::Rc, time::Duration};

mod dynamic_theme;
pub mod glass;
pub use dynamic_theme::{Colors, SongColors};

pub fn color(mode: impl Into<Colors>, key: &str) -> Hsla {
    let mut colors = mode.into();
    // On a white window the original light theme is the palette, without a cover's colours.
    if glass::paper() {
        colors = Colors {
            mode: mio_tokens::Mode::Light,
            song: None,
        };
    }
    let mode = colors.mode;
    // The glass palette comes first: a cover colour tints the canvas, never the ink.
    if let Some(value) = glass::color(mode, key) {
        return value;
    }
    if glass::paper()
        && let Ok([r, g, b, a]) = mio_tokens::color(mode, key)
    {
        return Hsla::from(Rgba { r, g, b, a });
    }
    if glass::paper() {
        // A token the light theme does not know: a thin veil.
        return glass::sheet(0.12);
    }
    if let Some(song) = colors.song {
        // Resolve static aliases against the same dynamic overrides as CSS var().
        let mut resolved = key;
        for _ in 0..32 {
            if let Some(value) = song.color(resolved) {
                return value;
            }
            match mio_tokens::raw(mode, resolved).and_then(|value| {
                value
                    .strip_prefix("var(")
                    .and_then(|value| value.strip_suffix(')'))
            }) {
                Some(alias) if alias.starts_with("--") && !alias.contains(',') => {
                    resolved = alias.trim()
                }
                _ => break,
            }
        }
    }
    let [r, g, b, a] = mio_tokens::color(mode, key).unwrap_or_else(|error| panic!("{error}"));
    Hsla::from(Rgba { r, g, b, a })
}
/// Fill of a glass dialog. macOS blurs what is behind it and can let a little through; other
/// platforms have no backdrop filter, so the pane stays nearly opaque.
pub fn glass_dialog_bg(colors: impl Into<Colors>) -> Hsla {
    let fill = glass::overlay(colors.into().mode);
    if cfg!(target_os = "macos") {
        fill.opacity(0.88)
    } else {
        fill
    }
}
/// Edge of a glass dialog.
pub fn glass_dialog_border(_: impl Into<Colors>) -> Hsla {
    glass::overlay_border()
}
pub fn icon(name: &'static str) -> Icon {
    Icon::default().path(format!("icons/{name}.svg"))
}

// TDesign appearance with Kit focus/keyboard behavior.
pub fn control(
    id: impl Into<ElementId>,
    name: &'static str,
    label: String,
    mode: impl Into<Colors>,
    cx: &App,
) -> Button {
    let mode = mode.into();
    Button::new(id)
        .custom(
            ButtonCustomVariant::new(cx)
                .foreground(color(mode, "--td-text-color-secondary"))
                .hover(color(mode, "--td-bg-color-component-hover"))
                .active(color(mode, "--td-bg-color-component-active")),
        )
        .icon(icon(name))
        .accessibility_label(label.clone())
        .tooltip(label)
        .rounded(px(999.))
        .w(px(32.))
        .h(px(32.))
}

pub fn colored_control(
    id: &'static str,
    name: &'static str,
    label: String,
    foreground: Hsla,
    hover: Hsla,
    background: Hsla,
    hover_background: Hsla,
) -> gpui_kit::base::Button {
    sized_control(
        None,
        id,
        name,
        label,
        foreground,
        hover,
        background,
        hover_background,
    )
}

/// [`colored_control`] with a glyph size of the caller's choosing.
#[allow(clippy::too_many_arguments)]
pub fn sized_control(
    glyph_size: Option<f32>,
    id: &'static str,
    name: &'static str,
    label: String,
    foreground: Hsla,
    hover: Hsla,
    background: Hsla,
    hover_background: Hsla,
) -> gpui_kit::base::Button {
    let original = match name {
        "SkipPrev" => Some("shangyishou"),
        "SkipNext" => Some("xiayishou"),
        "PlayFilled" => Some("bofang"),
        "Pause" => Some("zanting"),
        "Repeat" => Some("shunxubofangtubiao"),
        "RepeatSong" => Some("bofang-xunhuanbofang"),
        "Shuffle" => Some("suijibofang"),
        "VolumeUp" | "VolumeMute" => Some("shengyin"),
        "PlayList" => Some("liebiao"),
        _ => None,
    };
    let center = matches!(id, "play" | "previous" | "next");
    let icon_size = glyph_size.unwrap_or_else(|| match id {
        "volume" => 20.,
        "queue" => 21.,
        _ if center => 28.,
        _ => 18.,
    });
    let control_size = match id {
        "play-mode" | "queue" | "desktop-lyrics" => 32.,
        "volume" => 28.,
        _ if center => 38.,
        _ => 26.,
    };
    let image = original
        .map(glyph)
        .unwrap_or_else(|| {
            icon(if name == "DesktopLyric" {
                "lyricOpen"
            } else {
                name
            })
        })
        .size(px(icon_size));
    gpui_kit::base::Button::new(id)
        .accessibility_label(label.clone())
        .tooltip(move |window, cx| {
            gpui_kit::component::tooltip::Tooltip::new(label.clone()).build(window, cx)
        })
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .size(px(control_size))
        .rounded(px(999.))
        .cursor_pointer()
        .bg(background)
        .text_color(foreground)
        .hover(move |style| style.bg(hover_background).text_color(hover))
        .styles(|styles| styles.disabled(|style| style.opacity(0.6)))
        .focus_visible(|style| style.border_1().border_color(hover))
        .child(image)
}

#[derive(IntoElement)]
pub struct QueueCount(pub usize);

impl RenderOnce for QueueCount {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let label: SharedString = if self.0 > 99 {
            "99+".into()
        } else {
            self.0.to_string().into()
        };
        let features = FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]));
        let run = TextRun {
            len: label.len(),
            font: Font {
                family: ".SystemUIFont".into(),
                features: features.clone(),
                ..Font::default()
            },
            color: crate::skin::glass::lit(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let width = window
            .text_system()
            .shape_line(label.clone(), px(12.), &[run], None)
            .width()
            + px(12.);
        div()
            .absolute()
            .left(relative(1.))
            .top(px(-9.))
            .ml(-width * 0.5)
            .w(width)
            .h(px(18.))
            .rounded(px(9.))
            .bg(glass::badge())
            .border_1()
            .border_color(glass::glass_at(0.5))
            .font_family(".SystemUIFont")
            .font_features(features)
            .font_weight(FontWeight::NORMAL)
            .text_size(px(12.))
            .line_height(px(18.))
            .text_color(crate::skin::glass::lit())
            .text_center()
            .child(label)
    }
}

/// Keep Kit state and accessibility, committing the pointer's final position even
/// when a native drag coalesces move events before mouse-up.
pub fn playback_slider(
    state: &Entity<gpui_kit::component::slider::SliderState>,
    pressed: &Rc<Cell<bool>>,
    disabled: bool,
    mode: impl Into<Colors>,
    cx: &App,
) -> impl IntoElement {
    colored_playback_slider(state, pressed, disabled, mode, cx, None)
}

pub fn colored_playback_slider(
    state: &Entity<gpui_kit::component::slider::SliderState>,
    pressed: &Rc<Cell<bool>>,
    disabled: bool,
    mode: impl Into<Colors>,
    cx: &App,
    palette: Option<(Hsla, Hsla)>,
) -> impl IntoElement {
    let mode = mode.into();
    let percentage = state.read(cx).percentage().end.clamp(0., 1.);
    let brand = palette
        .map(|colors| colors.0)
        .unwrap_or_else(|| color(mode, "--td-brand-color"));
    let thumb = palette
        .map(|colors| colors.1)
        .unwrap_or_else(crate::skin::glass::lit);
    let pointer = slider_pointer(state, pressed, Axis::Horizontal, disabled);
    gpui_kit::base::Slider::new(state)
        .disabled(disabled)
        .h(px(4.))
        .w_full()
        .flex()
        .items_center()
        .child(
            div()
                .h(px(16.))
                .w_full()
                .flex()
                .items_center()
                .relative()
                .child(
                    gpui_kit::base::SliderIndicator::new(state)
                        .h(px(4.))
                        .w_full()
                        .relative()
                        .rounded(px(2.))
                        // Over a cover's colour the brand colour is the glass's own, so the track
                        // and the played part are drawn in the light of the thumb.
                        .bg(if palette.is_some() {
                            thumb.opacity(0.28)
                        } else {
                            glass::glass_at(0.3)
                        })
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top_0()
                                .h_full()
                                .w(relative(percentage))
                                .rounded(px(2.))
                                .when(palette.is_some(), |fill| {
                                    fill.bg(linear_gradient(
                                        90.,
                                        linear_color_stop(thumb.opacity(0.55), 0.),
                                        linear_color_stop(thumb, 0.85),
                                    )
                                    .color_space(ColorSpace::Srgb))
                                })
                                .when(palette.is_none(), |fill| fill.bg(brand)),
                        )
                        .child(
                            div()
                                .absolute()
                                .left(relative(percentage))
                                .top(px(-6.))
                                .ml(px(-8.))
                                .size(px(16.))
                                .rounded(px(8.))
                                .bg(thumb)
                                .border_1()
                                .border_color(brand),
                        ),
                )
                .child(pointer),
        )
}

const EDGE_LINE: f32 = 4.;

/// The part between `from` and `to` of a line along the top edge of a rounded pane, which
/// bends down the corners to the pane's sides. `bounds` starts at the pane's top left corner.
fn paint_edge(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    radius: Pixels,
    (from, to): (Pixels, Pixels),
    ink: Hsla,
) {
    if to <= from {
        return;
    }
    let pane = Bounds::new(bounds.origin, size(bounds.size.width, radius * 2.));
    let shown = Bounds::new(
        bounds.origin + point(from, px(0.)),
        size(to - from, radius * 2.),
    );
    window.with_content_mask(Some(ContentMask { bounds: shown }), |window| {
        window.paint_quad(quad(
            pane,
            Corners::all(radius),
            transparent_black(),
            Edges {
                top: px(EDGE_LINE),
                ..Edges::default()
            },
            ink,
            BorderStyle::Solid,
        ));
    });
}

/// The whole top edge of a pane in one colour.
pub fn edge_line(radius: f32, ink: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let all = (px(0.), bounds.size.width);
            paint_edge(window, bounds, px(radius), all, ink);
        },
    )
    .w_full()
    .h(px(EDGE_LINE))
}

/// `colored_playback_slider` as the top edge of a pane of the given inner width and corner
/// radius: it runs to both ends of the pane and its thumb follows the corners.
#[allow(clippy::too_many_arguments)]
pub fn edge_playback_slider(
    state: &Entity<gpui_kit::component::slider::SliderState>,
    pressed: &Rc<Cell<bool>>,
    disabled: bool,
    mode: impl Into<Colors>,
    cx: &App,
    palette: Option<(Hsla, Hsla)>,
    width: f32,
    radius: f32,
    breathe: bool,
) -> impl IntoElement {
    let mode = mode.into();
    let percentage = state.read(cx).percentage().end.clamp(0., 1.);
    let brand = palette
        .map(|colors| colors.0)
        .unwrap_or_else(|| color(mode, "--td-brand-color"));
    let thumb = palette
        .map(|colors| colors.1)
        .unwrap_or_else(crate::skin::glass::lit);
    // A cover palette leaves the unplayed part bare.
    let rest = palette
        .is_none()
        .then(|| color(mode, "--td-border-level-1-color"));
    let gradient = palette.is_some();
    let line = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let width = bounds.size.width;
            let radius = px(radius);
            let played = width * percentage;
            if let Some(rest) = rest {
                paint_edge(window, bounds, radius, (played, width), rest);
            }
            if !gradient {
                paint_edge(window, bounds, radius, (px(0.), played), brand);
                return;
            }
            // Borders take one colour, so the gradient lives on the straight stretch.
            let faint = brand.opacity(0.2);
            paint_edge(window, bounds, radius, (px(0.), played.min(radius)), faint);
            let end = played.min(width - radius);
            if end > radius {
                window.paint_quad(fill(
                    Bounds::new(
                        bounds.origin + point(radius, px(0.)),
                        size(end - radius, px(EDGE_LINE)),
                    ),
                    linear_gradient(
                        90.,
                        linear_color_stop(faint, 0.),
                        linear_color_stop(brand, 0.8),
                    )
                    .color_space(ColorSpace::Srgb),
                ));
            }
            paint_edge(window, bounds, radius, (width - radius, played), brand);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    // The thumb stays inside the pane and dips with the corner under it.
    let centre = (width * percentage).clamp(7., (width - 7.).max(7.));
    let near = centre.min(width - centre).max(0.);
    let dip = if near < radius {
        radius - (radius * radius - (radius - near).powi(2)).max(0.).sqrt()
    } else {
        0.
    };
    let pointer = slider_pointer(state, pressed, Axis::Horizontal, disabled);
    gpui_kit::base::Slider::new(state)
        .disabled(disabled)
        .h(px(EDGE_LINE))
        .w_full()
        .flex()
        .items_center()
        .child(
            div()
                .h(px(16.))
                .w_full()
                .flex()
                .items_center()
                .relative()
                .child(
                    gpui_kit::base::SliderIndicator::new(state)
                        .h(px(EDGE_LINE))
                        .w_full()
                        .relative()
                        .child(line)
                        // The halo breathes behind the thumb while the song plays.
                        .when(breathe, |track| {
                            track.child(
                                div()
                                    .absolute()
                                    .left(px(centre - 8.))
                                    .top(px(dip - 6.))
                                    .size(px(16.))
                                    .rounded(px(13.))
                                    .bg(thumb.opacity(0.))
                                    .with_animation(
                                        "progress-thumb-breath",
                                        Animation::new(Duration::from_millis(2600))
                                            .repeat()
                                            .with_easing(|t| {
                                                // 0 → 1 → 0, slow at both ends.
                                                let t =
                                                    if t < 0.5 { t * 2. } else { (1. - t) * 2. };
                                                t * t * (3. - 2. * t)
                                            }),
                                        move |halo, amount| {
                                            let grow = 10. * amount;
                                            halo.left(px(centre - 8. - grow * 0.5))
                                                .top(px(dip - 6. - grow * 0.5))
                                                .size(px(16. + grow))
                                                .bg(thumb.opacity(0.1 + 0.34 * (1. - amount)))
                                        },
                                    ),
                            )
                        })
                        .child(
                            div()
                                .absolute()
                                .left(px(centre - 8.))
                                .top(px(dip - 6.))
                                .size(px(16.))
                                .rounded(px(8.))
                                .bg(thumb)
                                .border_1()
                                .border_color(brand),
                        ),
                )
                .child(pointer),
        )
}

pub fn volume_slider(
    state: &Entity<gpui_kit::component::slider::SliderState>,
    pressed: &Rc<Cell<bool>>,
    disabled: bool,
    brand: Hsla,
    cx: &App,
) -> impl IntoElement {
    let percentage = state.read(cx).percentage().end.clamp(0., 1.);
    gpui_kit::base::Slider::new(state)
        .vertical()
        .disabled(disabled)
        .w(px(12.))
        .h(px(100.))
        .relative()
        .flex()
        .justify_center()
        .child(
            gpui_kit::base::SliderIndicator::new(state)
                .relative()
                .w(px(4.))
                .h_full()
                .rounded(px(2.))
                .bg(glass::glass_at(0.34))
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .w_full()
                        .h(relative(percentage))
                        .rounded(px(2.))
                        .bg(brand),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(-4.))
                        .bottom(relative(percentage))
                        .mb(px(-6.))
                        .size(px(12.))
                        .rounded(px(6.))
                        .bg(brand),
                ),
        )
        .child(slider_pointer(state, pressed, Axis::Vertical, disabled))
}

pub(crate) fn slider_pointer(
    state: &Entity<gpui_kit::component::slider::SliderState>,
    pressed: &Rc<Cell<bool>>,
    axis: Axis,
    disabled: bool,
) -> impl IntoElement {
    if disabled {
        pressed.set(false);
    }
    let pointer_state = state.clone();
    let pressed = pressed.clone();
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            if disabled {
                return;
            }
            window.set_cursor_style(CursorStyle::PointingHand, &hitbox);
            let state = pointer_state.clone();
            let active = pressed.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if phase.bubble() && event.button == MouseButton::Left && hitbox.is_hovered(window)
                {
                    active.set(true);
                    state.update(cx, |state, cx| {
                        state.update_value_by_position(axis, event.position, false, window, cx);
                    });
                    cx.stop_propagation();
                }
            });
            let state = pointer_state.clone();
            let active = pressed.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase.capture() && active.get() {
                    state.update(cx, |state, cx| {
                        state.update_value_by_position(axis, event.position, false, window, cx);
                    });
                }
            });
            let state = pointer_state.clone();
            let active = pressed.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase.capture() && event.button == MouseButton::Left && active.replace(false) {
                    state.update(cx, |state, cx| {
                        state.update_value_by_position(axis, event.position, false, window, cx);
                        state.handle_release(cx);
                    });
                    cx.stop_propagation();
                }
            });
        },
    )
    .absolute()
    .size_full()
}

/// Original HomeLayout viewport-relative two-stop gradients.
pub fn mixed_color(
    mode: impl Into<Colors>,
    foreground: &str,
    amount: f32,
    background: &str,
) -> Hsla {
    let mode = mode.into();
    let foreground = color(mode, foreground).to_rgb();
    let background = color(mode, background).to_rgb();
    Hsla::from(Rgba {
        r: foreground.r * amount + background.r * (1. - amount),
        g: foreground.g * amount + background.g * (1. - amount),
        b: foreground.b * amount + background.b * (1. - amount),
        a: foreground.a * amount + background.a * (1. - amount),
    })
}

/// Paths extracted unchanged from the original iconfont SVG, avoiding platform font fallback.
pub fn glyph(name: &str) -> Icon {
    Icon::default()
        .path(format!("icons/nav-{name}.svg"))
        .size(rems(1.))
}
