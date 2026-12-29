use super::preview::{self, Kind};
use crate::{
    InputState, Label, TextareaState, Theme,
    motion::{self, Spring},
    theme::RADIUS_MD,
};
use gpui::{
    AnyElement, App, Bounds, BoxShadow, CursorStyle, ElementId, Entity, Focusable, FontWeight,
    MouseButton, MouseMoveEvent, PathBuilder, Pixels, SharedString, Window, canvas, div, fill,
    point, prelude::*, px, size,
};
use gpui_component::ElementExt;
use gpui_component::input::{
    Enter, Input as NativeInput, InputContentType, Textarea as NativeTextarea,
};
use std::time::Instant;

type Validator = Box<dyn Fn(&str) -> Option<SharedString>>;

/// A single-line field. Use a persistent [InputState::builder] entity.
#[derive(IntoElement)]
pub struct Input {
    id: ElementId,
    state: Entity<InputState>,
    theme: Theme,
    label: SharedString,
    hint: Option<SharedString>,
    icon: Option<AnyElement>,
    trailing: Option<AnyElement>,
    label_action: Option<AnyElement>,
    validate: Option<Validator>,
    show_check: bool,
    min_height: Pixels,
    required: bool,
    disabled: bool,
}

impl Input {
    pub fn new(id: impl Into<ElementId>, state: &Entity<InputState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            theme: Theme::default(),
            label: SharedString::default(),
            hint: None,
            icon: None,
            trailing: None,
            label_action: None,
            validate: None,
            show_check: true,
            min_height: px(45.),
            required: false,
            disabled: false,
        }
    }

    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    pub fn trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing = Some(trailing.into_any_element());
        self
    }

    pub fn label_action(mut self, action: impl IntoElement) -> Self {
        self.label_action = Some(action.into_any_element());
        self
    }

    pub fn validate(mut self, validate: impl Fn(&str) -> Option<SharedString> + 'static) -> Self {
        self.validate = Some(Box::new(validate));
        self
    }

    /// Show a check on nonempty values without an error (default true).
    /// Hiding the check leaves error indicators and hints enabled.
    pub fn show_check(mut self, show: bool) -> Self {
        self.show_check = show;
        self
    }

    /// Minimum field height including its border, excluding the label and hint.
    /// Defaults to 45px.
    pub fn min_height(mut self, height: Pixels) -> Self {
        self.min_height = height.max(px(0.));
        self
    }

    /// Show the required marker. The app owns validation and submission.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Removes the field from Tab traversal. The native editor clears undo
    /// and redo when disabled. Keep it live during snapshot saves.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(Debug, PartialEq)]
enum Status {
    Empty,
    Editing,
    Valid,
    Error(SharedString),
}

impl Status {
    fn badge(&self, show_check: bool) -> Option<bool> {
        match self {
            Self::Error(_) => Some(true),
            Self::Valid if show_check => Some(false),
            _ => None,
        }
    }
}

fn status(value: &str, error: Option<SharedString>, touched: bool, focused: bool) -> Status {
    if let Some(error) = error.filter(|e| !e.is_empty()) {
        if touched && !focused {
            return Status::Error(error);
        }
        if !value.is_empty() {
            return Status::Editing;
        }
    }
    if value.is_empty() {
        Status::Empty
    } else {
        Status::Valid
    }
}

#[derive(Clone, Copy, Default)]
struct Transition {
    from: f32,
    to: f32,
    start: Option<Instant>,
}

impl Transition {
    fn sample(&mut self, goal: bool, now: Instant, duration: f32, reduced: bool) -> f32 {
        let target = f32::from(goal);
        let Some(start) = self.start.filter(|_| !reduced) else {
            *self = Self {
                from: target,
                to: target,
                start: Some(now),
            };
            return target;
        };
        let progress = motion::ease(now.duration_since(start).as_secs_f32() / duration);
        let value = if progress >= 1. {
            self.to
        } else {
            self.from + (self.to - self.from) * progress
        };
        if self.to != target {
            *self = Self {
                from: value,
                to: target,
                start: Some(now),
            };
        }
        value
    }
}

#[derive(Default)]
struct FieldMotion {
    last: Option<Instant>,
    ring: Transition,
    helper: Transition,
    fade: Transition,
    offset: Transition,
    shown: Option<(SharedString, bool)>,
    badge: Option<bool>,
    scale: Spring,
    message_height: f32,
}

