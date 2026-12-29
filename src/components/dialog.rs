//! Responsive modal surfaces. Mount the stack in a [crate::Root] for Tab and
//! Shift-Tab containment. The overlay stack owns Escape and focus restoration.
use crate::{BoundsObserver, Part, dialog_picture, measured};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    AnyElement, App, Bounds, FocusHandle, FontWeight, MouseButton, Pixels, Role, SharedString,
    Window, black, div, prelude::*, px,
};
use gpui_component::{ElementExt, FocusTrapElement};

use crate::{Button, ButtonSize, ButtonVariant, Theme, overlay::OverlayStack, theme};

/// A form or confirmation. Outside presses dismiss it by default.
pub type Dialog = Modal<false>;
/// A confirmation with initial focus on Cancel, or on the panel when no
/// enabled Cancel button is present. Outside presses are ignored.
pub type AlertDialog = Modal<true>;

type Body = dyn Fn(&mut Window, &mut App) -> AnyElement;
type Action = dyn Fn(&mut Window, &mut App);

/// Responsive panel geometry. Below the breakpoint, a sheet fills the width
/// and aligns to the bottom. Set the breakpoint to zero to always center.
#[derive(Clone, Copy, Debug)]
pub struct DialogStyle {
    pub width: Option<Pixels>,
    pub sheet_below: Pixels,
    /// Offset from center for non-sheet panels.
    pub offset: gpui::Point<Pixels>,
    pub padding: Option<gpui::Edges<Pixels>>,
    pub gap: Option<Pixels>,
    pub heading_gap: Option<Pixels>,
    pub footer_gap: Option<Pixels>,
    /// Override the default narrow-window vertical button stack.
    pub stack_actions: Option<bool>,
}

impl Default for DialogStyle {
    fn default() -> Self {
        Self {
            width: None,
            sheet_below: px(640.),
            offset: Default::default(),
            padding: None,
            gap: None,
            heading_gap: None,
            footer_gap: None,
            stack_actions: None,
        }
    }
}

impl DialogStyle {
    fn layout<const ALERT: bool>(&self, viewport: Pixels) -> (bool, Pixels) {
        if viewport < self.sheet_below {
            (true, viewport)
        } else {
            (
                false,
                self.width
                    .unwrap_or(px(if ALERT { 448. } else { 512. }))
                    .min(viewport),
            )
        }
    }

    fn header(self, sheet: bool) -> gpui::Div {
        div()
            .flex()
            .flex_none()
            .flex_col()
            .gap_2()
            .when_some(self.heading_gap, |el, gap| el.gap(gap))
            .when(sheet, |el| el.text_center())
    }

    fn actions(self, stacked: bool) -> gpui::Div {
        div()
            .flex()
            .flex_none()
            .gap_2()
            .when_some(self.footer_gap, |el, gap| el.gap(gap))
            .when(stacked, |el| el.flex_col_reverse())
            .when(!stacked, |el| el.justify_end())
    }
}

#[derive(Default)]
struct Control {
    busy: Cell<bool>,
    error: RefCell<Option<SharedString>>,
    owner: RefCell<Option<(OverlayStack, FocusHandle)>>,
    scroll: gpui::ScrollHandle,
    centered: RefCell<Option<FocusHandle>>,
    confirm: RefCell<Option<FocusHandle>>,
}

/// Keep one handle per opening. A controlled confirm stays open until the app
/// closes it. The handle cannot close a different dialog or a nested popup.
#[derive(Clone, Default)]
pub struct DialogHandle(Rc<Control>);

impl DialogHandle {
    pub fn is_busy(&self) -> bool {
        self.0.busy.get()
    }
    /// Disable the built-in actions and refuse Escape and backdrop clicks.
    pub fn set_busy(&self, busy: bool, window: &mut Window) {
        self.0.busy.set(busy);
        window.refresh();
    }
    /// Display an inline alert above the footer. Pass None to clear it.
    pub fn set_error(&self, error: Option<SharedString>, window: &mut Window) {
        self.0.error.replace(error);
        window.refresh();
    }

