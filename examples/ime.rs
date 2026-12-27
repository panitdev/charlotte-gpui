//! Single-line editing probe. Run with cargo run --example ime.
use gpui::{
    App, Bounds, Context, Entity, SharedString, Window, WindowBounds, WindowOptions, div,
    prelude::*, px, rgb, size,
};
use gpui_component::{
    Root,
    input::{Input, InputEvent, InputState},
};

struct Probe {
    editor: Entity<InputState>,
    submitted: Option<SharedString>,
}

impl Probe {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| InputState::new(window, cx).placeholder("이름을 입력하세요"));
        // Marked text updates notify observers without emitting InputEvent::Change.
        cx.observe(&editor, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&editor, |this, editor, event: &InputEvent, cx| {
            let state = editor.read(cx);
            if matches!(event, InputEvent::PressEnter { .. }) && !state.is_composing() {
                this.submitted = Some(state.value());
                cx.notify();
            }
        })
        .detach();
        Self {
            editor,
            submitted: None,
        }
    }

    fn load_sample(&mut self, _: &gpui::ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.editor.update(cx, |state, cx| {
            // set_value resets selection and undo history. Ignore echoes and active preedit.
            let sample = "샬롯 🌿";
            if !state.is_composing() && state.value().as_ref() != sample {
                state.set_value(sample, window, cx);
            }
            state.focus(window, cx);
        });
        cx.notify();
    }
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editor = self.editor.read(cx);
        let status = if editor.is_composing() {
            "조합 중"
        } else {
            "입력"
        };
        div()
            .size_full()
            .bg(rgb(0xf7f7f8))
            .text_color(rgb(0x18181b))
            .flex()
            .flex_col()
            .gap_3()
            .p_8()
            .child("이름")
            .child(
                div()
                    .bg(rgb(0xffffff))
                    .border_1()
                    .border_color(rgb(0xd4d4d8))
                    .rounded_lg()
                    .px_3()
                    .py_2()
                    .child(
                        Input::new(&self.editor)
                            .aria_label("이름")
                            .appearance(false)
                            .bordered(false)
                            .focus_bordered(false),
                    ),
            )
            .child(format!(
                "{status} · {} · 선택 범위 (바이트) {:?}",
                editor.value(),
                editor.selected_range()
            ))
            .child(format!(
                "Enter로 제출한 값 · {}",
                self.submitted.as_deref().unwrap_or("—")
            ))
            .child(
                div()
                    .id("load-sample")
                    .cursor_pointer()
                    .underline()
                    .on_click(cx.listener(Self::load_sample))
                    .child("예시 이름 불러오기"),
            )
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        gpui_component::init(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(480.), px(320.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("Charlotte · IME");
                let view = cx.new(|cx| Probe::new(window, cx));
                cx.new(|cx| Root::new(view, window, cx))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