impl FieldMotion {
    fn update(
        &mut self,
        badge: Option<bool>,
        message: Option<(SharedString, bool)>,
        highlighted: bool,
        window: &Window,
        reduced: bool,
    ) -> (f32, f32, f32, f32) {
        let now = Instant::now();
        let last = self.last.replace(now);
        if last.is_none() || reduced {
            self.badge = badge;
            self.scale.set(f32::from(badge.is_some()));
        }
        if self.badge.is_none() {
            self.badge = badge;
        }
        let exiting = self.badge != badge;
        let mut active = self.scale.step(
            f32::from(self.badge.is_some() && !exiting),
            now.duration_since(last.unwrap_or(now))
                .as_secs_f32()
                .min(0.08),
            500.,
            22.,
            1.,
        );
        if exiting && self.scale.value <= 0.001 {
            self.scale.set(0.);
            self.badge = badge;
            active = badge.is_some();
        }
        let visible = message.is_some();
        let ring = self.ring.sample(highlighted, now, 0.20, reduced);
        let height = self.helper.sample(visible, now, 0.18, reduced);
        let alpha = self.fade.sample(visible, now, 0.12, reduced);
        let offset = self.offset.sample(visible, now, 0.15, reduced);
        if visible || height == 0. {
            self.shown = message;
        }
        if active || height != self.helper.to || ring != self.ring.to {
            window.request_animation_frame();
        }
        (ring, height, alpha, offset)
    }
}

fn badge(error: bool, scale: f32, t: Theme) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            if scale <= 0.001 {
                return;
            }
            let center = b.center();
            let radius = px(10. * scale);
            let rect = Bounds::new(
                center - point(radius, radius),
                size(radius * 2., radius * 2.),
            );
            let (bg, fg) = if error {
                (t.destructive.opacity(0.1), t.destructive)
            } else {
                (t.primary, t.primary_foreground)
            };
            window.paint_quad(fill(rect, bg).corner_radii(radius));
            let (sin, cos) = (-20_f32.to_radians() * (1. - scale)).sin_cos();
            let at = |x: f32, y: f32| {
                center
                    + point(
                        px((x * cos - y * sin) * scale),
                        px((x * sin + y * cos) * scale),
                    )
            };
            let mut path = PathBuilder::stroke(px(if error { 1.5 } else { 1.75 } * scale));
            if error {
                for i in 0..=32 {
                    let angle = i as f32 * std::f32::consts::TAU / 32.;
                    let point = at(angle.cos() * 6.67, angle.sin() * 6.67);
                    if i == 0 {
                        path.move_to(point);
                    } else {
                        path.line_to(point);
                    }
                }
                path.move_to(at(0., -3.));
                path.line_to(at(0., 0.5));
                path.move_to(at(0., 2.));
                path.line_to(at(0., 3.3));
            } else {
                path.move_to(at(-4.5, 0.));
                path.line_to(at(-1.4, 3.));
                path.line_to(at(4.7, -3.1));
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, fg);
            }
        },
    )
    .size(px(20.))
    .flex_none()
}