    /// Programmatic dismissal is allowed while busy.
    pub fn close(&self, window: &mut Window, cx: &mut App) {
        if let Some((stack, layer)) = self.0.owner.borrow().clone()
            && stack.is_top(&layer, cx)
        {
            stack.close(window, cx);
        }
    }
    /// Wrap a focusable control to center it once when focus enters it.
    pub fn reveal_on_focus(&self, focus: &FocusHandle, child: impl IntoElement) -> gpui::Div {
        let state = self.0.clone();
        let focus = focus.clone();
        div()
            .flex_none()
            .child(child)
            .on_prepaint(move |bounds, window, cx| {
                let mut centered = state.centered.borrow_mut();
                if focus.is_focused(window) || focus.contains_focused(window, cx) {
                    if centered.as_ref() != Some(&focus) {
                        *centered = Some(focus);
                        let scroll = &state.scroll;
                        let delta = scroll.bounds().center().y - bounds.center().y;
                        let y = (scroll.offset().y + delta).clamp(-scroll.max_offset().y, px(0.));
                        scroll.set_offset(gpui::point(px(0.), y));
                        window.request_animation_frame();
                    }
                } else if centered.as_ref() == Some(&focus) {
                    *centered = None;
                }
            })
    }
}

#[derive(Clone, Default)]
struct Panel {
    shadows: Option<Vec<gpui::BoxShadow>>,
    radius: Option<Pixels>,
    squircle: bool,
}

impl Panel {
    fn style<E: Styled + ParentElement>(&self, panel: E, sheet: bool, theme: Theme) -> E {
        let radius = self
            .radius
            .unwrap_or(px(if sheet { theme::RADIUS_XL } else { 24. }));
        let panel = match &self.shadows {
            Some(shadows) => panel.shadow(shadows.clone()),
            None => panel.shadow_lg(),
        }
        .border_1();
        let panel = if sheet {
            panel.rounded_tl(radius).rounded_tr(radius)
        } else {
            panel.rounded(radius)
        };
        if !self.squircle || radius == px(0.) {
            return panel.bg(theme.background).border_color(theme.border);
        }
        // The border still participates in layout. Draw both layers on the
        // border box, including on the non-interactive closing preview.
        panel.border_color(gpui::transparent_black()).child(
            gpui::canvas(
                |_, _, _| (),
                move |bounds, _, w, _| {
                    for (inset, color) in [(px(0.), theme.border), (px(1.), theme.background)] {
                        let b = bounds.inset(inset);
                        if b.size.width <= px(0.) || b.size.height <= px(0.) {
                            continue;
                        }
                        let r = (radius - inset)
                            .max(px(0.))
                            .min(b.size.width / 2.)
                            .min(b.size.height / 2.);
                        let mut path = gpui::PathBuilder::fill();
                        path.move_to(gpui::point(b.left() + r, b.top()));
                        for (x, y, corner) in [
                            (b.right() - r, b.top() + r, 0),
                            (b.right() - r, b.bottom() - r, 1),
                            (b.left() + r, b.bottom() - r, 2),
                            (b.left() + r, b.top() + r, 3),
                        ] {
                            if sheet && matches!(corner, 1 | 2) {
                                path.line_to(gpui::point(
                                    if corner == 1 { b.right() } else { b.left() },
                                    b.bottom(),
                                ));
                                continue;
                            }
                            // CSS squircle is a fourth-power superellipse.
                            // Normalize points on the diagonal to x⁴ + y⁴ = 1.
                            for step in 0..=24 {
                                let t = step as f32 / 24.;
                                let scale = (t.powi(4) + (1. - t).powi(4)).sqrt().sqrt();
                                let (u, v) = (r * (t / scale), r * ((1. - t) / scale));
                                let (dx, dy) = match corner {
                                    0 => (u, -v),
                                    1 => (v, u),
                                    2 => (-u, v),
                                    _ => (-v, -u),
                                };
                                path.line_to(gpui::point(x + dx, y + dy));
                            }
                        }
                        path.close();
                        if let Ok(path) = path.build() {
                            w.paint_path(path, color);
                        }
                    }
                },
            )
            .absolute()
            .inset(px(-1.)),
        )
    }
}

