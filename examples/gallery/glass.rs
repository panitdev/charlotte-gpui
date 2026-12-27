use charlotte_gpui::{Button, Switch};
use gpui::{Context, Role, Window, div, prelude::*, px, rgb};
const GRID_SIZE: usize = 100;
const BUTTON_ID: usize = GRID_SIZE;

/// Interactive Switch and Button samples used by the gallery.
pub struct GlassDemo {
    checked: [bool; GRID_SIZE],
    glass: bool,
    stripes: bool,
    reduced: bool,
    grid: bool,
    clicks: usize,
}

impl GlassDemo {
    /// Start with the default-size Switch and a wide Button.
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            checked: [false; GRID_SIZE],
            glass: true,
            stripes: false,
            reduced: false,
            grid: false,
            clicks: 0,
        }
    }

    fn control(&self, index: usize, disabled: bool, cx: &Context<Self>) -> impl IntoElement {
        if index == BUTTON_ID {
            return div()
                .w(px(116.))
                .child(
                    Button::new("glass-button")
                        .full_width(true)
                        .glass(self.glass)
                        .reduced_motion(self.reduced)
                        .label("Press me")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.clicks += 1;
                            cx.notify();
                        })),
                )
                .into_any_element();
        }
        Switch::new(("glass", index))
            .aria_label(format!("Switch {}", index + 1))
            .disabled(disabled)
            .checked(self.checked[index])
            .striped(self.stripes)
            .glass(self.glass)
            .reduced_motion(self.reduced)
            .on_change(cx.processor(move |this, checked, _, cx| {
                this.checked[index] = checked;
                cx.notify();
            }))
            .into_any_element()
    }
    fn option(
        &self,
        label: &'static str,
        field: fn(&mut Self) -> &mut bool,
        enabled: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(label)
            .tab_index(0)
            .role(Role::Button)
            .aria_label(label)
            .aria_toggled(enabled.into())
            .rounded_full()
            .px_3()
            .py_1()
            .text_sm()
            .cursor_pointer()
            .bg(rgb(if enabled { 0x27272a } else { 0xf0f0f2 }))
            .text_color(rgb(if enabled { 0xffffff } else { 0x3f3f46 }))
            .focus_visible(|s| s.bg(rgb(0x475569)).text_color(rgb(0xffffff)))
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                let value = field(this);
                *value = !*value;
                cx.notify();
            }))
    }
}

impl Render for GlassDemo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .tab_group()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(self.option("Glass", |s| &mut s.glass, self.glass, cx))
                    .child(self.option("Stripes", |s| &mut s.stripes, self.stripes, cx))
                    .child(self.option("Reduce motion", |s| &mut s.reduced, self.reduced, cx))
                    .child(self.option("100 switches", |s| &mut s.grid, self.grid, cx)),
            )
            .when_else(
                self.grid,
                |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_4()
                            .max_w(px(610.))
                            .children((0..GRID_SIZE).map(|index| self.control(index, false, cx))),
                    )
                },
                |el| {
                    el.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_5()
                            .text_sm()
                            .child("Notifications")
                            .child(self.control(0, false, cx))
                            .child("Disabled")
                            .child(self.control(1, true, cx))
                            .child(self.control(BUTTON_ID, false, cx))
                            .child(format!("Clicks  {}", self.clicks)),
                    )
                },
            )
    }
}