impl RenderOnce for Input {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let animation = window.use_keyed_state((self.id.clone(), "field-motion"), cx, |_, _| {
            FieldMotion::default()
        });
        let state = self.state.read(cx);
        let editor = &state.editor;
        let theme = self.theme;
        let focus = state.focus_handle(cx).tab_stop(!self.disabled);
        let focused = focus.is_focused(window) && !self.disabled;
        let presentation = editor.read(cx).presentation();
        let masked = presentation.is_masked();
        let value = state.value(cx);
        let status = status(
            &value,
            self.validate.and_then(|validate| validate(&value)),
            state.touched,
            focused,
        );
        let invalid = matches!(status, Status::Error(_));
        let ring = if invalid {
            theme.destructive
        } else {
            theme.primary
        };
        let icon = status.badge(self.show_check);
        let message = match status {
            Status::Error(error) => Some((error, true)),
            Status::Empty => self
                .hint
                .filter(|hint| !hint.is_empty())
                .map(|hint| (hint, false)),
            _ => None,
        };
        let guard = editor.clone();
        let editor = editor.clone();
        let (glow, height, alpha, offset) = animation.update(cx, |a, cx| {
            a.update(
                icon,
                message,
                (focused || invalid) && !self.disabled,
                window,
                cx.reduce_motion(),
            )
        });
        let anim = animation.read(cx);
        let scale = anim.scale.value;
        let badge_state = anim.badge;
        let shown = anim.shown.clone();
        let message_height = anim.message_height.max(16.);
        let caption = self.label.clone();
        let empty = value.is_empty();
        let frame = div()
            .flex()
            .items_center()
            .w_full()
            .min_h(self.min_height)
            .on_prepaint(move |rect, w, cx| {
                preview::record(cx, w, rect, Kind::Input, || {
                    if value.is_empty() {
                        presentation.placeholder().clone()
                    } else if masked {
                        "••••".into()
                    } else {
                        value
                    }
                })
            })
            .rounded_full()
            .border_1()
            .border_color(theme.border)
            .bg(theme.card)
            .pr_3()
            .when(self.disabled, |el| {
                el.bg(theme.muted.opacity(0.4))
                    .opacity(0.8)
                    .cursor_not_allowed()
            })
            .when(glow > 0., |el| {
                el.border_color({
                    let target = if invalid { ring.opacity(0.7) } else { ring };
                    let mut color = theme.border.blend(ring.opacity(glow));
                    color.a = theme.border.a + (target.a - theme.border.a) * glow;
                    color
                })
                .shadow(vec![
                    BoxShadow::new(px(0.), px(0.), ring.opacity(0.1 * glow))
                        .spread_radius(px(4. * glow)),
                ])
            })
            .when(!self.disabled && !focused && !invalid, |el| {
                el.hover(|el| el.border_color(theme.foreground.opacity(0.2)))
            })
            .when_some(self.icon, |el, icon| {
                el.child(
                    div()
                        .pl_4()
                        .text_color(
                            theme
                                .muted_foreground
                                .blend(theme.primary.opacity(if invalid { 0. } else { glow })),
                        )
                        .child(icon),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(empty && !self.disabled, |el| el.opacity(0.7))
                    .child(
                        NativeInput::new(&editor)
                            .when(masked, |el| el.content_type(InputContentType::Password))
                            .when(!self.label.is_empty(), |el| {
                                el.aria_label(self.label.clone())
                            })
                            .appearance(false)
                            .bordered(false)
                            .focus_bordered(false)
                            .disabled(self.disabled)
                            .text_color(theme.foreground)
                            .text_size(px(15.))
                            .px_3()
                            .line_height(px(22.5))
                            .py(px(10.))
                            .when(self.min_height < px(45.), |el| el.h_auto().py_0())
                            .min_h((self.min_height - px(2.)).max(px(0.))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .children(self.trailing)
                    .when_some(badge_state, |el, error| {
                        el.child(badge(error, scale, theme))
                    }),
            );
        div()
            .id(self.id)
            .capture_action(move |_: &Enter, _, cx| {
                if guard.read(cx).is_composing() {
                    cx.stop_propagation();
                }
            })
            // A native submit propagates Enter. Consume it before GPUI
            // falls back to inserting the key's character as IME input.
            .on_action(|_: &Enter, _, cx| cx.stop_propagation())
            .w_full()
            .when(
                !self.label.is_empty() || self.label_action.is_some(),
                |el| {
                    let label = div()
                        .id("caption")
                        .on_prepaint(move |rect, w, cx| {
                            preview::record(cx, w, rect, Kind::Caption, || caption)
                        })
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.foreground.opacity(0.8))
                        .child(self.label)
                        .when(self.required, |el| {
                            el.child(
                                div()
                                    .text_color(theme.accent_foreground.opacity(0.7))
                                    .child("*"),
                            )
                        })
                        .when(!self.disabled, |el| {
                            el.cursor_pointer()
                                .on_click(move |_, window, cx| focus.focus(window, cx))
                        });
                    el.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .mb(px(6.))
                            .child(label)
                            .children(self.label_action),
                    )
                },
            )
            .child(frame)
            .when_some(shown, |el, (message, error)| {
                el.child(
                    div()
                        .mt(px(4. * height))
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .opacity(alpha)
                        .when(height < 1., |el| el.h(px(message_height * height)))
                        .on_children_prepainted(move |bounds, _, cx| {
                            animation
                                .update(cx, |a, _| a.message_height = bounds[0].size.height.into())
                        })
                        .child(
                            div()
                                .relative()
                                .top(px(-4. * (1. - offset)))
                                .flex_none()
                                .text_xs()
                                .line_height(px(16.))
                                .text_color(if error {
                                    theme.destructive
                                } else {
                                    theme.muted_foreground
                                })
                                .child(message),
                        ),
                )
            })
    }
}

/// A wrapping editor with internal scrolling. Use [TextareaState::builder].
#[derive(IntoElement)]
pub struct Textarea {
    id: ElementId,
    state: Entity<TextareaState>,
    label: SharedString,
    theme: Theme,
    invalid: bool,
    disabled: bool,
    resizable: bool,
    min_height: Pixels,
}

impl Textarea {
    pub fn new(id: impl Into<ElementId>, state: &Entity<TextareaState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            label: SharedString::default(),
            theme: Theme::default(),
            invalid: false,
            resizable: true,
            min_height: px(64.),
            disabled: false,
        }
    }

    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Minimum field height including its border, excluding the label.
    /// Defaults to 64px and also limits manual resizing.
    pub fn min_height(mut self, height: Pixels) -> Self {
        self.min_height = height.max(px(0.));
        self
    }