pub struct Modal<const ALERT: bool> {
    title: SharedString,
    style: DialogStyle,
    panel: Panel,
    preview_content: bool,
    control: Option<DialogHandle>,
    observer: Option<BoundsObserver>,
    heading: Option<Box<Body>>,
    custom_footer: Option<Box<Body>>,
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
    /// Dismissal unmounts the entire body immediately. Use [dialog_picture]
    /// with [Self::preview_content] to preserve custom display content on exit.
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
    /// Replace the built-in actions and layout. The app owns custom handlers.
    /// An alert with a custom footer starts focus on its panel.
    pub fn footer<E: IntoElement>(
        mut self,
        render: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.custom_footer = Some(Box::new(move |w, cx| render(w, cx).into_any_element()));
        self
    }

    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            style: Default::default(),
            panel: Default::default(),
            preview_content: false,
            control: None,
            observer: None,
            heading: None,
            custom_footer: None,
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

    /// Include buttons, alerts and [dialog_picture] visuals from the heading,
    /// body and footer in the closing preview. The live elements and their
    /// handlers still unmount immediately. The default previews only built-in
    /// headings, actions, fields and captions.
    pub fn preview_content(mut self, enabled: bool) -> Self {
        self.preview_content = enabled;
        self
    }

    pub fn controlled(mut self, handle: &DialogHandle) -> Self {
        self.control = Some(handle.clone());
        self
    }
    /// Replace the large drop shadow. An empty list removes it.
    pub fn shadows(mut self, shadows: Vec<gpui::BoxShadow>) -> Self {
        self.panel.shadows = Some(shadows);
        self
    }
    /// Set the corner extent. Bottom sheets retain square lower corners.
    pub fn corner_radius(mut self, radius: Pixels) -> Self {
        self.panel.radius = Some(radius.max(px(0.)));
        self
    }
    /// Paint fourth-power superellipse corners instead of circular arcs.
    pub fn squircle(mut self, enabled: bool) -> Self {
        self.panel.squircle = enabled;
        self
    }
    pub fn style(mut self, style: DialogStyle) -> Self {
        self.style = style;
        self
    }
    pub fn observe_bounds(mut self, observer: &BoundsObserver) -> Self {
        self.observer = Some(observer.clone());
        self
    }
    /// Replace the visible heading. The title still names the dialog.
    pub fn heading<E: IntoElement>(
        mut self,
        render: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.heading = Some(Box::new(move |w, cx| render(w, cx).into_any_element()));
        self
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

    /// Closes before the callback unless a DialogHandle controls dismissal.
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
        let control = self.control.clone();
        if let Some(handle) = &control {
            handle
                .0
                .confirm
                .replace(Some(cx.focus_handle().tab_stop(true)));
        }
        let keys = control.clone();
        let opened = stack.push(
            restore,
            if control.is_some() {
                crate::overlay::LayerKind::ControlledDialog
            } else {
                crate::overlay::LayerKind::Dialog
            },
            move |event, window, cx| {
                if event.keystroke.key == "escape"
                    && let Some(handle) = &keys
                    && !handle.is_busy()
                {
                    handle.close(window, cx);
                }
            },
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
                        let fallback = if panel.contains(&cancel, window) {
                            &cancel
                        } else {
                            &panel
                        };
                        if ALERT {
                            fallback.focus(window, cx);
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
                                    fallback.focus(window, cx);
                                    break;
                                }
                                visited.push(focused);
                            }
                        }
                    });
                }

                let (sheet, width) = self.style.layout::<ALERT>(window.viewport_size().width);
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
                let control = self.control.clone();
                let busy = control.as_ref().is_some_and(DialogHandle::is_busy);
                let error = control.as_ref().and_then(|c| c.0.error.borrow().clone());
                let observer = self.observer.as_ref();
                let style = self.style;
                let preview_panel = self.panel.clone();
                let position = if sheet {
                    gpui::Point::default()
                } else {
                    style.offset
                };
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
                        if dismiss
                            && outside.is_top(&focus, cx)
                            && !control.as_ref().is_some_and(DialogHandle::is_busy)
                        {
                            outside.close(window, cx);
                        }
                    });

                let full = self.preview_content;
                let show_close = self.show_close;
                let theme = self.theme;
                let title = if let Some(render) = &self.heading {
                    render(window, cx)
                } else {
                    let title = self.title.clone();
                    dialog_picture(move || {
                        div()
                            .when(show_close, |el| el.pr_6())
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(18.))
                            .child(title.clone())
                    })
                    .into_any_element()
                };
                // The default preview reserves space for a custom heading.
                let heading_height =
                    (!full && self.heading.is_some() && self.description.is_some())
                        .then(|| Rc::new(Cell::new(px(0.))));
                let header = style
                    .header(sheet)
                    .when_some(heading_height.clone(), |el, height| {
                        el.on_children_prepainted(move |bounds, _, _| {
                            height.set(bounds[0].size.height);
                        })
                    })
                    .child(measured(title, observer, Part::DialogTitle))
                    .when_some(self.description.clone(), |el, description| {
                        el.child(measured(
                            dialog_picture(move || {
                                div()
                                    .text_size(px(14.))
                                    .text_color(theme.muted_foreground)
                                    .child(description.clone())
                            }),
                            observer,
                            Part::DialogDescription,
                        ))
                    });

                // Only static chrome and labels survive dismissal. The custom body
                // can own arbitrary focus handles, editors and application callbacks.
                let exit = transition.clone();
                let preview = super::preview::Preview::new(full);
                let fields = preview.clone();
                let title = (!full && self.heading.is_none()).then(|| self.title.clone());
                let has_body = self.body.is_some();
                let description = self.description.clone().filter(|_| !full);
                let cancel_text = self
                    .cancel
                    .clone()
                    .unwrap_or_else(|| crate::LabelKey::Cancel.text(cx));
                let stacked = style.stack_actions.unwrap_or(sheet);
                let actions = (!full && self.custom_footer.is_none()).then(|| {
                    (
                        cancel_text.clone(),
                        self.confirm.as_ref().map(|(label, _)| label.clone()),
                    )
                });
                let destructive = self.destructive;
                let footer = if let Some(render) = &self.custom_footer {
                    render(window, cx)
                } else {
                    self.actions(cancel_text, stacked, &cancel, &owner, layer)
                        .into_any_element()
                };
                let surface = div()
                    .left(position.x + offset.x * (1. - p))
                    .top(position.y + offset.y * (1. - p))
                    .opacity(p)
                    .on_prepaint(move |bounds, _, _| {
                        exit.record(move |remaining| {
                            #[cfg(all(test, target_os = "linux"))]
                            window::EXIT_LABELS.set(Some(0));
                            let alpha = p * remaining;
                            // on_prepaint reports the panel's padding box.
                            let panel = if full { bounds.dilate(px(1.)) } else { bounds };
                            let label = |text: SharedString, fill, ink| {
                                #[cfg(all(test, target_os = "linux"))]
                                window::count_label();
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
                            let header = style
                                .header(sheet)
                                .when_some(heading_height.as_ref(), |el, height| {
                                    el.child(div().h(height.get()))
                                })
                                .when_some(title.clone(), |el, text| {
                                    #[cfg(all(test, target_os = "linux"))]
                                    window::count_label();
                                    el.child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_size(px(18.))
                                            .child(text),
                                    )
                                })
                                .when_some(description.clone(), |el, text| {
                                    el.child(
                                        div()
                                            .text_size(px(14.))
                                            .text_color(theme.muted_foreground)
                                            .child(text),
                                    )
                                });
                            let footer = actions.clone().map(|(cancel, confirm)| {
                                style
                                    .actions(stacked)
                                    .child(
                                        label(cancel, theme.background, theme.foreground)
                                            .border_1()
                                            .border_color(theme.border),
                                    )
                                    .when_some(confirm, |el, text| {
                                        el.child(label(
                                            text,
                                            if destructive {
                                                theme.destructive
                                            } else {
                                                theme.primary
                                            },
                                            theme.primary_foreground,
                                        ))
                                    })
                            });
                            div()
                                .absolute()
                                .inset_0()
                                .bg(black().opacity(0.5 * alpha))
                                .child(
                                    div()
                                        .absolute()
                                        .left(panel.left() + offset.x * (p - alpha))
                                        .top(panel.top() + offset.y * (p - alpha))
                                        .w(panel.size.width)
                                        .h(panel.size.height)
                                        .opacity(alpha)
                                        .overflow_hidden()
                                        .map(|el| preview_panel.style(el, sheet, theme))
                                        .text_color(theme.foreground)
                                        .when(sheet, |el| el.text_center())
                                        .flex()
                                        .flex_col()
                                        .justify_between()
                                        .gap_4()
                                        .p_6()
                                        .when_some(style.padding, crate::padded)
                                        .when_some(style.gap, |el, g| el.gap(g))
                                        .font(theme::sans())
                                        .when(!full, |el| {
                                            el.child(header)
                                                .when(has_body, |el| el.child(div().flex_1()))
                                                .children(footer)
                                        })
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
                                        }),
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
                    .map(|el| self.panel.style(el, sheet, theme))
                    .text_color(self.theme.foreground)
                    .font(theme::sans())
                    .child(
                        div()
                            .id("content")
                            .overflow_y_scroll()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .p_6()
                            .when_some(style.padding, crate::padded)
                            .when_some(style.gap, |el, g| el.gap(g))
                            .when_some(self.control.as_ref(), |el, c| el.track_scroll(&c.0.scroll))
                            .when(full, |el| preview.clone().begin(el))
                            .child(header)
                            .when_some(self.body.as_ref(), |el, body| {
                                el.when(!full, |el| preview.begin(el))
                                    .child(measured(body(window, cx), observer, Part::DialogBody))
                                    .when(!full, super::preview::Preview::end)
                            })
                            .when_some(error, |el, text| {
                                el.child({
                                    let message = text.clone();
                                    dialog_picture(move || {
                                        div()
                                            .flex_none()
                                            .text_color(theme.destructive)
                                            .child(message.clone())
                                    })
                                    .id("dialog-error")
                                    .role(Role::Alert)
                                    .aria_label(text)
                                })
                            })
                            .child(measured(footer, observer, Part::DialogFooter))
                            .when(full, super::preview::Preview::end),
                    )
                    .when(self.show_close, |el| {
                        el.child(
                            div().absolute().top_2().right_2().child(measured(
                                Button::new("close")
                                    .size(ButtonSize::IconXs)
                                    .variant(ButtonVariant::Ghost)
                                    .theme(self.theme)
                                    .aria_label(crate::LabelKey::Close.text(cx))
                                    .label("×")
                                    .disabled(busy)
                                    .on_click(close(&owner, layer, self.control.clone(), None)),
                                observer,
                                Part::DialogClose,
                            )),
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
                    .child(measured(surface, observer, Part::DialogSurface))
                    .into_any_element()
            },
            window,
            cx,
        );
        if let (Some(handle), Some(layer)) = (control, opened) {
            handle.0.owner.replace(Some((stack.clone(), layer)));
        }
    }

    #[cfg(test)]
    fn layout(viewport: Pixels) -> (bool, Pixels) {
        DialogStyle::default().layout::<ALERT>(viewport)
    }

    fn actions(
        &self,
        cancel_text: SharedString,
        sheet: bool,
        cancel: &FocusHandle,
        stack: &OverlayStack,
        layer: &FocusHandle,
    ) -> gpui::Div {
        let busy = self.control.as_ref().is_some_and(DialogHandle::is_busy);
        self.style
            .actions(sheet)
            .child(
                Button::new("cancel")
                    .theme(self.theme)
                    .size(ButtonSize::Sm)
                    .label(cancel_text)
                    .variant(ButtonVariant::Outline)
                    .full_width(sheet)
                    .track_focus(cancel)
                    .disabled(busy)
                    .on_click(close(stack, layer, self.control.clone(), None)),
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
                        .when_some(self.control.as_ref(), |el, c| {
                            el.track_focus(c.0.confirm.borrow().as_ref().unwrap())
                        })
                        .loading(busy)
                        .on_click(close(stack, layer, self.control.clone(), Some(action))),
                )
            })
    }
}

