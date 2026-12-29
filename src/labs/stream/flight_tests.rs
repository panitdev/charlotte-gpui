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

#[test]
#[ignore = "requires a Linux display"]
fn trailing_prompt_lifts_previous_rows_with_the_inner_form() {
    let clock = Rc::new(Cell::new(0));
    let time = clock.clone();
    let editor = Rc::new(std::cell::OnceCell::new());
    let focus = editor.clone();
    let handle = ChatScrollHandle::default();
    let scroll = handle.clone();
    let form = Rc::new(Cell::new(None));
    let origin = form.clone();
    let prompt = Rc::new(Cell::new(None));
    let bubble = prompt.clone();
    let last = Rc::new(Cell::new(None));
    let previous = last.clone();
    run(
        move |w, cx| {
            let draft = cx.new(|cx| TextareaState::builder().default_value("Hi").build(w, cx));
            editor.set(draft.focus_handle(cx)).ok().unwrap();
            let observer = BoundsObserver::new(move |part, b| match part {
                Part::ComposerForm => form.set(Some(b)),
                Part::Prompt(_) => prompt.set(Some(b)),
                _ => {}
            });
            let start = Instant::now();
            Box::new(move |w, cx| {
                let ms = time.get();
                let last = last.clone();
                let mut chat = AgentChat::new("chat", Theme::light())
                    .height(350.)
                    .tail_motion(true)
                    .flight_from_form(Theme::light().card)
                    .scroll_handle(&scroll)
                    .observe_bounds(&observer)
                    .composer(&draft, |_, _, _| {})
                    .leading(div().w(px(110.)).h(px(32.)))
                    .turn(
                        "old",
                        div()
                            .h(px(50.))
                            .on_prepaint(move |b, _, _| last.set(Some(b.bottom()))),
                    );
                if ms > 0 {
                    chat = chat.user("sent", "Hi", false).flight_target("sent");
                }
                chat.render_at(start + Duration::from_millis(ms), w, cx)
                    .into_any_element()
            })
        },
        move |w, cx| {
            focus.get().unwrap().focus(w, cx);
            draw(w, cx);
            let from = origin.get().unwrap();
            let bottom = previous.get().unwrap();
            key(w, cx, "enter");
            let sample = |ms, w: &mut Window, cx: &mut App| {
                clock.set(ms);
                bubble.set(None);
                draw(w, cx);
                assert_eq!(handle.is_landing(), ms < 351);
                let pos = bubble.get().unwrap();
                let edge = previous.get().unwrap();
                assert!(pos.top() >= edge, "{ms}: {pos:?} crosses {edge:?}");
                (pos, edge)
            };
            let (first, initial) = sample(1, w, cx);
            assert_eq!(first.origin, from.origin);
            assert_eq!(first.size.height, from.size.height);
            assert_eq!(initial, bottom);
            let frames = [49, 97, 145, 193, 241, 289, 337].map(|ms| sample(ms, w, cx));
            let (end, final_edge) = sample(351, w, cx);
            assert_eq!(first.size.width, end.size.width + px(12.));
            assert!(bottom > final_edge && first.top() > end.top());
            for (pos, edge) in frames {
                let lift = f32::from(first.top() - pos.top()) / f32::from(first.top() - end.top());
                let expected = bottom - (bottom - final_edge) * lift;
                assert!(
                    (edge - expected).abs() <= px(2.),
                    "{edge:?} vs {expected:?}"
                );
            }
        },
    );
}

#[test]
#[ignore = "requires a Linux display"]
fn a_saved_prompt_does_not_slide_back_through_later_rows() {
    let clock = Rc::new(Cell::new(0));
    let time = clock.clone();
    let prompt = Rc::new(Cell::new(None));
    let seen = prompt.clone();
    let marker = Rc::new(Cell::new(None));
    let below = marker.clone();
    run(
        move |_, _| {
            let observer = BoundsObserver::new(move |part, b| {
                if matches!(part, Part::Prompt(_)) {
                    prompt.set(Some(b));
                }
            });
            let start = Instant::now();
            Box::new(move |w, cx| {
                let ms = time.get();
                let marker = marker.clone();
                let mut chat = AgentChat::new("chat", Theme::light())
                    .tail_motion(true)
                    .observe_bounds(&observer)
                    .metadata("old", div().h(px(80.)));
                if ms > 0 {
                    chat = chat
                        .user("sent", "Prompt", false)
                        .turn("new", div().h(px(28.)));
                }
                chat = chat
                    .metadata(
                        "date",
                        div()
                            .h(px(20.))
                            .on_prepaint(move |b, _, _| marker.set(Some(b))),
                    )
                    .turn("waiting", div().h(px(64.)));
                if ms == 0 {
                    chat = chat.user("sent", "Prompt", false);
                }
                chat.render_at(start + Duration::from_millis(ms), w, cx)
                    .into_any_element()
            })
        },
        move |w, cx| {
            let mut settled = None;
            for ms in [1, 49, 97, 145, 193, 241, 289] {
                clock.set(ms);
                draw(w, cx);
                let pos = seen.get().unwrap();
                let date = below.get().unwrap();
                assert!(pos.bottom() < date.top());
                assert_eq!(*settled.get_or_insert((pos, date)), (pos, date));
            }
        },
    );
}
