use gpui::{
    App, Bounds, Context, Window, WindowBounds, WindowOptions, div, prelude::*, px, rgb, size,
};

struct Gallery;

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("gallery")
            .size_full()
            .overflow_y_scroll()
            .bg(rgb(0xf8f8fa))
            .text_color(rgb(0x18181b))
            .p_8()
            .child(div().text_2xl().child("Charlotte"))
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(960.), px(720.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("Charlotte Gallery");
                cx.new(|_| Gallery)
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