fn close(
    stack: &OverlayStack,
    layer: &FocusHandle,
    control: Option<DialogHandle>,
    action: Option<Rc<Action>>,
) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + use<> {
    let stack = stack.clone();
    let layer = layer.clone();
    move |_, window, cx| {
        if stack.is_top(&layer, cx) && !control.as_ref().is_some_and(DialogHandle::is_busy) {
            if action.is_none() || control.is_none() {
                stack.close(window, cx);
            }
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

#[cfg(test)]
mod controlled_tests {
    use super::*;
    #[test]
    fn controlled_layout_is_opt_in() {
        let dialog = Dialog::new("Edit");
        assert!(dialog.control.is_none());
        assert!(dialog.panel.radius.is_none() && !dialog.panel.squircle);
        let rounded = dialog.corner_radius(px(32.)).squircle(true);
        assert_eq!(rounded.panel.radius, Some(px(32.)));
        assert!(rounded.panel.squircle);
        assert!(AlertDialog::new("Delete").control.is_none());
        let style = DialogStyle {
            width: Some(px(600.)),
            sheet_below: px(820.),
            ..Default::default()
        };
        assert_eq!(style.layout::<false>(px(800.)), (true, px(800.)));
        assert_eq!(style.layout::<true>(px(900.)), (false, px(600.)));
    }
}

#[cfg(all(test, target_os = "linux"))]
mod window {
    use super::*;
    use crate::window_tests::{draw, key, run};

    thread_local! {
        pub(super) static EXIT_LABELS: Cell<Option<usize>> = const { Cell::new(None) };
    }

    pub(super) fn count_label() {
        EXIT_LABELS.set(EXIT_LABELS.get().map(|n| n + 1));
    }

    #[test]
    #[ignore = "requires a Linux display"]
    fn custom_dialog_exit_never_invents_a_title_or_actions() {
        let handle = DialogHandle::default();
        let dialog = handle.clone();
        run(
            move |w, cx| {
                cx.set_reduce_motion(true);
                let (host, stack) = crate::OverlayHost::new(w, cx);
                Dialog::new("Accessible name only")
                    .controlled(&dialog)
                    .show_close_button(false)
                    .heading(|_, _| div().h(px(28.)))
                    .footer(|_, _| div().h(px(36.)))
                    .confirm("Unused", |_, _| unreachable!())
                    .open(&stack, cx.focus_handle(), w, cx);
                Box::new(move |_, _| div().size_full().child(host.clone()).into_any_element())
            },
            move |w, cx| {
                EXIT_LABELS.set(None);
                cx.set_reduce_motion(false);
                handle.close(w, cx);
                draw(w, cx);
                assert_eq!(EXIT_LABELS.get(), Some(0));
            },
        );
    }

    #[test]
    #[ignore = "requires a Linux display"]
    fn closing_previews_release_handlers_before_replaying_the_last_picture() {
        let handle = DialogHandle::default();
        let dialog = handle.clone();
        let draws = Rc::new(Cell::new(0));
        let paints = draws.clone();
        let live = Rc::new(());
        let listener = Rc::downgrade(&live);
        run(
            move |w, cx| {
                cx.set_reduce_motion(true);
                let (host, stack) = crate::OverlayHost::new(w, cx);
                Dialog::new("Preview")
                    .controlled(&dialog)
                    .preview_content(true)
                    .body(move |_, _| {
                        let paints = paints.clone();
                        let guard = live.clone();
                        dialog_picture(move || {
                            paints.set(paints.get() + 1);
                            div().child("Read only")
                        })
                        .id("live")
                        .on_click(move |_, _, _| {
                            let _ = &guard;
                        })
                    })
                    .open(&stack, cx.focus_handle(), w, cx);
                Box::new(move |_, _| div().size_full().child(host.clone()).into_any_element())
            },
            move |w, cx| {
                let before = draws.get();
                assert!(before > 0 && listener.upgrade().is_some());
                cx.set_reduce_motion(false);
                handle.close(w, cx);
                draw(w, cx);
                assert!(listener.upgrade().is_none());
                assert!(draws.get() > before);
                let closing = draws.get();
                cx.set_reduce_motion(true);
                draw(w, cx);
                assert_eq!(draws.get(), closing);
            },
        );
    }

    #[test]
    #[ignore = "requires a Linux display"]
    fn busy_alert_focus_stays_inside_the_panel_without_cancel() {
        alert_without_cancel(false);
    }

    #[test]
    #[ignore = "requires a Linux display"]
    fn custom_alert_footer_starts_with_panel_focus() {
        alert_without_cancel(true);
    }

    fn alert_without_cancel(custom: bool) {
        let handle = DialogHandle::default();
        let dialog = handle.clone();
        run(
            move |w, cx| {
                cx.set_reduce_motion(true);
                let (host, stack) = crate::OverlayHost::new(w, cx);
                let alert = AlertDialog::new("Waiting").controlled(&dialog);
                let alert = if custom {
                    alert.footer(|_, _| div().h(px(36.)))
                } else {
                    dialog.set_busy(true, w);
                    alert
                };
                alert.open(&stack, cx.focus_handle(), w, cx);
                Box::new(move |_, _| div().size_full().child(host.clone()).into_any_element())
            },
            move |w, cx| {
                let (_, layer) = handle.0.owner.borrow().clone().unwrap();
                let focused = w.focused(cx).expect("panel has focus");
                assert_ne!(layer, focused);
                assert!(layer.contains(&focused, w));
                assert!(focused.is_rendered(w));
                handle.set_busy(false, w);
                draw(w, cx);
                key(w, cx, "escape");
                draw(w, cx);
                assert!(!layer.is_rendered(w));
            },
        );
    }

    #[test]
    #[ignore = "requires a Linux display"]
    fn controlled_confirmation_blocks_escape_and_can_retry() {
        let handle = DialogHandle::default();
        let dialog = handle.clone();
        let hits = Rc::new(Cell::new(0));
        let count = hits.clone();
        let parts = Rc::new(RefCell::new(std::collections::HashMap::new()));
        let seen = parts.clone();
        run(
            move |w, cx| {
                cx.set_reduce_motion(true);
                let (host, stack) = crate::OverlayHost::new(w, cx);
                AlertDialog::new("Save?")
                    .description("Write changes")
                    .controlled(&dialog)
                    .observe_bounds(&BoundsObserver::new(move |part, b| {
                        parts.borrow_mut().insert(part, b);
                    }))
                    .confirm("Save", move |w, cx| {
                        hits.set(hits.get() + 1);
                        if hits.get() == 1 {
                            dialog.set_busy(true, w);
                        } else {
                            dialog.close(w, cx);
                        }
                    })
                    .open(&stack, cx.focus_handle(), w, cx);
                Box::new(move |_, _| div().size_full().child(host.clone()).into_any_element())
            },
            move |w, cx| {
                assert!(
                    seen.borrow()[&Part::DialogTitle].top()
                        < seen.borrow()[&Part::DialogDescription].top()
                );
                let (_, focus) = handle.0.owner.borrow().clone().unwrap();
                let first = seen.borrow()[&Part::DialogFooter].top();
                // AlertDialog focuses Cancel first.
                w.focus_next(cx);
                draw(w, cx);
                key(w, cx, "enter");
                assert!(handle.is_busy());
                key(w, cx, "enter");
                key(w, cx, "escape");
                draw(w, cx);
                assert!(focus.is_rendered(w));
                assert_eq!(count.get(), 1);
                handle.set_error(Some("Try again".into()), w);
                handle.set_busy(false, w);
                draw(w, cx);
                assert!(seen.borrow()[&Part::DialogFooter].top() > first);
                key(w, cx, "enter");
                draw(w, cx);
                assert_eq!(count.get(), 2);
                assert!(!focus.is_rendered(w));
            },
        );
    }
}
