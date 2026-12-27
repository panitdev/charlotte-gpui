//! Run with xvfb-run -a cargo test --lib --all-features window_tests -- --ignored --test-threads=1
use super::*;
use gpui::{AnyElement, App, Context, Window, WindowOptions, div, prelude::*};
#[cfg(feature = "labs")]
use labs::*;
use std::{cell::Cell, rc::Rc};

type Paint = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;
struct View(Paint);
impl Render for View {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        (self.0)(window, cx)
    }
}

fn run(
    setup: impl FnOnce(&mut Window, &mut App) -> Paint + 'static,
    check: impl FnOnce(&mut Window, &mut App) + 'static,
) {
    gpui_platform::application().run(move |cx| {
        init(cx);
        let handle = cx.open_window(WindowOptions::default(), move |w, cx| {
            w.set_window_title("Charlotte window test");
            let paint = setup(w, cx);
            let view = cx.new(|_| View(paint));
            cx.new(|cx| Root::new(view, w, cx))
        });
        cx.spawn(async move |cx| {
            let handle = handle.await.unwrap();
            let handle = gpui::AnyWindowHandle::from(handle);
            if !handle.update(cx, |_, w, _| w.is_window_active()).unwrap() {
                assert!(
                    std::process::Command::new("xdotool")
                        .args([
                            "search",
                            "--onlyvisible",
                            "--all",
                            "--pid",
                            &std::process::id().to_string(),
                            "--name",
                            "Charlotte window test",
                            "windowfocus"
                        ])
                        .status()
                        .unwrap()
                        .success()
                );
                for _ in 0..100 {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(10))
                        .await;
                    if handle.update(cx, |_, w, _| w.is_window_active()).unwrap() {
                        break;
                    }
                }
            }
            handle
                .update(cx, |_, w, cx| {
                    assert!(w.is_window_active());
                    draw(w, cx);
                    check(w, cx);
                })
                .unwrap();
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}

fn draw(w: &mut Window, cx: &mut App) {
    w.refresh();
    w.draw(cx).clear(cx);
}
fn key(w: &mut Window, cx: &mut App, key: &'static str) {
    let keystroke = gpui::Keystroke::parse(key).unwrap();
    w.dispatch_keystroke(keystroke.clone(), cx);
    w.dispatch_event(
        gpui::PlatformInput::KeyUp(gpui::KeyUpEvent { keystroke }),
        cx,
    );
}

#[cfg(feature = "labs")]
#[test]
#[ignore = "requires a Linux display"]
fn peek_measures_body() {
    let height = Rc::new(Cell::new(0.));
    let read = height.clone();
    run(
        move |_, _| {
            Box::new(move |_, _| {
                let height = height.clone();
                div()
                    .on_children_prepainted(move |b, _, _| height.set(f32::from(b[0].size.height)))
                    .child(
                        AgentRun::new("run", Theme::light())
                            .reveal_on_mount(false)
                            .thinking(
                                AgentStep::new("step", "Peek", "line")
                                    .mode(AgentThinkingMode::Peek),
                            ),
                    )
                    .into_any_element()
            })
        },
        move |w, cx| {
            draw(w, cx);
            assert!(read.get() > 22.);
        },
    );
}

#[cfg(feature = "labs")]
#[test]
#[ignore = "requires a Linux display"]
fn sibling_steps_toggle_independently() {
    let second = Rc::new(Cell::new(false));
    let read = second.clone();
    run(
        move |_, _| {
            Box::new(move |_, _| {
                let second = second.clone();
                div()
                    .child(AgentStep::new("one", "First", "one"))
                    .child(AgentStep::new(
                        "two",
                        "Second",
                        gpui::canvas(move |_, _, _| second.set(true), |_, _, _, _| {}).size_4(),
                    ))
                    .into_any_element()
            })
        },
        move |w, cx| {
            w.focus_next(cx);
            assert!(w.focused(cx).is_some());
            key(w, cx, "enter");
            draw(w, cx);
            assert!(!read.get());
        },
    );
}
