//! The living background: the painted canvas, the drifting refraction clouds and the slow
//! waves along the bottom. It is a view of its own with its own clock, which stops while
//! the window is inactive, covered by the full player, or motion is reduced.
use super::{
    backdrop_media,
    backdrop_video::{self, Video},
};
use crate::skin::glass;
use gpui_kit::*;
use mio_core::window_backdrop::{Kind, Medium, WindowBackdrop, medium};
use mio_tokens::Mode;
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

/// 20 frames a second: the drift is slow, and every frame redraws the window.
const FRAME: Duration = Duration::from_millis(50);
const CLOUD: u32 = 96;
/// A picture that is not the atmosphere is checked this often; nothing in it moves.
const IDLE: Duration = Duration::from_millis(250);
/// A video, or a picture fading into the next, redraws at about 30 frames a second.
const MOTION: Duration = Duration::from_millis(33);
/// How long a picture takes to fade into the next.
const FADE: Duration = Duration::from_millis(900);

type Key = (Mode, Option<[u8; 3]>);

/// The picture of the song or of the user's rotation, with the one it is replacing.
#[derive(Default)]
struct Stage {
    current: Option<Arc<RenderImage>>,
    /// Still drawn under `current` while it fades in.
    outgoing: Option<Arc<RenderImage>>,
    fading_since: Option<Instant>,
}

/// Where the user's rotation of pictures and videos stands.
struct Slides {
    /// The entry that is loaded next.
    next: usize,
    /// Since when the picture on the stage is shown.
    since: Instant,
    loading: bool,
    video: Option<Video>,
    /// The next frame of the playing video is the first of it: it fades in.
    first_frame: bool,
    /// Consecutive entries that could not be shown; when every one failed, the rotation stops.
    failures: usize,
    /// Changes with the list, so that a picture still being decoded for an old one is dropped.
    generation: u64,
}

impl Default for Slides {
    fn default() -> Self {
        Self {
            next: 0,
            since: Instant::now(),
            loading: false,
            video: None,
            first_frame: false,
            failures: 0,
            generation: 0,
        }
    }
}

