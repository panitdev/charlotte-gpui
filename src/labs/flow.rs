//! In-place navigation inside a single modal layer. Keep form entities in the
//! caller and capture them in the body builder so revisiting a page preserves edits.
use crate::motion::{Spring, ease};
use crate::{Button, ButtonSize, ButtonVariant, OverlayStack, Theme, theme};
use gpui::{
    App, Entity, FocusHandle, FontWeight, MouseButton, Role, SharedString, Window, black, div,
    prelude::*, px,
};
use gpui_component::ElementExt;
use std::time::Instant;

/// Bottom-aligned command surface with nested destinations.
pub type CommandDrawer = FlowPanel<true>;
/// Centered dialog that becomes a bottom sheet on compact windows.
pub type FlowDialog = FlowPanel<false>;

pub struct FlowPanel<const DRAWER: bool> {
    title: SharedString,
    theme: Theme,
    dismissible: bool,
}

#[derive(Default)]
struct History {
    pages: Vec<SharedString>,
    previous: Option<(Instant, Option<SharedString>, usize)>,
    entered: Option<Instant>,
    height: Height,
}

#[derive(Default)]
struct Height {
    value: Spring,
    target: f32,
    from: f32,
    changed: Option<Instant>,
    last: Option<Instant>,
}

impl Height {
    fn measure(&mut self, height: f32, now: Instant) -> bool {
        if (self.target - height).abs() < 0.5 {
            return false;
        }
        if self.target == 0. {
            self.value.set(height);
        }
        self.from = self.value.value;
        self.target = height;
        self.changed = Some(now);
        self.last = Some(now);
        true
    }
    fn advance(&mut self, now: Instant, drawer: bool, reduced: bool) -> bool {
        let Some(start) = self.changed else {
            return false;
        };
        let elapsed = now.duration_since(start).as_secs_f32();
        let dt = now
            .duration_since(self.last.replace(now).unwrap_or(start))
            .as_secs_f32();
        if !reduced && elapsed < 0.65 {
            if drawer {
                if self.value.step(self.target, dt, 350., 30., 1.) {
                    return true;
                }
            } else if elapsed < 0.25 && self.from != self.target {
                self.value
                    .set(self.from + (self.target - self.from) * ease(elapsed / 0.25));
                return true;
            }
        }
        self.value.set(self.target);
        self.changed = None;
        false
    }
}

struct Frame {
    visibility: f32,
    opacity: f32,
    page: Option<SharedString>,
    depth: usize,
    height: f32,
    active: bool,
    outgoing: bool,
}

impl History {
    fn visibility(&self, now: Instant) -> f32 {
        self.entered.map_or(0., |start| {
            ease(now.duration_since(start).as_secs_f32() / 0.30)
        })
    }
    fn frame(&mut self, now: Instant, drawer: bool, reduced: bool) -> Frame {
        self.entered.get_or_insert(now);
        let visibility = if reduced { 1. } else { self.visibility(now) };
        let mut active = self.height.advance(now, drawer, reduced);
        let mut page = self.pages.last().cloned();
        let mut depth = self.pages.len();
        let mut opacity = 1.;
        let mut outgoing = false;
        if let Some((start, old, old_depth)) = &self.previous {
            let elapsed = now.duration_since(*start).as_secs_f32();
            let fade = if drawer { 0.12 } else { 0.25 };
            let delay = if drawer { 0. } else { fade };
            if reduced || elapsed >= 2. * fade + delay {
                self.previous = None;
            } else {
                active = true;
                outgoing = elapsed < fade;
                if outgoing {
                    page = old.clone();
                    depth = *old_depth;
                }
                let t = if outgoing {
                    elapsed / fade
                } else {
                    ((elapsed - fade - delay) / fade).max(0.)
                };
                let amount = if drawer { t } else { ease(t) };
                opacity = if outgoing { 1. - amount } else { amount };
            }
        }
        Frame {
            visibility,
            opacity,
            page,
            depth,
            height: self.height.value.value,
            active: active || visibility < 1.,
            outgoing,
        }
    }
}

impl History {
    fn push(&mut self, page: SharedString) {
        if self.pages.last() != Some(&page) {
            self.pages.push(page);
        }
    }
}

/// A snapshot of the current destination. Clone into row and button callbacks.
#[derive(Clone)]
pub struct Flow {
    pub page: Option<SharedString>,
    history: Entity<History>,
    stack: OverlayStack,
    layer: FocusHandle,
}

