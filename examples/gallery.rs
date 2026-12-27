use charlotte_gpui::{
    Button, ButtonSize as Size, ButtonVariant as Variant, Card, Label, Theme, glass::GlassDemo,
    theme,
};
use gpui::{
    App, Bounds, Context, Entity, FocusHandle, FontWeight, Window, WindowBounds, WindowOptions,
    div, prelude::*, px, size,
};

gpui::actions!(gallery, [NextField, PreviousField]);

struct Gallery {
    glass: Entity<GlassDemo>,
    dark: bool,
    loading: bool,
    reduce_motion: bool,
    submit: FocusHandle,
    last: &'static str,
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = if self.dark {
            Theme::dark()
        } else {
            Theme::light()
        };
        let variants = [
            ("Default", Variant::Default),
            ("Destructive", Variant::Destructive),
            ("Outline", Variant::Outline),
            ("Secondary", Variant::Secondary),
            ("Ghost", Variant::Ghost),
            ("Link", Variant::Link),
        ];
        let sizes = [
            ("XS", Size::Xs),
            ("Small", Size::Sm),
            ("Default", Size::Default),
            ("Large", Size::Lg),
            ("Add extra small", Size::IconXs),
            ("Add small", Size::IconSm),
            ("Add", Size::Icon),
            ("Add large", Size::IconLg),
        ];
        let row = || div().flex().items_center().flex_wrap().gap_3();
        let section = |title| {
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.muted_foreground)
                .child(title)
        };
        div()
            .id("gallery")
            .on_action(|_: &NextField, window, cx| window.focus_next(cx))
            .on_action(|_: &PreviousField, window, cx| window.focus_prev(cx))
            .size_full()
            .overflow_y_scroll()
            .bg(t.background)
            .text_color(t.foreground)
            .font(theme::sans())
            .p_8()
            .child(
                row()
                    .justify_between()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Charlotte"),
                    )
                    .child(
                        Button::new("theme")
                            .theme(t)
                            .variant(Variant::Outline)
                            .size(Size::Sm)
                            .label(if self.dark {
                                "Light theme"
                            } else {
                                "Dark theme"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.dark = !this.dark;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                Card::new()
                    .theme(t)
                    .mt_6()
                    .child(
                        Card::header("Button")
                            .theme(t)
                            .description("Variants and sizes")
                            .action(
                                Button::new("disabled")
                                    .theme(t)
                                    .disabled(true)
                                    .size(Size::Sm)
                                    .label("Disabled"),
                            ),
                    )
                    .child(
                        Card::content()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(row().children(variants.into_iter().enumerate().map(
                                |(i, (name, variant))| {
                                    Button::new(("variant", i))
                                        .theme(t)
                                        .variant(variant)
                                        .label(name)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.last = name;
                                            cx.notify();
                                        }))
                                },
                            )))
                            .child(row().children(sizes.into_iter().enumerate().map(
                                |(i, (name, size))| {
                                    let button = Button::new(("size", i))
                                        .theme(t)
                                        .size(size)
                                        .variant(Variant::Secondary)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.last = name;
                                            cx.notify();
                                        }));
                                    if i < 4 {
                                        button.label(name)
                                    } else {
                                        button.icon("＋").aria_label(name)
                                    }
                                },
                            )))
                            .child(
                                Button::new("motion")
                                    .theme(t)
                                    .variant(Variant::Outline)
                                    .full_width(true)
                                    .label(if self.reduce_motion {
                                        "Enable motion"
                                    } else {
                                        "Reduce motion"
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.reduce_motion = !this.reduce_motion;
                                        cx.set_reduce_motion(this.reduce_motion);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        Card::divided_footer(t)
                            .flex_wrap()
                            .gap_3()
                            .child(
                                Label::new("deployment-label")
                                    .for_control(&self.submit)
                                    .disabled(self.loading)
                                    .child("Production"),
                            )
                            .child(
                                Button::new("deploy")
                                    .theme(t)
                                    .track_focus(&self.submit)
                                    .label("Deploy")
                                    .loading(self.loading)
                                    .loading_text("Deploying…")
                                    .animate_width(true)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.loading = true;
                                        this.last = "Deploy";
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("reset")
                                    .theme(t)
                                    .variant(Variant::Ghost)
                                    .label("Reset")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.loading = false;
                                        this.last = "—";
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .ml_auto()
                                    .text_sm()
                                    .text_color(t.muted_foreground)
                                    .child(format!("Last action   {}", self.last)),
                            ),
                    ),
            )
            .child(
                div()
                    .mt_6()
                    .mb_3()
                    .child(section("Liquid Glass · light surface")),
            )
            .child(
                div()
                    .bg(Theme::light().card)
                    .text_color(Theme::light().card_foreground)
                    .rounded(px(theme::RADIUS_XL))
                    .border_1()
                    .border_color(Theme::light().border)
                    .p_6()
                    .child(self.glass.clone()),
            )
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
                    dark: false,
                    loading: false,
                    reduce_motion: cx.reduce_motion(),
                    submit: cx.focus_handle().tab_stop(true),
                    last: "—",
                })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
