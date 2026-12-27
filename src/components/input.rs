use crate::{Label, TextState, Theme, text::Editor, theme::RADIUS_MD};
use gpui::{
    AnyElement, App, BoxShadow, Div, ElementId, Entity, FocusHandle, Focusable, SharedString,
    Window, div, prelude::*, px,
};
use gpui_component::input::{Input as NativeInput, Textarea as NativeTextarea};

type Validator = Box<dyn Fn(&str) -> Option<SharedString>>;

/// A single-line field. Use a persistent [TextState::input] entity.
#[derive(IntoElement)]
pub struct Input {
    id: ElementId,
    state: Entity<TextState>,
    theme: Theme,
    label: SharedString,
    hint: Option<SharedString>,
    icon: Option<AnyElement>,
    trailing: Option<AnyElement>,
    label_action: Option<AnyElement>,
    validate: Option<Validator>,
    required: bool,
    disabled: bool,
}

impl Input {
    pub fn new(id: impl Into<ElementId>, state: &Entity<TextState>) -> Self {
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

    /// Show the required marker. The app owns validation and submission.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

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

fn caption(
    label: SharedString,
    focus: &FocusHandle,
    disabled: bool,
    required: bool,
    theme: Theme,
) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .mb(px(6.))
        .text_color(theme.foreground.opacity(0.8))
        .child(
            Label::new("label")
                .for_control(focus)
                .disabled(disabled)
                .child(label)
                .when(required, |label| {
                    label.child(
                        div()
                            .text_color(theme.accent_foreground.opacity(0.7))
                            .child("*"),
                    )
                }),
        )
}

impl RenderOnce for Input {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state.read(cx);
        let Editor::Input(editor) = &state.editor else {
            panic!("Input requires TextState::input()")
        };
        let theme = self.theme;
        let focus = state.focus_handle(cx);
        let focused = focus.is_focused(window);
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
        let frame = div()
            .flex()
            .items_center()
            .w_full()
            .min_h(px(44.))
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
            .when(!self.disabled && (focused || invalid), |el| {
                el.border_color(if invalid { ring.opacity(0.7) } else { ring })
                    .shadow(vec![
                        BoxShadow::new(px(0.), px(0.), ring.opacity(0.1)).spread_radius(px(4.)),
                    ])
            })
            .when(!self.disabled && !focused && !invalid, |el| {
                el.hover(|el| el.border_color(theme.foreground.opacity(0.2)))
            })
            .when_some(self.icon, |el, icon| {
                el.child(
                    div()
                        .pl_4()
                        .text_color(if focused {
                            theme.primary
                        } else {
                            theme.muted_foreground
                        })
                        .child(icon),
                )
            })
            .child(
                div().flex_1().min_w_0().child(
                    NativeInput::new(editor)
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
                        .min_h(px(42.)),
                ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .children(self.trailing)
                    .when(invalid || status == Status::Valid, |el| {
                        el.child(
                            div()
                                .size(px(20.))
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_sm()
                                .bg(if invalid { ring.opacity(0.1) } else { ring })
                                .text_color(if invalid {
                                    ring
                                } else {
                                    theme.primary_foreground
                                })
                                .child(if invalid { "!" } else { "✓" }),
                        )
                    }),
            );
        let message = match status {
            Status::Error(error) => Some(error),
            Status::Empty => self.hint.filter(|hint| !hint.is_empty()),
            _ => None,
        };
        div()
            .id(self.id)
            .w_full()
            .when(
                !self.label.is_empty() || self.label_action.is_some(),
                |el| {
                    el.child(
                        caption(self.label, &focus, self.disabled, self.required, theme)
                            .children(self.label_action),
                    )
                },
            )
            .child(frame)
            .when_some(message, |el, message| {
                el.child(
                    div()
                        .mt_1()
                        .text_xs()
                        .text_color(if invalid {
                            theme.destructive
                        } else {
                            theme.muted_foreground
                        })
                        .child(message),
                )
            })
    }
}

/// A wrapping editor with internal scrolling. Use [TextState::textarea].
#[derive(IntoElement)]
pub struct Textarea {
    id: ElementId,
    state: Entity<TextState>,
    label: SharedString,
    theme: Theme,
    invalid: bool,
    disabled: bool,
}

impl Textarea {
    pub fn new(id: impl Into<ElementId>, state: &Entity<TextState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            label: SharedString::default(),
            theme: Theme::default(),
            invalid: false,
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

    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Textarea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state.read(cx);
        let Editor::Textarea(editor) = &state.editor else {
            panic!("Textarea requires TextState::textarea()")
        };
        let focus = state.focus_handle(cx);
        let theme = self.theme;
        let focused = focus.is_focused(window);
        let field = div()
            .min_h(px(64.))
            .w_full()
            .border_1()
            .border_color(theme.input)
            .rounded(px(RADIUS_MD))
            .when(theme.is_dark, |el| el.bg(theme.input.opacity(0.3)))
            .when(self.disabled, |el| el.cursor_not_allowed().opacity(0.5))
            .when((focused || self.invalid) && !self.disabled, |el| {
                el.border_color(if self.invalid {
                    theme.destructive
                } else {
                    theme.ring
                })
                .shadow(vec![theme.focus_ring(self.invalid)])
            })
            .child(
                NativeTextarea::new(editor)
                    .when(!self.label.is_empty(), |el| {
                        el.aria_label(self.label.clone())
                    })
                    .appearance(false)
                    .bordered(false)
                    .disabled(self.disabled)
                    .text_color(theme.foreground)
                    .text_sm()
                    .px_3()
                    .py_2(),
            );
        div()
            .id(self.id)
            .w_full()
            .when(!self.label.is_empty(), |el| {
                el.child(caption(self.label, &focus, self.disabled, false, theme))
            })
            .child(field)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
