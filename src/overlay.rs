//! Mount one [OverlayHost] as the last child of a relative, window-sized
//! container, outside any scroll view. Pass its [OverlayStack] to triggers.
use gpui::{
    AnyElement, App, Bounds, Context, Entity, FocusHandle, KeyDownEvent, Pixels, Render, Size,
    WeakEntity, Window, WindowId, div, point, prelude::*, px, size,
};
use gpui_component::FocusTrapElement;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Instant,
};

/// Place below when possible, otherwise use the larger side and limit scrolling
/// content to the available height. Anchors use window coordinates.
pub fn place_popup(
    anchor: Bounds<Pixels>,
    desired: Size<Pixels>,
    viewport: Size<Pixels>,
) -> Bounds<Pixels> {
    let zero = px(0.);
    let mx = px(8.).min(viewport.width / 2.);
    let my = px(8.).min(viewport.height / 2.);
    let width = desired.width.clamp(zero, viewport.width - mx * 2.);
    let x = anchor.left().clamp(mx, viewport.width - mx - width);
    let bottom = viewport.height - my;
    let start = (anchor.bottom() + px(4.)).clamp(my, bottom);
    let end = (anchor.top() - px(4.)).clamp(my, bottom);
    let below = bottom - start;
    let above = end - my;
    let (y, height) = if below >= desired.height || below >= above {
        (start, desired.height.clamp(zero, below))
    } else {
        let height = desired.height.clamp(zero, above);
        (end - height, height)
    };
    Bounds::new(point(x, y), size(width, height))
}

// An origin is scoped to the synchronous activation, including a menu
// command opening a dialog. Programmatic openers can pass explicit bounds.
#[derive(Default)]
struct Origin(Option<(WindowId, Bounds<Pixels>)>);
impl gpui::Global for Origin {}

pub(crate) fn at_trigger(
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
    run: impl FnOnce(&mut Window, &mut App),
) {
    let before = cx
        .default_global::<Origin>()
        .0
        .replace((window.window_handle().window_id(), bounds));
    run(window, cx);
    cx.default_global::<Origin>().0 = before;
}

