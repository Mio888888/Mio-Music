//! The "Liquid Glass" desktop appearance: one palette for every colour token the views ask
//! for, the atmospheric canvas painted behind the window, and the few surfaces they share.
//!
//! Light mode is the slate-mist canvas, dark mode the abyss one; both carry white text. The
//! cover-derived dynamic theme tints the clouds of the canvas instead of replacing the text
//! and surface colours.
use gpui_kit::*;
use mio_tokens::Mode;
use std::sync::Arc;

/// Width of the icon rail that replaces the labelled sidebar, bulge included.
pub const SIDEBAR_WIDTH: f32 = 100.;
/// The ink of white buttons and of anything drawn on the brand fill.
const INK: u32 = 0x232a31;
/// The green of a switch that is on, and of success states.
pub const GREEN: u32 = 0x2ce075;

/// The track of a switch that is on.
pub fn switch_on() -> Hsla {
    solid(GREEN)
}

fn white_at(alpha: f32) -> Hsla {
    white().opacity(alpha)
}

fn solid(hex: u32) -> Hsla {
    Hsla::from(rgb(hex))
}

fn tint(hex: u32, alpha: f32) -> Hsla {
    solid(hex).opacity(alpha)
}

/// The glass value of a colour token, or `None` for a token that keeps its original value.
pub fn color(mode: Mode, key: &str) -> Option<Hsla> {
    let dark = mode == Mode::Dark;
    Some(match key {
        "--td-text-color-primary"
        | "--theme-text-primary"
        | "--settings-text-primary"
        | "--settings-nav-label-active"
        | "--settings-nav-icon-active"
        | "--search-title-color"
        | "--search-empty-title"
        | "--song-list-title-color"
        | "--song-list-title-hover" => white_at(0.96),
        "--td-text-color-secondary"
        | "--theme-text-secondary"
        | "--settings-text-secondary"
        | "--settings-nav-label-color"
        | "--settings-nav-icon-color"
        | "--song-list-artist-color"
        | "--song-list-album-color"
        | "--search-info-color" => white_at(0.85),
        "--td-text-color-placeholder"
        | "--settings-nav-desc-color"
        | "--song-list-header-text"
        | "--search-empty-text"
        | "--search-loading-text" => white_at(0.70),
        "--td-text-color-disabled" => white_at(0.36),
        "--td-text-color-anti" => solid(INK),

        // The accent is white glass: fills carry ink, tints are thin white.
        "--td-brand-color" | "--search-keyword-color" => white(),
        "--td-brand-color-hover" => solid(0xf1f5f8),
        "--td-brand-color-active" => solid(0xdfe6ec),
        "--td-brand-color-focus" | "--td-brand-color-light" => white_at(0.20),
        "--td-brand-color-1" => white_at(0.12),
        "--td-brand-color-3" => white_at(0.46),
        "--td-brand-color-4" => white_at(0.24),
        "--td-brand-color-5" => white_at(0.30),
        "--td-brand-color-6" | "--td-brand-color-7" | "--td-brand-color-8" => solid(0xdfe6ec),

        "--td-success-color" => solid(GREEN),
        "--td-success-color-hover" => solid(0x4ee88c),
        "--td-success-color-1" => tint(GREEN, 0.18),
        "--td-warning-color" | "--td-warning-color-6" => solid(0xffd28c),
        "--td-warning-color-1" => tint(0xffd28c, 0.18),
        "--td-error-color" | "--td-error-color-6" => solid(0xff9c9c),
        "--td-error-color-hover" => solid(0xffb3b3),
        "--td-error-color-active" => solid(0xff8585),
        "--td-error-color-disabled" => tint(0xff9c9c, 0.42),
        "--td-error-color-1" | "--td-error-color-light" => tint(0xff7a7a, 0.18),
        "--td-error-color-3" => tint(0xff9c9c, 0.46),

        // The canvas shows through the page itself.
        "--td-bg-color-page" | "--settings-main-bg" | "--settings-header-bg" => transparent_black(),
        "--song-list-content-bg" | "--search-bg" | "--search-content-bg" => transparent_black(),
        "--td-bg-color-container"
        | "--theme-bg-primary"
        | "--settings-group-bg"
        | "--settings-feature-bg"
        | "--settings-preview-bg"
        | "--song-list-header-bg"
        | "--mobile-glass-bg" => white_at(if dark { 0.09 } else { 0.13 }),
        "--td-bg-color-secondarycontainer" | "--theme-bg-tertiary" => {
            white_at(if dark { 0.06 } else { 0.09 })
        }
        "--td-bg-color-specialcomponent" | "--song-list-quality-bg" | "--song-list-source-bg" => {
            white_at(0.12)
        }
        "--td-bg-color-component" => white_at(0.14),
        "--td-bg-color-component-disabled" => white_at(0.07),
        "--td-bg-color-component-hover"
        | "--td-bg-color-container-hover"
        | "--theme-hover-bg"
        | "--settings-nav-hover-bg"
        | "--song-list-item-hover" => white_at(0.13),
        "--td-bg-color-component-active"
        | "--td-bg-color-container-active"
        | "--song-list-item-playing" => white_at(0.22),
        "--settings-nav-active-bg" => white_at(0.24),
        "--settings-nav-active-border" => white_at(0.68),
        "--settings-sidebar-bg" => white_at(if dark { 0.05 } else { 0.08 }),
        "--song-list-quality-color" | "--song-list-source-color" => white_at(0.88),

        "--td-border-level-1-color"
        | "--theme-border"
        | "--song-list-header-border"
        | "--song-list-item-border" => white_at(0.18),
        "--td-border-level-2-color"
        | "--td-component-border"
        | "--settings-feature-border"
        | "--settings-preview-border"
        | "--mobile-glass-border" => white_at(0.28),
        "--td-component-stroke" => white_at(0.15),
        "--settings-group-border" => white_at(0.22),
        "--settings-group-shadow" => tint(0x121c28, 0.18),

        "--td-mask-active" | "--mobile-scrim" => tint(0x0a101a, 0.56),
        "--mobile-glass-bg-strong" => overlay(mode),

        "--player-text-idle" => white_at(0.84),
        "--player-text-hover-idle" => white(),
        "--player-btn-bg-idle" => white_at(0.18),
        "--player-btn-bg-hover-idle" => white_at(0.28),
        "--player-bg-idle" | "--player-bg-default" => white_at(0.12),
        "--search-info-bg" => white_at(0.12),
        _ => return None,
    })
}

