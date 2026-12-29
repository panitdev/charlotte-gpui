//! The chat form owns the outline. Its inner editor has no field chrome.
use crate::{
    BoundsObserver, Button, ButtonSize, ButtonStyle, Part, TextareaState, Theme, measured,
};
use gpui::{
    AnyElement, App, Bounds, Corners, Edges, ElementId, Entity, Focusable, PathBuilder, Pixels,
    SharedString, Window, canvas, div, point, prelude::*, px,
};
use gpui_component::{
    Sizable, Size,
    input::{Enter, Textarea},
};
use std::{cell::Cell, rc::Rc};

/// Layout shared by the standalone and integrated forms.
#[derive(Clone, Copy, Debug)]
pub struct ComposerStyle {
    pub max_width: Pixels,
    /// Space outside the form.
    pub outer: Edges<Pixels>,
    /// Padding inside the outline.
    pub insets: Edges<Pixels>,
    pub corners: Corners<Pixels>,
    pub gap: Pixels,
    /// Total space around the text, including the native editor insets.
    /// None preserves the original vertically centered, compact layout.
    pub editor_padding: Option<Edges<Pixels>>,
    pub text_size: Pixels,
    pub line_height: Pixels,
    pub min_height: Pixels,
    pub max_height: Pixels,
    pub send: ButtonStyle,
}

impl Default for ComposerStyle {
    fn default() -> Self {
        Self {
            max_width: px(770.),
            outer: Edges {
                top: px(0.),
                ..Edges::all(px(10.))
            },
            insets: Edges {
                left: px(2.),
                ..Edges::all(px(6.))
            },
            corners: px(14.).into(),
            gap: px(6.),
            editor_padding: None,
            text_size: px(14.),
            line_height: px(20.),
            min_height: px(32.),
            max_height: px(200.),
            send: Default::default(),
        }
    }
}

/// Additional presentation shared by standalone and integrated composers.
/// Keep the draft's native placeholder empty when supplying styled text.
#[derive(Clone, Debug)]
pub struct ComposerAppearance {
    /// Spacing after the leading slot. None uses [ComposerStyle::gap].
    pub leading_gap: Option<Pixels>,
    /// Inner form around the text area and actions, after the leading slot.
    pub form_padding: Edges<Pixels>,
    pub form_corners: Corners<Pixels>,
    /// Space from the border to the two-pixel focus outline. Negative is inset.
    pub focus_offset: Pixels,
    /// Hint and color shown for an empty draft, also providing its accessible
    /// label. A native placeholder on the draft takes precedence.
    pub placeholder: Option<(SharedString, gpui::Hsla)>,
    /// Overrides the send button's shadows, including when disabled.
    pub send_shadows: Option<Vec<gpui::BoxShadow>>,
}

impl Default for ComposerAppearance {
    fn default() -> Self {
        Self {
            leading_gap: None,
            form_padding: Default::default(),
            form_corners: Default::default(),
            focus_offset: px(1.),
            placeholder: None,
            send_shadows: None,
        }
    }
}

type SendMessage = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;

/// Standalone chat or comment editor. Observe the draft from the owner to
/// update the send button. Enter sends and clears, Shift+Enter adds a line.
#[derive(IntoElement)]
pub struct ChatComposer {
    id: ElementId,
    draft: Entity<TextareaState>,
    theme: Theme,
    pub(super) stop: Option<Button>,
    pub(super) leading: Option<AnyElement>,
    pub(super) observer: Option<BoundsObserver>,
    pub(super) measure_inner: bool,
    style: ComposerStyle,
    appearance: ComposerAppearance,
    sending: bool,
    send: SendMessage,
}