pub(crate) fn trigger_bounds(window: &Window, cx: &App) -> Option<Bounds<Pixels>> {
    let (id, bounds) = cx.try_global::<Origin>()?.0?;
    (id == window.window_handle().window_id()).then_some(bounds)
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum LayerKind {
    Custom,
    Menu,
    Dialog,
    ControlledDialog,
    #[cfg(feature = "labs")]
    Flow(bool),
}
impl LayerKind {
    fn dismissible(self) -> bool {
        match self {
            Self::ControlledDialog => false,
            #[cfg(feature = "labs")]
            Self::Flow(dismissible) => dismissible,
            Self::Custom | Self::Dialog | Self::Menu => true,
        }
    }
}

// Exit frames are paint-only descriptions. Never retain the layer builder,
// dispatch tree, focus trap or application-supplied content after dismissal.
type PaintExit = dyn Fn(f32) -> AnyElement;
struct Exit {
    started: Instant,
    paint: Box<PaintExit>,
    kind: LayerKind,
    restore: FocusHandle,
    from: f32,
}
impl Exit {
    fn remaining(&self, now: Instant) -> f32 {
        1. - crate::motion::ease(now.duration_since(self.started).as_secs_f32() / 0.20)
    }
}

#[derive(Clone)]
pub(crate) struct Transition {
    started: Instant,
    from: f32,
    visible: Rc<Cell<f32>>,
    paint: Rc<RefCell<Option<Box<PaintExit>>>>,
}

impl Transition {
    fn new(from: f32) -> Self {
        Self {
            started: Instant::now(),
            from,
            visible: Rc::new(Cell::new(from)),
            paint: Default::default(),
        }
    }
    fn sample(&self, elapsed: f32, reduced: bool) -> f32 {
        if reduced {
            1.
        } else {
            self.from + (1. - self.from) * crate::motion::ease(elapsed / 0.24)
        }
    }
    pub fn progress(&self, window: &Window, cx: &App) -> f32 {
        let value = self
            .sample(self.started.elapsed().as_secs_f32(), cx.reduce_motion())
            .max(self.visible.get());
        self.visible.set(value);
        if value < 1. {
            window.request_animation_frame();
        }
        value
    }
    pub fn record(&self, paint: impl Fn(f32) -> AnyElement + 'static) {
        self.paint.replace(Some(Box::new(paint)));
    }
}

type Content = dyn Fn(&FocusHandle, &Transition, &mut Window, &mut App) -> AnyElement;
type Keys = dyn Fn(&KeyDownEvent, &mut Window, &mut App);

#[derive(Clone, IntoElement)]
struct Layer {
    id: usize,
    focus: FocusHandle,
    restore: FocusHandle,
    stack: OverlayStack,
    content: Rc<Content>,
    transition: Transition,
    keys: Rc<Keys>,
    kind: LayerKind,
    alive: Rc<Cell<bool>>,
}

impl RenderOnce for Layer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let child = (self.content)(&self.focus, &self.transition, window, cx);
        let focus = self.focus.clone();
        let alive = self.alive.clone();
        div()
            .absolute()
            .inset_0()
            .capture_key_down(move |event, window, cx| {
                if !self.stack.is_top(&self.focus, cx) {
                    return;
                }
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    window.prevent_default();
                    if !event.is_held {
                        if self.kind.dismissible() {
                            self.stack.close(window, cx);
                        } else {
                            // The layer owns its Escape policy.
                            (self.keys)(event, window, cx);
                        }
                    }
                } else {
                    (self.keys)(event, window, cx);
                }
            })
            // Mouse events can still target the previous frame before redraw.
            .child(
                gpui::canvas(
                    |_, _, _| (),
                    move |_, _, window, _| {
                        let down = alive.clone();
                        window.on_mouse_event(move |_: &gpui::MouseDownEvent, phase, _, cx| {
                            if phase.capture() && !down.get() {
                                cx.stop_propagation();
                            }
                        });
                        window.on_mouse_event(move |_: &gpui::MouseUpEvent, phase, _, cx| {
                            if phase.capture() && !alive.get() {
                                cx.stop_propagation();
                            }
                        });
                    },
                )
                .absolute(),
            )
            .child(child)
            .focus_trap(("charlotte-overlay", self.id), &focus)
    }
}

/// Owns the live layers for one window, keeping covered content mounted.
pub struct OverlayHost {
    layers: Vec<Layer>,
    exit: Option<Exit>,
    next_id: usize,
}

impl OverlayHost {
    pub fn new(window: &Window, cx: &mut App) -> (Entity<Self>, OverlayStack) {
        let host = cx.new(|_| Self {
            layers: vec![],
            exit: None,
            next_id: 0,
        });
        let stack = OverlayStack {
            host: host.downgrade(),
            window: window.window_handle().window_id(),
        };
        (host, stack)
    }
}

impl Render for OverlayHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let exit = self.exit.as_ref().and_then(|e| {
            let remaining = e.remaining(Instant::now());
            if remaining <= 0. || cx.reduce_motion() {
                return None;
            }
            window.request_animation_frame();
            Some((e.paint)(remaining))
        });
        if exit.is_none() {
            self.exit = None;
        }
        div()
            .absolute()
            .inset_0()
            .children(self.layers.iter().cloned())
            .children(exit)
    }
}

/// Weak so that actions and layer builders can freely capture a stack handle.
#[derive(Clone)]
pub struct OverlayStack {
    host: WeakEntity<OverlayHost>,
    window: WindowId,
}

impl OverlayStack {
    pub fn is_top(&self, focus: &FocusHandle, cx: &App) -> bool {
        self.host.upgrade().is_some_and(|host| {
            host.read(cx)
                .layers
                .last()
                .is_some_and(|l| l.focus == *focus)
        })
    }

    pub fn open(
        &self,
        restore: FocusHandle,
        render: impl Fn(&FocusHandle, &mut Window, &mut App) -> AnyElement + 'static,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.open_with_keys(restore, |_, _, _| {}, render, window, cx);
    }

