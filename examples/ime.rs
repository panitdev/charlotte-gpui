//! Single-line editing and password probe. Run with cargo run --example ime.
use charlotte_gpui::{Input, InputState, Root, TextEvent, init};
use gpui::{
    App, Bounds, Context, Entity, Focusable, SharedString, Window, WindowBounds, WindowOptions,
    div, prelude::*, px, rgb, size,
};

struct Probe {
    editor: Entity<InputState>,
    password: Entity<InputState>,
    submitted: Option<SharedString>,
}

impl Probe {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            InputState::builder()
                .placeholder("이름을 입력하세요")
                .build(window, cx)
        });
        let password = cx.new(|cx| InputState::builder().masked(true).build(window, cx));
        cx.observe(&editor, |_, _, cx| cx.notify()).detach();
        cx.observe(&password, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&editor, |this, _, event: &TextEvent, cx| {
            if let TextEvent::Submit(value) = event {
                this.submitted = Some(value.clone());
                cx.notify();
            }
        })
        .detach();
        Self {
            editor,
            password,
            submitted: None,
        }
    }

    fn load_sample(&mut self, _: &gpui::ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.editor.update(cx, |state, cx| {
            state.set_value("샬롯 🌿", window, cx);
            state.focus_handle(cx).focus(window, cx);
        });
        cx.notify();
    }
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editor = self.editor.read(cx);
        let status = if editor.is_composing(cx) {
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
            .child(Input::new("name", &self.editor).label("이름"))
            .child(format!(
                "{status} · {} · 선택 범위 (바이트) {:?}",
                editor.value(cx),
                editor.selected_range(cx)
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
            .child(Input::new("password", &self.password).label("암호"))
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        init(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(480.), px(380.)), cx);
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