    /// Allow vertical resizing from the lower right corner. Enabled by default.
    pub fn resizable(mut self, value: bool) -> Self {
        self.resizable = value;
        self
    }

    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Removes the field from Tab traversal. The native editor clears undo
    /// and redo when disabled. Keep it live during snapshot saves.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(Default)]
struct TextareaLayout {
    height: Option<Pixels>,
    measured: Pixels,
    drag: Option<(Pixels, Pixels)>,
    ring: Transition,
}

impl TextareaLayout {
    fn drag_to(&mut self, y: Pixels, min_height: Pixels) {
        if let Some((start, height)) = self.drag {
            self.height = Some((height + y - start).max(min_height));
        }
    }
}

fn resize_handle(
    layout: Entity<TextareaLayout>,
    theme: Theme,
    min_height: Pixels,
) -> impl IntoElement {
    let paint = layout.clone();
    let up = layout.clone();
    let outside = layout.clone();
    div()
        .absolute()
        .right(px(1.))
        .bottom(px(1.))
        .size(px(12.))
        .occlude()
        .cursor(CursorStyle::ResizeUpDown)
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
            layout.update(cx, |state, cx| {
                state.drag = Some((event.position.y, state.measured));
                cx.notify();
            });
        })
        .on_mouse_up(MouseButton::Left, move |_, _, cx| {
            up.update(cx, |s, _| s.drag = None)
        })
        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
            outside.update(cx, |s, _| s.drag = None)
        })
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    let mut grip = PathBuilder::stroke(px(1.));
                    for len in [3., 6.] {
                        grip.move_to(point(
                            bounds.right() - px(len + 1.),
                            bounds.bottom() - px(1.),
                        ));
                        grip.line_to(point(
                            bounds.right() - px(1.),
                            bounds.bottom() - px(len + 1.),
                        ));
                    }
                    if let Ok(path) = grip.build() {
                        window.paint_path(path, theme.muted_foreground);
                    }
                    if paint.read(cx).drag.is_some() {
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                            if phase.capture() {
                                paint.update(cx, |s, cx| {
                                    if event.dragging() {
                                        s.drag_to(event.position.y, min_height)
                                    } else {
                                        s.drag = None
                                    }
                                    cx.notify();
                                });
                            }
                        });
                    }
                },
            )
            .size_full(),
        )
}

