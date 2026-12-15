//! The liquid icon rail: a glass pane whose edge swells towards the current destination and,
//! faintly, towards the pointer. The motion is the design's spring, stepped at 60 Hz.
use super::*;
use crate::skin::glass::SIDEBAR_WIDTH;

/// Width of the straight pane (`W_BASE`).
const BASE: f32 = 80.;
/// The gentle swell of the current item and of the pointer.
const SWELL: f32 = 15.;
const SPREAD: f32 = 112.;
const HOVER_SWELL: f32 = 4.5;
const HOVER_SPREAD: f32 = 90.;
const STIFFNESS: f32 = 0.115;
const DAMPING: f32 = 0.77;
const ITEM: f32 = 40.;
const GAP: f32 = 20.;
/// The space under the floating player dock.
const DOCK_MARGIN: f32 = 10.;

#[derive(Clone, Copy, Default)]
pub(super) struct RailSpring {
    y: f32,
    velocity: f32,
    /// How far the swell of the current item has grown, 0 to 1.
    presence: f32,
    hover_y: f32,
    hover_target: f32,
    hover: f32,
    hover_on: bool,
    stepped: Option<Instant>,
}

impl RailSpring {
    /// Advance towards the targets; returns whether anything is still moving.
    fn step(&mut self, target: Option<f32>, reduced: bool) -> bool {
        let now = Instant::now();
        let Some(last) = self.stepped else {
            self.stepped = Some(now);
            self.y = target.unwrap_or(0.);
            self.presence = if target.is_some() { 1. } else { 0. };
            return false;
        };
        let frames = (now.duration_since(last).as_secs_f32() * 60.).round() as u32;
        if frames > 0 {
            self.stepped = Some(now);
        }
        let want = if target.is_some() { 1. } else { 0. };
        let hover_want = if self.hover_on { HOVER_SWELL } else { 0. };
        let target = target.unwrap_or(self.y);
        // Coming back after a pause is one step, not a leap through the whole gap.
        for _ in 0..if frames > 12 { 1 } else { frames } {
            self.velocity = (self.velocity + (target - self.y) * STIFFNESS) * DAMPING;
            self.y += self.velocity;
            self.presence += (want - self.presence) * 0.16;
            self.hover_y += (self.hover_target - self.hover_y) * 0.2;
            self.hover += (hover_want - self.hover) * 0.16;
        }
        let moving = (target - self.y).abs() > 0.1
            || self.velocity.abs() > 0.05
            || (want - self.presence).abs() > 0.01
            || (hover_want - self.hover).abs() > 0.05
            || (self.hover > 0.05 && (self.hover_target - self.hover_y).abs() > 0.3);
        if !moving || reduced {
            self.y = target;
            self.velocity = 0.;
            self.presence = want;
            self.hover = hover_want;
            self.hover_y = self.hover_target;
            return false;
        }
        true
    }
}

/// The raised-cosine bump the design shapes its edge with.
fn bell(distance: f32, radius: f32) -> f32 {
    if distance.abs() >= radius {
        0.
    } else {
        0.5 * (1. + (std::f32::consts::PI * distance / radius).cos())
    }
}

#[derive(Clone, Copy)]
struct Shape {
    y: f32,
    swell: f32,
    spread: f32,
    hover_y: f32,
    hover: f32,
}

impl Shape {
    fn edge(&self, y: f32) -> f32 {
        BASE + self.swell * bell(y - self.y, self.spread)
            + self.hover * bell(y - self.hover_y, HOVER_SPREAD)
    }
}

fn pane(shape: Shape, corner: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let height = f32::from(bounds.size.height);
            let at = |x: f32, y: f32| bounds.origin + point(px(x), px(y));
            let mut ys = vec![0.];
            let mut y = 3.;
            while y < height {
                ys.push(y);
                y += 3.;
            }
            ys.push(height);
            let stroke = |window: &mut Window, shift: f32, width: f32, tint: Hsla| {
                let mut path = PathBuilder::stroke(px(width));
                path.move_to(at(shape.edge(0.) + shift, 0.));
                for &y in &ys[1..] {
                    path.line_to(at(shape.edge(y) + shift, y));
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, tint);
                }
            };
            let mut fill = PathBuilder::fill();
            fill.move_to(at(0., corner));
            fill.curve_to(at(corner, 0.), at(0., 0.));
            for &y in &ys {
                fill.line_to(at(shape.edge(y), y));
            }
            fill.line_to(at(corner, height));
            fill.curve_to(at(0., height - corner), at(0., height));
            fill.close();
            if let Ok(path) = fill.build() {
                window.paint_path(
                    path,
                    linear_gradient(
                        90.,
                        linear_color_stop(crate::skin::glass::glass_at(0.115), 0.),
                        linear_color_stop(Hsla::from(rgb(0xe4f4ff)).opacity(0.17), 1.),
                    ),
                );
            }
            // Inner caustic, rim, then the bright crest over the swell.
            stroke(window, -2., 1.5, Hsla::from(rgb(0xdcf2ff)).opacity(0.20));
            stroke(window, 0., 1., crate::skin::glass::glass_at(0.28));
            if shape.swell > 0.5 {
                let from = (shape.y - shape.spread).max(0.);
                let to = (shape.y + shape.spread).min(height);
                let mut start = from;
                while start < to {
                    let end = (start + 9.).min(to);
                    let mut path = PathBuilder::stroke(px(1.15));
                    path.move_to(at(shape.edge(start), start));
                    path.line_to(at(shape.edge((start + end) * 0.5), (start + end) * 0.5));
                    path.line_to(at(shape.edge(end), end));
                    if let Ok(path) = path.build() {
                        let strength = bell((start + end) * 0.5 - shape.y, shape.spread);
                        window.paint_path(path, crate::skin::glass::glass_at(0.56 * strength));
                    }
                    start = end;
                }
            }
        },
    )
    .absolute()
    .size_full()
}