    pub fn open_with_keys(
        &self,
        restore: FocusHandle,
        keys: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
        render: impl Fn(&FocusHandle, &mut Window, &mut App) -> AnyElement + 'static,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.push(
            restore,
            LayerKind::Custom,
            keys,
            move |focus, _, w, cx| render(focus, w, cx),
            window,
            cx,
        );
    }

    #[cfg(feature = "labs")]
    pub(crate) fn owns(&self, window: &Window) -> bool {
        window.window_handle().window_id() == self.window
    }

    pub(crate) fn push(
        &self,
        restore: FocusHandle,
        kind: LayerKind,
        keys: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
        render: impl Fn(&FocusHandle, &Transition, &mut Window, &mut App) -> AnyElement + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<FocusHandle> {
        if window.window_handle().window_id() != self.window {
            return None;
        }
        self.host
            .update(cx, |host, cx| {
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                host.next_id += 1;
                let from = host
                    .exit
                    .take()
                    .filter(|e| e.kind == kind && e.restore == restore)
                    .map_or(0., |e| e.from * e.remaining(Instant::now()));
                host.layers.push(Layer {
                    id: host.next_id,
                    focus: focus.clone(),
                    restore,
                    stack: self.clone(),
                    content: Rc::new(render),
                    transition: Transition::new(from),
                    alive: Rc::new(Cell::new(true)),
                    keys: Rc::new(keys),
                    kind,
                });
                cx.notify();
                focus
            })
            .ok()
    }

    /// Dismiss only the topmost layer and return to its trigger.
    pub fn close(&self, window: &mut Window, cx: &mut App) {
        self.dismiss(None, window, cx);
    }

    /// Use a surviving target when the action removes its own trigger.
    pub fn close_to(&self, fallback: &FocusHandle, window: &mut Window, cx: &mut App) {
        self.dismiss(Some(fallback), window, cx);
    }

    fn dismiss(&self, target: Option<&FocusHandle>, window: &mut Window, cx: &mut App) {
        if window.window_handle().window_id() != self.window {
            return;
        }
        let _ = self.host.update(cx, |host, cx| {
            if let Some(layer) = host.layers.pop() {
                layer.alive.set(false);
                host.exit = layer
                    .transition
                    .paint
                    .take()
                    .filter(|_| !cx.reduce_motion())
                    .map(|paint| Exit {
                        kind: layer.kind,
                        restore: layer.restore.clone(),
                        from: layer.transition.visible.get(),
                        started: Instant::now(),
                        paint,
                    });
                let target = target.unwrap_or(&layer.restore);
                let exposed = host.layers.last().map(|l| &l.focus);
                if target.is_rendered(window)
                    && !layer.focus.contains(target, window)
                    && exposed.is_none_or(|parent| parent.contains(target, window))
                {
                    target.focus(window, cx);
                } else if let Some(parent) = exposed {
                    parent.focus(window, cx);
                } else {
                    window.blur(cx);
                }
                cx.notify();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reversing_and_reducing_motion_preserve_the_current_frame() {
        let opening = Transition::new(0.);
        let mid = opening.sample(0.04, false);
        assert!((0. ..1.).contains(&mid));
        let next = Transition::new(mid);
        assert_eq!(next.sample(0., false), mid);
        assert_eq!(next.sample(0., true), 1.);
        assert_eq!(next.sample(0.25, false), 1.);
    }
    #[test]
    fn flip_shift_and_shrink() {
        let anchor = Bounds::new(point(px(290.), px(210.)), size(px(20.), px(20.)));
        let popup = place_popup(anchor, size(px(160.), px(300.)), size(px(320.), px(240.)));
        assert_eq!(popup.origin, point(px(152.), px(8.)));
        assert_eq!(popup.bottom(), px(206.));
        assert_eq!(
            place_popup(anchor, popup.size, size(px(8.), px(10.))).size,
            size(px(0.), px(0.))
        );
    }

    #[test]
    fn prefer_below_when_both_fit() {
        let anchor = Bounds::new(point(px(25.), px(100.)), size(px(40.), px(24.)));
        let popup = place_popup(anchor, size(px(100.), px(64.)), size(px(320.), px(240.)));
        assert_eq!(popup.origin, point(px(25.), px(128.)));
    }
}
