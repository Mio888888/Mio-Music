//! Native counterpart of the reference's Mio text-particle convergence and three-second skip.
//! The fixed Arial-Black mask is sampled once; no per-frame text rasterization or disk writes.
use super::*;
use crate::skin::glass;
use std::sync::OnceLock;

fn text_points() -> &'static [(f32, f32)] {
    static POINTS: OnceLock<Vec<(f32, f32)>> = OnceLock::new();
    POINTS.get_or_init(|| {
        let image = image::load_from_memory(include_bytes!("../../assets/welcome/mio-mask.png"))
            .expect("bundled welcome mask")
            .to_rgba8();
        (0..image.height())
            .step_by(4)
            .flat_map(|y| {
                let image = &image;
                (0..image.width()).step_by(4).filter_map(move |x| {
                    (image.get_pixel(x, y).0[3] > 128).then_some((x as f32 - 300., y as f32 - 150.))
                })
            })
            .collect()
    })
}

impl Mio {
    pub(super) fn finish_welcome(&mut self, cx: &mut Context<Self>) {
        // Replace the splash route: Back must never restart the startup countdown.
        self.navigation = Navigation::new();
        self.ensure_online_discovery(cx);
        cx.notify();
    }
    pub(super) fn welcome_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let elapsed = self.welcome_started.elapsed().as_secs_f32();
        let reduced = cx.reduce_motion();
        let elapsed = if reduced { elapsed + 2. } else { elapsed };
        if elapsed >= 5. {
            let entity = cx.entity().downgrade();
            cx.defer(move |cx| {
                let _ = entity.update(cx, |this, cx| this.finish_welcome(cx));
            });
        }
        // Inactive windows do not paint particles continuously; wake completes elapsed time.
        if window.is_window_active() {
            window.request_animation_frame();
        }
        let brand = color(self.ui_colors(), "--td-brand-color");
        let started = self.welcome_started;
        // The whole screen eases in, and out again as it hands over to the app.
        let fade = (elapsed / 0.7).min((5. - elapsed) / 0.5).clamp(0., 1.);
        let corner = crate::platform::corner();
        div()
            .id("welcome-page")
            .size_full()
            .relative()
            .rounded(px(corner))
            .overflow_hidden()
            .opacity(fade)
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        let t = if reduced {
                            2.
                        } else {
                            started.elapsed().as_secs_f32()
                        };
                        let width = f32::from(bounds.size.width);
                        let height = f32::from(bounds.size.height);
                        let scale = (width / 600.).min(height / 500.).min(1.5);
                        let convergence = (1. - (-1.5 * t).exp()).clamp(0., 1.);
                        let center = point(
                            bounds.origin.x + px(width * 0.5),
                            bounds.origin.y + px(height * 0.44),
                        );
                        let dot = |window: &mut Window, x: f32, y: f32, r: f32, tint: Hsla| {
                            window.paint_quad(PaintQuad {
                                bounds: Bounds::new(
                                    point(center.x + px(x - r), center.y + px(y - r)),
                                    size(px(r * 2.), px(r * 2.)),
                                ),
                                corner_radii: Corners::all(px(r)),
                                background: tint.into(),
                                border_widths: Edges::all(px(0.)),
                                border_color: transparent_black(),
                                border_style: BorderStyle::Solid,
                            });
                        };
                        let ring = |window: &mut Window, r: f32, tint: Hsla| {
                            window.paint_quad(PaintQuad {
                                bounds: Bounds::new(
                                    point(center.x - px(r), center.y - px(r)),
                                    size(px(r * 2.), px(r * 2.)),
                                ),
                                corner_radii: Corners::all(px(r)),
                                background: transparent_black().into(),
                                border_widths: Edges::all(px(1.)),
                                border_color: tint,
                                border_style: BorderStyle::Solid,
                            });
                        };
                        // A pool of light behind the wordmark: stacked discs, widest first.
                        let glow = 0.4 + 0.6 * convergence;
                        for layer in 0..7 {
                            let radius = (300. - layer as f32 * 36.) * scale;
                            dot(
                                window,
                                0.,
                                -6. * scale,
                                radius,
                                glass::glass_at(0.012 * glow),
                            );
                        }
                        // Two rings of glass spread from the centre as the dots arrive.
                        for (index, delay) in [0., 0.45].into_iter().enumerate() {
                            let age = ((t - delay) / 2.4).clamp(0., 1.);
                            if age > 0. && age < 1. {
                                let eased = 1. - (1. - age).powi(3);
                                ring(
                                    window,
                                    (60. + eased * 330. + index as f32 * 24.) * scale,
                                    crate::skin::glass::sheet((1. - age) * 0.3),
                                );
                            }
                        }
                        // Fixed phases make the native animation reproducible, with a bounded scene.
                        for i in 0..160 {
                            let phase = i as f32 * 2.399963;
                            let x = phase.sin() * width * 0.55 + (t * 0.22 + phase).sin() * 14.;
                            let y = (phase * 1.73).cos() * height * 0.55
                                + (t * 0.35 + phase).cos() * 16.;
                            let r = 1.5 + (phase.sin() + 1.) * 1.5;
                            // Each drifts in and out of focus, with a soft halo of its own.
                            let focus = 0.6 + 0.4 * (t * 0.8 + phase * 3.).sin();
                            dot(window, x, y, r * 2.6, brand.opacity(0.035 * focus));
                            dot(window, x, y, r, brand.opacity(0.14 * focus));
                        }
                        for (i, (x, y)) in text_points().iter().enumerate() {
                            let phase = i as f32 * 2.399963;
                            let drift = (1. - convergence) * 320. * scale;
                            let (px_, py_) = (x * scale, y * scale);
                            // Once settled, a band of light sweeps across the letters.
                            let sweep = ((px_ + py_ * 0.45) * 0.012 - t * 1.6).cos();
                            let lit = if convergence > 0.95 {
                                sweep.max(0.).powi(8)
                            } else {
                                0.
                            };
                            let x = px_ + phase.cos() * drift;
                            let y = py_ + phase.sin() * drift + (t * 1.2).sin() * 3.;
                            dot(
                                window,
                                x,
                                y,
                                (1.4 + lit * 0.55) * scale.max(0.65),
                                brand.opacity((0.55 + convergence * 0.4 + lit * 0.3).min(1.)),
                            );
                        }
                    },
                )
                .size_full(),
            )
            // The loading beat, in a capsule of glass.
            .child(
                div()
                    .absolute()
                    .bottom(px(112.))
                    .left(px(0.))
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .px(px(16.))
                            .py(px(9.))
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .rounded_full()
                            .bg(glass::glass_at(0.12))
                            .border_1()
                            .border_color(glass::glass_at(0.26))
                            .shadow(glass::dock_shadow(false))
                            .children((0..5).map(|i| {
                                div()
                                    .w(px(4.))
                                    .h(px(if reduced {
                                        14.
                                    } else {
                                        8. + ((elapsed * 3. + i as f32 * 0.9).sin() + 1.) * 7.
                                    }))
                                    .rounded(px(2.))
                                    .bg(crate::skin::glass::sheet(0.88))
                            })),
                    ),
            )
            .when(elapsed >= 2., |body| {
                let remaining = (5. - elapsed).ceil().max(0.) as u32;
                body.child(
                    div()
                        .absolute()
                        .bottom(px(54.))
                        .left(px(0.))
                        .w_full()
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .id("welcome-skip")
                                .relative()
                                .h(px(34.))
                                .px(px(20.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .overflow_hidden()
                                .cursor_pointer()
                                .bg(glass::glass_at(0.12))
                                .border_1()
                                .border_color(glass::glass_at(0.3))
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(crate::skin::glass::sheet(0.92))
                                .hover(|style| style.bg(glass::glass_at(0.22)))
                                .active(|style| style.opacity(0.88))
                                // The time that is left runs out along the pill.
                                .child(
                                    div()
                                        .absolute()
                                        .top_0()
                                        .bottom_0()
                                        .left_0()
                                        .w(relative(((elapsed - 2.) / 3.).clamp(0., 1.)))
                                        .rounded_full()
                                        .bg(glass::glass_at(0.16)),
                                )
                                .child(div().relative().child(format!(
                                    "{} {}s",
                                    self.t("music.welcome.skip"),
                                    remaining
                                )))
                                .on_click(cx.listener(|this, _, _, cx| this.finish_welcome(cx))),
                        ),
                )
            })
    }
}
