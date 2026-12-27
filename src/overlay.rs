//! Mount one [OverlayHost] as the last child of a relative, window-sized
//! container, outside any scroll view. Pass its [OverlayStack] to triggers.
use gpui::{
    AnyElement, App, Bounds, Context, Entity, FocusHandle, KeyDownEvent, Pixels, Render, Size,
    WeakEntity, Window, WindowId, div, point, prelude::*, px, size,
};
use gpui_component::FocusTrapElement;
use std::rc::Rc;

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

type Content = dyn Fn(&FocusHandle, &mut Window, &mut App) -> AnyElement;
type Keys = dyn Fn(&KeyDownEvent, &mut Window, &mut App);

#[derive(Clone, IntoElement)]
struct Layer {
    id: usize,
    focus: FocusHandle,
    restore: FocusHandle,
    stack: OverlayStack,
    content: Rc<Content>,
    keys: Rc<Keys>,
    escape: bool,
}

impl RenderOnce for Layer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let child = (self.content)(&self.focus, window, cx);
        let focus = self.focus.clone();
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
                        if self.escape {
                            self.stack.close(window, cx);
                        } else {
                            // Custom layers can retain their contents for an exit transition.
                            (self.keys)(event, window, cx);
                        }
                    }
                } else {
                    (self.keys)(event, window, cx);
                }
            })
            .child(child)
            .focus_trap(("charlotte-overlay", self.id), &focus)
    }
}

/// Owns the live layers for one window, keeping covered content mounted.
pub struct OverlayHost {
    layers: Vec<Layer>,
    next_id: usize,
}

impl OverlayHost {
    pub fn new(window: &Window, cx: &mut App) -> (Entity<Self>, OverlayStack) {
        let host = cx.new(|_| Self {
            layers: vec![],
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
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .absolute()
            .inset_0()
            .children(self.layers.iter().cloned())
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
        self.push(restore, true, keys, render, window, cx);
    }

    pub(crate) fn push(
        &self,
        restore: FocusHandle,
        escape: bool,
        keys: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
        render: impl Fn(&FocusHandle, &mut Window, &mut App) -> AnyElement + 'static,
        window: &mut Window,
        cx: &mut App,
    ) {
        if window.window_handle().window_id() != self.window {
            return;
        }
        let _ = self.host.update(cx, |host, cx| {
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            host.next_id += 1;
            host.layers.push(Layer {
                id: host.next_id,
                focus,
                restore,
                stack: self.clone(),
                content: Rc::new(render),
                keys: Rc::new(keys),
                escape,
            });
            cx.notify();
        });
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
