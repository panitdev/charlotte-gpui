//! Matched specimens for docs/pressed-comparison.html. Pass --dark for dark mode.
use charlotte_gpui::*;
use gpui::{
    App, Bounds, Context, Entity, Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};

struct Samples {
    label_focus: gpui::FocusHandle,
    theme: Theme,
    names: Vec<Entity<InputState>>,
    bios: Vec<Entity<TextareaState>>,
}

impl Samples {
    fn new(theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let names = ["", "Charlotte", "", "Charlotte"]
            .map(|value| {
                let field = cx.new(|cx| {
                    InputState::builder()
                        .placeholder("Your name")
                        .default_value(value)
                        .build(window, cx)
                });
                cx.subscribe(&field, |_, _, _: &TextEvent, cx| cx.notify())
                    .detach();
                field
            })
            .to_vec();
        let bios = [
            "",
            "Charlotte UI\nDesktop preview",
            "Check this text",
            "Read only",
        ]
        .map(|value| {
            let field = cx.new(|cx| {
                TextareaState::builder()
                    .placeholder("Write a note")
                    .default_value(value)
                    .build(window, cx)
            });
            cx.subscribe(&field, |_, _, _: &TextEvent, cx| cx.notify())
                .detach();
            field
        })
        .to_vec();
        Self {
            theme,
            names,
            bios,
            label_focus: cx.focus_handle().tab_stop(true),
        }
    }

    fn sample(&self, i: usize) -> impl IntoElement {
        let t = self.theme;
        let row = |y: f32| {
            div()
                .absolute()
                .top(px(y))
                .left(px(20.))
                .w(px(260.))
                .flex()
                .items_center()
                .justify_center()
        };
        let small = if i == 2 {
            ToggleSize::Small
        } else {
            ToggleSize::Default
        };
        let mut card = Card::new().theme(t).w_full();
        let mut header = Card::header("Production").theme(t).divider(i == 3);
        if i != 0 {
            header = header.description("Last deployed 2 hours ago.");
        }
        if i >= 2 {
            header = header.action(
                Button::new(("logs", i))
                    .theme(t)
                    .size(ButtonSize::Xs)
                    .variant(ButtonVariant::Outline)
                    .label("Logs"),
            );
        }
        card = card.child(header);
        if i != 0 {
            card = card.child(Card::content().text_sm().child("All checks passed."));
        }
        if i >= 2 {
            let footer = if i == 3 {
                Card::divided_footer(t)
            } else {
                Card::footer()
            };
            card = card.child(
                footer.justify_end().child(
                    Button::new(("deploy", i))
                        .theme(t)
                        .size(ButtonSize::Sm)
                        .label("Redeploy"),
                ),
            );
        }
        div()
            .id(("specimen", i))
            .relative()
            .w(px(300.))
            .h_full()
            .child(
                row(13.).h(px(64.)).child(
                    Switch::new(("switch", i))
                        .theme(t)
                        .size(small)
                        .default_checked(i != 0)
                        .disabled(i == 3),
                ),
            )
            .child(
                row(87.).h(px(64.)).child(
                    Checkbox::new(("check", i))
                        .theme(t)
                        .default_checked(if i == 2 {
                            CheckState::Indeterminate
                        } else {
                            (i != 0).into()
                        })
                        .disabled(i == 3),
                ),
            )
            .child(
                row(174.).child(
                    Input::new(("name", i), &self.names[i])
                        .theme(t)
                        .label("Display name")
                        .required(true)
                        .hint("Use your public name.")
                        .disabled(i == 3)
                        .validate(|s| s.is_empty().then(|| "Enter a display name.".into())),
                ),
            )
            .child(
                row(302.).child(
                    Textarea::new(("bio", i), &self.bios[i])
                        .theme(t)
                        .label("Bio")
                        .invalid(i == 2)
                        .disabled(i == 3),
                ),
            )
            .child(
                row(428.)
                    .h(px(56.))
                    .gap_3()
                    .when(i >= 2, |el| {
                        el.child(
                            Switch::new(("label-switch", i))
                                .theme(t)
                                .when(i == 2, |s| s.track_focus(&self.label_focus))
                                .default_checked(true)
                                .disabled(i == 3),
                        )
                    })
                    .child(
                        Label::new(("label", i))
                            .disabled(i == 1 || i == 3)
                            .when(i == 2, |l| l.for_control(&self.label_focus))
                            .child("Marketing emails"),
                    ),
            )
            .child(row(514.).child(card))
    }
}
impl Render for Samples {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .size_full()
            .font(theme::sans())
            .bg(self.theme.background)
            .text_color(self.theme.foreground)
            .children((0..4).map(|i| self.sample(i)))
    }
}
fn main() {
    let t = if std::env::args().any(|s| s == "--dark") {
        Theme::dark()
    } else {
        Theme::light()
    };
    gpui_platform::application().run(move |cx: &mut App| {
        charlotte_gpui::init(cx);
        t.apply(cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let bounds = Bounds::centered(None, size(px(1200.), px(812.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                low_power_frame_interval: None,
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("Charlotte Comparison");
                let view = cx.new(|cx| Samples::new(t, window, cx));
                cx.new(|cx| Root::new(view, window, cx))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
