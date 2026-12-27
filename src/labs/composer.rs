//! The chat form owns the outline. Its inner editor has no field chrome.
use crate::{Button, ButtonSize, TextareaState, Theme};
use gpui::{
    App, Bounds, Entity, Focusable, PathBuilder, Pixels, Window, canvas, div, point, prelude::*, px,
};
use gpui_component::{
    Sizable, Size,
    input::{Enter, Textarea},
};
use std::{cell::Cell, rc::Rc};

type Submit = Rc<dyn Fn(&mut Window, &mut App)>;

pub(super) struct ComposerView {
    pub draft: Entity<TextareaState>,
    pub theme: Theme,
    pub stop: Option<Button>,
    pub disabled: bool,
    pub placeholder_opacity: f32,
    pub submit: Submit,
}

impl ComposerView {
    pub fn render(
        self,
        measure: impl Fn(Bounds<Pixels>, Bounds<Pixels>, &mut App) + 'static,
        window: &Window,
        cx: &App,
    ) -> impl IntoElement {
        let Self {
            draft,
            theme,
            stop,
            disabled,
            placeholder_opacity,
            submit,
        } = self;
        let state = draft.read(cx);
        let editor = &state.editor;
        let focused = state.focus_handle(cx).is_focused(window);
        let alpha = if state.value(cx).is_empty() {
            placeholder_opacity.clamp(0., 1.)
        } else {
            1.
        };
        let guard = editor.clone();
        let enter = submit.clone();
        let text_bounds = Rc::new(Cell::new(None));
        let measured = text_bounds.clone();
        // Small native editors have an 8px horizontal and 2px vertical inset.
        // Account for that inset in layout and in the measured flight origin.
        let input = div()
            .flex_1()
            .min_w_0()
            .min_h(px(32.))
            .mr(px(-8.))
            .opacity(alpha)
            .on_children_prepainted(move |bounds, _, _| {
                let mut field = bounds[0];
                field.origin.x += px(8.);
                field.size.width = (field.size.width - px(16.)).max(px(0.));
                measured.set(Some(field));
            })
            .capture_action(move |action: &Enter, window, cx| {
                if guard.read(cx).is_composing() {
                    cx.stop_propagation();
                } else if !action.shift {
                    cx.stop_propagation();
                    enter(window, cx);
                }
            })
            .child(
                Textarea::new(editor)
                    .with_size(Size::Small)
                    .aria_label(crate::LabelKey::Message.text(cx))
                    .appearance(false)
                    .bordered(false)
                    .text_color(theme.foreground)
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .py(px(2.))
                    .min_h(px(32.))
                    .max_h(px(200.)),
            );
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
                    window.paint_path(path, theme.primary_foreground);
                }
            },
        )
        .size(px(16.));
        let form = div()
            .relative()
            .w_full()
            .max_w(px(770.))
            .flex()
            .items_end()
            .gap(px(6.))
            .p(px(6.))
            .pl(px(2.))
            .rounded(px(14.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.card)
            .when(focused, |el| {
                el.child(
                    div()
                        .absolute()
                        .inset(px(-4.))
                        .rounded(px(17.))
                        .border_2()
                        .border_color(theme.ring),
                )
            })
            .child(input)
            .children(stop)
            .child(
                Button::new("send")
                    .theme(theme)
                    .size(ButtonSize::IconSm)
                    .aria_label(crate::LabelKey::Send.text(cx))
                    .icon(arrow)
                    .disabled(disabled)
                    .on_click(move |_, w, c| submit(w, c)),
            );
        div()
            .flex()
            .justify_center()
            .flex_none()
            .px(px(10.))
            .pb(px(10.))
            .on_children_prepainted(move |bounds, _, cx| {
                if let Some(text) = text_bounds.get() {
                    measure(bounds[0], text, cx);
                }
            })
            .child(form)
    }
}
