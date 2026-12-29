use charlotte_gpui::{
    Button, ButtonSize as Size, ButtonVariant as Variant, Card, Label, OverlayHost, Theme, theme,
};
use gpui::{
    App, Bounds, Context, Entity, FocusHandle, FontWeight, Window, WindowBounds, WindowOptions,
    div, prelude::*, px, size,
};

#[path = "gallery/glass.rs"]
mod glass;
#[path = "gallery/korean.rs"]
mod korean;
use glass::GlassDemo;
#[path = "gallery/settings.rs"]
mod settings;
use settings::Settings;

#[path = "gallery/overlays.rs"]
mod overlays;
use overlays::Overlays;
#[cfg(feature = "labs")]
#[path = "gallery/ambient.rs"]
mod ambient;
#[cfg(feature = "labs")]
#[path = "gallery/flow.rs"]
mod flow;
#[cfg(feature = "labs")]
#[path = "gallery/navigation.rs"]
mod navigation;
#[cfg(feature = "labs")]
#[path = "gallery/stream.rs"]
mod stream;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Settings,
    Components,
    Overlays,
    #[cfg(feature = "labs")]
    Labs,
}

struct Gallery {
    settings: Entity<Settings>,
    fields: Entity<settings::FieldDemo>,
    page: Page,
    #[cfg(feature = "labs")]
    lab: usize,
    #[cfg(feature = "labs")]
    navigation: Entity<navigation::Navigation>,
    #[cfg(feature = "labs")]
    flow: Entity<flow::FlowsDemo>,
    #[cfg(feature = "labs")]
    stream: Entity<stream::Stream>,
    #[cfg(feature = "labs")]
    ambient: Entity<ambient::Ambient>,
    host: Entity<OverlayHost>,
    overlays: Entity<Overlays>,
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
        let content = div()
            .id("gallery")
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
                        row()
                            .children(
                                [
                                    (Page::Settings, "Settings"),
                                    (Page::Components, "Components"),
                                    (Page::Overlays, "Overlays"),
                                    #[cfg(feature = "labs")]
                                    (Page::Labs, "Labs"),
                                ]
                                .into_iter()
                                .map(|(page, label)| {
                                    Button::new(label)
                                        .theme(t)
                                        .size(Size::Sm)
                                        .variant(if page == self.page {
                                            Variant::Secondary
                                        } else {
                                            Variant::Ghost
                                        })
                                        .label(label)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.page = page;
                                            cx.notify();
                                        }))
                                }),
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
                                        let palette = if this.dark {
                                            Theme::dark()
                                        } else {
                                            Theme::light()
                                        };
                                        palette.apply(cx);
                                        #[cfg(feature = "labs")]
                                        this.navigation.update(cx, |page, cx| {
                                            page.theme = palette;
                                            cx.notify();
                                        });
                                        #[cfg(feature = "labs")]
                                        this.flow.update(cx, |page, cx| {
                                            page.theme = palette;
                                            cx.notify();
                                        });
                                        #[cfg(feature = "labs")]
                                        this.stream.update(cx, |page, cx| {
                                            page.theme = palette;
                                            cx.notify();
                                        });
                                        #[cfg(feature = "labs")]
                                        this.ambient.update(cx, |page, cx| {
                                            page.theme = palette;
                                            cx.notify();
                                        });
                                        this.overlays.update(cx, |overlays, cx| {
                                            overlays.theme = palette;
                                            cx.notify();
                                        });
                                        this.fields.update(cx, |fields, cx| {
                                            fields.theme = palette;
                                            cx.notify();
                                        });
                                        this.settings.update(cx, |settings, cx| {
                                            settings.theme = palette;
                                            cx.notify();
                                        });
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .when(self.page == Page::Settings, |el| {
                el.child(self.settings.clone())
            })
            .when(self.page == Page::Overlays, |el| {
                el.child(self.overlays.clone())
            })
            .when(self.page == Page::Components, |el| {
                el.child(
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
                .child(self.fields.clone())
                .child(
                    div().mt_4().child(
                        Button::new("compact")
                            .theme(t)
                            .variant(Variant::Outline)
                            .label("Compact action")
                            .style(charlotte_gpui::ButtonStyle {
                                borderless: true,
                                padding: Some(gpui::Edges::all(px(6.))),
                                height: Some(px(32.)),
                                ..Default::default()
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.last = "Compact";
                                cx.notify();
                            })),
                    ),
                )
            });
        #[cfg(feature = "labs")]
        let content = content.when(self.page == Page::Labs, |el| {
            el.child(
                row().mt_5().mb_3().children(
                    ["Navigation", "Flows", "Streaming", "Ambient"]
                        .into_iter()
                        .enumerate()
                        .map(|(index, title)| {
                            Button::new(("labs-tab", index))
                                .theme(t)
                                .label(title)
                                .size(Size::Sm)
                                .variant(if index == self.lab {
                                    Variant::Outline
                                } else {
                                    Variant::Ghost
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.lab = index;
                                    cx.notify();
                                }))
                        }),
                ),
            )
            .child(match self.lab {
                0 => self.navigation.clone().into_any_element(),
                1 => self.flow.clone().into_any_element(),
                2 => self.stream.clone().into_any_element(),
                3 => self.ambient.clone().into_any_element(),
                _ => unreachable!(),
            })
        });
        div()
            .relative()
            .size_full()
            .font(theme::sans())
            .text_color(t.foreground)
            .child(content)
            .child(self.host.clone())
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        charlotte_gpui::init(cx);
        if std::env::var_os("CHARLOTTE_KO").is_some() {
            charlotte_gpui::set_labels(cx, korean::translate);
        }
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
                // Preview animation at display cadence even under the power-saver profile.
                low_power_frame_interval: None,
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("Charlotte Gallery");
                let (host, stack) = OverlayHost::new(window, cx);
                let view = cx.new(|cx| Gallery {
                    fields: cx.new(|cx| settings::FieldDemo::new(window, cx)),
                    settings: cx.new(|cx| Settings::new(window, cx)),
                    page: Page::Settings,
                    host,
                    #[cfg(feature = "labs")]
                    lab: 0,
                    #[cfg(feature = "labs")]
                    navigation: cx.new(|cx| navigation::Navigation::new(stack.clone(), window, cx)),
                    #[cfg(feature = "labs")]
                    flow: cx.new(|cx| flow::FlowsDemo::new(stack.clone(), window, cx)),
                    #[cfg(feature = "labs")]
                    stream: cx.new(|cx| stream::Stream::new(stack.clone(), window, cx)),
                    #[cfg(feature = "labs")]
                    ambient: cx.new(|cx| ambient::Ambient::new(stack.clone(), window, cx)),
                    overlays: cx.new(|cx| Overlays::new(stack, window, cx)),
                    glass: cx.new(GlassDemo::new),
                    dark: false,
                    loading: false,
                    reduce_motion: cx.reduce_motion(),
                    submit: cx.focus_handle().tab_stop(true),
                    last: "—",
                });
                cx.new(|cx| charlotte_gpui::Root::new(view, window, cx))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
