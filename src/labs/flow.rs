//! In-place navigation inside a single modal layer. Keep form entities in the
//! caller and capture them in the body builder so revisiting a page preserves edits.
use crate::{Button, ButtonSize, ButtonVariant, OverlayStack, Theme, theme};
use gpui::{
    App, Entity, FocusHandle, FontWeight, MouseButton, Role, SharedString, Window, black, div,
    prelude::*, px,
};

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
        if self.stack.is_top(&self.layer, cx) {
            self.history.update(cx, |h, cx| {
                change(h);
                cx.notify();
            });
            window.focus(&self.layer, cx);
            window.refresh();
        }
    }

    /// Explicit completion is available even in a non-dismissible flow.
    pub fn finish(&self, window: &mut Window, cx: &mut App) {
        if self.stack.is_top(&self.layer, cx) {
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
            self.dismissible,
            |_, _, _| {},
            move |layer, window, cx| {
                let page = history.read(cx).pages.last().cloned();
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
                if layer.is_focused(window) {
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
                                .label("‹ Back")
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
                                .aria_label("Close")
                                .label("×")
                                .on_click(move |_, w, c| close.finish(w, c)),
                        )
                    });
                let surface = div()
                    .id("flow")
                    .role(Role::Dialog)
                    .aria_label(title.clone())
                    .track_focus(&panel)
                    .tab_group()
                    .occlude()
                    .flex()
                    .flex_col()
                    .w(if sheet { screen.width } else { px(512.) })
                    .max_h(screen.height * 0.9)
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
                            .id(("page", history.read(cx).pages.len()))
                            .min_h_0()
                            .overflow_y_scroll()
                            .p_5()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(header)
                            .child(body(flow, window, cx)),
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
                            .bg(black().opacity(0.5))
                            .on_mouse_down(MouseButton::Left, move |_, w, c| {
                                c.stop_propagation();
                                w.prevent_default();
                                if self.dismissible {
                                    outside.finish(w, c);
                                }
                            }),
                    )
                    .child(surface)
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
