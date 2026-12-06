//! The living background: the painted canvas, the drifting refraction clouds and the slow
//! waves along the bottom. It is a view of its own with its own clock, which stops while
//! the window is inactive, covered by the full player, or motion is reduced.
use crate::skin::glass;
use gpui_kit::*;
use mio_tokens::Mode;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// 20 frames a second: the drift is slow, and every frame redraws the window.
const FRAME: Duration = Duration::from_millis(50);
const CLOUD: u32 = 96;

type Key = (Mode, Option<[u8; 3]>);

pub(super) struct Atmosphere {
    canvas: glass::Canvas,
    clouds: Option<(Key, [Arc<RenderImage>; 3])>,
    key: Key,
    playing: bool,
    covered: bool,
    corner: f32,
    phase: f32,
    drift: f32,
    stepped: Instant,
}

/// A soft cloud: `inner` at the centre, `outer` at `middle`, nothing at the rim.
fn cloud(inner: ([u8; 3], f32), outer: ([u8; 3], f32), middle: f32) -> Arc<RenderImage> {
    let pixels = image::RgbaImage::from_fn(CLOUD, CLOUD, |x, y| {
        let half = CLOUD as f32 * 0.5;
        let dx = (x as f32 + 0.5 - half) / half;
        let dy = (y as f32 + 0.5 - half) / half;
        let distance = (dx * dx + dy * dy).sqrt();
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let (colour, alpha) = if distance < middle {
            let t = distance / middle;
            (
                [0, 1, 2].map(|i| mix(f32::from(inner.0[i]), f32::from(outer.0[i]), t)),
                mix(inner.1, outer.1, t),
            )
        } else {
            // Eased to nothing, standing in for the CSS blur.
            let t = ((distance - middle) / (1. - middle)).clamp(0., 1.);
            (
                outer.0.map(f32::from),
                outer.1 * (1. - t * t * (3. - 2. * t)),
            )
        };
        // BGRA, as GPUI's render images expect.
        image::Rgba([
            colour[2] as u8,
            colour[1] as u8,
            colour[0] as u8,
            (alpha * 255.).round() as u8,
        ])
    });
    Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]))
}

fn clouds(key: Key) -> [Arc<RenderImage>; 3] {
    let strength = if key.0 == Mode::Dark { 0.55 } else { 1. };
    let glow = key.1.unwrap_or([186, 228, 255]);
    let warm = key.1.unwrap_or([255, 198, 150]);
    [
        cloud((glow, 0.52 * strength), (warm, 0.30 * strength), 0.55),
        cloud(
            ([255, 255, 255], 0.44 * strength),
            ([156, 224, 255], 0.24 * strength),
            0.54,
        ),
        cloud(
            (warm, 0.32 * strength),
            ([148, 202, 255], 0.16 * strength),
            0.56,
        ),
    ]
}

/// CSS `ease-in-out infinite alternate`: 0 to 1 and back, one way per `period`.
fn alternate(time: f32, period: f32) -> f32 {
    let t = (time / period).rem_euclid(2.);
    let t = if t > 1. { 2. - t } else { t };
    t * t * (3. - 2. * t)
}