pub(super) struct Atmosphere {
    backdrop: WindowBackdrop,
    stage: Stage,
    slides: Slides,
    /// Encoded cover of the song that is on, with a number that changes with each song.
    cover: Option<(u64, Arc<Vec<u8>>)>,
    shown_cover: Option<u64>,
    loading_cover: Option<u64>,
    /// Images to give back to the renderer at the next frame.
    retired: Vec<Arc<RenderImage>>,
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
            let mut wait = FRAME;
            loop {
                cx.background_executor().timer(wait).await;
                match this.update_in(cx, |this, window, cx| {
                    this.tick(window, cx);
                    this.period()
                }) {
                    Ok(next) => wait = next,
                    Err(_) => break,
                }
            }
        })
        .detach();
        Self {
            backdrop: WindowBackdrop::default(),
            stage: Stage::default(),
            slides: Slides::default(),
            cover: None,
            shown_cover: None,
            loading_cover: None,
            retired: Vec::new(),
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
        backdrop: &WindowBackdrop,
        cx: &mut Context<Self>,
    ) {
        let key = (mode, accent);
        self.covered = covered;
        let corner = crate::platform::corner();
        let mut changed = false;
        if self.backdrop != *backdrop {
            self.reset_backdrop();
            self.backdrop = backdrop.clone();
            changed = true;
        }
        if changed || self.key != key || self.playing != playing || self.corner != corner {
            self.corner = corner;
            self.key = key;
            self.playing = playing;
            cx.notify();
        }
    }

    /// The encoded cover of the song that is on, or `None` while there is none.
    pub(super) fn set_cover(&mut self, cover: Option<(u64, Arc<Vec<u8>>)>, cx: &mut Context<Self>) {
        if self.cover.as_ref().map(|c| c.0) != cover.as_ref().map(|c| c.0) {
            self.cover = cover;
            cx.notify();
        }
    }

    /// Forgets what the stage and the rotation show, as when the kind or the list changes.
    fn reset_backdrop(&mut self) {
        self.retired.extend(self.stage.current.take());
        self.retired.extend(self.stage.outgoing.take());
        self.stage.fading_since = None;
        self.shown_cover = None;
        self.loading_cover = None;
        let generation = self.slides.generation + 1;
        self.slides = Slides {
            generation,
            ..Slides::default()
        };
    }

    /// Puts a picture on the stage, fading from the one that is there or replacing it.
    fn present(&mut self, image: Arc<RenderImage>, fade: bool) {
        if fade && self.stage.current.is_some() {
            self.retired.extend(self.stage.outgoing.take());
            self.stage.outgoing = self.stage.current.take();
            self.stage.fading_since = Some(Instant::now());
        } else {
            self.retired.extend(self.stage.current.take());
        }
        self.stage.current = Some(image);
    }

    fn period(&self) -> Duration {
        match self.backdrop.kind {
            Kind::Living => FRAME,
            Kind::Song | Kind::Custom
                if self.stage.outgoing.is_some() || self.slides.video.is_some() =>
            {
                MOTION
            }
            _ => IDLE,
        }
    }

    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let running = !(self.covered || cx.reduce_motion() || !window.is_window_active());
        match self.backdrop.kind {
            Kind::Living => {
                if running {
                    self.advance();
                    cx.notify();
                }
            }
            Kind::Song => self.sync_cover(cx),
            Kind::Custom => self.step_slides(running, cx),
            _ => {}
        }
        if let Some(since) = self.stage.fading_since {
            if since.elapsed() >= FADE {
                self.stage.fading_since = None;
                self.retired.extend(self.stage.outgoing.take());
            }
            cx.notify();
        }
    }

    /// Loads the cover of the song that is on, once per song.
    fn sync_cover(&mut self, cx: &mut Context<Self>) {
        let want = self.cover.as_ref().map(|cover| cover.0);
        if want == self.shown_cover || (want.is_some() && want == self.loading_cover) {
            return;
        }
        let Some((id, bytes)) = self.cover.clone() else {
            self.reset_backdrop();
            return;
        };
        self.loading_cover = Some(id);
        let task = cx
            .background_executor()
            .spawn(async move { backdrop_media::cover(&bytes) });
        cx.spawn(async move |this, cx| {
            let image = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.loading_cover != Some(id) {
                    return;
                }
                this.loading_cover = None;
                this.shown_cover = Some(id);
                match image {
                    Some(image) => this.present(image, true),
                    None => {
                        this.retired.extend(this.stage.current.take());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Moves the rotation on: the first entry, the next one when the picture has been shown for
    /// its time or the video has ended, and the frames of a playing video.
    fn step_slides(&mut self, running: bool, cx: &mut Context<Self>) {
        let count = self.backdrop.media.len();
        if count == 0 {
            if self.stage.current.is_some() {
                self.reset_backdrop();
            }
            return;
        }
        if self.slides.failures >= count {
            return;
        }
        if let Some(video) = &self.slides.video {
            video.set_paused(!running);
            match video.poll() {
                Some(backdrop_video::Event::Frame(frame)) => {
                    if let Some(image) = backdrop_media::frame(frame) {
                        let fade = std::mem::take(&mut self.slides.first_frame);
                        self.slides.failures = 0;
                        self.present(image, fade);
                        cx.notify();
                    }
                }
                Some(backdrop_video::Event::Ended) => self.slides.video = None,
                Some(backdrop_video::Event::Failed) => {
                    self.slides.video = None;
                    self.slides.failures += 1;
                }
                None => {}
            }
            return;
        }
        if self.slides.loading {
            return;
        }
        let due = self.stage.current.is_none()
            || (count > 1
                && running
                && self.slides.since.elapsed()
                    >= Duration::from_secs(self.backdrop.interval.into()));
        if due {
            self.start_slide(cx);
        }
    }

    fn start_slide(&mut self, cx: &mut Context<Self>) {
        let count = self.backdrop.media.len();
        let index = self.slides.next % count;
        self.slides.next = (index + 1) % count;
        let path = PathBuf::from(&self.backdrop.media[index]);
        self.slides.since = Instant::now();
        match medium(&path) {
            Some(Medium::Video) => {
                self.slides.video = Some(Video::open(path, count == 1));
                self.slides.first_frame = true;
            }
            Some(Medium::Image) => {
                self.slides.loading = true;
                let generation = self.slides.generation;
                let task = cx
                    .background_executor()
                    .spawn(async move { backdrop_media::still(&path) });
                cx.spawn(async move |this, cx| {
                    let image = task.await;
                    let _ = this.update(cx, |this, cx| {
                        if this.slides.generation != generation {
                            return;
                        }
                        this.slides.loading = false;
                        match image {
                            Some(image) => {
                                this.slides.failures = 0;
                                this.slides.since = Instant::now();
                                this.present(image, true);
                            }
                            None => this.slides.failures += 1,
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            None => self.slides.failures += 1,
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

/// A picture drawn to cover the window, cropped (never stretched) and clipped to its corners.
fn cover_fit(image: Arc<RenderImage>, corner: f32, opacity: f32) -> impl IntoElement {
    let corners = Corners::all(px(corner));
    div()
        .absolute()
        .inset_0()
        .size_full()
        .opacity(opacity)
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let size = image.size(0);
                    if size.width.0 <= 0 || size.height.0 <= 0 {
                        return;
                    }
                    let image_bounds = ObjectFit::Cover.get_bounds(bounds, size);
                    let _ =
                        window.paint_image(bounds, image_bounds, corners, image.clone(), 0, false);
                },
            )
            .size_full(),
        )
}

impl Render for Atmosphere {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let kind = self.backdrop.kind;
        let living = kind == Kind::Living;
        let staged = matches!(kind, Kind::Song | Kind::Custom) && self.stage.current.is_some();
        // The painted canvas is the ground of the atmosphere, of the theme colour, and of a
        // picture that is not there (yet).
        let canvas_ground = matches!(kind, Kind::Living | Kind::Theme)
            || (matches!(kind, Kind::Song | Kind::Custom) && !staged);
        let mut retired = std::mem::take(&mut self.retired);
        let base = canvas_ground.then(|| self.canvas.image(self.key.0, self.key.1, &mut retired));
        if !living {
            if let Some((_, old)) = self.clouds.take() {
                retired.extend(old);
            }
        } else if self.clouds.as_ref().is_none_or(|(key, _)| *key != self.key) {
            if let Some((_, old)) = self.clouds.replace((self.key, clouds(self.key))) {
                retired.extend(old);
            }
        }
        for image in retired {
            let _ = window.drop_image(image);
        }
        let view = window.viewport_size();
        let (width, height) = (f32::from(view.width), f32::from(view.height));
        let corner = self.corner;
        let mut root = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .overflow_hidden()
            .rounded(px(corner));
        if let Some(base) = base {
            root = root.child(
                img(base)
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .rounded(px(corner))
                    .object_fit(ObjectFit::Fill),
            );
        }
        match kind {
            Kind::White | Kind::Black => {
                let fill = if kind == Kind::White {
                    white()
                } else {
                    black()
                };
                return root.child(div().absolute().size_full().rounded(px(corner)).bg(fill));
            }
            Kind::Acrylic => {
                // The desktop is blurred by the system behind the window; this only tints it so
                // the white ink of the interface stays readable.
                return root.child(
                    div()
                        .absolute()
                        .size_full()
                        .rounded(px(corner))
                        .bg(Hsla::from(rgb(0x0f1620)).opacity(0.25 + self.backdrop.dim * 0.75)),
                );
            }
            _ => {}
        }
        if staged {
            let fading = self
                .stage
                .fading_since
                .map(|since| (since.elapsed().as_secs_f32() / FADE.as_secs_f32()).clamp(0., 1.));
            if let Some(outgoing) = self.stage.outgoing.clone() {
                root = root.child(cover_fit(outgoing, corner, 1.));
            }
            if let Some(current) = self.stage.current.clone() {
                root = root.child(cover_fit(current, corner, fading.unwrap_or(1.)));
            }
            return root.child(
                div()
                    .absolute()
                    .size_full()
                    .rounded(px(corner))
                    .bg(black().opacity(self.backdrop.dim)),
            );
        }
        if !living {
            return root;
        }
        let [first, second, third] = match &self.clouds {
            Some((_, images)) => images.clone(),
            None => clouds(self.key),
        };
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
        let (scale_a, scale_b) = (1. + 0.08 * a, 1.04 - 0.08 * b);
        root.child(place(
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
