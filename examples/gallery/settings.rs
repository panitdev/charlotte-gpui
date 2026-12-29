// The demo simulates a save locally. Only a successful attempt replaces the saved data.
use charlotte_gpui::{
    Button, ButtonSize, ButtonVariant, Card, CheckState, Checkbox, ControlSize, Input, InputState,
    Switch, TextEvent, Textarea, TextareaState, Theme,
};
use gpui::{App, Context, Entity, Focusable, SharedString, Window, div, prelude::*, px};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
struct Profile {
    name: SharedString,
    bio: SharedString,
    notify: bool,
    channels: [bool; 2],
}

impl Profile {
    fn channel_state(&self) -> CheckState {
        match self.channels {
            [true, true] => CheckState::Checked,
            [false, false] => CheckState::Unchecked,
            _ => CheckState::Indeterminate,
        }
    }
}

#[derive(Default, Debug, PartialEq)]
enum Status {
    #[default]
    Idle,
    Saving,
    Failed,
    Saved,
}

impl Status {
    fn begin(&mut self, draft: &Profile, saved: &Profile) -> Option<Profile> {
        if *self == Self::Saving || draft == saved || validate_name(&draft.name).is_some() {
            return None;
        }
        *self = Self::Saving;
        Some(draft.clone())
    }

    fn complete(&mut self, pending: Profile, failed: bool, saved: &mut Profile, draft: &Profile) {
        if failed {
            *self = Self::Failed;
            return;
        }
        *saved = pending;
        *self = if saved == draft {
            Self::Saved
        } else {
            Self::Idle
        };
    }
}

pub struct Settings {
    pub theme: Theme,
    name: Entity<InputState>,
    bio: Entity<TextareaState>,
    draft: Profile,
    saved: Profile,
    status: Status,
    fail_next: bool,
}

fn validate_name(name: &str) -> Option<SharedString> {
    name.trim()
        .is_empty()
        .then(|| "Enter a display name.".into())
}

impl Settings {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let saved = Profile {
            name: "Charlotte".into(),
            bio: "".into(),
            notify: true,
            channels: [true, false],
        };
        let name = cx.new(|cx| {
            InputState::builder()
                .default_value(saved.name.clone())
                .placeholder("Your name")
                .build(window, cx)
        });
        let bio = cx.new(|cx| {
            TextareaState::builder()
                .placeholder("A few words about you")
                .build(window, cx)
        });
        cx.subscribe(&name, |this, _, event: &TextEvent, cx| match event {
            TextEvent::Change(value) => {
                this.draft.name = value.clone();
                this.edited(cx);
            }
            TextEvent::Submit(_) => this.save(cx),
            _ => cx.notify(),
        })
        .detach();
        cx.subscribe(&bio, |this, _, event: &TextEvent, cx| {
            if let TextEvent::Change(value) = event {
                this.draft.bio = value.clone();
                this.edited(cx);
            } else {
                cx.notify();
            }
        })
        .detach();
        Self {
            theme: Theme::light(),
            name,
            bio,
            draft: saved.clone(),
            saved,
            status: Status::Idle,
            fail_next: false,
        }
    }

    fn edited(&mut self, cx: &mut Context<Self>) {
        if self.status == Status::Saved
            || (self.status == Status::Failed && self.draft == self.saved)
        {
            self.status = Status::Idle;
        }
        cx.notify();
    }

    fn composing(&self, cx: &App) -> bool {
        self.name.read(cx).is_composing(cx) || self.bio.read(cx).is_composing(cx)
    }

    fn restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.status == Status::Saving || self.composing(cx) {
            return;
        }
        self.draft = self.saved.clone();
        self.name
            .update(cx, |s, cx| s.set_value(self.saved.name.clone(), window, cx));
        self.bio
            .update(cx, |s, cx| s.set_value(self.saved.bio.clone(), window, cx));
        self.status = Status::Idle;
        cx.notify();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.status == Status::Saving || self.composing(cx) {
            return;
        }
        self.draft.name = self.name.read(cx).value(cx);
        self.draft.bio = self.bio.read(cx).value(cx);
        let Some(pending) = self.status.begin(&self.draft, &self.saved) else {
            return;
        };
        let fail = std::mem::take(&mut self.fail_next);
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(900))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.status
                    .complete(pending, fail, &mut this.saved, &this.draft);
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let busy = self.status == Status::Saving;
        let dirty = self.saved != self.draft;
        let off = busy || !self.draft.notify;
        let small = ControlSize::Sm;
        let message = match self.status {
            Status::Failed => "Save failed. Your edits are still here.",
            Status::Saved => "Saved in this session.",
            Status::Idle if dirty => "Unsaved changes",
            _ => "",
        };
        let channels = ["Email", "Desktop"]
            .into_iter()
            .enumerate()
            .map(|(index, text)| {
                Checkbox::new(("channel", index))
                    .theme(t)
                    .label(text)
                    .size(small)
                    .checked(self.draft.channels[index])
                    .disabled(off)
                    .on_change(cx.processor(move |this, value: CheckState, _, cx| {
                        this.draft.channels[index] = value == CheckState::Checked;
                        this.edited(cx);
                    }))
            });
        Card::new()
            .theme(t)
            .mt_6()
            .child(
                Card::header("Profile")
                    .theme(t)
                    .description("Changes are saved for this session.")
                    .action(
                        Switch::new("fail")
                            .theme(t)
                            .size(small)
                            .label("Fail next save")
                            .checked(self.fail_next)
                            .disabled(busy)
                            .on_change(cx.processor(|this, value: bool, _, cx| {
                                this.fail_next = value;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                Card::content()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        Input::new("name", &self.name)
                            .theme(t)
                            .label("Display name")
                            .required(true)
                            .hint("Choose a name for your profile.")
                            .validate(validate_name),
                    )
                    .child(Textarea::new("bio", &self.bio).theme(t).label("Bio"))
                    .child(
                        Switch::new("notifications")
                            .theme(t)
                            .label("Notifications")
                            .checked(self.draft.notify)
                            .disabled(busy)
                            .on_change(cx.processor(|this, value: bool, _, cx| {
                                this.draft.notify = value;
                                this.edited(cx);
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_5()
                            .child(
                                Checkbox::new("channels")
                                    .theme(t)
                                    .label("All channels")
                                    .checked(self.draft.channel_state())
                                    .disabled(off)
                                    .on_change(cx.processor(|this, value: CheckState, _, cx| {
                                        this.draft.channels = [value == CheckState::Checked; 2];
                                        this.edited(cx);
                                    })),
                            )
                            .children(channels),
                    ),
            )
            .child(
                Card::divided_footer(t)
                    .gap_3()
                    .flex_wrap()
                    .child(
                        div()
                            .text_sm()
                            .text_color(if self.status == Status::Failed {
                                t.destructive
                            } else {
                                t.muted_foreground
                            })
                            .child(message),
                    )
                    .child(
                        div().ml_auto().child(
                            Button::new("restore")
                                .theme(t)
                                .variant(ButtonVariant::Ghost)
                                .size(ButtonSize::Sm)
                                .label("Restore")
                                .disabled(!dirty || busy)
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.restore(window, cx)),
                                ),
                        ),
                    )
                    .child(
                        Button::new("save")
                            .theme(t)
                            .size(ButtonSize::Sm)
                            .label(if self.status == Status::Failed {
                                "Retry"
                            } else {
                                "Save changes"
                            })
                            .loading(busy)
                            .loading_text("Saving…")
                            .animate_width(true)
                            .disabled(!dirty || validate_name(&self.draft.name).is_some())
                            .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                    ),
            )
    }
}

pub struct FieldDemo {
    pub theme: Theme,
    name: Entity<InputState>,
    message: Entity<TextareaState>,
}

impl FieldDemo {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            theme: Theme::light(),
            name: cx.new(|cx| {
                InputState::builder()
                    .default_value("Charlotte")
                    .build(window, cx)
            }),
            message: cx.new(|cx| {
                TextareaState::builder()
                    .placeholder("Select text or move the caret, then insert a name.")
                    .build(window, cx)
            }),
        }
    }
}