/// A soft round light, drawn as the blurred shadow of a small disc.
fn glow(x: f32, y: f32, alpha: f32) -> Div {
    div()
        .absolute()
        .left(px(x - 8.))
        .top(px(y - 8.))
        .size(px(16.))
        .rounded_full()
        .shadow(vec![
            BoxShadow::new(px(0.), px(0.), crate::skin::glass::glass_at(alpha))
                .blur_radius(px(48.))
                .spread_radius(px(18.)),
        ])
}

/// The soft light of the selected destination.
fn selected_shadow() -> Vec<BoxShadow> {
    vec![BoxShadow::new(px(0.), px(0.), crate::skin::glass::glass_at(0.13)).blur_radius(px(18.))]
}

impl Mio {
    fn rail_hover(&mut self, position: Option<f32>, cx: &mut Context<Self>) {
        let mut spring = self.rail.get();
        match position {
            Some(y) => {
                if !spring.hover_on && spring.hover < 0.05 {
                    spring.hover_y = y;
                }
                spring.hover_target = y;
                spring.hover_on = true;
            }
            None => spring.hover_on = false,
        }
        // The pause before this event must not count as animation time.
        spring.stepped = Some(Instant::now() - std::time::Duration::from_millis(16));
        self.rail.set(spring);
        cx.notify();
    }

    /// The brand mark closes the rail, round like the destinations and level with the
    /// player dock. It is the destination for About, selected and lifted like the others,
    /// and wears a tag while a newer version waits there.
    fn brand(
        &self,
        y: f32,
        lift: f32,
        near: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let label = self.t("common.settingsCategory.about");
        let tip = label.clone();
        let active = self.navigation.current() == Page::About;
        gpui_kit::base::Button::new("brand")
            .accessibility_label(label)
            .tooltip(move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
            })
            .absolute()
            .top(px(y - ITEM * 0.5))
            .left(px((BASE - ITEM) * 0.5 + lift * 4. + near * 1.2))
            .size(px(ITEM))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            // The light of a selected destination, carried outwards: the opaque art hides
            // what shows through a line icon.
            .when(active, |brand| {
                brand.shadow(vec![
                    BoxShadow::new(px(0.), px(0.), crate::skin::glass::glass_at(0.26))
                        .blur_radius(px(18.))
                        .spread_radius(px(3.)),
                ])
            })
            .on_click(cx.listener(|this, _, _, cx| this.open_about(cx)))
            .child(
                img("images/logo-round.png")
                    .size(px(ITEM * (1. + lift * 0.11 + near * 0.025)))
                    .flex_shrink_0()
                    .rounded_full(),
            )
            .when(self.update_pending(), |brand| {
                brand.child(
                    div()
                        .id("update-tag")
                        .test_support()
                        .absolute()
                        .top(px(-7.))
                        .right(px(-8.))
                        .h(px(16.))
                        .px(px(5.))
                        .flex()
                        .items_center()
                        .rounded_full()
                        .bg(rgb(crate::skin::glass::GREEN))
                        .border_1()
                        .border_color(crate::skin::glass::glass_at(0.7))
                        .text_color(rgb(0x0b2a18))
                        .text_size(px(10.))
                        .line_height(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .whitespace_nowrap()
                        .child(self.t("settings.about.updateTag")),
                )
            })
    }

