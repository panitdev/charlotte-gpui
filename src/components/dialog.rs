//! Responsive modal surfaces. Mount the stack in a [crate::Root] for Tab and
//! Shift-Tab containment. The overlay stack owns Escape and focus restoration.
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, FocusHandle, FontWeight, MouseButton, Pixels, Role, SharedString,
    Window, black, div, prelude::*, px,
};
use gpui_component::{ElementExt, FocusTrapElement};

use crate::{Button, ButtonSize, ButtonVariant, Theme, overlay::OverlayStack, theme};

/// A form or confirmation. Outside presses dismiss it by default.
pub type Dialog = Modal<false>;
/// A confirmation with initial focus on Cancel. Outside presses are ignored.
pub type AlertDialog = Modal<true>;

type Body = dyn Fn(&mut Window, &mut App) -> AnyElement;
type Action = dyn Fn(&mut Window, &mut App);

pub struct Modal<const ALERT: bool> {
    title: SharedString,
    anchor: Option<Bounds<Pixels>>,
    description: Option<SharedString>,
    theme: Theme,
    body: Option<Box<Body>>,
    initial_focus: Option<FocusHandle>,
    dismiss_outside: bool,
    show_close: bool,
    cancel: Option<SharedString>,
    confirm: Option<(SharedString, Rc<Action>)>,
    destructive: bool,
}

impl Dialog {
    /// Capture the editor entity here so edits and selection survive resizing.
    /// Dismissal unmounts the entire body immediately. The closing surface
    /// can preview Charlotte fields and captions, but cannot replay arbitrary
    /// custom elements or their handlers.
    pub fn body<E: IntoElement>(
        mut self,
        render: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.body = Some(Box::new(move |window, cx| {
            render(window, cx).into_any_element()
        }));
        self
    }

    /// Defaults to the first tab stop within the panel.
    pub fn initial_focus(mut self, focus: &FocusHandle) -> Self {
        self.initial_focus = Some(focus.clone());
        self
    }

    pub fn dismiss_on_outside(mut self, dismiss: bool) -> Self {
        self.dismiss_outside = dismiss;
        self
    }

    pub fn show_close_button(mut self, show: bool) -> Self {
        self.show_close = show;
        self
    }
}