/// Fill of anything floating above the page: menus, drawers, dialogs, toasts. Nearly opaque,
/// so it stays readable where the renderer cannot blur what is behind it.
pub fn overlay(mode: Mode) -> Hsla {
    match mode {
        Mode::Light => tint(0x2c3a4e, 0.96),
        Mode::Dark => tint(0x1a2534, 0.97),
    }
}

/// The hairline of a floating surface.
pub fn overlay_border() -> Hsla {
    white_at(0.42)
}

pub fn overlay_shadow() -> Vec<BoxShadow> {
    vec![
        BoxShadow::new(px(0.), px(22.), tint(0x080e18, 0.46)).blur_radius(px(48.)),
        inner_highlight(0.40),
    ]
}

/// The bright upper lip of a pane of glass.
pub fn inner_highlight(alpha: f32) -> BoxShadow {
    BoxShadow {
        color: white_at(alpha),
        offset: point(px(0.), px(1.)),
        blur_radius: px(0.),
        spread_radius: px(0.),
        inset: true,
    }
}

pub fn panel_shadow() -> Vec<BoxShadow> {
    vec![
        BoxShadow::new(px(0.), px(14.), tint(0x121c28, 0.18))
            .blur_radius(px(30.))
            .spread_radius(px(-8.)),
        inner_highlight(0.28),
    ]
}

/// `.mio-glass-panel` / `.liquid-player-dock`: the lit gradient of a resting pane.
pub fn panel_fill(strong: bool) -> Background {
    let (top, bottom) = if strong { (0.25, 0.15) } else { (0.17, 0.11) };
    linear_gradient(
        160.,
        linear_color_stop(white_at(top), 0.),
        linear_color_stop(tint(0xd7e4f0, bottom), 1.),
    )
    .color_space(ColorSpace::Srgb)
}

const CANVAS_WIDTH: u32 = 400;
const CANVAS_HEIGHT: u32 = 260;

#[derive(Clone, Copy)]
struct Blob {
    /// Centre and radii as fractions of the canvas.
    centre: (f32, f32),
    radius: (f32, f32),
    /// `(distance, colour, alpha)` from the centre outwards.
    stops: [(f32, [u8; 3], f32); 3],
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Source-over of one colour onto an opaque pixel.
fn blend(pixel: &mut [f32; 3], colour: [f32; 3], alpha: f32) {
    for (channel, value) in pixel.iter_mut().zip(colour) {
        *channel = mix(*channel, value, alpha);
    }
}

fn sample(stops: &[(f32, [u8; 3], f32)], at: f32) -> Option<([f32; 3], f32)> {
    let colour = |c: [u8; 3]| c.map(f32::from);
    let first = stops.first()?;
    if at <= first.0 {
        return Some((colour(first.1), first.2));
    }
    for pair in stops.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        if at <= to.0 {
            let t = ((at - from.0) / (to.0 - from.0).max(f32::EPSILON)).clamp(0., 1.);
            let (a, b) = (colour(from.1), colour(to.1));
            return Some((
                [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)],
                mix(from.2, to.2, t),
            ));
        }
    }
    None
}

