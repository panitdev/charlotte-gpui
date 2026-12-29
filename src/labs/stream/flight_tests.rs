//! Sample the actual log and flight layers, reconstructing the panel on every draw.
use super::*;
use crate::window_tests::{draw, key, run};
use gpui::Focusable;
use std::{cell::Cell, time::Duration};

#[test]
#[ignore = "requires a Linux display"]
fn named_flight_follows_saved_prompt_before_a_live_turn_across_polls() {
    let clock = Rc::new(Cell::new(0));
    let time = clock.clone();
    let shots = Rc::new(RefCell::new(Vec::new()));
    let seen = shots.clone();
    let focus = Rc::new(std::cell::OnceCell::new());
    let editor = focus.clone();
    let form = Rc::new(Cell::new(None));
    let origin = form.clone();
    let live = Rc::new(Cell::new(false));
    let present = live.clone();
    run(
        move |w, cx| {
            let draft = cx.new(|cx| {
                TextareaState::builder()
                    .default_value("prompt")
                    .build(w, cx)
            });
            editor.set(draft.focus_handle(cx)).ok().unwrap();
            let observer = BoundsObserver::new(move |part, b| match part {
                Part::Prompt(id) if id == ElementId::from("receipt") => shots.borrow_mut().push(b),
                Part::Composer => form.set(Some(b)),
                _ => {}
            });
            let start = Instant::now();
            Box::new(move |w, cx| {
                let ms = time.get();
                let mut chat = AgentChat::new("chat", Theme::light())
                    .height(350.)
                    .tail_motion(true)
                    .observe_bounds(&observer)
                    .composer(&draft, |_, _, _| {})
                    .metadata("start", div().h(px(340.)));
                if ms >= 120 {
                    chat = chat
                        .user("receipt", "saved", false)
                        .flight_target("receipt");
                }
                let live = live.clone();
                chat = chat.turn(
                    "live",
                    div().h(px(50.)).on_prepaint(move |_, _, _| live.set(true)),
                );
                chat.render_at(start + Duration::from_millis(ms), w, cx)
                    .into_any_element()
            })
        },
        move |w, cx| {
            focus.get().unwrap().focus(w, cx);
            draw(w, cx);
            let form = origin.get().unwrap();
            key(w, cx, "enter");
            for ms in [1, 75, 100] {
                clock.set(ms);
                draw(w, cx);
                assert!(seen.borrow().is_empty());
            }
            let sample = |ms, w: &mut Window, cx: &mut App| {
                present.set(false);
                clock.set(ms);
                seen.borrow_mut().clear();
                draw(w, cx);
                assert!(present.get());
                assert_eq!(seen.borrow().len(), 1);
                seen.borrow()[0]
            };
            let mut last = sample(120, w, cx);
            assert_eq!(last.origin, form.origin);
            for ms in [155, 185, 245, 320] {
                let b = sample(ms, w, cx);
                assert!(
                    b.left() > last.left() && b.top() < last.top(),
                    "{last:?} -> {b:?}"
                );
                assert_eq!(b, sample(ms, w, cx));
                last = b;
            }
            cx.set_reduce_motion(true);
            let landed = sample(321, w, cx);
            assert!(landed.left() > last.left() && landed.top() < last.top());
            cx.set_reduce_motion(false);
            assert_eq!(landed, sample(322, w, cx));
            assert_eq!(landed, sample(1000, w, cx));
        },
    );
}

#[test]
#[ignore = "requires a Linux display"]
fn jump_returns_through_intermediate_frames_on_identical_polls_and_growth() {
    let clock = Rc::new(Cell::new(0));
    let time = clock.clone();
    let tail = Rc::new(Cell::new(None));
    let seen = tail.clone();
    run(
        move |_, _| {
            let start = Instant::now();
            Box::new(move |w, cx| {
                let ms = time.get();
                let tail = tail.clone();
                AgentChat::new("chat", Theme::light())
                    .height(260.)
                    .metadata("past", div().h(px(if ms >= 90 { 620. } else { 580. })))
                    .turn(
                        "tail",
                        div()
                            .h(px(60.))
                            .on_prepaint(move |b, _, _| tail.set(Some(b.bottom()))),
                    )
                    .render_at(start + Duration::from_millis(ms), w, cx)
                    .into_any_element()
            })
        },
        move |w, cx| {
            let bottom = seen.get().unwrap();
            let jump = |w: &mut Window, cx: &mut App| {
                w.dispatch_event(
                    gpui::PlatformInput::Scroll(gpui::ScrollEvent {
                        position: point(px(50.), px(120.)),
                        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(150.))),
                        ..Default::default()
                    }),
                    cx,
                );
                draw(w, cx);
                draw(w, cx);
                assert_eq!(seen.get().unwrap(), bottom + px(150.));
                w.focus_next(cx);
                draw(w, cx);
                key(w, cx, "enter");
            };
            jump(w, cx);
            for ms in [0, 45, 90, 120, 180] {
                clock.set(ms);
                draw(w, cx);
                let expected = bottom
                    + px(150. * (1. - motion::cubic_bezier(ms as f32 / 180., [0.5, 0.33, 0., 0.])));
                assert!(
                    (seen.get().unwrap() - expected).abs() <= px(1.),
                    "at {ms} saw {:?}, expected {expected:?}",
                    seen.get()
                );
            }
            cx.set_reduce_motion(true);
            jump(w, cx);
            draw(w, cx);
            assert_eq!(seen.get().unwrap(), bottom);
        },
    );
}

#[test]
#[ignore = "requires a Linux display"]
fn restoring_a_gap_keeps_the_first_turn_still_when_the_next_expands() {
    let handle = ChatScrollHandle::default();
    let scroll = handle.clone();
    let expanded = Rc::new(Cell::new(false));
    let open = expanded.clone();
    let first = Rc::new(Cell::new(None));
    let seen = first.clone();
    run(
        move |_, _| {
            Box::new(move |_, _| {
                let first = first.clone();
                AgentChat::new("chat", Theme::light())
                    .height(200.)
                    .scroll_handle(&scroll)
                    .style(ChatStyle {
                        insets: Some(px(8.).into()),
                        row_gap: Some(px(0.)),
                        ..Default::default()
                    })
                    .metadata(
                        "first",
                        div()
                            .h(px(24.))
                            .on_prepaint(move |b, _, _| first.set(Some(b))),
                    )
                    .metadata("next", div().h(px(if open.get() { 290. } else { 163. })))
                    .into_any_element()
            })
        },
        move |w, cx| {
            cx.set_reduce_motion(true);
            draw(w, cx);
            let top = seen.get().unwrap().top();
            let bookmark = handle.position_with_gap().unwrap();
            let original = handle.position().unwrap();
            assert_eq!(bookmark.fraction, 0.);
            expanded.set(true);
            handle.restore(bookmark);
            draw(w, cx);
            assert_eq!(seen.get().unwrap().top(), top);
            handle.restore(original);
            draw(w, cx);
            assert_eq!(seen.get().unwrap().top(), top - px(5.));
        },
    );
}
