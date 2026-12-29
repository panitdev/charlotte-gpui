//! Local, deterministic replies. The gallery owns the queue and its timer.
use charlotte_gpui::{
    BoundsObserver, Button, ButtonSize, ButtonStyle, ButtonVariant, OverlayStack, Part,
    TextareaState, Theme,
    labs::{
        AgentChat, AgentReply, AgentRun, AgentStep, AgentStepState, BubbleStyle, ChatComposer,
        ChatStyle, ComposerAppearance, ComposerStyle, StreamText,
    },
};
use gpui::{Context, Entity, FontWeight, SharedString, Task, Window, div, prelude::*, px};
use std::time::Duration;

const QUESTION: &str = "What changed in the docs?";
const PREVIEW: &str = "How do I preview it?";
const SUMMARY: &str = "The Agent Chat page now opens with a live conversation. Send a message, queue a follow-up while the first answer streams, or stop a reply midway. The example keeps the composer visible as the conversation grows.\n\nScroll up to revisit a previous answer. The jump button takes you back to the latest reply and resumes following new text.";
const HOW: &str = "Open Labs and select Streaming. Send a message, then expand Review plan below the conversation to inspect the run.\n\nTry narrowing the window while reading an older reply. The text will wrap, and the log should keep the same passage in view.";

struct Turn {
    question: SharedString,
    answer: Option<SharedString>,
}

pub struct Stream {
    pub theme: Theme,
    draft: Entity<TextareaState>,
    comment: Entity<TextareaState>,
    last_comment: SharedString,
    editor_height: std::rc::Rc<std::cell::Cell<gpui::Pixels>>,
    turns: Vec<Turn>,
    active: usize,
    timer: Option<Task<()>>,
}

impl Stream {
    pub fn new(_stack: OverlayStack, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let draft = cx.new(|cx| {
            TextareaState::builder()
                .max_rows(8)
                .default_value(PREVIEW)
                .build(window, cx)
        });
        cx.observe(&draft, |_, _, cx| cx.notify()).detach();
        let comment = cx.new(|cx| {
            TextareaState::builder()
                .placeholder("Write a comment")
                .max_rows(5)
                .build(window, cx)
        });
        cx.observe(&comment, |_, _, cx| cx.notify()).detach();
        let turns = vec![
            Turn {
                question: QUESTION.into(),
                answer: Some(SUMMARY.into()),
            },
            Turn {
                question: "Where is the new page?".into(),
                answer: Some(
                    "Open Labs, then choose Streaming. Agent run appears below the chat.".into(),
                ),
            },
        ];
        Self {
            theme: Theme::default(),
            draft,
            comment,
            last_comment: "".into(),
            editor_height: Default::default(),
            active: turns.len(),
            turns,
            timer: None,
        }
    }

    fn enqueue(&mut self, text: SharedString, composed: bool, cx: &mut Context<Self>) {
        let idle = self.active == self.turns.len();
        self.turns.push(Turn {
            question: text,
            answer: None,
        });
        if idle {
            self.start(composed && !cx.reduce_motion(), cx);
        }
        cx.notify();
    }

    fn start(&mut self, landing: bool, cx: &mut Context<Self>) {
        let Some(turn) = self.turns.get(self.active) else {
            self.timer = None;
            return;
        };
        let answer = if turn.question.to_lowercase().contains("preview") {
            HOW
        } else {
            SUMMARY
        };
        self.timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(if landing { 1350 } else { 1000 }))
                .await;
            for end in answer
                .char_indices()
                .map(|(index, _)| index)
                .skip(5)
                .step_by(5)
                .chain([answer.len()])
            {
                let chunk = SharedString::from(&answer[..end]);
                if this
                    .update(cx, |this, cx| {
                        this.turns[this.active].answer = Some(chunk);
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
            }
            let _ = this.update(cx, |this, cx| {
                this.active += 1;
                this.start(false, cx);
                cx.notify();
            });
        }));
    }
    fn stop(&mut self, cx: &mut Context<Self>) {
        if let Some(turn) = self.turns.get_mut(self.active) {
            self.timer = None;
            turn.answer.get_or_insert_with(|| "Stopped.".into());
            self.active += 1;
            self.start(false, cx);
            cx.notify();
        }
    }
}

