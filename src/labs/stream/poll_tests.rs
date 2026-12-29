//! Recreate the builders and their input strings on every draw, including
//! unchanged polls. Sample the same clock as the real animation callbacks.
use super::*;
use crate::window_tests::{draw, run};
use std::{cell::Cell, time::Duration};

#[test]
#[ignore = "requires a Linux display"]
fn rebuilt_stream_keeps_word_fades_when_saved_under_the_same_key() {
    let time = Rc::new(Cell::new(0));
    let clock = time.clone();
    let seen = Rc::new(RefCell::new((
        SharedString::default(),
        WordHighlights::new(),
    )));
    let result = seen.clone();
    run(
        move |_, _| {
            let epoch = Instant::now();
            Box::new(move |w, cx| {
                let ms = time.get();
                let text = if ms < 10 {
                    "history "
                } else if ms < 400 {
                    "history 한글 "
                } else {
                    "history 한글 now"
                };
                let seen = seen.clone();
                StreamText::new(if ms < 240 { "same" } else { "new" }, text.to_owned())
                    .streaming(ms < 100)
                    .render_with_fades(move |shown, ranges| {
                        seen.replace((shown.clone(), ranges));
                        shown
                    })
                    .render_at(epoch + Duration::from_millis(ms), w, cx)
                    .into_any_element()
            })
        },
        move |w, cx| {
            let sample = |ms, w: &mut Window, cx: &mut App| {
                clock.set(ms);
                draw(w, cx);
                result.borrow().clone()
            };
            assert_eq!(sample(10, w, cx).0.as_ref(), "history ");
            assert_eq!(sample(51, w, cx).1[0].1.fade_out, Some(1.));
            let mut previous = 1.;
            for ms in [55, 85, 100, 155, 225] {
                let (shown, ranges) = sample(ms, w, cx);
                assert_eq!(shown.as_ref(), "history 한글 ");
                assert_eq!(ranges.len(), 1);
                assert_eq!(&shown[ranges[0].0.clone()], "한글 ");
                let fade = ranges[0].1.fade_out.unwrap();
                assert!(fade > 0. && fade < previous);
                previous = fade;
            }
            // A changed key is a new mount. Its text is history.
            assert!(sample(240, w, cx).1.is_empty());
            assert_eq!(sample(400, w, cx).0.as_ref(), "history 한글 ");
            cx.set_reduce_motion(true);
            let (shown, ranges) = sample(410, w, cx);
            assert_eq!(shown.as_ref(), "history 한글 now");
            assert!(ranges.is_empty());
        },
    );
}

#[test]
#[ignore = "requires a Linux display"]
fn rebuilt_run_keeps_fold_progress_through_polls_and_reverses_in_place() {
    let time = Rc::new(Cell::new(0));
    let clock = time.clone();
    let height = Rc::new(Cell::new(px(0.)));
    let result = height.clone();
    run(
        move |_, _| {
            let epoch = Instant::now();
            Box::new(move |w, cx| {
                let ms = time.get();
                let mode = if (10..180).contains(&ms) {
                    AgentThinkingMode::Expanded
                } else {
                    AgentThinkingMode::Collapsed
                };
                let height = height.clone();
                let step = AgentStep::new("fold", "Read", div().h(px(120.)))
                    .mode(mode)
                    .render_at(epoch + Duration::from_millis(ms), w, cx);
                let body = div()
                    .on_children_prepainted(move |b, _, _| height.set(b[0].size.height))
                    .child(step);
                AgentRun::new("run", Theme::light())
                    .reveal_on_mount(false)
                    .message("row", body)
                    .into_any_element()
            })
        },
        move |w, cx| {
            let mut sample = |ms| {
                clock.set(ms);
                draw(w, cx);
                result.get()
            };
            let closed = sample(0);
            assert_eq!(sample(10), closed);
            // Allow prepaint to measure the newly mounted body.
            sample(20);
            let a = sample(70);
            let b = sample(130);
            let peak = sample(180);
            let down = sample(300);
            assert!(closed < a && a < b && b < peak && peak < closed + px(124.));
            assert!(closed < down && down < peak);
            assert_eq!(sample(500), closed);
        },
    );
}