impl<const ALERT: bool> Modal<ALERT> {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            anchor: None,
            description: None,
            theme: Theme::default(),
            body: None,
            initial_focus: None,
            dismiss_outside: !ALERT,
            show_close: !ALERT,
            cancel: None,
            confirm: None,
            destructive: false,
        }
    }

    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn cancel_label(mut self, label: impl Into<SharedString>) -> Self {
        self.cancel = Some(label.into());
        self
    }

    /// The modal closes before the callback, so it may open another layer.
    pub fn confirm(
        mut self,
        label: impl Into<SharedString>,
        action: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.confirm = Some((label.into(), Rc::new(action)));
        self
    }

    pub fn destructive(mut self, destructive: bool) -> Self {
        self.destructive = destructive;
        self
    }

    /// Set trigger bounds in window coordinates for a custom or asynchronous
    /// opener. Synchronous Button and menu callbacks supply these automatically.
    pub fn anchor(mut self, bounds: Bounds<Pixels>) -> Self {
        self.anchor = Some(bounds);
        self
    }

    pub fn open(
        self,
        stack: &OverlayStack,
        restore: FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) {
        let panel = cx.focus_handle().tab_index(isize::MIN);
        let cancel = cx.focus_handle().tab_stop(true);
        let owner = stack.clone();
        let anchor = self
            .anchor
            .or_else(|| crate::overlay::trigger_bounds(window, cx));
        stack.push(
            restore,
            crate::overlay::LayerKind::Dialog,
            |_, _, _| {},
            move |layer, transition, window, cx| {
                if layer.is_focused(window) {
                    // GPUI knows the tab order and containment after the first paint.
                    let layer = layer.clone();
                    let panel = panel.clone();
                    let cancel = cancel.clone();
                    let initial = self.initial_focus.clone();
                    window.defer(cx, move |window, cx| {
                        if !layer.is_focused(window) || !panel.is_rendered(window) {
                            return;
                        }
                        if ALERT {
                            cancel.focus(window, cx);
                        } else if let Some(target) = initial.filter(|f| panel.contains(f, window)) {
                            target.focus(window, cx);
                        } else {
                            panel.focus(window, cx);
                            // Tab groups in stacked dialogs can share their sort
                            // index. Skip the earlier panels for at most one cycle.
                            let mut visited = Vec::new();
                            loop {
                                window.focus_next(cx);
                                if panel.contains_focused(window, cx) {
                                    break;
                                }
                                let focused = window.focused(cx);
                                if visited.contains(&focused) {
                                    cancel.focus(window, cx);
                                    break;
                                }
                                visited.push(focused);
                            }
                        }
                    });
                }

                let (sheet, width) = Self::layout(window.viewport_size().width);
                let p = transition.progress(window, cx);
                let viewport = window.viewport_size();
                let center = gpui::point(
                    viewport.width / 2.,
                    if sheet {
                        viewport.height
                    } else {
                        viewport.height / 2.
                    },
                );
                let offset = anchor.map_or(gpui::point(px(0.), px(18.)), |bounds| {
                    let delta = bounds.center() - center;
                    gpui::point(delta.x * 0.12, delta.y * 0.12)
                });
                let dismiss = self.dismiss_outside;
                let outside = owner.clone();
                let focus = layer.clone();
                let backdrop = div()
                    .absolute()
                    .inset_0()
                    .bg(black().opacity(0.5 * p))
                    .occlude()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        if dismiss && outside.is_top(&focus, cx) {
                            outside.close(window, cx);
                        }
                    });

                let header = div()
                    .flex()
                    .flex_none()
                    .flex_col()
                    .gap_2()
                    .when(sheet, |el| el.text_center())
                    .child(
                        div()
                            .when(self.show_close, |el| el.pr_6())
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(18.))
                            .child(self.title.clone()),
                    )
                    .when_some(self.description.clone(), |el, description| {
                        el.child(
                            div()
                                .text_size(px(14.))
                                .text_color(self.theme.muted_foreground)
                                .child(description),
                        )
                    });

                // Only static chrome and labels survive dismissal. The custom body
                // can own arbitrary focus handles, editors and application callbacks.
                let exit = transition.clone();
                let preview = super::preview::Preview::default();
                let fields = preview.clone();
                let show_close = self.show_close;
                let title = self.title.clone();
                let description = self.description.clone();
                let theme = self.theme;
                let cancel_text = self
                    .cancel
                    .clone()
                    .unwrap_or_else(|| crate::LabelKey::Cancel.text(cx));
                let cancel_label = cancel_text.clone();
                let confirm_label = self.confirm.as_ref().map(|(label, _)| label.clone());
                let destructive = self.destructive;
                let surface = div()
                    .left(offset.x * (1. - p))
                    .top(offset.y * (1. - p))
                    .opacity(p)
                    .on_prepaint(move |bounds, _, _| {
                        exit.record(move |remaining| {
                            let alpha = p * remaining;
                            let label = |text: SharedString, fill, ink| {
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .h(px(36.))
                                    .px_4()
                                    .rounded_full()
                                    .bg(fill)
                                    .text_color(ink)
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(text)
                            };
                            div()
                                .absolute()
                                .inset_0()
                                .bg(black().opacity(0.5 * alpha))
                                .child(
                                    div()
                                        .absolute()
                                        .left(bounds.left() + offset.x * (p - alpha))
                                        .top(bounds.top() + offset.y * (p - alpha))
                                        .w(bounds.size.width)
                                        .h(bounds.size.height)
                                        .opacity(alpha)
                                        .overflow_hidden()
                                        .bg(theme.background)
                                        .text_color(theme.foreground)
                                        .shadow_lg()
                                        .border_1()
                                        .border_color(theme.border)
                                        .when(sheet, |el| {
                                            el.rounded_tl(px(theme::RADIUS_XL))
                                                .rounded_tr(px(theme::RADIUS_XL))
                                                .text_center()
                                        })
                                        .when(!sheet, |el| el.rounded(px(24.)))
                                        .flex()
                                        .flex_col()
                                        .gap_2()
                                        .p_6()
                                        .font(theme::sans())
                                        .child(
                                            div()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_size(px(18.))
                                                .child(title.clone()),
                                        )
                                        .when_some(description.clone(), |el, text| {
                                            el.child(
                                                div()
                                                    .text_size(px(14.))
                                                    .text_color(theme.muted_foreground)
                                                    .child(text),
                                            )
                                        })
                                        .child(div().flex_1())
                                        .child(fields.draw(bounds, theme))
                                        .when(show_close, |el| {
                                            el.child(
                                                div()
                                                    .absolute()
                                                    .top_3()
                                                    .right_4()
                                                    .text_sm()
                                                    .child("×"),
                                            )
                                        })
                                        .child(
                                            div()
                                                .flex()
                                                .gap_2()
                                                .when(sheet, |el| el.flex_col_reverse())
                                                .when(!sheet, |el| el.justify_end())
                                                .child(
                                                    label(
                                                        cancel_label.clone(),
                                                        theme.background,
                                                        theme.foreground,
                                                    )
                                                    .border_1()
                                                    .border_color(theme.border),
                                                )
                                                .when_some(confirm_label.clone(), |el, text| {
                                                    el.child(label(
                                                        text,
                                                        if destructive {
                                                            theme.destructive
                                                        } else {
                                                            theme.primary
                                                        },
                                                        theme.primary_foreground,
                                                    ))
                                                }),
                                        ),
                                )
                                .into_any_element()
                        });
                    })
                    .id("panel")
                    .relative()
                    .flex()
                    .flex_col()
                    .occlude()
                    .tab_group()
                    .role(if ALERT {
                        Role::AlertDialog
                    } else {
                        Role::Dialog
                    })
                    .aria_label(self.title.clone())
                    .when_some(self.description.clone(), |el, text| {
                        el.aria_description(text)
                    })
                    .when(owner.is_top(layer, cx), |el| {
                        el.a11y_synthetic_children(|tree| tree.parent_node().set_modal())
                    })
                    .w(width)
                    .max_h(window.viewport_size().height * 0.9)
                    .bg(self.theme.background)
                    .text_color(self.theme.foreground)
                    .font(theme::sans())
                    .border_1()
                    .border_color(self.theme.border)
                    .shadow_lg()
                    .when(sheet, |el| {
                        el.rounded_tl(px(theme::RADIUS_XL))
                            .rounded_tr(px(theme::RADIUS_XL))
                    })
                    .when(!sheet, |el| el.rounded(px(24.)))
                    .child(
                        div()
                            .id("content")
                            .overflow_y_scroll()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .p_6()
                            .child(header)
                            .when_some(self.body.as_ref(), |el, body| {
                                preview.body(el, body(window, cx))
                            })
                            .child(self.footer(cancel_text, sheet, &cancel, &owner, layer)),
                    )
                    .when(self.show_close, |el| {
                        el.child(
                            div().absolute().top_2().right_2().child(
                                Button::new("close")
                                    .size(ButtonSize::IconXs)
                                    .variant(ButtonVariant::Ghost)
                                    .theme(self.theme)
                                    .aria_label(crate::LabelKey::Close.text(cx))
                                    .label("×")
                                    .on_click(close(&owner, layer, None)),
                            ),
                        )
                    })
                    .focus_trap("dialog", &panel);

                div()
                    .size_full()
                    .flex()
                    .justify_center()
                    .when(sheet, |el| el.items_end())
                    .when(!sheet, |el| el.items_center())
                    .child(backdrop)
                    .child(surface)
                    .into_any_element()
            },
            window,
            cx,
        );
    }

    fn layout(viewport: Pixels) -> (bool, Pixels) {
        if viewport < px(640.) {
            (true, viewport)
        } else {
            (false, px(if ALERT { 448. } else { 512. }))
        }
    }

    fn footer(
        &self,
        cancel_text: SharedString,
        sheet: bool,
        cancel: &FocusHandle,
        stack: &OverlayStack,
        layer: &FocusHandle,
    ) -> gpui::Div {
        div()
            .flex()
            .flex_none()
            .gap_2()
            .when(sheet, |el| el.flex_col_reverse())
            .when(!sheet, |el| el.justify_end())
            .child(
                Button::new("cancel")
                    .theme(self.theme)
                    .size(ButtonSize::Sm)
                    .label(cancel_text)
                    .variant(ButtonVariant::Outline)
                    .full_width(sheet)
                    .track_focus(cancel)
                    .on_click(close(stack, layer, None)),
            )
            .when_some(self.confirm.clone(), |el, (label, action)| {
                el.child(
                    Button::new("confirm")
                        .theme(self.theme)
                        .size(ButtonSize::Sm)
                        .label(label)
                        .full_width(sheet)
                        .variant(if self.destructive {
                            ButtonVariant::Destructive
                        } else {
                            ButtonVariant::Default
                        })
                        .on_click(close(stack, layer, Some(action))),
                )
            })
    }
}

fn close(
    stack: &OverlayStack,
    layer: &FocusHandle,
    action: Option<Rc<Action>>,
) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + use<> {
    let stack = stack.clone();
    let layer = layer.clone();
    move |_, window, cx| {
        if stack.is_top(&layer, cx) {
            stack.close(window, cx);
            if let Some(action) = &action {
                action(window, cx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn responsive_widths_in_logical_pixels() {
        assert_eq!(Dialog::layout(px(639.)), (true, px(639.)));
        assert_eq!(AlertDialog::layout(px(639.)), (true, px(639.)));
        assert_eq!(Dialog::layout(px(640.)), (false, px(512.)));
        assert_eq!(AlertDialog::layout(px(640.)), (false, px(448.)));
    }

    #[test]
    fn only_regular_dialogs_offer_outside_and_close_dismissal() {
        let alert = AlertDialog::new("Leave?");
        assert!(!alert.dismiss_outside && !alert.show_close);
        let dialog = Dialog::new("Edit");
        assert!(dialog.dismiss_outside && dialog.show_close);
        assert!(!dialog.dismiss_on_outside(false).dismiss_outside);
    }
}
