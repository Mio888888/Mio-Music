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

/// The colours offered for switches that are on: id, hex. The first is the default.
pub const THEME_COLORS: [(&str, u32); 8] = [
    ("green", GREEN),
    ("blue", 0x4da3ff),
    ("cyan", 0x2fd5d0),
    ("purple", 0xa78bfa),
    ("pink", 0xff7aa8),
    ("orange", 0xffa94d),
    ("yellow", 0xf2d049),
    ("white", 0xe9eef4),
];

thread_local! {
    static THEME_COLOR: std::cell::Cell<u32> = const { std::cell::Cell::new(GREEN) };
}

/// The colour of a theme id; an unknown one is the default.
pub fn theme_color_hex(id: &str) -> u32 {
    THEME_COLORS
        .iter()
        .find(|(name, _)| *name == id)
        .map_or(GREEN, |(_, hex)| *hex)
}

/// Sets the theme colour views read through [`switch_on`], once per frame.
pub fn set_theme_color(hex: u32) {
    THEME_COLOR.with(|color| color.set(hex));
}

/// The track of a switch that is on: the theme colour.
pub fn switch_on() -> Hsla {
    solid(THEME_COLOR.with(std::cell::Cell::get))
}

fn white_at(alpha: f32) -> Hsla {
    white().opacity(alpha)
}

/// The ink of the interface on a white window.
const PAPER_INK: u32 = 0x1b2733;

thread_local! {
    // Set once per frame by the main window, like the cover tint.
    static PAPER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the main window is drawn on a white ground: dark ink and thin dark veils instead of
/// white glass. The full player, the tray panel and the desktop lyric keep their own darkness.
pub fn set_paper(on: bool) {
    PAPER.with(|paper| paper.set(on));
}

pub fn paper() -> bool {
    PAPER.with(std::cell::Cell::get)
}

/// White at `alpha`; on a white window, the ink at about half of it (a hairline, a hover).
pub fn sheet(alpha: f32) -> Hsla {
    if paper() {
        solid(PAPER_INK).opacity(alpha * 0.55)
    } else {
        white_at(alpha)
    }
}

/// White, or the ink on a white window: what text and icons drawn "in white" become there.
pub fn lit() -> Hsla {
    if paper() { solid(PAPER_INK) } else { white() }
}

fn solid(hex: u32) -> Hsla {
    Hsla::from(rgb(hex))
}

fn tint(hex: u32, alpha: f32) -> Hsla {
    solid(hex).opacity(alpha)
}

/// The colours the cover lends to the glass: tints of the surfaces, the brand colour and
/// the wash of the canvas, all derived from the cover's main colour.
#[derive(Clone, Copy)]
struct Tints {
    /// A pastel of the cover hue that stands in for white on every glass surface.
    glass: [f32; 3],
    /// The brand colour: near white, with the cover's hue.
    brand: [f32; 3],
    brand_hover: [f32; 3],
    brand_active: [f32; 3],
    /// A mid-dark version of the cover colour, for the overlays and the canvas wash.
    deep: [f32; 3],
    /// Alpha multiplier of the glass: a warm tint over the cool canvas cancels towards grey,
    /// so yellows and oranges need more body to read.
    body: f32,
    /// How much of `deep` the canvas takes.
    wash: f32,
}

thread_local! {
    // The interface runs on one thread; the main window sets this each frame and every view,
    // of any window, reads it while it builds its elements.
    static TINTS: std::cell::Cell<Option<Tints>> = const { std::cell::Cell::new(None) };
}

fn to_hsl([r, g, b]: [f32; 3]) -> [f32; 3] {
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) * 0.5;
    if (max - min).abs() < 1e-6 {
        return [0., 0., l];
    }
    let d = max - min;
    let s = d / (1. - (2. * l - 1.).abs());
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.)
    } else if max == g {
        (b - r) / d + 2.
    } else {
        (r - g) / d + 4.
    };
    [h / 6., s, l]
}

fn from_hsl([h, s, l]: [f32; 3]) -> [f32; 3] {
    let c = (1. - (2. * l - 1.).abs()) * s;
    let x = c * (1. - ((h * 6.).rem_euclid(2.) - 1.).abs());
    let m = l - c * 0.5;
    let (r, g, b) = match (h * 6.).floor() as i32 {
        0 => (c, x, 0.),
        1 => (x, c, 0.),
        2 => (0., c, x),
        3 => (0., x, c),
        4 => (x, 0., c),
        _ => (c, 0., x),
    };
    [r + m, g + m, b + m]
}