impl Render for FieldDemo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let message = self.message.clone();
        let name = self.name.clone();
        Card::new()
            .theme(theme)
            .mt_6()
            .child(Card::header("Edit at the caret").theme(theme))
            .child(
                Card::content()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        Input::new("name", &self.name)
                            .theme(theme)
                            .label("Name")
                            .show_check(false)
                            .min_height(px(38.)),
                    )
                    .child(
                        Textarea::new("message", &self.message)
                            .theme(theme)
                            .label("Message")
                            .min_height(px(108.)),
                    ),
            )
            .child(
                Card::divided_footer(theme)
                    .gap_3()
                    .child(
                        Button::new("select-all")
                            .theme(theme)
                            .variant(ButtonVariant::Ghost)
                            .label("Select all")
                            .on_click(cx.listener(|this, _, w, cx| {
                                this.message.update(cx, |s, cx| {
                                    s.set_selected_range(0..s.value(cx).len(), cx);
                                    s.focus_handle(cx).focus(w, cx);
                                });
                            })),
                    )
                    .child(
                        Button::new("insert")
                            .theme(theme)
                            .label("Insert name")
                            .on_click(move |_, w, cx| {
                                let text = name.read(cx).value(cx);
                                message.update(cx, |s, cx| {
                                    s.insert(text, w, cx);
                                    s.focus_handle(cx).focus(w, cx);
                                });
                            }),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Profile {
        Profile {
            name: "Charlotte".into(),
            bio: "".into(),
            notify: true,
            channels: [true, false],
        }
    }

    #[test]
    fn failed_save_preserves_edits_and_retry_uses_latest_values() {
        let mut status = Status::Idle;
        let mut saved = sample();
        let mut draft = saved.clone();
        assert!(status.begin(&draft, &saved).is_none());
        draft.name = "   ".into();
        assert!(status.begin(&draft, &saved).is_none());
        draft.name = "샬롯".into();
        draft.notify = false;
        let first = status.begin(&draft, &saved).unwrap();
        assert!(status.begin(&draft, &saved).is_none());
        status.complete(first, true, &mut saved, &draft);
        assert_eq!(status, Status::Failed);
        assert_eq!(saved, sample());
        assert_eq!(draft.name.as_ref(), "샬롯");
        draft.bio = "수정 🌿\n두 번째 줄".into();
        let retry = status.begin(&draft, &saved).unwrap();
        status.complete(retry, false, &mut saved, &draft);
        assert_eq!(status, Status::Saved);
        assert_eq!(saved, draft);
    }

    #[test]
    fn master_checkbox_reflects_channels() {
        let mut profile = sample();
        assert_eq!(profile.channel_state(), CheckState::Indeterminate);
        profile.channels = [true; 2];
        assert_eq!(profile.channel_state(), CheckState::Checked);
        profile.channels = [false; 2];
        assert_eq!(profile.channel_state(), CheckState::Unchecked);
    }
}