impl ChatComposer {
    pub fn new(
        id: impl Into<ElementId>,
        draft: &Entity<TextareaState>,
        send: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            draft: draft.clone(),
            theme: Theme::default(),
            stop: None,
            leading: None,
            observer: None,
            measure_inner: false,
            style: Default::default(),
            appearance: Default::default(),
            sending: false,
            send: Rc::new(send),
        }
    }
    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }
    pub fn style(mut self, style: ComposerStyle) -> Self {
        self.style = style;
        self
    }
    pub fn appearance(mut self, appearance: ComposerAppearance) -> Self {
        self.appearance = appearance;
        self
    }
    pub fn sending(mut self, sending: bool) -> Self {
        self.sending = sending;
        self
    }
    pub fn leading(mut self, element: impl IntoElement) -> Self {
        self.leading = Some(element.into_any_element());
        self
    }
    pub fn observe_bounds(mut self, observer: &BoundsObserver) -> Self {
        self.observer = Some(observer.clone());
        self
    }
    pub fn on_stop(mut self, stop: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.stop = Some(Self::stop_button(stop));
        self
    }
    pub(super) fn stop_button(stop: impl Fn(&mut Window, &mut App) + 'static) -> Button {
        Button::new("stop")
            .label("□")
            .size(ButtonSize::IconSm)
            .variant(crate::ButtonVariant::Outline)
            .on_click(move |_, w, cx| stop(w, cx))
    }

    pub(super) fn form(
        self,
        placeholder_opacity: f32,
        measure: impl Fn(Bounds<Pixels>, Bounds<Pixels>, &mut App) + 'static,
        on_submit: impl Fn(&SharedString, &mut App) + 'static,
        window: &Window,
        cx: &App,
    ) -> gpui::Div {
        let Self {
            draft,
            theme,
            stop,
            sending,
            style,
            appearance,
            leading,
            observer,
            measure_inner,
            send,
            ..
        } = self;
        let stop = stop.map(|button| {
            button
                .theme(theme)
                .aria_label(crate::LabelKey::Stop.text(cx))
        });
        let disabled = sending || draft.read(cx).value(cx).trim().is_empty();
        let field = draft.clone();
        let submit = Rc::new(move |window: &mut Window, cx: &mut App| {
            let text = field.read(cx).value(cx);
            if sending || text.trim().is_empty() || field.read(cx).is_composing(cx) {
                return;
            }
            field.update(cx, |s, cx| s.set_value("", window, cx));
            on_submit(&text, cx);
            send(text, window, cx);
        });
        let state = draft.read(cx);
        let editor = &state.editor;
        let focused = state.focus_handle(cx).is_focused(window);
        let empty = state.value(cx).is_empty();
        let placeholder = appearance.placeholder.filter(|(text, _)| {
            !text.is_empty() && editor.read(cx).presentation().placeholder().is_empty()
        });
        let label = placeholder.as_ref().map_or_else(
            || crate::LabelKey::Message.text(cx),
            |(text, _)| text.clone(),
        );
        let alpha = if empty {
            placeholder_opacity.clamp(0., 1.)
        } else {
            1.
        };
        let guard = editor.clone();
        let enter = submit.clone();
        let text_bounds = Rc::new(Cell::new(None));
        let origin = text_bounds.clone();
        // The native editor always insets the text. Add any extra padding to
        // the editor and recover smaller insets with negative margins.
        let native = Edges {
            left: Size::Small.input_px(),
            right: Size::Small.input_px(),
            ..Edges::all(Size::Small.input_py())
        };
        let adjustment = match style.editor_padding {
            Some(pad) => pad + native.map(|p| -*p),
            None => Edges {
                left: px(0.),
                right: -native.right,
                ..Edges::all(px(2.))
            },
        };
        let margin = adjustment.map(|p| (*p).min(px(0.)));
        let extra = adjustment.map(|p| (*p).max(px(0.)));
        let vertical = -margin.top - margin.bottom;
        let inset = (native + extra).map(|p| -*p);
        let input = div()
            .flex_1()
            .min_w_0()
            .min_h(style.min_height + vertical)
            .mt(margin.top)
            .mr(margin.right)
            .mb(margin.bottom)
            .ml(margin.left)
            .on_children_prepainted(move |bounds, _, _| {
                let mut field = bounds[0].extend(inset);
                field.size = field.size.map(|v| v.max(px(0.)));
                origin.set(Some(field));
            })
            .capture_action(move |action: &Enter, window, cx| {
                if guard.read(cx).is_composing() {
                    cx.stop_propagation();
                } else if !action.shift {
                    cx.stop_propagation();
                    enter(window, cx);
                }
            })
            .child(measured(
                Textarea::new(editor)
                    .with_size(Size::Small)
                    .aria_label(label)
                    .appearance(false)
                    .bordered(false)
                    .text_color(theme.foreground)
                    .text_size(style.text_size)
                    .line_height(style.line_height)
                    .when(style.editor_padding.is_some(), |el| el.items_start())
                    .map(|el| crate::padded(el, extra))
                    .min_h(style.min_height + vertical)
                    .max_h(style.max_height + vertical),
                observer.as_ref(),
                Part::Editor,
            ));
        // Keep the hint behind the native editor so its caret, IME and hit
        // targets remain native. Never change the global editor palette.
        let editor_box = div()
            .relative()
            .flex()
            .flex_1()
            .min_w_0()
            .opacity(alpha)
            .when_some(placeholder.filter(|_| empty), |el, (hint, color)| {
                el.child(
                    div()
                        .absolute()
                        .inset_0()
                        .overflow_hidden()
                        .flex()
                        .map(|hint| match style.editor_padding {
                            Some(pad) => crate::padded(hint, pad),
                            None => hint.items_center().pl(native.left),
                        })
                        .text_size(style.text_size)
                        .line_height(style.line_height)
                        .text_color(color)
                        .child(hint),
                )
            })
            .child(input);
        let arrow = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let at = |x, y| bounds.center() + point(px(x), px(y));
                let mut path = PathBuilder::stroke(px(1.6));
                path.move_to(at(0., 5.5));
                path.line_to(at(0., -5.));
                path.move_to(at(-5., 0.));
                path.line_to(at(0., -5.));
                path.line_to(at(5., 0.));
                if let Ok(path) = path.build() {
                    window.paint_path(
                        path,
                        if disabled {
                            style
                                .send
                                .disabled_foreground
                                .unwrap_or(theme.primary_foreground)
                        } else {
                            theme.primary_foreground
                        },
                    );
                }
            },
        )
        .size(px(16.));
        let inner = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_end()
            .gap(style.gap)
            .map(|el| crate::padded(el, appearance.form_padding))
            .map(|el| crate::rounded(el, appearance.form_corners))
            .child(measured(editor_box, observer.as_ref(), Part::EditorContent))
            .children(stop)
            .child(measured(
                Button::new("send")
                    .style(style.send)
                    .when_some(appearance.send_shadows, Button::shadows)
                    .theme(theme)
                    .size(ButtonSize::IconSm)
                    .aria_label(crate::LabelKey::Send.text(cx))
                    .icon(measured(arrow, observer.as_ref(), Part::SendIcon))
                    .disabled(disabled)
                    .on_click(move |_, w, c| submit(w, c)),
                observer.as_ref(),
                Part::Send,
            ));
        let inner_bounds = measure_inner.then(|| Rc::new(Cell::new(None)));
        let form = div()
            .when_some(inner_bounds.clone(), |el, inner| {
                el.on_children_prepainted(move |bounds, _, _| inner.set(bounds.last().copied()))
            })
            .w_full()
            .flex()
            .items_end()
            .gap(appearance.leading_gap.unwrap_or(style.gap))
            .map(|el| crate::padded(el, style.insets))
            .map(|el| crate::rounded(el, style.corners))
            .border_1()
            .border_color(theme.border)
            .bg(theme.card)
            .children(leading)
            .child(measured(inner, observer.as_ref(), Part::ComposerForm));
        // GPUI paints a parent's border after its children. Paint the focus
        // ring as a sibling so it can also overlap that border.
        let outset = appearance.focus_offset + px(2.);
        let frame = div()
            .relative()
            .w_full()
            .max_w(style.max_width)
            .child(measured(form, observer.as_ref(), Part::Composer))
            .when(focused, |el| {
                el.child(
                    div()
                        .absolute()
                        .inset(-outset)
                        .map(|el| {
                            crate::rounded(el, style.corners.map(|r| (*r + outset).max(px(0.))))
                        })
                        .border_2()
                        .border_color(theme.ring),
                )
            });
        div()
            .flex()
            .justify_center()
            .flex_none()
            .map(|el| crate::padded(el, style.outer))
            .on_children_prepainted(move |bounds, _, cx| {
                if let Some(text) = text_bounds.get() {
                    let form = inner_bounds
                        .as_ref()
                        .and_then(|b| b.get())
                        .unwrap_or(bounds[0]);
                    measure(form, text, cx);
                }
            })
            .child(frame)
    }
}