impl Tints {
    fn of(base: [u8; 3]) -> Self {
        let [h, s, _] = to_hsl(base.map(|c| f32::from(c) / 255.));
        // A grey cover still reads as grey; a vivid one keeps most of its colour.
        let s = s.clamp(0., 0.9);
        // 1 at yellow/orange, 0 from green and red outwards.
        let warm = 1. - ((h - 0.14).abs() / 0.1).min(1.);
        // Yellows are bright at any lightness; the colour is scaled down until white text
        // sits on it comfortably.
        let mut deep = from_hsl([
            h,
            s.max(0.2 + 0.4 * warm).min(0.7 + 0.15 * warm),
            0.32 + 0.12 * warm,
        ]);
        let luma = 0.2126 * deep[0] + 0.7152 * deep[1] + 0.0722 * deep[2];
        if luma > 0.3 {
            deep = deep.map(|c| c * 0.3 / luma);
        }
        Self {
            glass: from_hsl([h, s.min(0.9), 0.68]),
            brand: from_hsl([h, s * 0.55, 0.92]),
            brand_hover: from_hsl([h, s * 0.5, 0.96]),
            brand_active: from_hsl([h, s * 0.6, 0.84]),
            deep,
            body: 1.3 + 0.9 * warm,
            wash: 0.46 + 0.14 * warm,
        }
    }
}

/// Sets the cover colour the glass follows; `None` returns it to plain white glass.
pub fn set_accent(base: Option<[u8; 3]>) {
    TINTS.with(|tints| tints.set(base.map(Tints::of)));
}

fn tints() -> Option<Tints> {
    TINTS.with(std::cell::Cell::get)
}

fn rgba(rgb: [f32; 3], alpha: f32) -> Hsla {
    Hsla::from(Rgba {
        r: rgb[0],
        g: rgb[1],
        b: rgb[2],
        a: alpha,
    })
}

/// White glass at `alpha`, tinted with the cover's hue when there is one.
pub fn glass_at(alpha: f32) -> Hsla {
    if paper() {
        return solid(PAPER_INK).opacity(alpha * 0.45);
    }
    match tints() {
        // A touch more body than plain white glass, so the hue carries.
        Some(tints) => rgba(tints.glass, (alpha * tints.body).min(1.)),
        None => white_at(alpha),
    }
}

/// The play button's disc: an opaque pale glass in the cover's hue, so the dark glyph and the
/// disc stand out from a bar of any colour. `None` keeps the plain white disc.
pub fn disc() -> Option<Hsla> {
    tints().map(|tints| rgba(tints.glass.map(|c| c * 0.25 + 0.75), 0.96))
}

/// A brand colour: white without a cover, else near white in the cover's hue.
fn brand(pick: impl Fn(&Tints) -> [f32; 3], plain: Hsla) -> Hsla {
    tints().map_or(plain, |tints| rgba(pick(&tints), 1.))
}