impl Render for Stream {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let active = self.active;
        let busy = active < self.turns.len();
        let view = cx.entity().downgrade();
        let style = ComposerStyle {
            insets: px(7.).into(),
            corners: px(24.).into(),
            gap: px(4.),
            editor_padding: Some(gpui::Edges {
                top: px(7.),
                bottom: px(7.),
                ..Default::default()
            }),
            line_height: px(22.),
            send: ButtonStyle {
                disabled_background: Some(t.muted),
                disabled_foreground: Some(t.muted_foreground),
                disabled_opacity: Some(1.),
                ..Default::default()
            },
            ..Default::default()
        };
        let mut chat = AgentChat::new("conversation", t)
            .height(420.)
            .style(ChatStyle {
                max_width: px(760.),
                insets: Some(px(16.).into()),
                row_gap: Some(px(18.)),
                selectable: true,
                user: BubbleStyle {
                    background: Some(t.secondary),
                    width_fraction: 0.82,
                    max_width: Some(px(560.)),
                    corners: gpui::Corners {
                        bottom_right: px(6.),
                        ..gpui::Corners::all(px(22.))
                    },
                    line_height: Some(px(21.)),
                    ..Default::default()
                },
                agent: BubbleStyle {
                    background: Some(t.muted),
                    padding: Some(px(14.).into()),
                    corners: gpui::Corners {
                        top_left: px(6.),
                        ..gpui::Corners::all(px(22.))
                    },
                    ..Default::default()
                },
                jump: Some(gpui::point(px(0.).into(), px(12.).into())),
                top_fade: false,
            })
            .tail_motion(true)
            .flight_target(("prompt", self.turns.len() - 1))
            .before_composer(
                div()
                    .px_4()
                    .pb_2()
                    .flex_none()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(if busy { "Writing a reply…" } else { "Ready" }),
            )
            .leading(div().rounded_full().bg(t.muted).px_3().py_2().child("Docs"))
            .composer_style(style)
            .composer_appearance(ComposerAppearance {
                placeholder: Some(("Message the agent".into(), t.muted_foreground)),
                focus_offset: px(-1.),
                send_shadows: Some(vec![]),
                ..Default::default()
            })
            .composer(&self.draft, move |text, _, cx| {
                let _ = view.update(cx, |this, cx| this.enqueue(text, true, cx));
            });
        if busy {
            let view = cx.entity().downgrade();
            chat = chat.on_stop(move |_, cx| {
                let _ = view.update(cx, |this, cx| this.stop(cx));
            });
        }
        for (i, turn) in self.turns.iter().enumerate() {
            chat = chat.user(("prompt", i), turn.question.clone(), i > active);
            if i <= active {
                chat = if i < 2 {
                    chat.reply(("reply", i), turn.answer.clone(), false)
                } else {
                    let answer = AgentReply::new("answer", turn.answer.clone())
                        .theme(t)
                        .fresh(true)
                        .style(BubbleStyle {
                            thinking: Some(t.muted_foreground),
                            background: Some(t.muted),
                            ..Default::default()
                        })
                        .streaming(i == active);
                    chat.turn(
                        ("reply", i),
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xs().text_color(t.muted_foreground).child("Docs"))
                            .child(answer),
                    )
                };
            }
        }
        let row = || {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .flex_wrap()
        };
        let label = |title| div().font_weight(FontWeight::SEMIBOLD).child(title);
        let note = |text| div().text_sm().text_color(t.muted_foreground).child(text);
        let card = || {
            div()
                .w_full()
                .rounded(px(14.))
                .bg(t.card)
                .border_1()
                .border_color(t.border)
        };
        let view = cx.weak_entity();
        let height = self.editor_height.clone();
        let observer = BoundsObserver::new(move |part, bounds| {
            if part == Part::Editor {
                height.set(bounds.size.height);
            }
        });
        let comment = ChatComposer::new("comment", &self.comment, move |text, _, cx| {
            let _ = view.update(cx, |this, cx| {
                this.last_comment = format!(
                    "{text}   ·   Editor height at send  {} px",
                    f32::from(this.editor_height.get())
                )
                .into();
                cx.notify();
            });
        })
        .theme(t)
        .style(style)
        .observe_bounds(&observer);
        let run = AgentRun::new("run", t)
            .thinking(AgentStep::new(
                "plan",
                "Review plan",
                "Check the page, locate its sidebar entry and report the result.",
            ))
            .tool(
                AgentStepState::Success,
                AgentStep::new(
                    "read",
                    "Read documentation",
                    "Found the live example and a props table in agent-chat.mdx.",
                ),
            )
            .tool(
                if busy {
                    AgentStepState::Running
                } else {
                    AgentStepState::Success
                },
                AgentStep::new(
                    "write",
                    "Prepare reply",
                    "The simulator releases five characters every 120 ms.",
                ),
            )
            .message(
                "prose",
                StreamText::new(
                    "summary",
                    self.turns[active.min(self.turns.len() - 1)]
                        .answer
                        .clone()
                        .unwrap_or_default(),
                )
                .streaming(busy),
            );
        let run = if busy {
            run.tail(note("•••  Working"))
        } else {
            run
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .child(row().child(label("Agent chat")).child(note(
                "Local replies   ·   Enter to send   ·   Shift + Enter for a new line",
            )))
            .child(card().child(chat))
            .child(
                row().child(label("Agent run")).child(
                    Button::new("example")
                        .theme(t)
                        .variant(ButtonVariant::Outline)
                        .size(ButtonSize::Sm)
                        .label(if busy {
                            "Queue example"
                        } else {
                            "Stream example"
                        })
                        .on_click(
                            cx.listener(|this, _, _, cx| this.enqueue(QUESTION.into(), false, cx)),
                        ),
                ),
            )
            .child(card().p_5().child(run))
            .child(label("Standalone comment"))
            .child(comment)
            .when(!self.last_comment.is_empty(), |el| {
                el.child(self.last_comment.clone())
            })
    }
}