impl RenderOnce for ChatComposer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        self.form(1., |_, _, _| {}, |_, _| {}, window, cx).id(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn composer_and_chat_preserve_original_metrics() {
        let style = ComposerStyle::default();
        assert_eq!(style.max_width, px(770.));
        assert_eq!(style.insets.left, px(2.));
        assert_eq!(style.insets.top, px(6.));
        assert_eq!(style.corners, px(14.).into());
        assert_eq!(style.line_height, px(20.));
        assert_eq!(style.send.disabled_opacity, None);
        let appearance = ComposerAppearance::default();
        assert_eq!(appearance.focus_offset, px(1.));
        assert_eq!(appearance.leading_gap, None);
        assert_eq!(appearance.form_padding, px(0.).into());
        assert!(appearance.placeholder.is_none());
        assert!(appearance.send_shadows.is_none());
        let chat = crate::labs::ChatStyle::default();
        assert_eq!(chat.max_width, px(736.));
        assert_eq!(chat.row_gap, None);
        assert_eq!(chat.insets, None);
        assert!(!chat.selectable);
        for bubble in [chat.user, chat.agent] {
            assert_eq!(bubble.corners, px(24.).into());
            assert_eq!(bubble.width_fraction, 0.86);
            assert_eq!(bubble.background, None);
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requires a Linux display"]
    fn composer_padding_is_total_and_flight_starts_at_painted_text() {
        let setting = Rc::new(Cell::new(None));
        let padding = setting.clone();
        let sample = Rc::new(Cell::new(None));
        let seen = sample.clone();
        let editor = Rc::new(std::cell::OnceCell::new());
        let native = editor.clone();
        crate::window_tests::run(
            move |w, cx| {
                let draft =
                    cx.new(|cx| TextareaState::builder().default_value("text").build(w, cx));
                native.set(draft.read(cx).editor.clone()).ok().unwrap();
                Box::new(move |w, cx| {
                    let sample = sample.clone();
                    ChatComposer::new("draft", &draft, |_, _, _| {})
                        .style(ComposerStyle {
                            editor_padding: padding.get(),
                            min_height: px(48.),
                            ..Default::default()
                        })
                        .form(
                            1.,
                            move |form, field, _| sample.set(Some((form, field))),
                            |_, _| {},
                            w,
                            cx,
                        )
                        .id("draft")
                        .into_any_element()
                })
            },
            move |w, cx| {
                for requested in [
                    None,
                    Some(Edges::all(px(0.))),
                    Some(Edges {
                        top: px(7.),
                        bottom: px(1.),
                        left: px(3.),
                        right: px(14.),
                    }),
                ] {
                    setting.set(requested);
                    crate::window_tests::draw(w, cx);
                    let (form, field) = seen.get().unwrap();
                    let text = editor.get().unwrap().read(cx).text_bounds().unwrap();
                    let pad = requested.unwrap_or(Edges {
                        left: px(8.),
                        right: px(0.),
                        ..Edges::all(px(4.))
                    });
                    let style = ComposerStyle::default();
                    assert_eq!(text.left(), field.left());
                    if requested.is_some() {
                        assert_eq!(text.top(), field.top());
                    } else {
                        // The original field centers a short line, while its
                        // flight always starts 4 px inside the editor.
                        assert_eq!(text.top(), form.center().y - style.line_height / 2.);
                    }
                    assert_eq!(text.size.width, field.size.width);
                    assert_eq!(
                        field.left(),
                        form.left() + px(1.) + style.insets.left + pad.left
                    );
                    assert_eq!(
                        field.top(),
                        form.top() + px(1.) + style.insets.top + pad.top
                    );
                    assert_eq!(
                        field.right(),
                        form.right()
                            - px(1.)
                            - style.insets.right
                            - px(36.)
                            - style.gap
                            - pad.right
                    );
                    assert_eq!(
                        field.bottom(),
                        form.bottom() - px(1.) - style.insets.bottom - pad.bottom
                    );
                }
            },
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requires a Linux display"]
    fn measured_parts_follow_layout_in_both_composers() {
        use crate::{BoundsObserver, Part, labs::*};
        let bounds = Rc::new(std::cell::RefCell::new(std::collections::HashMap::new()));
        let seen = bounds.clone();
        let standalone = Rc::new(std::cell::RefCell::new(std::collections::HashMap::new()));
        let comment = standalone.clone();
        crate::window_tests::run(
            move |w, cx| {
                let observer = BoundsObserver::new(move |part, b| {
                    bounds.borrow_mut().insert(part, b);
                });
                let standalone = BoundsObserver::new(move |part, b| {
                    standalone.borrow_mut().insert(part, b);
                });
                let draft = cx.new(|cx| TextareaState::builder().build(w, cx));
                let other = cx.new(|cx| TextareaState::builder().build(w, cx));
                Box::new(move |_, _| {
                    let style = ChatStyle {
                        max_width: px(280.),
                        selectable: true,
                        user: BubbleStyle {
                            padding: Some(px(5.).into()),
                            line_height: Some(px(24.)),
                            ..Default::default()
                        },
                        ..Default::default()
                    };
                    div()
                        .w(px(500.))
                        .child(
                            AgentChat::new("chat", Theme::light())
                                .style(style)
                                .user_group(
                                    "one",
                                    "Hello",
                                    false,
                                    Some(div().h(px(12.)).into_any_element()),
                                    Some(div().h(px(17.)).into_any_element()),
                                )
                                .before_composer(div().h(px(18.)))
                                .composer(&draft, |_, _, _| {})
                                .leading(div().w(px(30.)))
                                .observe_bounds(&observer),
                        )
                        .child(
                            ChatComposer::new("comment", &other, |_, _, _| {})
                                .leading(div().w(px(20.)))
                                .appearance(ComposerAppearance {
                                    leading_gap: Some(px(3.)),
                                    form_padding: px(4.).into(),
                                    placeholder: Some(("Hint".into(), gpui::black().opacity(0.5))),
                                    ..Default::default()
                                })
                                .observe_bounds(&standalone),
                        )
                        .into_any_element()
                })
            },
            move |_, _| {
                let b = seen.borrow();
                let prompt = b[&Part::Prompt("one".into())];
                assert_eq!(prompt.size.height, px(34.));
                let group = b[&Part::PromptGroup("one".into())];
                assert_eq!(group.size.width, px(280.));
                assert_eq!(group.top() + px(12.), prompt.top());
                assert_eq!(group.bottom() - px(17.), prompt.bottom());
                let form = b[&Part::ComposerForm];
                assert_eq!(
                    form.left(),
                    b[&Part::Composer].left() + px(1. + 2. + 30. + 6.)
                );
                assert_eq!(form.right(), b[&Part::Send].right());
                let field = b[&Part::EditorContent];
                assert_eq!(field.left(), form.left());
                assert_eq!(field.right(), b[&Part::Editor].right() - px(8.));
                assert_eq!(b[&Part::SendIcon].center(), b[&Part::Send].center());
                assert_eq!(prompt.right(), b[&Part::Composer].center().x + px(140.));
                assert!(b[&Part::Editor].left() >= b[&Part::Composer].left() + px(30.));
                assert_eq!(b[&Part::Send].size.width, px(36.));
                assert!(b[&Part::Editor].right() <= b[&Part::Send].left() + px(8.));
                assert!(prompt.bottom() + px(18.) <= b[&Part::Composer].top());
                let b = comment.borrow();
                let form = b[&Part::ComposerForm];
                assert_eq!(
                    form.left(),
                    b[&Part::Composer].left() + px(1. + 2. + 20. + 3.)
                );
                assert_eq!(b[&Part::EditorContent].left(), form.left() + px(4.));
                assert_eq!(b[&Part::Send].right(), form.right() - px(4.));
                assert_eq!(b[&Part::SendIcon].center(), b[&Part::Send].center());
            },
        );
    }
}
