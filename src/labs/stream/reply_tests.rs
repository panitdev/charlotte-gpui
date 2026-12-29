//! Sample the elements actually laid out by the nested reply. The parent is
//! rebuilt even when the poll returns identical data.
use super::*;
use crate::window_tests::{draw, run};
use std::{cell::Cell, time::Duration};

#[derive(Default, Clone, Debug)]
pub(super) struct Sample {
    pub(super) bubble: ChatBounds,
    pub(super) outline: ChatBounds,
    pub(super) seed: ChatBounds,
    pub(super) dots: Vec<ChatBounds>,
    pub(super) answer: f32,
    pub(super) text: SharedString,
    pub(super) fades: WordHighlights,
}
thread_local! {pub(super) static FRAME:RefCell<Sample>=RefCell::default();}

#[test]
#[ignore = "requires a Linux display"]
fn rebuilt_tail_keeps_thinking_typing_answer_and_growth() {
    sample_rebuilt_reply(false);
}

#[test]
#[ignore = "requires a Linux display"]
fn inserted_reply_animates_before_an_existing_live_turn() {
    sample_rebuilt_reply(true);
}

fn sample_rebuilt_reply(insert_before_live: bool) {
    let clock = Rc::new(Cell::new(0));
    let time = clock.clone();
    run(
        move |_, _| {
            let start = Instant::now();
            Box::new(move |w, cx| {
                let ms = time.get();
                let mut chat = AgentChat::new("chat", Theme::light())
                    .tail_motion(true)
                    .height(400.);
                if ms >= 10 {
                    chat = chat.user("old", "History", false).history_len(1);
                }
                if ms >= 100 {
                    let body = if ms < 750 {
                        None
                    } else if ms < 1930 {
                        Some("Hello ")
                    } else {
                        Some("Hello world\nsecond line")
                    };
                    chat = chat.reply("stable", body.map(|s| s.to_owned().into()), ms < 1990);
                }
                if insert_before_live && ms >= 10 {
                    chat = chat.turn("live", div().h(px(36.)));
                }
                div()
                    .w(px(420.))
                    .child(chat.render_at(start + Duration::from_millis(ms), w, cx))
                    .into_any_element()
            })
        },
        move |w, cx| {
            let sample = |ms, w: &mut Window, cx: &mut App| {
                clock.set(ms);
                FRAME.take();
                draw(w, cx);
                FRAME.take()
            };
            sample(10, w, cx);
            sample(100, w, cx);
            let early = sample(265, w, cx);
            let late = sample(415, w, cx);
            assert!(
                early.seed.size.width > px(0.) && early.seed.size.width < late.seed.size.width,
                "{early:?} -> {late:?}"
            );
            assert!(early.outline.size.width < late.outline.size.width);
            let thinking = sample(740, w, cx);
            sample(750, w, cx);
            let spread = sample(922, w, cx);
            let bounce = sample(1210, w, cx);
            let other = sample(1400, w, cx);
            assert_eq!(spread.dots.len(), 3);
            assert!(
                spread.dots[2].left() - spread.dots[0].left()
                    < bounce.dots[2].left() - bounce.dots[0].left()
            );
            assert_ne!(bounce.dots[0].top(), other.dots[0].top());
            assert!(
                thinking.bubble.size.width > spread.bubble.size.width
                    && spread.bubble.size.width > bounce.bubble.size.width
            );
            sample(1670, w, cx);
            let first = sample(1720, w, cx);
            let exit = sample(1800, w, cx);
            assert!(first.dots[0].size.width > exit.dots[0].size.width);
            let answer = sample(1930, w, cx);
            assert!(answer.answer > 0. && answer.answer < 1.);
            let delta = sample(1980, w, cx);
            let saved = sample(2030, w, cx);
            assert!(!saved.fades.is_empty());
            assert!(saved.fades[0].1.fade_out < delta.fades[0].1.fade_out);
            let growing = sample(2110, w, cx);
            let end = sample(2700, w, cx);
            assert!(
                delta.bubble.size.height < growing.bubble.size.height
                    && growing.bubble.size.height < end.bubble.size.height,
                "{delta:?} {growing:?} {end:?}"
            );
            assert_eq!(end.text.as_ref(), "Hello world\nsecond line");
            assert_eq!(end.answer, 1.);
            assert!(end.fades.is_empty());
        },
    );
}

// Resolve keyed state inside the real chat turn, just as RenderOnce would.
#[derive(IntoElement)]
struct At(AgentReply, Instant);
impl RenderOnce for At {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.0.render_at(self.1, window, cx)
    }
}

#[test]
#[ignore = "requires a Linux display"]
fn custom_reply_starts_with_preview_and_settles_in_reduced_motion() {
    let clock = Rc::new(Cell::new(0));
    let time = clock.clone();
    run(
        move |_, _| {
            let start = Instant::now();
            Box::new(move |w, cx| {
                let ms = time.get();
                let now = start + Duration::from_millis(ms);
                let text = if ms < 1000 {
                    "Preview"
                } else {
                    "Preview saved"
                };
                let reply = AgentReply::new("reply", Some(text.into()))
                    .fresh(ms == 0)
                    .style(BubbleStyle {
                        padding: Some(px(0.).into()),
                        ..Default::default()
                    })
                    .streaming(ms < 1000)
                    .render_with_fades(|s, r| StyledText::new(s).with_highlights(r));
                AgentChat::new("log", Theme::light())
                    .tail_motion(true)
                    .turn("stable", div().child("Name").child(At(reply, now)))
                    .render_at(now, w, cx)
                    .into_any_element()
            })
        },
        move |w, cx| {
            let sample = |ms, w: &mut Window, cx: &mut App| {
                clock.set(ms);
                FRAME.take();
                draw(w, cx);
                FRAME.take()
            };
            let seed = sample(185, w, cx);
            let outline = sample(340, w, cx);
            assert!(seed.seed.size.width < outline.seed.size.width);
            let spread = sample(730, w, cx);
            let saved = sample(1050, w, cx);
            assert_eq!(saved.dots.len(), 3);
            for dot in &saved.dots {
                assert!(saved.bubble.contains(&dot.center()), "{saved:?}");
            }
            assert!(
                spread.dots[2].left() - spread.dots[0].left()
                    < saved.dots[2].left() - saved.dots[0].left()
            );
            cx.set_reduce_motion(true);
            let reduced = sample(1060, w, cx);
            assert_eq!(reduced.text.as_ref(), "Preview saved");
            assert_eq!(reduced.answer, 1.);
            assert!(reduced.dots.is_empty() && reduced.fades.is_empty());
        },
    );
}

#[derive(IntoElement)]
struct RenderedAnswer(SharedString);
impl RenderOnce for RenderedAnswer {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let value = w.use_keyed_state("highlight", cx, |_, _| self.0.clone());
        assert_eq!(value.read(cx), &self.0);
        self.0
    }
}

#[test]
#[ignore = "requires a Linux display"]
fn standalone_replies_scope_renderer_state() {
    run(
        |_, _| {
            Box::new(|_, _| {
                div()
                    .children(["first", "second"].map(|text| {
                        AgentReply::new(text, Some(text.into()))
                            .render_with_fades(|s, _| RenderedAnswer(s))
                    }))
                    .into_any_element()
            })
        },
        draw,
    );
}
