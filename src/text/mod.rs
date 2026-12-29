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
    InputEvent, InputState as NativeInput, Rope, TextareaState as NativeTextarea,
};
use std::ops::Range;

#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextEvent {
    Change(SharedString),
    /// Enter outside IME composition in a single-line field or opt-in composer.
    Submit(SharedString),
    Focus,
    Blur,
}

// Even a generic event logger must not expose a password.
impl std::fmt::Debug for TextEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Change(_) => "Change([redacted])",
            Self::Submit(_) => "Submit([redacted])",
            Self::Focus => "Focus",
            Self::Blur => "Blur",
        })
    }
}

#[derive(Clone, Default)]
pub struct InputBuilder {
    masked: bool,
    value: SharedString,
    placeholder: SharedString,
}

#[derive(Clone, Default)]
pub struct TextareaBuilder {
    submit_on_enter: bool,
    value: SharedString,
    placeholder: SharedString,
    max_rows: Option<usize>,
}

impl InputBuilder {
    /// Mask display and omit the accessibility value. The editor, its native
    /// undo history and application callbacks still handle the actual text.
    pub fn masked(mut self, masked: bool) -> Self {
        self.masked = masked;
        self
    }
    pub fn build(self, window: &mut Window, cx: &mut Context<InputState>) -> InputState {
        let editor = cx.new(|cx| {
            NativeInput::new(window, cx)
                .masked(self.masked)
                .placeholder(self.placeholder)
                .default_value(self.value)
        });
        InputState::listen(editor, true, window, cx)
    }
}

impl TextareaBuilder {
    /// Emit [TextEvent::Submit] on Enter. Shift+Enter inserts a line break.
    /// By default plain Enter also inserts a line break.
    pub fn submit_on_enter(mut self, enabled: bool) -> Self {
        self.submit_on_enter = enabled;
        self
    }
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
                .submit_on_enter(self.submit_on_enter)
                .placeholder(self.placeholder)
                .default_value(self.value)
        });
        TextareaState::listen(editor, self.submit_on_enter, window, cx)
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
            committed: Rope,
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
                submit_on_enter: bool,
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
                cx.subscribe_in(
                    &editor,
                    window,
                    move |this, _, event: &InputEvent, w, cx| {
                        this.reconcile(w, cx);
                        match event {
                            InputEvent::Change => {}
                            InputEvent::PressEnter { shift, .. } => {
                                if can_submit(
                                    submit_on_enter,
                                    $multiline && *shift,
                                    this.is_composing(cx),
                                ) {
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
                    },
                )
                .detach();
                Self {
                    committed: editor.read(cx).text().clone(),
                    editor,
                    touched: false,
                    pending: None,
                }
            }

            fn reconcile(&mut self, window: &Window, cx: &mut Context<Self>) {
                if self.is_composing(cx) {
                    return;
                }
                let text = self.editor.read(cx).text();
                if &self.committed != text {
                    self.committed = text.clone();
                    cx.emit(TextEvent::Change(self.value(cx)));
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
            /// replacement is applied after preedit finishes. Replacing the
            /// value puts the caret at the end of the new text.
            pub fn set_value(
                &mut self,
                value: impl Into<SharedString>,
                window: &mut Window,
                cx: &mut Context<Self>,
            ) {
                let value = value.into();
                // Match the single-line editor before comparing or deferring an echo.
                let value = if !$multiline && value.contains(['\n', '\r', '\t']) {
                    SharedString::from(value.replace(['\n', '\r', '\t'], ""))
                } else {
                    value
                };
                if let Some(value) = replacement(
                    &self.value(cx),
                    self.is_composing(cx),
                    value,
                    &mut self.pending,
                ) {
                    self.editor.update(cx, |state, cx| {
                        state.set_value(value, window, cx);
                        if $multiline {
                            // Native multiline replacements reset to the start.
                            // Use the actual length after native normalization.
                            let end = state.text().len();
                            state.set_selected_range(end..end, cx);
                        }
                    });
                    self.committed = self.editor.read(cx).text().clone();
                }
            }
        }
    };
}
field!(InputState, InputBuilder, NativeInput, false);
field!(TextareaState, TextareaBuilder, NativeTextarea, true);

impl TextareaState {
    /// The active caret's UTF-8 byte offset, including any marked text.
    pub fn cursor(&self, cx: &App) -> usize {
        self.editor.read(cx).cursor()
    }

    /// Select a UTF-8 byte range, or pass `offset..offset` to move the caret.
    /// The editor expands selections to character boundaries and clips a caret
    /// to the preceding boundary. Returns false during IME composition.
    pub fn set_selected_range(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> bool {
        if self.is_composing(cx) {
            return false;
        }
        self.editor
            .update(cx, |state, cx| state.set_selected_range(range, cx));
        true
    }

    /// Insert at the caret, replacing any selection as a single native edit.
    /// A changed value emits [TextEvent::Change]. Returns false during IME
    /// composition, leaving the marked text and selection intact.
    pub fn insert(
        &mut self,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.is_composing(cx) {
            return false;
        }
        self.pending = None;
        self.editor.update(cx, |state, cx| {
            // Native insert ignores the selection. Replace follows typing
            // semantics for both an empty caret and a selected range.
            state.replace(text, window, cx);
        });
        true
    }
}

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

fn can_submit(enabled: bool, newline: bool, composing: bool) -> bool {
    enabled && !newline && !composing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_keeps_preedit_and_multiline_changes_local() {
        assert!(can_submit(true, false, false));
        assert!(!can_submit(true, false, true));
        assert!(!can_submit(true, true, false));
        assert!(!can_submit(false, false, false));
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
    #[test]
    fn debug_redacts_secrets() {
        for event in [
            TextEvent::Change("secret".into()),
            TextEvent::Submit("secret".into()),
        ] {
            assert!(!format!("{event:?}").contains("secret"));
        }
    }
}