impl RenderOnce for Textarea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let layout = window.use_keyed_state((self.id.clone(), "textarea-layout"), cx, |_, _| {
            TextareaLayout::default()
        });
        let state = self.state.read(cx);
        let editor = &state.editor;
        let focus = state.focus_handle(cx).tab_stop(!self.disabled);
        let theme = self.theme;
        let focused = focus.is_focused(window) && !self.disabled;
        let compact = window.viewport_size().width < px(768.);
        let guard = editor.clone();
        let editor = editor.clone();
        let (height, glow) = layout.update(cx, |s, cx| {
            let amount = s
                .ring
                .sample(focused, Instant::now(), 0.15, cx.reduce_motion());
            if amount != s.ring.to {
                window.request_animation_frame();
            }
            (s.height, amount)
        });
        let height = height.filter(|_| self.resizable);
        let measure = layout.clone();
        let click_focus = focus.clone();
        let text = editor.clone();
        let field = div()
            .id("field")
            .relative()
            .min_h(self.min_height)
            .w_full()
            .border_1()
            .border_color(theme.input)
            .rounded(px(RADIUS_MD))
            .when(theme.is_dark, |el| {
                el.bg(theme.input.opacity(if self.disabled { 0.15 } else { 0.3 }))
            })
            .when(!self.disabled, |el| {
                el.cursor_text().on_click(move |_, window, cx| {
                    if !click_focus.is_focused(window) {
                        click_focus.focus(window, cx);
                    }
                })
            })
            // A bottom edge shadow leaves the transparent center untinted.
            .child(
                div()
                    .absolute()
                    .inset(px(-1.))
                    .bottom(px(-2.))
                    .rounded(px(RADIUS_MD))
                    .border_b_1()
                    .border_color(gpui::black().opacity(0.05)),
            )
            .when(self.disabled, |el| {
                el.cursor_not_allowed()
                    .border_color(theme.input.opacity(0.5))
            })
            .when((focused || self.invalid) && !self.disabled, |el| {
                el.border_color(if self.invalid {
                    theme.destructive
                } else {
                    theme.ring
                })
            })
            .when(glow > 0., |el| {
                el.child(
                    div()
                        .absolute()
                        .inset(px(-4.))
                        .border(px(3.))
                        .border_color(theme.focus_ring(self.invalid).color.opacity(glow))
                        .rounded(px(RADIUS_MD + 3.)),
                )
            })
            .child(
                NativeTextarea::new(&editor)
                    .when(!self.label.is_empty(), |el| {
                        el.aria_label(self.label.clone())
                    })
                    .appearance(false)
                    .bordered(false)
                    .disabled(self.disabled)
                    .text_color(theme.foreground)
                    .text_size(px(if compact { 16. } else { 14. }))
                    .line_height(px(if compact { 24. } else { 20. }))
                    // NativeTextarea already insets its editor by 10px / 8px.
                    .px(px(2.))
                    .when_some(height, |el, h| {
                        el.h((h.max(self.min_height) - px(2.)).max(px(0.)))
                    }),
            )
            .when(self.resizable, |el| {
                el.child(resize_handle(layout, theme, self.min_height))
            })
            .on_prepaint(move |bounds, w, cx| {
                preview::record(cx, w, bounds, Kind::Textarea, || text.read(cx).value());
                measure.update(cx, |s, _| s.measured = bounds.size.height)
            });
        div()
            .id(self.id)
            .capture_action(move |_: &Enter, _, cx| {
                if guard.read(cx).is_composing() {
                    cx.stop_propagation();
                }
            })
            // A native submit propagates Enter. Consume it before GPUI
            // falls back to inserting the key's character as IME input.
            .on_action(|_: &Enter, _, cx| cx.stop_propagation())
            .w_full()
            .when(!self.label.is_empty(), |el| {
                el.child(
                    div()
                        .mb(px(6.))
                        .text_color(
                            theme
                                .foreground
                                .opacity(if self.disabled { 0.5 } else { 0.8 }),
                        )
                        .child(
                            Label::new("label")
                                .when(!self.disabled, |el| el.for_control(&focus))
                                .child(self.label),
                        ),
                )
            })
            .child(field)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hiding_the_check_preserves_validation_errors() {
        let valid = status("Charlotte", None, false, false);
        assert_eq!(valid.badge(true), Some(false));
        assert_eq!(valid.badge(false), None);
        let error = status("x", Some("Too short".into()), true, false);
        assert_eq!(error.badge(false), Some(true));
    }

    #[test]
    fn resize_keeps_minimum_and_does_not_accumulate_drag_deltas() {
        let mut layout = TextareaLayout {
            drag: Some((px(50.), px(64.))),
            ..Default::default()
        };
        layout.drag_to(px(100.), px(64.));
        assert_eq!(layout.height, Some(px(114.)));
        layout.drag_to(px(20.), px(64.));
        assert_eq!(layout.height, Some(px(64.)));
        layout.drag_to(px(20.), px(108.));
        assert_eq!(layout.height, Some(px(108.)));
    }

    #[test]
    fn helper_reverses_from_its_current_height() {
        let t = Instant::now();
        let mut motion = Transition::default();
        motion.sample(false, t, 0.18, false);
        motion.sample(true, t, 0.18, false);
        let mid = t + std::time::Duration::from_millis(55);
        let current = motion.sample(true, mid, 0.18, false);
        assert!(current > 0. && current < 1.);
        assert_eq!(motion.sample(false, mid, 0.18, false), current);
        assert_eq!(motion.sample(false, mid, 0.18, true), 0.);
    }

    #[test]
    fn error_replaces_hint_only_after_blur_and_hides_on_refocus() {
        let invalid =
            |value, touched, focused| status(value, Some("Required".into()), touched, focused);
        assert_eq!(invalid("", false, false), Status::Empty);
        assert_eq!(invalid("", false, true), Status::Empty);
        assert_eq!(invalid("", true, false), Status::Error("Required".into()));
        assert_eq!(invalid("", true, true), Status::Empty);
        assert_eq!(invalid(" ", true, true), Status::Editing);
        assert_eq!(status("샬롯", None, true, true), Status::Valid);
    }
}
