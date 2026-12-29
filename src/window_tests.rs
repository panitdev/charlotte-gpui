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

pub(crate) fn run(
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

pub(crate) fn draw(w: &mut Window, cx: &mut App) {
    w.refresh();
    w.draw(cx).clear(cx);
}
pub(crate) fn key(w: &mut Window, cx: &mut App, key: &'static str) {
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
fn mount<S: 'static>(
    setup: impl FnOnce(&mut Window, &mut App) -> (S, Paint) + 'static,
    check: impl FnOnce(&mut Window, &mut App, &S) + 'static,
) {
    let state = Rc::new(std::cell::OnceCell::new());
    let read = state.clone();
    run(
        move |w, cx| {
            let (s, paint) = setup(w, cx);
            state.set(s).ok().unwrap();
            paint
        },
        move |w, cx| check(w, cx, read.get().unwrap()),
    );
}

#[test]
#[ignore = "requires a Linux display"]
fn removed_select_falls_back_to_dialog() {
    mount(
        |w, cx| {
            let (host, stack) = OverlayHost::new(w, cx);
            let select = cx.focus_handle().tab_stop(true);
            let shown = Rc::new(Cell::new(true));
            let state = (stack.clone(), select.clone(), shown.clone());
            let owner = stack.clone();
            Dialog::new("Edit")
                .body(move |_, _| {
                    div().when(shown.get(), |d| {
                        d.child(
                            Select::new("choice", owner.clone())
                                .track_focus(&select)
                                .option("a", "A"),
                        )
                    })
                })
                .open(&stack, cx.focus_handle(), w, cx);
            (
                (state, w.focused(cx).unwrap()),
                Box::new(move |_, _| div().size_full().child(host.clone()).into_any_element()),
            )
        },
        |w, cx, ((stack, select, shown), layer)| {
            select.focus(w, cx);
            key(w, cx, "down");
            draw(w, cx);
            assert!(!stack.is_top(layer, cx));
            shown.set(false);
            draw(w, cx);
            assert!(!select.is_rendered(w));
            key(w, cx, "escape");
            draw(w, cx);
            assert!(stack.is_top(layer, cx));
            key(w, cx, "escape");
            assert!(!stack.is_top(layer, cx));
        },
    );
}

#[test]
#[ignore = "requires a Linux display"]
fn loading_keeps_tab_path() {
    mount(
        |_, cx| {
            let button = cx.focus_handle().tab_stop(true);
            let reset = cx.focus_handle().tab_stop(true);
            let busy = Rc::new(Cell::new(false));
            (
                (button.clone(), reset.clone()),
                Box::new(move |_, _| {
                    let start = busy.clone();
                    div()
                        .child(
                            Button::new("deploy")
                                .track_focus(&button)
                                .loading(busy.get())
                                .on_click(move |_, _, _| start.set(true)),
                        )
                        .child(Button::new("reset").track_focus(&reset))
                        .into_any_element()
                }),
            )
        },
        |w, cx, (button, reset)| {
            button.focus(w, cx);
            key(w, cx, "enter");
            draw(w, cx);
            key(w, cx, "tab");
            assert!(reset.is_focused(w));
        },
    );
}

#[cfg(feature = "labs")]
#[test]
#[ignore = "requires a Linux display"]
fn action_row_is_a_tab_stop() {
    let clicked = Rc::new(Cell::new(false));
    let check = clicked.clone();
    run(
        move |_, _| {
            Box::new(move |_, _| {
                let clicked = clicked.clone();
                ActionRow::new("settings", "Settings")
                    .on_select(move |_, _, _| clicked.set(true))
                    .into_any_element()
            })
        },
        move |w, cx| {
            w.focus_next(cx);
            key(w, cx, "enter");
            assert!(check.get());
        },
    );
}

#[test]
#[ignore = "requires a Linux display"]
fn disabled_menu_command_is_revoked() {
    mount(
        |w, cx| {
            let (host, stack) = OverlayHost::new(w, cx);
            let trigger = cx.focus_handle().tab_stop(true);
            let changed = Rc::new(Cell::new(false));
            let ran = Rc::new(Cell::new(false));
            (
                (trigger.clone(), changed.clone(), ran.clone()),
                Box::new(move |_, _| {
                    let menu = DropdownMenu::new("actions", stack.clone()).track_focus(&trigger);
                    let ran = ran.clone();
                    let menu = if changed.get() {
                        menu.disabled_item("Delete")
                    } else {
                        menu.item("Delete", move |_, _| ran.set(true))
                    };
                    div()
                        .size_full()
                        .child(menu)
                        .child(host.clone())
                        .into_any_element()
                }),
            )
        },
        |w, cx, (trigger, changed, ran)| {
            trigger.focus(w, cx);
            key(w, cx, "down");
            draw(w, cx);
            assert!(!trigger.is_focused(w));
            changed.set(true);
            draw(w, cx);
            key(w, cx, "enter");
            assert!(!ran.get());
        },
    );
}

#[test]
#[ignore = "requires a Linux display"]
fn select_compares_against_live_value() {
    mount(
        |w, cx| {
            let (host, stack) = OverlayHost::new(w, cx);
            let trigger = cx.focus_handle().tab_stop(true);
            let value = Rc::new(Cell::new("A"));
            (
                (trigger.clone(), value.clone()),
                Box::new(move |_, _| {
                    let selection = value.clone();
                    let select = Select::new("choice", stack.clone())
                        .track_focus(&trigger)
                        .option("A", "A")
                        .option("B", "B")
                        .value(value.get())
                        .on_change(move |v, _, _| {
                            if v == "A" {
                                selection.set("A")
                            }
                        });
                    div()
                        .size_full()
                        .child(select)
                        .child(host.clone())
                        .into_any_element()
                }),
            )
        },
        |w, cx, (trigger, value)| {
            trigger.focus(w, cx);
            key(w, cx, "down");
            draw(w, cx);
            value.set("B");
            draw(w, cx);
            key(w, cx, "home");
            key(w, cx, "enter");
            assert_eq!(value.get(), "A");
        },
    );
}

#[cfg(feature = "labs")]
#[test]
#[ignore = "requires a Linux display"]
fn escape_then_enter_cannot_save() {
    mount(
        |w, cx| {
            let (host, stack) = OverlayHost::new(w, cx);
            let save = cx.focus_handle().tab_stop(true);
            let saved = Rc::new(Cell::new(false));
            let state = (save.clone(), saved.clone());
            FlowDialog::new("Finish").open(
                &stack,
                cx.focus_handle(),
                move |_, _, _| {
                    let saved = saved.clone();
                    Button::new("save")
                        .track_focus(&save)
                        .on_click(move |_, _, _| saved.set(true))
                },
                w,
                cx,
            );
            (
                state,
                Box::new(move |_, _| div().size_full().child(host.clone()).into_any_element()),
            )
        },
        |w, cx, (save, saved)| {
            save.focus(w, cx);
            draw(w, cx);
            key(w, cx, "escape");
            key(w, cx, "enter");
            assert!(!saved.get());
        },
    );
}

#[cfg(feature = "labs")]
#[test]
#[ignore = "requires a Linux display"]
fn sending_before_composer_locks_enter() {
    mount(
        |w, cx| {
            let draft = cx.new(|cx| TextareaState::builder().default_value("draft").build(w, cx));
            (
                draft.clone(),
                Box::new(move |_, _| {
                    AgentChat::new("chat", Theme::light())
                        .sending(true)
                        .composer(&draft, |_, _, _| panic!("sent"))
                        .into_any_element()
                }),
            )
        },
        |w, cx, draft| {
            draft.focus_handle(cx).focus(w, cx);
            draw(w, cx);
            key(w, cx, "enter");
            assert_eq!(draft.read(cx).value(cx).as_ref(), "draft");
        },
    );
}
use gpui::{EntityInputHandler, Focusable};
fn editor_probe(test: impl FnOnce(gpui::Entity<InputState>, &mut Window, &mut App) + 'static) {
    mount(
        |w, cx| {
            let input = cx.new(|cx| {
                InputState::builder()
                    .default_value("Charlotte")
                    .build(w, cx)
            });
            (
                input.clone(),
                Box::new(move |_, _| Input::new("input", &input).into_any_element()),
            )
        },
        move |w, cx, input| {
            input.focus_handle(cx).focus(w, cx);
            draw(w, cx);
            let input = input.clone();
            w.defer(cx, move |w, cx| test(input, w, cx));
        },
    );
}

#[test]
#[ignore = "requires a Linux display"]
fn blur_drains_pending_value() {
    editor_probe(|input, w, cx| {
        let editor = &input.read(cx).editor;
        editor.clone().update(cx, |e, cx| {
            e.replace_and_mark_text_in_range(None, "ㄱ", None, w, cx)
        });
        input.update(cx, |s, cx| s.set_value("server", w, cx));
        w.defer(cx, move |w, cx| {
            draw(w, cx);
            assert!(input.read(cx).is_composing(cx));
            w.blur(cx);
            draw(w, cx);
            w.defer(cx, move |w, cx| {
                w.defer(cx, move |_, cx| {
                    assert!(!input.read(cx).is_composing(cx));
                    assert_eq!(input.read(cx).value(cx).as_ref(), "server");
                })
            });
        });
    });
}

#[test]
#[ignore = "requires a Linux display"]
fn empty_preedit_after_selection_updates_model() {
    editor_probe(|input, w, cx| {
        let model = Rc::new(std::cell::RefCell::new(String::from("Charlotte")));
        let change = model.clone();
        cx.subscribe(&input, move |_, event: &TextEvent, _| {
            if let TextEvent::Change(value) = event {
                change.replace(value.to_string());
            }
        })
        .detach();
        let editor = &input.read(cx).editor;
        let editor = editor.clone();
        editor.update(cx, |e, cx| {
            e.set_selected_range(4..9, cx);
            e.replace_and_mark_text_in_range(None, "ㄱ", None, w, cx);
        });
        w.defer(cx, move |w, cx| {
            assert_eq!(input.read(cx).value(cx).as_ref(), "Charㄱ");
            editor.update(cx, |e, cx| {
                e.replace_and_mark_text_in_range(None, "", None, w, cx)
            });
            w.defer(cx, move |w, cx| {
                w.defer(cx, move |w, cx| {
                    w.defer(cx, move |_, cx| {
                        assert!(!input.read(cx).is_composing(cx));
                        assert_eq!(input.read(cx).value(cx).as_ref(), "Char");
                        assert_eq!(model.borrow().as_str(), "Char");
                    })
                })
            });
        });
    });
}

#[test]
#[ignore = "requires a Linux display"]
fn dialog_exit_unmounts_body_and_allows_immediate_reopen() {
    mount(
        |w, cx| {
            let (host, stack) = OverlayHost::new(w, cx);
            let trigger = cx.focus_handle().tab_stop(true);
            let action = cx.focus_handle().tab_stop(true);
            let calls = Rc::new(Cell::new(0));
            let state = (trigger.clone(), action.clone(), calls.clone());
            (
                state,
                Box::new(move |_, _| {
                    let stack = stack.clone();
                    let restore = trigger.clone();
                    let action = action.clone();
                    let calls = calls.clone();
                    div()
                        .size_full()
                        .child(
                            Button::new("open")
                                .label("Open")
                                .track_focus(&trigger)
                                .on_click(move |_, w, cx| {
                                    assert!(
                                        overlay::trigger_bounds(w, cx)
                                            .is_some_and(|b| b.size.width > gpui::px(0.))
                                    );
                                    let action = action.clone();
                                    let calls = calls.clone();
                                    Dialog::new("Edit")
                                        .body(move |_, _| {
                                            calls.set(calls.get() + 1);
                                            Button::new("save")
                                                .track_focus(&action)
                                                .on_click(|_, _, _| panic!("outgoing action"))
                                        })
                                        .open(&stack, restore.clone(), w, cx);
                                }),
                        )
                        .child(host.clone())
                        .into_any_element()
                }),
            )
        },
        |w, cx, (trigger, action, calls)| {
            trigger.focus(w, cx);
            for reduced in [false, true] {
                cx.set_reduce_motion(reduced);
                key(w, cx, "enter");
                draw(w, cx);
                assert!(action.is_rendered(w));
                action.focus(w, cx);
                key(w, cx, "escape");
                assert!(trigger.is_focused(w));
                let before = calls.get();
                draw(w, cx);
                assert!(!action.is_rendered(w));
                assert_eq!(calls.get(), before);
            }
        },
    );
}

#[test]
#[ignore = "requires a Linux display"]
fn hangul_composer_submits_exactly_once() {
    mount(
        |w, cx| {
            let state = cx.new(|cx| TextareaState::builder().submit_on_enter(true).build(w, cx));
            (
                state.clone(),
                Box::new(move |_, _| Textarea::new("draft", &state).into_any_element()),
            )
        },
        |w, cx, state| {
            let sent = Rc::new(std::cell::RefCell::new(Vec::new()));
            let out = sent.clone();
            cx.subscribe(state, move |_, event: &TextEvent, _| {
                if let TextEvent::Submit(v) = event {
                    out.borrow_mut().push(v.to_string());
                }
            })
            .detach();
            let editor = state.read(cx).editor.clone();
            state.focus_handle(cx).focus(w, cx);
            draw(w, cx);
            editor.update(cx, |e, cx| {
                e.replace_text_in_range(None, "한", w, cx);
                e.replace_and_mark_text_in_range(None, "글", None, w, cx);
            });
            key(w, cx, "enter");
            assert!(state.read(cx).is_composing(cx));
            editor.update(cx, |e, cx| e.replace_text_in_range(None, "글", w, cx));
            key(w, cx, "enter");
            after_events(w, cx, move |w, cx| {
                assert_eq!(sent.borrow().as_slice(), ["한글"]);
                key(w, cx, "shift-enter");
                after_events(w, cx, move |_, cx| {
                    assert_eq!(sent.borrow().as_slice(), ["한글"]);
                    assert_eq!(editor.read(cx).value().as_ref(), "한글\n");
                });
            });
        },
    );
}

#[test]
#[ignore = "requires a Linux display"]
fn password_hides_accessibility_value() {
    mount(
        |w, cx| {
            let state = cx.new(|cx| {
                InputState::builder()
                    .masked(true)
                    .default_value("secret123")
                    .build(w, cx)
            });
            (
                state.clone(),
                Box::new(move |_, _| {
                    Input::new("password", &state)
                        .label("Password")
                        .into_any_element()
                }),
            )
        },
        |w, cx, state| {
            assert!(state.read(cx).editor.read(cx).presentation().is_masked());
            assert_eq!(state.read(cx).value(cx).as_ref(), "secret123");
            if let Some(tree) = w.debug_a11y_tree_json() {
                assert!(!tree.contains("secret123"));
            }
        },
    );
}

// Native input events are translated by the state and delivered to the
// owner in a second batch of effects.
fn after_events(w: &Window, cx: &mut App, check: impl FnOnce(&mut Window, &mut App) + 'static) {
    w.defer(cx, move |w, cx| {
        w.defer(cx, move |w, cx| w.defer(cx, check))
    });
}

#[test]
#[ignore = "requires a Linux display"]
fn label_overrides_fall_back_to_english() {
    run(
        |_, cx| {
            assert_eq!(LabelKey::Menu.text(cx).as_ref(), "Menu");
            set_labels(cx, |key| match key {
                LabelKey::Menu => Some("메뉴".into()),
                #[cfg(feature = "labs")]
                LabelKey::NewReplies(n) => Some(format!("새 답변 {n}개").into()),
                _ => None,
            });
            Box::new(|_, _| div().into_any_element())
        },
        |_, cx| {
            assert_eq!(LabelKey::Menu.text(cx).as_ref(), "메뉴");
            assert_eq!(LabelKey::Cancel.text(cx).as_ref(), "Cancel");
            #[cfg(feature = "labs")]
            assert_eq!(LabelKey::NewReplies(3).text(cx).as_ref(), "새 답변 3개");
        },
    );
}

#[cfg(feature = "labs")]
#[test]
#[ignore = "requires a Linux display"]
fn chat_paints_history_at_saved_position_or_tail_on_first_frame() {
    mount(
        |_, _| {
            let loaded = Rc::new(Cell::new(false));
            let handles = [ChatScrollHandle::default(), ChatScrollHandle::default()];
            for handle in &handles {
                handle.restore(ChatPosition::new(4, 0.5));
            }
            // Keep the first paint even if the window draws again before the check.
            let first: Rc<[std::cell::OnceCell<f32>; 4]> = Rc::default();
            let state = (loaded.clone(), first.clone());
            (
                state,
                Box::new(move |_, _| {
                    let mut panel = div().flex().w_full();
                    // Mount one pair with history and load the other pair later.
                    for case in 0..4usize {
                        let restore = case % 2 == 0;
                        let mut chat = AgentChat::new(("chat", case), Theme::light())
                            .height(140.)
                            .history_len(10);
                        if restore {
                            chat = chat.scroll_handle(&handles[case / 2]);
                        }
                        if case < 2 || loaded.get() {
                            for i in 0..10usize {
                                let first = first.clone();
                                let body = gpui::canvas(
                                    |_, _, _| (),
                                    move |bounds, _, window, _| {
                                        let viewport = window.content_mask().bounds;
                                        if restore && i == 4 {
                                            // The row includes a 6px gap above the 100px body.
                                            first[case].get_or_init(|| {
                                                f32::from(bounds.top() - viewport.top())
                                            });
                                        } else if !restore && i == 9 {
                                            first[case].get_or_init(|| {
                                                f32::from(viewport.bottom() - bounds.bottom())
                                            });
                                        }
                                    },
                                )
                                .w_full()
                                .h(gpui::px(100.));
                                chat = chat.metadata(i, body);
                            }
                        }
                        panel = panel.child(chat);
                    }
                    panel.into_any_element()
                }),
            )
        },
        |w, cx, (loaded, first)| {
            assert!(first[2].get().is_none() && first[3].get().is_none());
            loaded.set(true);
            draw(w, cx);
            for (case, expected) in [-47., 12., -47., 12.].into_iter().enumerate() {
                let actual = first[case].get().unwrap();
                assert!((actual - expected).abs() <= 0.5, "case {case}: {first:?}");
            }
        },
    );
}

#[cfg(feature = "labs")]
#[test]
#[ignore = "requires a Linux display"]
fn chat_restores_by_turn_after_async_history_and_prepend() {
    mount(
        |_, _| {
            let handle = ChatScrollHandle::default();
            let phase = Rc::new(Cell::new(0usize));
            let state = (handle.clone(), phase.clone());
            handle.restore(ChatPosition::new(4, 0.35));
            (
                state,
                Box::new(move |_, _| {
                    let n = phase.get();
                    let mut chat = AgentChat::new(("chat", n), Theme::light())
                        .height(180.)
                        .scroll_handle(&handle)
                        .history_len(12);
                    if n > 0 {
                        for i in (if n == 1 { 2 } else { 0 })..12usize {
                            chat = chat.metadata(
                                i,
                                div().w_full().h(gpui::px(if n == 1 { 100. } else { 135. })),
                            );
                        }
                    }
                    chat.into_any_element()
                }),
            )
        },
        |w, cx, (handle, phase)| {
            assert!(handle.position().is_none());
            for n in [1, 2] {
                phase.set(n);
                draw(w, cx);
                draw(w, cx);
                let pos = handle.position().unwrap();
                assert_eq!(pos.turn, 4usize.into());
                assert!((pos.fraction - 0.35).abs() < 0.01, "{pos:?}");
                handle.restore(pos);
            }
        },
    );
}

#[test]
#[ignore = "requires a Linux display"]
fn normalizing_an_echo_does_not_reset_selection() {
    editor_probe(|input, w, cx| {
        input.update(cx, |s, cx| {
            s.editor.update(cx, |e, cx| e.set_selected_range(2..5, cx));
            s.set_value("Cha\nrl\rot\tte", w, cx);
            assert_eq!(s.selected_range(cx), 2..5);
        });
    });
}

#[test]
#[ignore = "requires a Linux display"]
fn tab_skips_disabled_editor() {
    mount(
        |w, cx| {
            let input = cx.new(|cx| InputState::builder().build(w, cx));
            let a = cx.focus_handle().tab_stop(true);
            let b = cx.focus_handle().tab_stop(true);
            (
                (a.clone(), b.clone()),
                Box::new(move |_, _| {
                    div()
                        .child(Button::new("a").track_focus(&a))
                        .child(Input::new("off", &input).disabled(true))
                        .child(Button::new("b").track_focus(&b))
                        .into_any_element()
                }),
            )
        },
        |w, cx, (a, b)| {
            a.focus(w, cx);
            key(w, cx, "tab");
            assert!(b.is_focused(w));
        },
    );
}

#[test]
#[ignore = "requires a Linux display"]
fn second_dialog_focus_starts_in_body() {
    mount(
        |w, cx| {
            let (host, stack) = OverlayHost::new(w, cx);
            let first = cx.focus_handle().tab_stop(true);
            let second = cx.focus_handle().tab_stop(true);
            let target = second.clone();
            Dialog::new("One")
                .body(move |_, _| Button::new("one").track_focus(&first))
                .open(&stack, cx.focus_handle(), w, cx);
            Dialog::new("Two")
                .body(move |_, _| Button::new("two").track_focus(&target))
                .open(&stack, cx.focus_handle(), w, cx);
            (
                second,
                Box::new(move |_, _| div().size_full().child(host.clone()).into_any_element()),
            )
        },
        |w, _, second| assert!(second.is_focused(w)),
    );
}

#[cfg(feature = "labs")]
#[test]
#[ignore = "requires a Linux display"]
fn run_uses_final_node_size() {
    let top = Rc::new(Cell::new(0.));
    let bottom = Rc::new(Cell::new(0.));
    let both = (top.clone(), bottom.clone());
    run(
        move |_, _| {
            Box::new(move |_, _| {
                let a = top.clone();
                let b = bottom.clone();
                let body = |pos: Rc<Cell<f32>>| {
                    gpui::canvas(
                        move |bounds, _, _| pos.set(f32::from(bounds.top())),
                        |_, _, _, _| {},
                    )
                    .h_1()
                };
                AgentRun::new("test", Theme::light())
                    .reveal_on_mount(false)
                    .tool(
                        AgentStepState::Success,
                        AgentStep::new("a", "A", body(a)).mode(AgentThinkingMode::Expanded),
                    )
                    .node_size(128.)
                    .tool(
                        AgentStepState::Success,
                        AgentStep::new("b", "B", body(b)).mode(AgentThinkingMode::Expanded),
                    )
                    .into_any_element()
            })
        },
        move |_, _| assert!(both.0.get() >= 128. && both.1.get() - both.0.get() >= 128.),
    );
}

// Exercise the gallery's actual save path with the same native window harness.
mod settings_probe {
    use crate as charlotte_gpui;
    include!("../examples/gallery/settings.rs");

    #[test]
    #[ignore = "requires a Linux display"]
    fn textarea_external_update_waits_for_hangul_commit() {
        use super::{after_events, draw, key, mount};
        use gpui::EntityInputHandler;
        mount(
            |w, cx| {
                let demo = cx.new(|cx| FieldDemo::new(w, cx));
                (
                    demo.read(cx).message.clone(),
                    Box::new(move |_, _| demo.clone().into_any_element()),
                )
            },
            |w, cx, draft| {
                draft.focus_handle(cx).focus(w, cx);
                draw(w, cx);
                let draft = draft.clone();
                let editor = draft.read(cx).editor.clone();
                editor.update(cx, |e, cx| {
                    e.replace_and_mark_text_in_range(None, "ㄱ", None, w, cx)
                });
                draft.update(cx, |s, cx| s.set_value("서버 🌿", w, cx));
                assert_eq!(draft.read(cx).value(cx).as_ref(), "ㄱ");
                editor.update(cx, |e, cx| e.replace_text_in_range(None, "글", w, cx));
                after_events(w, cx, move |w, cx| {
                    assert_eq!(draft.read(cx).value(cx).as_ref(), "서버 🌿");
                    assert_eq!(draft.read(cx).cursor(cx), "서버 🌿".len());
                    key(w, cx, "a");
                    assert_eq!(draft.read(cx).value(cx).as_ref(), "서버 🌿a");
                });
            },
        );
    }

    #[test]
    #[ignore = "requires a Linux display"]
    fn can_undo_after_failed_snapshot() {
        use gpui::Focusable;
        super::mount(
            |w, cx| {
                let settings = cx.new(|cx| Settings::new(w, cx));
                (
                    settings.clone(),
                    Box::new(move |_, _| settings.clone().into_any_element()),
                )
            },
            |w, cx, settings| {
                let name = settings.read(cx).name.clone();
                name.focus_handle(cx).focus(w, cx);
                super::draw(w, cx);
                super::key(w, cx, "a");
                assert_ne!(name.read(cx).value(cx).as_ref(), "Charlotte");
                settings.update(cx, |s, cx| {
                    s.fail_next = true;
                    s.save(cx);
                    assert_eq!(s.status, Status::Saving);
                });
                super::draw(w, cx);
                settings.update(cx, |s, cx| {
                    s.status = Status::Failed;
                    cx.notify();
                });
                super::draw(w, cx);
                name.focus_handle(cx).focus(w, cx);
                super::key(w, cx, "ctrl-z");
                assert_eq!(name.read(cx).value(cx).as_ref(), "Charlotte");
            },
        )
    }
}

#[cfg(feature = "labs")]
#[test]
#[ignore = "requires a Linux display"]
fn covered_flow_drops_finished_body() {
    mount(
        |w, cx| {
            cx.set_reduce_motion(true);
            let (host, stack) = OverlayHost::new(w, cx);
            let active = Rc::new(std::cell::OnceCell::new());
            let count = Rc::new(Cell::new(0));
            let state = (stack.clone(), active.clone(), count.clone());
            FlowDialog::new("One").open(
                &stack,
                cx.focus_handle(),
                move |flow, _, _| {
                    let _ = active.set(flow);
                    count.set(count.get() + 1);
                    div()
                },
                w,
                cx,
            );
            (
                state,
                Box::new(move |_, _| div().size_full().child(host.clone()).into_any_element()),
            )
        },
        |w, cx, (stack, flow, count)| {
            flow.get().unwrap().finish(w, cx);
            let before = count.get();
            Dialog::new("Two").open(stack, cx.focus_handle(), w, cx);
            draw(w, cx);
            assert_eq!(count.get(), before);
        },
    );
}

#[cfg(feature = "labs")]
#[test]
#[ignore = "requires a Linux display"]
fn retained_flow_rejects_foreign_window() {
    gpui_platform::application().run(|cx| {
        init(cx);
        let active = Rc::new(std::cell::OnceCell::new());
        let owner = active.clone();
        let a = cx.open_window(WindowOptions::default(), move |w, cx| {
            let (host, stack) = OverlayHost::new(w, cx);
            FlowDialog::new("One").open(
                &stack,
                cx.focus_handle(),
                move |flow, _, _| {
                    let _ = owner.set(flow);
                    div()
                },
                w,
                cx,
            );
            cx.new(|cx| Root::new(host, w, cx))
        });
        let b = cx.open_window(WindowOptions::default(), |_, cx| {
            cx.new(|_| View(Box::new(|_, _| div().into_any_element())))
        });
        cx.spawn(async move |cx| {
            let a = gpui::AnyWindowHandle::from(a.await.unwrap());
            let b = gpui::AnyWindowHandle::from(b.await.unwrap());
            a.update(cx, |_, w, cx| draw(w, cx)).unwrap();
            b.update(cx, |_, w, cx| {
                let own = cx.focus_handle();
                own.focus(w, cx);
                active.get().unwrap().push("Other", w, cx);
                assert!(own.is_focused(w));
                active.get().unwrap().finish(w, cx);
            })
            .unwrap();
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}

#[test]
#[ignore = "requires a Linux display"]
fn textarea_replacement_leaves_the_next_keystroke_at_the_end() {
    mount(
        |w, cx| {
            let draft = cx.new(|cx| TextareaState::builder().build(w, cx));
            (
                draft.clone(),
                Box::new(move |_, _| Textarea::new("draft", &draft).into_any_element()),
            )
        },
        |w, cx, draft| {
            draft.focus_handle(cx).focus(w, cx);
            draft.update(cx, |s, cx| s.set_value("@Juniper ", w, cx));
            assert_eq!(draft.read(cx).selected_range(cx), 9..9);
            draw(w, cx);
            for ch in ["r", "e", "a", "d", "y"] {
                key(w, cx, ch);
            }
            assert_eq!(draft.read(cx).value(cx).as_ref(), "@Juniper ready");
        },
    );
}

#[test]
#[ignore = "requires a Linux display"]
fn textarea_insert_selection_and_hangul_preedit() {
    mount(
        |w, cx| {
            let draft = cx.new(|cx| TextareaState::builder().submit_on_enter(true).build(w, cx));
            (
                draft.clone(),
                Box::new(move |_, _| Textarea::new("draft", &draft).into_any_element()),
            )
        },
        |w, cx, draft| {
            draft.focus_handle(cx).focus(w, cx);
            let editor = draft.read(cx).editor.clone();
            draft.update(cx, |s, cx| {
                s.set_value("한 @j\n🌿", w, cx);
                s.set_selected_range(4..6, cx);
                s.set_value("한 @j\n🌿", w, cx);
                assert_eq!(s.selected_range(cx), 4..6);
                assert!(s.insert("@Juniper ", w, cx));
                assert_eq!(s.cursor(cx), 13);
            });
            draw(w, cx);
            key(w, cx, "a");
            assert_eq!(draft.read(cx).value(cx).as_ref(), "한 @Juniper a\n🌿");
            draft.update(cx, |s, cx| {
                assert!(s.set_selected_range(4..4, cx));
                assert!(s.insert("b", w, cx));
                assert_eq!(s.cursor(cx), 5);
            });
            editor.update(cx, |e, cx| {
                e.replace_and_mark_text_in_range(None, "ㄱ", None, w, cx);
                e.replace_and_mark_text_in_range(None, "글", None, w, cx);
            });
            draft.update(cx, |s, cx| {
                assert!(s.is_composing(cx));
                assert!(!s.set_selected_range(0..0, cx));
                assert!(!s.insert("ignored", w, cx));
            });
            key(w, cx, "enter");
            assert!(draft.read(cx).is_composing(cx));
            editor.update(cx, |e, cx| e.replace_text_in_range(None, "글", w, cx));
            key(w, cx, "c");
            assert_eq!(draft.read(cx).value(cx).as_ref(), "한 b글c@Juniper a\n🌿");
        },
    );
}

#[test]
#[ignore = "requires a Linux display"]
fn field_minimum_heights_and_defaults() {
    use gpui::px;
    mount(
        |w, cx| {
            let name = cx.new(|cx| InputState::builder().default_value("Name").build(w, cx));
            let compact = cx.new(|cx| InputState::builder().default_value("Name").build(w, cx));
            let bio = cx.new(|cx| TextareaState::builder().build(w, cx));
            let tall = cx.new(|cx| TextareaState::builder().build(w, cx));
            let heights = Rc::new(Cell::new([px(0.); 4]));
            let trailing = Rc::new([Cell::new(px(0.)), Cell::new(px(0.))]);
            (
                (heights.clone(), trailing.clone()),
                Box::new(move |_, _| {
                    let heights = heights.clone();
                    let marker = |i: usize| {
                        let trailing = trailing.clone();
                        gpui::canvas(|_, _, _| (), move |b, _, _, _| trailing[i].set(b.left()))
                            .size(px(4.))
                    };
                    div()
                        .flex()
                        .flex_col()
                        .on_children_prepainted(move |b, _, _| {
                            heights.set(std::array::from_fn(|i| b[i].size.height));
                        })
                        .child(Input::new("input", &name).trailing(marker(0)))
                        .child(
                            Input::new("compact", &compact)
                                .trailing(marker(1))
                                .show_check(false)
                                .min_height(px(38.)),
                        )
                        .child(Textarea::new("area", &bio))
                        .child(Textarea::new("tall", &tall).min_height(px(108.)))
                        .into_any_element()
                }),
            )
        },
        |_, _, (heights, trailing)| {
            assert_eq!(heights.get(), [px(45.), px(38.), px(64.), px(108.)]);
            // A default nonempty field reserves a 20px check plus its 8px gap.
            assert_eq!(trailing[1].get() - trailing[0].get(), px(28.));
        },
    );
}

#[test]
#[ignore = "requires a Linux display"]
fn controlled_dialog_centers_the_focused_field() {
    use gpui::px;
    use gpui_component::ElementExt;
    mount(
        |w, cx| {
            cx.set_reduce_motion(true);
            let (host, stack) = OverlayHost::new(w, cx);
            let handle = DialogHandle::default();
            let field = cx.focus_handle().tab_stop(true);
            let seen = Rc::new(Cell::new(px(0.)));
            let data = (field.clone(), seen.clone());
            Dialog::new("Settings")
                .controlled(&handle)
                .body(move |_, _| {
                    let seen = seen.clone();
                    div()
                        .flex_none()
                        .child(div().h(px(1400.)))
                        .child(
                            handle.reveal_on_focus(
                                &field,
                                div()
                                    .id("field")
                                    .track_focus(&field)
                                    .h(px(40.))
                                    .on_prepaint(move |b, _, _| seen.set(b.center().y)),
                            ),
                        )
                        .child(div().h(px(1400.)))
                })
                .open(&stack, cx.focus_handle(), w, cx);
            (
                data,
                Box::new(move |_, _| div().size_full().child(host.clone()).into_any_element()),
            )
        },
        |w, cx, (field, seen)| {
            field.focus(w, cx);
            draw(w, cx);
            draw(w, cx);
            assert!(
                (seen.get() - w.viewport_size().height / 2.).abs() <= px(1.),
                "field at {:?} in {:?}",
                seen.get(),
                w.viewport_size()
            );
        },
    );
}
