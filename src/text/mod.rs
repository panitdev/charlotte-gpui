//! Persistent editing and IME state shared by Input and Textarea.
//!
//! Create the entity once in the owning view, e.g.
//! `cx.new(|cx| TextState::input().placeholder("Name").build(window, cx))`.
//! Subscribe to [TextEvent] for user edits. Use [TextState::set_value] for
//! external updates; rebuilding the field never replaces the editor.
use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, SharedString, Window, prelude::*,
};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use std::ops::Range;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextEvent {
    Change(SharedString),
    /// Enter outside IME composition in a single-line field.
    Submit(SharedString),
    Focus,
    Blur,
}

pub(crate) enum Editor {
    Input(Entity<InputState>),
    Textarea(Entity<TextareaState>),
}

pub struct TextState {
    pub(crate) editor: Editor,
    pub(crate) touched: bool,
    pending: Option<SharedString>,
}

impl EventEmitter<TextEvent> for TextState {}

impl Focusable for TextState {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.editor {
            Editor::Input(state) => state.focus_handle(cx),
            Editor::Textarea(state) => state.focus_handle(cx),
        }
    }
}

pub struct TextBuilder {
    multiline: bool,
    max_rows: usize,
    value: SharedString,
    placeholder: SharedString,
}

impl TextBuilder {
    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = value.into();
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Cap automatic growth for bounded composers. Additional lines scroll.
    /// Single-line editors ignore this setting.
    pub fn max_rows(mut self, rows: usize) -> Self {
        self.max_rows = rows.max(1);
        self
    }

    pub fn build(self, window: &mut Window, cx: &mut Context<TextState>) -> TextState {
        let editor = if self.multiline {
            let state = cx.new(|cx| {
                TextareaState::new(window, cx)
                    .auto_grow(1, self.max_rows)
                    .soft_wrap(true)
                    .placeholder(self.placeholder)
                    .default_value(self.value)
            });
            TextState::listen(&state, window, cx);
            Editor::Textarea(state)
        } else {
            let state = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(self.placeholder)
                    .default_value(self.value)
            });
            TextState::listen(&state, window, cx);
            Editor::Input(state)
        };
        TextState {
            editor,
            touched: false,
            pending: None,
        }
    }
}

impl TextState {
    pub fn input() -> TextBuilder {
        TextBuilder {
            multiline: false,
            max_rows: usize::MAX,
            value: SharedString::default(),
            placeholder: SharedString::default(),
        }
    }

    /// Wrap and grow with the content. Use [TextBuilder::max_rows] to limit the height.
    pub fn textarea() -> TextBuilder {
        TextBuilder {
            multiline: true,
            ..Self::input()
        }
    }

    fn listen<T: EventEmitter<InputEvent>>(
        editor: &Entity<T>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Preedit and cancellation notify the entity without emitting Change.
        cx.observe_in(editor, window, |this, _, window, cx| {
            if this.pending.is_some() && !this.is_composing(cx) {
                // Let the app echo or supersede the final committed text first.
                cx.defer_in(window, |this, window, cx| {
                    if let Some(value) = this.pending.take() {
                        this.set_value(value, window, cx);
                    }
                });
            }
            cx.notify();
        })
        .detach();
        cx.subscribe(editor, |this, _, event: &InputEvent, cx| {
            let event = match event {
                InputEvent::Change => TextEvent::Change(this.value(cx)),
                InputEvent::PressEnter { .. } => {
                    if !can_submit(
                        matches!(this.editor, Editor::Textarea(_)),
                        this.is_composing(cx),
                    ) {
                        return;
                    }
                    TextEvent::Submit(this.value(cx))
                }
                InputEvent::Focus => TextEvent::Focus,
                InputEvent::Blur => {
                    this.touched = true;
                    TextEvent::Blur
                }
            };
            cx.emit(event);
            cx.notify();
        })
        .detach();
    }

    pub fn value(&self, cx: &App) -> SharedString {
        match &self.editor {
            Editor::Input(state) => state.read(cx).value(),
            Editor::Textarea(state) => state.read(cx).value(),
        }
    }

    pub fn is_composing(&self, cx: &App) -> bool {
        match &self.editor {
            Editor::Input(state) => state.read(cx).is_composing(),
            Editor::Textarea(state) => state.read(cx).is_composing(),
        }
    }

    /// UTF-8 byte offsets, including for Korean and emoji.
    pub fn selected_range(&self, cx: &App) -> Range<usize> {
        match &self.editor {
            Editor::Input(state) => state.read(cx).selected_range(),
            Editor::Textarea(state) => state.read(cx).selected_range(),
        }
    }

    /// Equal values preserve selection and undo history. During composition,
    /// retain only the latest external replacement until preedit finishes.
    pub fn set_value(
        &mut self,
        value: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(value) = replacement(
            &self.value(cx),
            self.is_composing(cx),
            value.into(),
            &mut self.pending,
        ) else {
            return;
        };
        match &self.editor {
            Editor::Input(state) => {
                state.update(cx, |state, cx| state.set_value(value, window, cx))
            }
            Editor::Textarea(state) => {
                state.update(cx, |state, cx| state.set_value(value, window, cx))
            }
        }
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
