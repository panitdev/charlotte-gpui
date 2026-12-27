//! Local, deterministic replies. The gallery owns the queue and its timer.
use charlotte_gpui::{
    Button, ButtonSize, ButtonVariant, OverlayStack, TextState, Theme,
    labs::{AgentChat, AgentRun, AgentStep, AgentStepState, StreamText},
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
    draft: Entity<TextState>,
    turns: Vec<Turn>,
    active: usize,
    timer: Option<Task<()>>,
}

impl Stream {
    pub fn new(_stack: OverlayStack, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let draft = cx.new(|cx| {
            TextState::textarea()
                .max_rows(8)
                .default_value(PREVIEW)
                .placeholder("Message the agent")
                .build(window, cx)
        });
        cx.observe(&draft, |_, _, cx| cx.notify()).detach();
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
        let mut chat = AgentChat::new("conversation", t).height(420.).composer(
            &self.draft,
            move |text, _, cx| {
                let _ = view.update(cx, |this, cx| this.enqueue(text, true, cx));
            },
        );
        if busy {
            let view = cx.entity().downgrade();
            chat = chat.on_stop(move |_, cx| {
                let _ = view.update(cx, |this, cx| this.stop(cx));
            });
        }
        for (i, turn) in self.turns.iter().enumerate() {
            chat = chat.user(("prompt", i), turn.question.clone(), i > active);
            if i <= active {
                chat = chat.reply(("reply", i), turn.answer.clone(), i == active);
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
        let run = AgentRun::new("run", t)
            .thinking(
                "plan",
                AgentStep::new(
                    "Review plan",
                    "Check the page, locate its sidebar entry and report the result.",
                ),
            )
            .tool(
                "read",
                AgentStepState::Success,
                AgentStep::new(
                    "Read documentation",
                    "Found the live example and a props table in agent-chat.mdx.",
                ),
            )
            .tool(
                "write",
                if busy {
                    AgentStepState::Running
                } else {
                    AgentStepState::Success
                },
                AgentStep::new(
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
    }
}