    /// The full-height icon rail.
    pub(super) fn sidebar(
        &self,
        height: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let items = [
            (Page::Discover, "rail-discover", "common.homeNav.discover"),
            (
                Page::Playlists,
                "rail-playlists",
                "common.homeNav.playlists",
            ),
            (Page::Local, "rail-local", "common.homeNav.local"),
            (Page::Downloads, "rail-download", "common.homeNav.download"),
            (
                Page::Sources,
                "rail-plugins",
                "settings.musicSource.navMusic",
            ),
            (
                Page::Effects,
                "rail-effects",
                "settings.musicSource.navEffects",
            ),
            (Page::Appearance, "rail-settings", "settings.title"),
        ];
        let updates = self.has_plugin_updates();
        let current = items
            .iter()
            .position(|(page, ..)| self.navigation.current() == *page);
        let total = items.len() as f32 * (ITEM + GAP) - GAP;
        let top = ((height - total) * 0.5).max(64.);
        let centre = move |index: usize| top + index as f32 * (ITEM + GAP) + ITEM * 0.5;

        // The brand mark at the foot is a destination too, outside the centred group.
        let foot = height - (mio_tokens::player_height(height) - DOCK_MARGIN) * 0.5 - DOCK_MARGIN;
        let target = if self.navigation.current() == Page::About {
            Some(foot)
        } else {
            current.map(centre)
        };

        let mut spring = self.rail.get();
        if spring.step(target, cx.reduce_motion()) {
            window.request_animation_frame();
        }
        self.rail.set(spring);

        // A fast-moving swell stretches and flattens a little.
        let speed = (spring.velocity.abs() / 32.).min(1.);
        let swell = SWELL * spring.presence / (1. + speed * 0.15);
        let separation = ((spring.hover_y - spring.y).abs() / 90.).min(1.);
        let hover = spring.hover * (0.15 + 0.85 * separation);
        let shape = Shape {
            y: spring.y,
            swell,
            spread: SPREAD * (1. + speed * 0.2),
            hover_y: spring.hover_y,
            hover,
        };

        // How far an item at `y` leans out, towards the selection and towards the pointer.
        let lean = move |y: f32| {
            let lift = bell(y - spring.y, 64.) * spring.presence;
            let near = if hover > 0.4 {
                bell(y - spring.hover_y, 58.) * 0.35
            } else {
                0.
            };
            (lift, near)
        };
        let (foot_lift, foot_near) = lean(foot);

        div()
            .id("sidebar")
            .test_support()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .flex_shrink_0()
            .relative()
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                this.rail_hover(Some(f32::from(event.position.y)), cx)
            }))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if !hovered {
                    this.rail_hover(None, cx);
                }
            }))
            // The window's own corner, which the pane must not paint outside.
            .child(pane(shape, crate::platform::corner()))
            .when(spring.presence > 0.01, |rail| {
                rail.child(glow(
                    BASE * 0.5 + 4. + swell * 0.45,
                    spring.y,
                    0.075 * spring.presence,
                ))
            })
            .when(spring.hover > 0.05, |rail| {
                rail.child(glow(
                    BASE * 0.5,
                    spring.hover_y,
                    0.06 * spring.hover / HOVER_SWELL,
                ))
            })
            // The top of the rail stays the window's drag handle.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(px(BASE))
                    .h(px(64.))
                    .on_mouse_down(MouseButton::Left, |event, window, _| {
                        if !window.default_prevented() {
                            crate::platform::titlebar_mouse_down(window, event.click_count);
                        }
                    }),
            )
            .child(self.brand(foot, foot_lift, foot_near, cx))
            .children(
                items
                    .into_iter()
                    .enumerate()
                    .map(|(index, (page, name, key))| {
                        let active = current == Some(index);
                        let label = self.t(key);
                        let tip = label.clone();
                        let y = centre(index);
                        let (lift, near) = lean(y);
                        gpui_kit::base::Button::new(SharedString::from(key))
                            .accessibility_label(label)
                            .tooltip(move |window, cx| {
                                gpui_kit::component::tooltip::Tooltip::new(tip.clone())
                                    .build(window, cx)
                            })
                            .absolute()
                            .top(px(y - ITEM * 0.5))
                            .left(px((BASE - ITEM) * 0.5 + lift * 4. + near * 1.2))
                            .size(px(ITEM))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(999.))
                            .cursor_pointer()
                            .when(active, |item| item.shadow(selected_shadow()))
                            .text_color(crate::skin::glass::sheet(if active { 1. } else { 0.74 }))
                            .hover(|style| style.text_color(crate::skin::glass::lit()))
                            .child(icon(name).size(px(22. * (1. + lift * 0.11 + near * 0.025))))
                            // A plugin has a newer version.
                            .when(updates && page == Page::Sources, |item| {
                                item.child(
                                    div()
                                        .absolute()
                                        .top(px(5.))
                                        .right(px(5.))
                                        .size(px(9.))
                                        .rounded_full()
                                        .bg(rgb(super::glass_pill::UPDATE_COLOUR))
                                        .border_1()
                                        .border_color(crate::skin::glass::sheet(0.9)),
                                )
                            })
                            .on_click(cx.listener(move |this, _, _, cx| this.go(page, cx)))
                    }),
            )
    }
}
