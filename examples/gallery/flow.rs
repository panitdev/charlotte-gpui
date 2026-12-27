use charlotte_gpui::{
    Button, ButtonVariant, Card, Input, InputState, OverlayStack, Theme,
    labs::{ActionRow, ActionRowGroup, CommandDrawer, Flow, FlowDialog},
};
use gpui::{Context, FocusHandle, SharedString, Window, div, prelude::*};

pub struct FlowsDemo {
    pub theme: Theme,
    stack: OverlayStack,
    triggers: [FocusHandle; 3],
    name: SharedString,
}

fn destination(title: &'static str, desc: &'static str, flow: &Flow, t: Theme) -> ActionRow {
    let flow = flow.clone();
    ActionRow::new(title, title)
        .theme(t)
        .description(desc)
        .chevron(true)
        .on_select(move |_, w, c| flow.push(title, w, c))
}

impl FlowsDemo {
    pub fn new(stack: OverlayStack, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            theme: Theme::light(),
            stack,
            triggers: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            name: "Alex".into(),
        }
    }

    fn open(&self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let t = self.theme;
        let restore = self.triggers[index].clone();
        let view = cx.weak_entity();
        let name = cx.new(|cx| {
            InputState::builder()
                .default_value(self.name.clone())
                .build(window, cx)
        });
        let body = move |flow: Flow, _: &mut Window, cx: &mut gpui::App| {
            let mut content = div().flex().flex_col().gap_4();
            match flow.page.as_deref() {
                None if index == 0 => {
                    content = content.child(
                        ActionRowGroup::new()
                            .theme(t)
                            .child(destination("Settings", "Manage your account", &flow, t))
                            .child(destination("About", "Build information", &flow, t)),
                    )
                }
                Some("About") => {
                    content = content.child(concat!("Charlotte GPUI  ", env!("CARGO_PKG_VERSION")))
                }
                Some("Profile") | None if index == 2 || flow.page.is_some() => {
                    let next = flow.clone();
                    content = content
                        .child(Input::new("name", &name).theme(t).label("Display name"))
                        .child(
                            Button::new("review")
                                .theme(t)
                                .label("Review")
                                .on_click(move |_, w, c| next.push("Review", w, c)),
                        );
                }
                Some("Review") => {
                    let name = name.clone();
                    let view = view.clone();
                    let current = name.read(cx).value(cx);
                    content = content
                        .child(format!("Save “{current}” as your display name?"))
                        .child(Button::new("save").theme(t).label("Save changes").on_click(
                            move |_, w, c| {
                                let _ = view.update(c, |this, c| {
                                    this.name = name.read(c).value(c);
                                    c.notify();
                                });
                                flow.finish(w, c);
                            },
                        ));
                }
                _ => {
                    content = content.child(
                        ActionRowGroup::new()
                            .theme(t)
                            .child(destination("Profile", "Edit your display name", &flow, t))
                            .child(destination("About", "Build information", &flow, t)),
                    )
                }
            }
            content
        };
        if index == 0 {
            CommandDrawer::new("Menu")
                .theme(t)
                .open(&self.stack, restore, body, window, cx);
        } else {
            FlowDialog::new(if index == 1 {
                "Settings"
            } else {
                "Complete your profile"
            })
            .theme(t)
            .dismissible(index != 2)
            .open(&self.stack, restore, body, window, cx);
        }
    }
}

impl Render for FlowsDemo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        Card::new()
            .theme(t)
            .mt_4()
            .child(
                Card::header("Account")
                    .theme(t)
                    .description(format!("Display name  ·  {}", self.name)),
            )
            .child(
                Card::content().flex().flex_col().gap_3().children(
                    [
                        (
                            "Command drawer",
                            "Navigate nested settings in a bottom sheet.",
                        ),
                        (
                            "Flow dialog",
                            "Edit a profile and review changes before saving.",
                        ),
                        (
                            "Required setup",
                            "Complete both steps to leave this dialog.",
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(i, (title, detail))| {
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(div().flex_1().child(title).child(
                                div().text_sm().text_color(t.muted_foreground).child(detail),
                            ))
                            .child(
                                Button::new(("open-flow", i))
                                    .theme(t)
                                    .track_focus(&self.triggers[i])
                                    .variant(ButtonVariant::Outline)
                                    .label("Open")
                                    .aria_label(title)
                                    .on_click(cx.listener(move |this, _, w, c| this.open(i, w, c))),
                            )
                    }),
                ),
            )
    }
}