/// The glass value of a colour token, or `None` for a token that keeps its original value.
pub fn color(mode: Mode, key: &str) -> Option<Hsla> {
    if paper() {
        return paper_color(key);
    }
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
        "--td-brand-color" | "--search-keyword-color" => brand(|t| t.brand, white()),
        "--td-brand-color-hover" => brand(|t| t.brand_hover, solid(0xf1f5f8)),
        "--td-brand-color-active" => brand(|t| t.brand_active, solid(0xdfe6ec)),
        "--td-brand-color-focus" | "--td-brand-color-light" => glass_at(0.20),
        "--td-brand-color-1" => glass_at(0.12),
        "--td-brand-color-3" => glass_at(0.46),
        "--td-brand-color-4" => glass_at(0.24),
        "--td-brand-color-5" => glass_at(0.30),
        "--td-brand-color-6" | "--td-brand-color-7" | "--td-brand-color-8" => {
            brand(|t| t.brand_active, solid(0xdfe6ec))
        }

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
        | "--mobile-glass-bg" => glass_at(if dark { 0.09 } else { 0.13 }),
        "--td-bg-color-secondarycontainer" | "--theme-bg-tertiary" => {
            glass_at(if dark { 0.06 } else { 0.09 })
        }
        "--td-bg-color-specialcomponent" | "--song-list-quality-bg" | "--song-list-source-bg" => {
            glass_at(0.12)
        }
        "--td-bg-color-component" => glass_at(0.14),
        "--td-bg-color-component-disabled" => glass_at(0.07),
        "--td-bg-color-component-hover"
        | "--td-bg-color-container-hover"
        | "--theme-hover-bg"
        | "--settings-nav-hover-bg"
        | "--song-list-item-hover" => glass_at(0.13),
        "--td-bg-color-component-active"
        | "--td-bg-color-container-active"
        | "--song-list-item-playing" => glass_at(0.22),
        "--settings-nav-active-bg" => glass_at(0.24),
        "--settings-nav-active-border" => glass_at(0.68),
        "--settings-sidebar-bg" => glass_at(if dark { 0.05 } else { 0.08 }),
        "--song-list-quality-color" | "--song-list-source-color" => white_at(0.88),

        "--td-border-level-1-color"
        | "--theme-border"
        | "--song-list-header-border"
        | "--song-list-item-border" => glass_at(0.18),
        "--td-border-level-2-color"
        | "--td-component-border"
        | "--settings-feature-border"
        | "--settings-preview-border"
        | "--mobile-glass-border" => glass_at(0.34),
        "--td-component-stroke" => glass_at(0.15),
        "--settings-group-border" => glass_at(0.32),
        "--settings-group-shadow" => tint(0x121c28, 0.18),

        "--td-mask-active" | "--mobile-scrim" => tint(0x0a101a, 0.56),
        "--mobile-glass-bg-strong" => overlay(mode),

        "--player-text-idle" => white_at(0.84),
        "--player-text-hover-idle" => white(),
        "--player-btn-bg-idle" => glass_at(0.18),
        "--player-btn-bg-hover-idle" => glass_at(0.28),
        "--player-bg-idle" | "--player-bg-default" => glass_at(0.12),
        "--search-info-bg" => glass_at(0.12),
        _ => return None,
    })
}

/// The tokens that differ from the original light theme on a white window: the accent is a
/// dark pill rather than white glass. Every other token keeps the light theme's value.
fn paper_color(key: &str) -> Option<Hsla> {
    Some(match key {
        "--td-brand-color" | "--search-keyword-color" => solid(0x1f2a36),
        "--td-brand-color-hover" => solid(0x2b3948),
        "--td-brand-color-active"
        | "--td-brand-color-6"
        | "--td-brand-color-7"
        | "--td-brand-color-8" => solid(0x111a24),
        "--td-brand-color-focus" | "--td-brand-color-light" => glass_at(0.30),
        "--td-brand-color-1" => glass_at(0.18),
        "--td-brand-color-3" => glass_at(0.60),
        "--td-brand-color-4" => glass_at(0.36),
        "--td-brand-color-5" => glass_at(0.45),
        "--td-text-color-anti" => white(),
        _ => return None,
    })
}

/// Fill of anything floating above the page: menus, drawers, dialogs, toasts. Nearly opaque,
/// so it stays readable where the renderer cannot blur what is behind it.
pub fn overlay(mode: Mode) -> Hsla {
    if paper() {
        return tint(0xffffff, 0.98);
    }
    let (base, alpha) = match mode {
        Mode::Light => (0x2c3a4e, 0.96),
        Mode::Dark => (0x1a2534, 0.97),
    };
    match tints() {
        // The pane takes a quarter of the cover's colour.
        Some(tints) => {
            let base = Rgba::from(rgb(base));
            let mixed = [base.r, base.g, base.b]
                .into_iter()
                .zip(tints.deep)
                .map(|(from, to)| mix(from, to, 0.25))
                .collect::<Vec<_>>();
            rgba([mixed[0], mixed[1], mixed[2]], alpha)
        }
        None => tint(base, alpha),
    }
}

/// The hairline of a floating surface.
pub fn overlay_border() -> Hsla {
    if paper() {
        return solid(PAPER_INK).opacity(0.14);
    }
    white_at(0.42)
}

/// The fill of a small count badge: the cover's deep tone, or slate; white text sits on it.
pub fn badge() -> Hsla {
    match tints() {
        Some(tints) => rgba(tints.deep, 0.96),
        None => solid(0x4b5c70),
    }
}

/// The colour a pane casts: a deep blue-black, or the cover's deep tone when there is one.
pub fn cast(alpha: f32) -> Hsla {
    match tints() {
        Some(tints) => rgba(tints.deep.map(|c| c * 0.35), alpha),
        None => tint(0x0a1220, alpha),
    }
}

