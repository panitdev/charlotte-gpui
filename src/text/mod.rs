//! Store the entity built by [InputState::builder] or [TextareaState::builder]
//! in the owning view. Subscribe to [TextEvent] for committed user edits.
//! The editor mode is checked at compile time.
//!
//! ```compile_fail
//! use charlotte_gpui::{InputState, Textarea};
//! fn wrong(editor: &gpui::Entity<InputState>) { Textarea::new("bio", editor); }
//! ```
//! ```compile_fail
//! use charlotte_gpui::{TextareaState, Input};
//! fn wrong(editor: &gpui::Entity<TextareaState>) { Input::new("name", editor); }
//! ```
use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, SharedString, Window, prelude::*,
};
use gpui_component::input::{
    InputEvent, InputState as NativeInput, TextareaState as NativeTextarea,
};
use std::ops::Range;

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextEvent {
    Change(SharedString),
    /// Enter outside IME composition in a single-line field.
    Submit(SharedString),
    Focus,
    Blur,
}

#[derive(Clone, Default)]
pub struct InputBuilder {
    value: SharedString,
    placeholder: SharedString,
}

#[derive(Clone, Default)]
pub struct TextareaBuilder {
    value: SharedString,
    placeholder: SharedString,
    max_rows: Option<usize>,
}

impl InputBuilder {
    pub fn build(self, window: &mut Window, cx: &mut Context<InputState>) -> InputState {
        let editor = cx.new(|cx| {
            NativeInput::new(window, cx)
                .placeholder(self.placeholder)
                .default_value(self.value)
        });
        InputState::listen(editor, window, cx)
    }
}

impl TextareaBuilder {
    /// Cap automatic growth for bounded composers. Additional lines scroll.
    pub fn max_rows(mut self, rows: usize) -> Self {
        self.max_rows = Some(rows.max(1));
        self
    }
    pub fn build(self, window: &mut Window, cx: &mut Context<TextareaState>) -> TextareaState {
        let editor = cx.new(|cx| {
            NativeTextarea::new(window, cx)
                .auto_grow(1, self.max_rows.unwrap_or(usize::MAX))
                .soft_wrap(true)
                .placeholder(self.placeholder)
                .default_value(self.value)
        });
        TextareaState::listen(editor, window, cx)
    }
}

// The native editor exposes its two concrete states but keeps their shared
// engine private. Bind the same event protocol to each without type erasure.
macro_rules! field {
    ($state:ident, $builder:ident, $native:ty, $multiline:expr) => {
        pub struct $state {
            pub(crate) editor: Entity<$native>,
            pub(crate) touched: bool,
            pending: Option<SharedString>,
            committed: SharedString,
        }

        impl EventEmitter<TextEvent> for $state {}
        impl Focusable for $state {
            fn focus_handle(&self, cx: &App) -> FocusHandle {
                self.editor.focus_handle(cx)
            }
        }

        impl $builder {
            pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
                self.value = value.into();
                self
            }
            pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
                self.placeholder = placeholder.into();
                self
            }
        }

        impl $state {
            pub fn builder() -> $builder {
                Default::default()
            }

            fn listen(
                editor: Entity<$native>,
                window: &mut Window,
                cx: &mut Context<Self>,
            ) -> Self {
                // Preedit cancellation can notify without Change. During the
                // focus phase, blur and commit can arrive without a notify.
                cx.observe_in(&editor, window, |this, _, w, cx| {
                    this.reconcile(w, cx);
                    cx.notify();
                })
                .detach();
                cx.subscribe_in(&editor, window, |this, _, event: &InputEvent, w, cx| {
                    this.reconcile(w, cx);
                    match event {
                        InputEvent::Change => {}
                        InputEvent::PressEnter { .. } => {
                            if can_submit($multiline, this.is_composing(cx)) {
                                cx.emit(TextEvent::Submit(this.value(cx)));
                            }
                        }
                        InputEvent::Focus => cx.emit(TextEvent::Focus),
                        InputEvent::Blur => {
                            this.touched = true;
                            cx.emit(TextEvent::Blur);
                        }
                    }
                    cx.notify();
                })
                .detach();
                Self {
                    committed: editor.read(cx).value(),
                    editor,
                    touched: false,
                    pending: None,
                }
            }

            fn reconcile(&mut self, window: &Window, cx: &mut Context<Self>) {
                if self.is_composing(cx) {
                    return;
                }
                let value = self.value(cx);
                if self.committed != value {
                    self.committed = value.clone();
                    cx.emit(TextEvent::Change(value));
                }
                if self.pending.is_some() {
                    // A Change subscriber may supersede the pending replacement.
                    cx.defer_in(window, |this, w, cx| {
                        if !this.is_composing(cx)
                            && let Some(value) = this.pending.take()
                        {
                            this.set_value(value, w, cx);
                        }
                    });
                }
            }

            pub fn value(&self, cx: &App) -> SharedString {
                self.editor.read(cx).value()
            }
            pub fn is_composing(&self, cx: &App) -> bool {
                self.editor.read(cx).is_composing()
            }
            /// UTF-8 byte offsets, including for Korean and emoji.
            pub fn selected_range(&self, cx: &App) -> Range<usize> {
                self.editor.read(cx).selected_range()
            }

            /// Equal values preserve selection and undo. Only the latest external
            /// replacement is applied after preedit finishes.
            pub fn set_value(
                &mut self,
                value: impl Into<SharedString>,
                window: &mut Window,
                cx: &mut Context<Self>,
            ) {
                if let Some(value) = replacement(
                    &self.value(cx),
                    self.is_composing(cx),
                    value.into(),
                    &mut self.pending,
                ) {
                    self.editor
                        .update(cx, |state, cx| state.set_value(value, window, cx));
                    self.committed = self.value(cx);
                }
            }
        }
    };
}
field!(InputState, InputBuilder, NativeInput, false);
field!(TextareaState, TextareaBuilder, NativeTextarea, true);

fn replacement(
    current: &str,
    composing: bool,
    requested: SharedString,
    pending: &mut Option<SharedString>,
) -> Option<SharedString> {
    let change = (current != requested.as_ref()).then_some(requested);
    if composing {
        *pending = change;
        None
    } else {
        *pending = None;
        change
    }
}

fn can_submit(multiline: bool, composing: bool) -> bool {
    !multiline && !composing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_keeps_preedit_and_multiline_changes_local() {
        assert!(can_submit(false, false));
        assert!(!can_submit(false, true));
        assert!(!can_submit(true, false));
        assert!(!can_submit(true, true));
    }

    #[test]
    fn latest_external_value_waits_for_composition_and_echoes_preserve_selection() {
        let mut pending = None;
        assert_eq!(replacement("샬", true, "서버".into(), &mut pending), None);
        assert_eq!(replacement("샬ㄹ", true, "샬롯".into(), &mut pending), None);
        assert_eq!(pending.as_deref(), Some("샬롯"));
        let queued = pending.take().unwrap();
        assert_eq!(replacement("샬롯", false, queued, &mut pending), None);
        assert_eq!(
            replacement("샬롯", false, "샬롯 🌿\n둘".into(), &mut pending).as_deref(),
            Some("샬롯 🌿\n둘")
        );
    }

    #[test]
    fn app_echo_supersedes_a_stale_queued_change() {
        let mut pending = Some("처음".into());
        assert_eq!(
            replacement("편집", false, "편집".into(), &mut pending),
            None
        );
        assert_eq!(pending, None);
    }
}
