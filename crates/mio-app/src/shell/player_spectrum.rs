use super::*;

/// Points the analyser's range is sampled at, low to high.
const POINTS: usize = 12;
/// The analyser bands in use: the first 104 of 128 (up to about 15 kHz).
const BANDS: usize = 104;
/// How many dB under the loudest recent point still show; anything quieter lies flat.
const WINDOW_DB: f64 = 38.;
/// The three ribbons: the sample points each one listens to (lows, mids, highs).
const RIBBONS: [(usize, usize); 3] = [(0, 3), (3, 7), (7, 12)];

/// Three ribbons of light swaying along the top of the bar. Each one swells with the loudness
/// of its own part of the spectrum: lows, mids or highs.
pub(super) struct Spectrum {
    pub target: [f64; 128],
    shown: [f64; 128],
    /// Each ribbon's height, 0..1, eased.
    energy: [f32; 3],
    /// Advances every frame; the ribbons travel with it.
    phase: f32,
    /// The loudest recent point in dB, slowly forgotten; the window hangs under it, so loud
    /// and quiet passages both keep their movement.
    top: Option<f64>,
    pub last_frame: Option<Instant>,
    pub generation: u64,
}
impl Default for Spectrum {
    fn default() -> Self {
        Self {
            target: [-80.; 128],
            shown: [-80.; 128],
            energy: [0.; 3],
            phase: 0.,
            top: None,
            last_frame: None,
            generation: 0,
        }
    }
}
impl Spectrum {
    pub fn tick(&mut self, playing: bool) -> bool {
        if !playing {
            let changed = self.energy.iter().any(|v| *v > 0.001);
            let generation = self.generation;
            *self = Self {
                generation,
                ..Default::default()
            };
            return changed;
        }
        for i in 0..128 {
            let target = self.target[i].clamp(-80., 10.);
            let prev = self.shown[i];
            let retain = if target > prev { 0.25 } else { 0.82 };
            self.shown[i] = prev * retain + target * (1. - retain);
        }
        let mut adjusted = [0f64; BANDS];
        for (b, out) in adjusted.iter_mut().enumerate() {
            let (lo, hi) = (b.saturating_sub(8), (b + 8).min(BANDS - 1));
            let around = self.shown[lo..=hi].iter().sum::<f64>() / (hi - lo + 1) as f64;
            *out = self.shown[b] + 0.3 * (self.shown[b] - around);
        }
        let mut db = [0f64; POINTS];
        let mut loudest = f64::MIN;
        for (i, out) in db.iter_mut().enumerate() {
            let along = i as f64 / (POINTS - 1) as f64;
            let pos = along * (BANDS - 2) as f64;
            let b = pos.floor() as usize;
            let f = pos - b as f64;
            // Highs carry less energy; a tilt lifts them back into view.
            *out = adjusted[b] * (1. - f) + adjusted[b + 1] * f + 12. * along;
            loudest = loudest.max(*out);
        }
        let top = self.top.map_or(loudest, |top| loudest.max(top - 0.12));
        self.top = Some(top);
        let level =
            |db: f64| (((db - (top - WINDOW_DB)) / WINDOW_DB).clamp(0., 1.)).powf(1.7) as f32;
        for (k, &(from, to)) in RIBBONS.iter().enumerate() {
            let mean = db[from..to].iter().map(|v| level(*v)).sum::<f32>() / (to - from) as f32;
            self.energy[k] = self.energy[k] * 0.75 + mean * 0.25;
        }
        self.phase += 0.05;
        true
    }
}
/// `from` lifted toward white by `t` (0..1).
fn toward_white(from: Hsla, t: f32) -> Hsla {
    Hsla {
        h: from.h,
        s: from.s * (1. - t),
        l: from.l + (1. - from.l) * t,
        a: 1.,
    }
}
/// How far a ribbon may swing above the bar, in pixels.
const REACH: f32 = 90.;

