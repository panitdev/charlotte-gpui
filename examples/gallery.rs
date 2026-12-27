use charlotte_gpui::glass::GlassDemo;
use gpui::{
    App, Bounds, Context, Entity, Window, WindowBounds, WindowOptions, div, prelude::*, px, rgb,
    size,
};

gpui::actions!(gallery, [NextField, PreviousField]);

struct Gallery {
    glass: Entity<GlassDemo>,
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("gallery")
            .on_action(|_: &NextField, window, cx| window.focus_next(cx))
            .on_action(|_: &PreviousField, window, cx| window.focus_prev(cx))
            .size_full()
            .overflow_y_scroll()
            .bg(rgb(0xf8f8fa))
            .text_color(rgb(0x18181b))
            .p_8()
            .child(div().text_2xl().child("Charlotte"))
            .child(div().mt_6().mb_3().text_lg().child("Liquid Glass"))
            .child(self.glass.clone())
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.bind_keys([
            gpui::KeyBinding::new("tab", NextField, None),
            gpui::KeyBinding::new("shift-tab", PreviousField, None),
        ]);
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
                cx.new(|cx| Gallery {
                    glass: cx.new(GlassDemo::new),
                })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