impl Atmosphere {
    pub(super) fn new(mode: Mode, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(FRAME).await;
                let alive = this.update_in(cx, |this, window, cx| {
                    if this.covered || cx.reduce_motion() || !window.is_window_active() {
                        return;
                    }
                    this.advance();
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
        Self {
            canvas: Default::default(),
            clouds: None,
            key: (mode, None),
            playing: false,
            covered: false,
            corner: crate::platform::corner(),
            phase: 0.,
            drift: 0.,
            stepped: Instant::now(),
        }
    }

    fn advance(&mut self) {
        let now = Instant::now();
        let seconds = now.duration_since(self.stepped).as_secs_f32().min(0.1);
        self.stepped = now;
        self.drift += seconds;
        let energy = self.energy();
        let rate = if self.playing {
            0.014 + energy * 0.03
        } else {
            0.004
        };
        self.phase += rate * seconds * 60.;
    }

    fn energy(&self) -> f32 {
        if self.playing {
            0.25 + 0.12 * (self.phase * 2.2).sin()
        } else {
            0.
        }
    }

    /// What the window currently shows; a change repaints at once.
    pub(super) fn follow(
        &mut self,
        mode: Mode,
        accent: Option<[u8; 3]>,
        playing: bool,
        covered: bool,
        cx: &mut Context<Self>,
    ) {
        let key = (mode, accent);
        self.covered = covered;
        let corner = crate::platform::corner();
        if self.key != key || self.playing != playing || self.corner != corner {
            self.corner = corner;
            self.key = key;
            self.playing = playing;
            cx.notify();
        }
    }
}

fn waves(phase: f32, energy: f32, playing: bool, corner: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let width = f32::from(bounds.size.width);
            let height = f32::from(bounds.size.height);
            let at = |x: f32, y: f32| bounds.origin + point(px(x), px(y));
            for layer in 0..2 {
                let base = height * if layer == 0 { 0.68 } else { 0.76 };
                let amplitude = if playing { 26. + energy * 55. } else { 12. }
                    * if layer == 0 { 1. } else { 0.75 };
                let y = |x: f32| {
                    base + (x * 0.0032 + phase + layer as f32 * 1.7).sin() * amplitude
                        + (x * 0.006 - phase * 0.7).cos() * amplitude * 0.45
                };
                let mut path = PathBuilder::fill();
                path.move_to(at(0., y(0.)));
                let mut x = 24.;
                while x < width {
                    path.line_to(at(x, y(x)));
                    x += 24.;
                }
                path.line_to(at(width, y(width)));
                path.line_to(at(width, height - corner));
                path.curve_to(at(width - corner, height), at(width, height));
                path.line_to(at(corner, height));
                path.curve_to(at(0., height - corner), at(0., height));
                path.close();
                if let Ok(path) = path.build() {
                    window.paint_path(
                        path,
                        if layer == 0 {
                            Hsla::from(rgb(0xdcf0ff)).opacity(0.034)
                        } else {
                            Hsla::from(rgb(0xffe0c6)).opacity(0.028)
                        },
                    );
                }
            }
        },
    )
    .absolute()
    .size_full()
}

impl Render for Atmosphere {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut retired = Vec::new();
        let base = self.canvas.image(self.key.0, self.key.1, &mut retired);
        if self.clouds.as_ref().is_none_or(|(key, _)| *key != self.key) {
            if let Some((_, old)) = self.clouds.replace((self.key, clouds(self.key))) {
                retired.extend(old);
            }
        }
        for image in retired {
            let _ = window.drop_image(image);
        }
        let [first, second, third] = match &self.clouds {
            Some((_, images)) => images.clone(),
            None => clouds(self.key),
        };
        let view = window.viewport_size();
        let (width, height) = (f32::from(view.width), f32::from(view.height));
        // Linear sampling at an image's edge picks up half a texel of whatever lies next to
        // it in the texture atlas (a cover, say), which draws a faint line across the page.
        // The outer texel of a cloud is all but transparent, so it is cut off.
        let place = |image: Arc<RenderImage>, left: f32, top: f32, w: f32, h: f32| {
            let (x, y) = (w / CLOUD as f32, h / CLOUD as f32);
            div()
                .absolute()
                .left(px(left + x))
                .top(px(top + y))
                .w(px(w - 2. * x))
                .h(px(h - 2. * y))
                .overflow_hidden()
                .child(
                    img(image)
                        .absolute()
                        .left(px(-x))
                        .top(px(-y))
                        .w(px(w))
                        .h(px(h))
                        .object_fit(ObjectFit::Fill),
                )
        };
        // `driftCloudA` / `driftCloudB`; the margins stand in for the 44px blur.
        let a = alternate(self.drift, 16.);
        let b = alternate(self.drift, 20.);
        let corner = self.corner;
        let (scale_a, scale_b) = (1. + 0.08 * a, 1.04 - 0.08 * b);
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .overflow_hidden()
            .rounded(px(corner))
            .child(
                img(base)
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .rounded(px(corner))
                    .object_fit(ObjectFit::Fill),
            )
            .child(place(
                first,
                -99. + 26. * a,
                height * 0.14 - 44. - 18. + 62. * a,
                348. * scale_a,
                368. * scale_a,
            ))
            .child(place(
                second,
                -89. + 12. - 22. * b,
                height * 0.54 - 44. + 20. - 68. * b,
                318. * scale_b,
                348. * scale_b,
            ))
            .child(place(
                third,
                width * 0.95 - 624.,
                height * 0.16 - 44.,
                668.,
                568.,
            ))
            .child(waves(self.phase, self.energy(), self.playing, corner))
    }
}
