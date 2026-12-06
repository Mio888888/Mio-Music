//! `.glass-sliding-pill`: one pane of glass that slides to whichever tab is selected. The
//! selected tab marks its own bounds during layout and the track paints the pill under all
//! the tabs in the same frame, so nothing has to know tab sizes in advance.
use super::*;
use std::{cell::RefCell, rc::Rc};

const SLIDE: f32 = 0.36;

#[derive(Default)]
struct State {
    /// Window coordinates of the selected tab in the frame being drawn.
    marked: Option<Bounds<Pixels>>,
    /// `(x, y, width, height)` relative to the track, so scrolling does not animate.
    from: [f32; 4],
    to: Option<[f32; 4]>,
    shown: [f32; 4],
    started: Option<Instant>,
}

#[derive(Clone, Default)]
pub(super) struct PillTrack(Rc<RefCell<State>>);

impl PillTrack {
    /// A child of the selected tab, which must be positioned.
    pub(super) fn mark(&self) -> impl IntoElement + use<> {
        let state = self.0.clone();
        canvas(
            move |bounds, _, _| state.borrow_mut().marked = Some(bounds),
            |_, _, _, _| (),
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// The first child of the positioned track that holds the tabs.
    pub(super) fn slider(&self, radius: f32) -> impl IntoElement + use<> {
        let state = self.0.clone();
        canvas(
            |_, _, _| (),
            move |track, _, window, cx| {
                let mut state = state.borrow_mut();
                let Some(tab) = state.marked.take() else {
                    state.to = None;
                    return;
                };
                let target = [
                    f32::from(tab.origin.x - track.origin.x),
                    f32::from(tab.origin.y - track.origin.y),
                    f32::from(tab.size.width),
                    f32::from(tab.size.height),
                ];
                if state.to != Some(target) {
                    // The first appearance is already in place.
                    let slides = state.to.is_some() && !cx.reduce_motion();
                    state.from = if slides { state.shown } else { target };
                    state.started = slides.then(Instant::now);
                    state.to = Some(target);
                }
                let progress = state
                    .started
                    .map_or(1., |at| (at.elapsed().as_secs_f32() / SLIDE).min(1.));
                let eased = 1. - (1. - progress).powi(5);
                let from = state.from;
                state.shown = std::array::from_fn(|i| from[i] + (target[i] - from[i]) * eased);
                if progress < 1. {
                    window.request_animation_frame();
                }
                let [x, y, width, height] = state.shown;
                let bounds = Bounds::new(
                    track.origin + point(px(x), px(y)),
                    size(px(width), px(height)),
                );
                let radius = px(radius.min(height * 0.5));
                window.paint_quad(PaintQuad {
                    bounds,
                    corner_radii: Corners::all(radius),
                    background: crate::skin::glass::glass_at(0.22).into(),
                    border_widths: Edges::all(px(1.)),
                    border_color: crate::skin::glass::glass_at(0.62),
                    border_style: BorderStyle::Solid,
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
}

/// The tab strips that slide.
#[derive(Default)]
pub(super) struct PillTracks {
    pub(super) discovery: PillTrack,
    pub(super) downloads: PillTrack,
    pub(super) settings: PillTrack,
    pub(super) effects: PillTrack,
    pub(super) sound: PillTrack,
    pub(super) sources: PillTrack,
    pub(super) list_plugins: PillTrack,
    pub(super) singer: PillTrack,
    pub(super) search: PillTrack,
}

impl Mio {
    /// The segmented control at the head of a page with two tabs; `second` says which shows.
    pub(super) fn page_tabs(
        &self,
        track: &PillTrack,
        tabs: [(&'static str, &'static str); 2],
        second: bool,
        select: fn(&mut Mio, bool, &mut Window, &mut Context<Mio>),
        cx: &mut Context<Self>,
    ) -> Div {
        self.page_tabs_marked(track, tabs, [false; 2], second, select, cx)
    }

    /// `page_tabs`, with a small "update" tag on each tab `marked` says so of.
    pub(super) fn page_tabs_marked(
        &self,
        track: &PillTrack,
        tabs: [(&'static str, &'static str); 2],
        marked: [bool; 2],
        second: bool,
        select: fn(&mut Mio, bool, &mut Window, &mut Context<Mio>),
        cx: &mut Context<Self>,
    ) -> Div {
        let mode = self.ui_colors();
        let mut strip = div()
            .relative()
            .flex()
            .gap(px(4.))
            .p(px(3.))
            .rounded_full()
            .bg(crate::skin::glass::glass_at(0.07))
            .border_1()
            .border_color(crate::skin::glass::glass_at(0.14))
            .child(track.slider(999.));
        for (index, (id, key)) in tabs.into_iter().enumerate() {
            let tab = index == 1;
            let active = tab == second;
            strip = strip.child(
                gpui_kit::base::Button::new(id)
                    .accessibility_label(self.t(key))
                    .relative()
                    .h(px(28.))
                    .px(px(18.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(6.))
                    .rounded_full()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color(
                        mode,
                        if active {
                            "--td-text-color-primary"
                        } else {
                            "--td-text-color-secondary"
                        },
                    ))
                    .when(active, |button| button.child(track.mark()))
                    .child(self.t(key))
                    .when(marked[index], |button| button.child(self.update_tag()))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        select(this, tab, window, cx);
                        cx.notify();
                    })),
            );
        }
        div().flex().flex_shrink_0().child(strip)
    }

    /// The little tag that says a plugin has a newer version.
    pub(super) fn update_tag(&self) -> Div {
        div()
            .px(px(7.))
            .rounded_full()
            .bg(rgb(UPDATE_COLOUR))
            .text_size(px(10.))
            .line_height(px(15.))
            .font_weight(FontWeight::BOLD)
            .text_color(white())
            .child(if self.english { "Update" } else { "更新" })
    }
}

/// The colour of everything that points at a plugin update.
pub(super) const UPDATE_COLOUR: u32 = 0xff6b57;