fn paint_canvas(mode: Mode, accent: Option<[u8; 3]>) -> image::RgbaImage {
    // The base gradient, then the depth clouds laid over it.
    let (base, blobs): ([(f32, [u8; 3]); 4], Vec<Blob>) = match mode {
        Mode::Light => (
            [
                (0., [107, 127, 145]),
                (0.45, [120, 139, 156]),
                (0.78, [135, 153, 168]),
                (1., [93, 112, 130]),
            ],
            vec![
                Blob {
                    centre: (0.16, 0.08),
                    radius: (0.82, 0.76),
                    stops: [
                        (0., [91, 110, 128], 1.),
                        (0.52, [93, 112, 130], 0.68),
                        (0.84, [93, 112, 130], 0.),
                    ],
                },
                Blob {
                    centre: (0.88, 0.12),
                    radius: (0.75, 0.75),
                    stops: [
                        (0., [93, 112, 130], 1.),
                        (0.4, [93, 112, 130], 0.5),
                        (0.74, [93, 112, 130], 0.),
                    ],
                },
                Blob {
                    centre: (0.12, 0.95),
                    radius: (0.92, 0.85),
                    stops: [
                        (0., [170, 184, 198], 0.55),
                        (0.46, [132, 150, 166], 0.28),
                        (0.76, [146, 162, 176], 0.),
                    ],
                },
            ],
        ),
        Mode::Dark => (
            [
                (0., [45, 60, 78]),
                (0.46, [56, 74, 94]),
                (0.78, [65, 85, 107]),
                (1., [37, 51, 66]),
            ],
            vec![
                Blob {
                    centre: (0.16, 0.08),
                    radius: (0.82, 0.76),
                    stops: [
                        (0., [40, 54, 70], 1.),
                        (0.52, [32, 44, 58], 0.76),
                        (0.84, [32, 44, 58], 0.),
                    ],
                },
                Blob {
                    centre: (0.12, 0.95),
                    radius: (0.92, 0.85),
                    stops: [
                        (0., [72, 92, 114], 0.68),
                        (0.48, [38, 52, 68], 0.42),
                        (0.78, [38, 52, 68], 0.),
                    ],
                },
            ],
        ),
    };
    image::RgbaImage::from_fn(CANVAS_WIDTH, CANVAS_HEIGHT, |x, y| {
        let u = (x as f32 + 0.5) / CANVAS_WIDTH as f32;
        let v = (y as f32 + 0.5) / CANVAS_HEIGHT as f32;
        let along = ((u + v) * 0.5).clamp(0., 1.);
        let mut pixel = base[3].1.map(f32::from);
        for pair in base.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            if along <= to.0 {
                let t = ((along - from.0) / (to.0 - from.0)).clamp(0., 1.);
                let (a, b) = (from.1.map(f32::from), to.1.map(f32::from));
                pixel = [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)];
                break;
            }
        }
        // A cover colour also washes the whole canvas a little, so a change is visible.
        if let Some(accent) = accent {
            blend(&mut pixel, accent.map(f32::from), 0.16);
        }
        for blob in &blobs {
            let dx = (u - blob.centre.0) / blob.radius.0;
            let dy = (v - blob.centre.1) / blob.radius.1;
            if let Some((colour, alpha)) = sample(&blob.stops, (dx * dx + dy * dy).sqrt()) {
                blend(&mut pixel, colour, alpha);
            }
        }
        // Half a step of ordered noise keeps the stretched gradient free of bands.
        let dither = ((x % 2 * 2 + y % 2 * 3) % 4) as f32 / 4. - 0.375;
        // GPUI's render images are BGRA.
        let byte = |value: f32| (value + dither).round().clamp(0., 255.) as u8;
        image::Rgba([byte(pixel[2]), byte(pixel[1]), byte(pixel[0]), 255])
    })
}

/// The painted canvas of the window and the one it replaced, so the window can release its
/// texture.
#[derive(Default)]
pub struct Canvas {
    current: Option<((Mode, Option<[u8; 3]>), Arc<RenderImage>)>,
}

impl Canvas {
    /// The atmosphere for a mode and cover colour, painted only when either changes and then
    /// stretched, so it costs nothing per frame.
    pub fn image(
        &mut self,
        mode: Mode,
        accent: Option<[u8; 3]>,
        retired: &mut Vec<Arc<RenderImage>>,
    ) -> Arc<RenderImage> {
        let key = (mode, accent);
        if let Some((cached, image)) = &self.current
            && *cached == key
        {
            return image.clone();
        }
        let image = Arc::new(RenderImage::new(vec![image::Frame::new(paint_canvas(
            mode, accent,
        ))]));
        if let Some((_, old)) = self.current.replace((key, image.clone())) {
            retired.push(old);
        }
        image
    }
}