/// What a frame of the ribbons needs to paint, wherever it is painted.
#[derive(Clone, Copy)]
pub(super) struct Ribbons {
    energy: [f32; 3],
    phase: f32,
    tints: [Hsla; 3],
}
impl Ribbons {
    /// Paints the ribbons across `width` from `left`, swaying about the line `mid`, with every
    /// colour scaled by `alpha`.
    pub(super) fn paint(
        &self,
        window: &mut Window,
        left: Pixels,
        mid: Pixels,
        width: f32,
        alpha: f32,
    ) {
        let at = |x: f32, y: f32| point(left + px(x), mid + px(y));
        for (k, tint) in self.tints.iter().enumerate() {
            let kf = k as f32;
            // Raised by a power under one, so a moderate level already swings high.
            let amp = self.energy[k].powf(0.6) * REACH * 0.95;
            let phase = self.phase;
            let sway = 0.6 + 0.4 * (phase * 0.7 + kf).cos();
            // The ribbon is a sine that swells in the middle and dies away at both ends; each
            // one has its own wavelength and speed.
            let wave = |x: f32| {
                let u = x / width * 2. - 1.;
                let envelope = (-u * u * 3.2).exp();
                amp * envelope
                    * (x / width * std::f32::consts::PI * (3. + kf) + phase * (1. + kf * 0.4)).sin()
                    * sway
            };
            let samples = (width / 4.).ceil() as usize;
            let xs = (0..=samples).map(|s| (s as f32 * 4.).min(width));
            // The ribbon's body, above the midline and its mirror below.
            for sign in [1., -1.] {
                let mut body = PathBuilder::fill();
                body.move_to(at(0., 0.));
                for x in xs.clone() {
                    body.line_to(at(x, -sign * wave(x)));
                }
                body.line_to(at(width, 0.));
                body.close();
                if let Ok(path) = body.build() {
                    window.paint_path(path, tint.opacity(0.18 * alpha));
                }
            }
            let mut line = PathBuilder::stroke(px(1.4));
            line.move_to(at(0., -wave(0.)));
            for x in xs {
                line.line_to(at(x, -wave(x)));
            }
            if let Ok(path) = line.build() {
                window.paint_path(path, tint.opacity(0.8 * alpha));
            }
        }
    }
}

impl Mio {
    /// The ribbons of this frame, when the full player shows them.
    pub(super) fn ribbons(&self) -> Option<Ribbons> {
        if !self.audio_visualization || self.player.status != Status::Playing {
            return None;
        }
        // The ribbons take the cover's colour: the lows the colour itself, the mids a turn
        // around the colour wheel, the highs nearly white.
        let tints = match self.theme_palette() {
            Some(palette) => {
                let main = palette.main;
                let turned = Hsla {
                    h: (main.h + 0.11).fract(),
                    s: main.s.max(0.45),
                    ..main
                };
                [
                    toward_white(main, 0.4),
                    toward_white(turned, 0.45),
                    toward_white(main, 0.88),
                ]
            }
            None => [
                hsla(0.02, 1., 0.79, 1.),
                hsla(0.73, 1., 0.79, 1.),
                hsla(0.03, 1., 0.93, 1.),
            ],
        };
        Some(Ribbons {
            energy: self.player_spectrum.energy,
            phase: self.player_spectrum.phase,
            tints,
        })
    }

    pub(super) fn player_spectrum(&self, height: f32) -> impl IntoElement {
        let ribbons = self.ribbons();
        let idle = self.player_motion.idle_visibility;
        let player_height = mio_tokens::player_height(height);
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let Some(ribbons) = ribbons else {
                    return;
                };
                // The canvas's foot is 10px behind the bar: the midline is the bar's top edge.
                ribbons.paint(
                    window,
                    bounds.origin.x,
                    bounds.origin.y + bounds.size.height - px(10.),
                    f32::from(bounds.size.width),
                    1.,
                );
            },
        )
        .absolute()
        .left_0()
        .w_full()
        .h(px(REACH + 10.))
        // The spectrum rides on the bar's top edge, tucks 10px behind it and follows the bar
        // down as it leaves.
        .bottom(px(player_height - 10. - player_height * idle))
        .opacity(1.)
        .into_any_element()
    }
}