impl Flow {
    pub fn push(&self, title: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
        self.navigate(|h| h.push(title.into()), window, cx);
    }

    pub fn back(&self, window: &mut Window, cx: &mut App) {
        self.navigate(
            |h| {
                h.pages.pop();
            },
            window,
            cx,
        );
    }

    fn navigate(&self, change: impl FnOnce(&mut History), window: &mut Window, cx: &mut App) {
        if self.stack.owns(window) && self.stack.is_top(&self.layer, cx) {
            self.history.update(cx, |h, cx| {
                let old = (Instant::now(), h.pages.last().cloned(), h.pages.len());
                change(h);
                if h.pages.len() != old.2 {
                    h.previous = Some(old);
                }
                cx.notify();
            });
            window.focus(&self.layer, cx);
            window.refresh();
        }
    }

    /// Explicit completion is available even in a non-dismissible flow.
    pub fn finish(&self, window: &mut Window, cx: &mut App) {
        if self.stack.owns(window) && self.stack.is_top(&self.layer, cx) {
            self.stack.close(window, cx);
        }
    }
}

impl<const DRAWER: bool> FlowPanel<DRAWER> {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            theme: Theme::default(),
            dismissible: true,
        }
    }

    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }
    /// When false the body must provide an action that calls [Flow::finish].
    pub fn dismissible(mut self, value: bool) -> Self {
        self.dismissible = value;
        self
    }

    pub fn open<E: IntoElement>(
        self,
        stack: &OverlayStack,
        restore: FocusHandle,
        body: impl Fn(Flow, &mut Window, &mut App) -> E + 'static,
        window: &mut Window,
        cx: &mut App,
    ) {
        let history = cx.new(|_| History::default());
        let owner = stack.clone();
        let panel = cx.focus_handle().tab_index(isize::MIN);
        let t = self.theme;
        stack.push(
            restore,
            crate::overlay::LayerKind::Flow(self.dismissible),
            |_, _, _| {},
            move |layer, transition, window, cx| {
                let reduced = cx.reduce_motion();
                let frame = history.update(cx, |h, _| h.frame(Instant::now(), DRAWER, reduced));
                if frame.active {
                    window.request_animation_frame();
                }
                let page = frame.page;
                let title = page.clone().unwrap_or_else(|| self.title.clone());
                let flow = Flow {
                    page,
                    history: history.clone(),
                    stack: owner.clone(),
                    layer: layer.clone(),
                };
                let outside = flow.clone();
                let back = flow.clone();
                let close = flow.clone();
                let screen = window.viewport_size();
                let sheet = DRAWER || screen.width < px(640.);
                if layer.is_focused(window) && !frame.outgoing && frame.opacity > 0. {
                    let layer = layer.clone();
                    let panel = panel.clone();
                    window.defer(cx, move |window, cx| {
                        if layer.is_focused(window) && panel.is_rendered(window) {
                            panel.focus(window, cx);
                            window.focus_next(cx);
                            if !panel.contains_focused(window, cx) {
                                panel.focus(window, cx);
                            }
                        }
                    });
                }
                let header = div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(flow.page.is_some(), |el| {
                        el.child(
                            Button::new("back")
                                .theme(t)
                                .size(ButtonSize::Sm)
                                .variant(ButtonVariant::Ghost)
                                .label(format!("‹ {}", crate::LabelKey::Back.text(cx)))
                                .on_click(move |_, w, c| back.back(w, c)),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_lg()
                            .child(title.clone()),
                    )
                    .when(self.dismissible, |el| {
                        el.child(
                            Button::new("close")
                                .theme(t)
                                .size(ButtonSize::IconSm)
                                .variant(ButtonVariant::Ghost)
                                .aria_label(crate::LabelKey::Close.text(cx))
                                .label("×")
                                .on_click(move |_, w, c| close.finish(w, c)),
                        )
                    });
                let measure = history.clone();
                let limit = if DRAWER {
                    (screen.height * 0.9).min(px(420.))
                } else {
                    screen.height * 0.9
                };
                let offset = if sheet {
                    if frame.height > 0. {
                        px(frame.height).min(limit)
                    } else {
                        limit
                    }
                } else {
                    px(16.)
                };
                let transition = transition.clone();
                let caption = title.clone();
                let surface = div()
                    .on_prepaint(move |bounds, _, _| {
                        let caption = caption.clone();
                        transition.record(move |remaining| {
                            let alpha = remaining * frame.visibility;
                            div()
                                .absolute()
                                .inset_0()
                                .bg(black().opacity(0.5 * alpha))
                                .child(
                                    div()
                                        .absolute()
                                        .left(bounds.left())
                                        .top(bounds.top() + offset * (frame.visibility - alpha))
                                        .w(bounds.size.width)
                                        .h(bounds.size.height)
                                        .opacity(alpha)
                                        .bg(t.background)
                                        .text_color(t.foreground)
                                        .shadow_lg()
                                        .when(sheet, |el| {
                                            el.rounded_tl(px(theme::RADIUS_XL))
                                                .rounded_tr(px(theme::RADIUS_XL))
                                        })
                                        .when(!sheet, |el| el.rounded(px(24.)))
                                        .p_5()
                                        .font(theme::sans())
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_lg()
                                        .child(caption.clone()),
                                )
                                .into_any_element()
                        });
                    })
                    .id("flow")
                    .role(Role::Dialog)
                    .aria_label(title.clone())
                    .track_focus(&panel)
                    .tab_group()
                    .occlude()
                    .flex()
                    .flex_col()
                    .w(if sheet { screen.width } else { px(512.) })
                    .max_h(limit)
                    .relative()
                    .top(offset * (1. - frame.visibility))
                    .opacity(frame.visibility)
                    .when(frame.height > 0. && !reduced, |el| {
                        el.h(px(frame.height).min(limit))
                    })
                    .overflow_hidden()
                    .bg(t.background)
                    .text_color(t.foreground)
                    .font(theme::sans())
                    .shadow_lg()
                    .when(sheet, |el| {
                        el.rounded_tl(px(theme::RADIUS_XL))
                            .rounded_tr(px(theme::RADIUS_XL))
                    })
                    .when(!sheet, |el| el.rounded(px(24.)))
                    .child(
                        div()
                            .on_children_prepainted(move |bounds, window, cx| {
                                if measure.update(cx, |h, _| {
                                    h.height
                                        .measure(bounds[0].size.height.into(), Instant::now())
                                }) {
                                    window.request_animation_frame();
                                }
                            })
                            .id(("page", frame.depth))
                            .min_h_0()
                            .overflow_y_scroll()
                            .opacity(frame.opacity)
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_none()
                                    .p_5()
                                    .gap_4()
                                    .child(header)
                                    .child(body(flow, window, cx)),
                            ),
                    );
                div()
                    .size_full()
                    .flex()
                    .justify_center()
                    .when(sheet, |el| el.items_end())
                    .when(!sheet, |el| el.items_center())
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .occlude()
                            .bg(black().opacity(0.5 * frame.visibility))
                            .on_mouse_down(MouseButton::Left, move |_, w, c| {
                                c.stop_propagation();
                                w.prevent_default();
                                if self.dismissible {
                                    outside.finish(w, c);
                                }
                            }),
                    )
                    .child(surface)
                    .when(frame.outgoing || frame.opacity == 0., |el| {
                        el.child(div().absolute().inset_0().occlude())
                    })
                    .into_any_element()
            },
            window,
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flow_keeps_old_content_until_faded_then_reveals_new_page() {
        use std::time::Duration;
        let t = Instant::now();
        let mut h = History {
            previous: Some((t, None, 0)),
            pages: vec!["Next".into()],
            ..Default::default()
        };
        let at = |ms| t + Duration::from_millis(ms);
        assert!(h.frame(at(120), false, false).outgoing);
        assert_eq!(h.frame(at(350), false, false).opacity, 0.);
        assert!(h.frame(at(600), false, false).opacity > 0.);
        assert!(!h.frame(at(760), false, false).active);
        assert!(!h.frame(at(810), false, true).active);
    }

    #[test]
    fn height_retargets_from_visible_size_and_reduced_motion_settles() {
        use std::time::Duration;
        let now = Instant::now();
        let mut h = Height::default();
        h.measure(150., now);
        h.measure(240., now);
        let t = now + Duration::from_millis(50);
        assert!(h.advance(t, true, false));
        assert!((150. ..240.).contains(&h.value.value));
        h.measure(120., t);
        assert_eq!(h.from, h.value.value);
        assert!(!h.advance(t, true, true));
        assert_eq!(h.value.value, 120.);
    }

    #[test]
    fn nested_pages_do_not_duplicate_and_reopen_at_root() {
        let mut history = History::default();
        for title in ["Settings", "Profile", "Profile"] {
            history.push(title.into());
        }
        history.pages.pop();
        assert_eq!(history.pages.last().unwrap().as_ref(), "Settings");
        assert!(History::default().pages.is_empty());
    }
}