/// One inset ring of light inside a pane's edge.
fn lip(offset_y: f32, alpha: f32, blur: f32) -> BoxShadow {
    BoxShadow {
        color: white_at(alpha),
        offset: point(px(0.), px(offset_y)),
        blur_radius: px(blur),
        spread_radius: px(0.),
        inset: true,
    }
}

/// The rim of a thick piece of glass: a sharp specular lip on top, a faint one below, and
/// light gathered along the whole edge.
fn rim(strength: f32) -> Vec<BoxShadow> {
    let side = |x: f32, alpha: f32| BoxShadow {
        color: white_at(alpha * strength),
        offset: point(px(x), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(0.),
        inset: true,
    };
    vec![
        lip(1.5, 0.95 * strength, 0.),
        lip(-1., 0.26 * strength, 0.),
        // The light comes from the upper left: the left edge catches more of it.
        side(1., 0.34),
        side(-1., 0.12),
        BoxShadow {
            color: white_at(0.32 * strength),
            offset: point(px(0.), px(0.)),
            blur_radius: px(22.),
            spread_radius: px(0.),
            inset: true,
        },
    ]
}

pub fn overlay_shadow() -> Vec<BoxShadow> {
    let mut shadows = vec![
        BoxShadow::new(px(0.), px(32.), cast(0.58)).blur_radius(px(68.)),
        BoxShadow::new(px(0.), px(4.), cast(0.34)).blur_radius(px(10.)),
    ];
    shadows.extend(rim(0.9));
    shadows
}

/// The dock of the player: a pane of glass that floats, or a flatter one while the full
/// player is open.
pub fn dock_shadow(floating: bool) -> Vec<BoxShadow> {
    let mut shadows = vec![
        BoxShadow::new(px(0.), px(16.), cast(0.34))
            .blur_radius(px(34.))
            .spread_radius(px(-6.)),
    ];
    shadows.extend(rim(if floating { 1. } else { 0.35 }));
    shadows
}

/// The shadow of a cover tile: it falls straight down under the tile and does not reach into
/// the gutters beside it, so a column of tiles leaves no grey band on the canvas.
pub fn tile_shadow(lifted: bool) -> Vec<BoxShadow> {
    let (offset, blur, alpha) = if lifted {
        (14., 22., 0.34)
    } else {
        (8., 16., 0.26)
    };
    vec![
        BoxShadow::new(px(0.), px(offset), cast(alpha))
            .blur_radius(px(blur))
            .spread_radius(px(-8.)),
    ]
}

pub fn panel_shadow() -> Vec<BoxShadow> {
    let mut shadows = vec![
        // The pane's weight on the canvas, then the contact right under its edge.
        // It must not reach further sideways than the narrowest gutter beside a pane: the page
        // column clips it, and a clipped shadow shows as a hard edge.
        BoxShadow::new(px(0.), px(16.), cast(0.42))
            .blur_radius(px(18.))
            .spread_radius(px(-12.)),
        BoxShadow::new(px(0.), px(2.), cast(0.26)).blur_radius(px(7.)),
    ];
    shadows.extend(rim(0.8));
    shadows
}

/// `.mio-glass-panel` / `.liquid-player-dock`: the lit gradient of a resting pane.
pub fn panel_fill(strong: bool) -> Background {
    if paper() {
        return linear_gradient(
            172.,
            linear_color_stop(tint(0xffffff, 0.96), 0.),
            linear_color_stop(tint(0xf3f6f9, 0.96), 1.),
        )
        .color_space(ColorSpace::Srgb);
    }
    let (top, bottom) = if strong { (0.32, 0.11) } else { (0.25, 0.08) };
    linear_gradient(
        172.,
        linear_color_stop(white_at(top), 0.),
        linear_color_stop(
            match tints() {
                Some(tints) => rgba(tints.glass, bottom),
                None => tint(0xd7e4f0, bottom),
            },
            1.,
        ),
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
    // The cover colour, held to a depth the white text can sit on.
    let wash = accent.map(|accent| {
        let tints = Tints::of(accent);
        (tints.deep.map(|c| c * 255.), tints.wash)
    });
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
        for blob in &blobs {
            let dx = (u - blob.centre.0) / blob.radius.0;
            let dy = (v - blob.centre.1) / blob.radius.1;
            if let Some((colour, alpha)) = sample(&blob.stops, (dx * dx + dy * dy).sqrt()) {
                blend(&mut pixel, colour, alpha);
            }
        }
        // A cover colour washes the whole canvas, clouds included, so a change is plain to see.
        if let Some((wash, strength)) = wash {
            blend(&mut pixel, wash, strength);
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
