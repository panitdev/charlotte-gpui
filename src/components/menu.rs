//! Commands and single-value choices share navigation and positioning. The
//! overlay owns keyboard focus while a row reports the active descendant.
use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, BoxShadow, ClickEvent, ElementId, Entity, FocusHandle,
    FontWeight, Hsla, KeyDownEvent, MouseButton, Pixels, Role, ScrollHandle, SharedString, Window,
    canvas, div, point, prelude::*, px, size,
};

use super::{Button, ButtonSize, ButtonVariant, ControlSize};
use crate::{
    BoundsObserver, Part, measured,
    overlay::{LayerKind, OverlayStack, Transition, at_trigger, place_popup},
    theme::{self, Theme},
};
use gpui_component::ElementExt;

type Command = Box<dyn Fn(&mut Window, &mut App)>;
type Change = Box<dyn Fn(SharedString, &mut Window, &mut App)>;

/// A menu command or choice's visible content. Its label is also the
/// typeahead key, independent of decoration or secondary text.
pub struct MenuRow {
    label: SharedString,
    leading: Option<Rc<dyn Fn(bool) -> AnyElement>>,
    secondary: Option<SharedString>,
    disabled: bool,
}

impl MenuRow {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            leading: None,
            secondary: None,
            disabled: false,
        }
    }

    /// Build a non-interactive icon or avatar for each popup frame.
    pub fn leading<E: IntoElement>(self, make: impl Fn() -> E + 'static) -> Self {
        self.leading_with(move |_| make())
    }

    /// The argument is true only in a closing preview with [MenuStyle::keep_leading].
    /// Use a still version of animated artwork there to avoid replaying its entrance.
    pub fn leading_with<E: IntoElement>(mut self, make: impl Fn(bool) -> E + 'static) -> Self {
        self.leading = Some(Rc::new(move |closing| make(closing).into_any_element()));
        self
    }

    pub fn secondary(mut self, text: impl Into<SharedString>) -> Self {
        self.secondary = Some(text.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

struct Entry {
    row: MenuRow,
    action: Action,
}

enum Action {
    Run(Command),
    Pick(SharedString),
    Radio(bool, Command),
    Checkbox(bool, Command),
    Label,
}

impl Entry {
    fn matches(&self, selected: Option<&SharedString>) -> bool {
        match &self.action {
            Action::Pick(value) => Some(value) == selected,
            Action::Radio(checked, _) | Action::Checkbox(checked, _) => *checked,
            _ => false,
        }
    }

    fn role(&self) -> Role {
        match self.action {
            Action::Run(_) => Role::MenuItem,
            Action::Pick(_) => Role::ListBoxOption,
            Action::Radio(..) => Role::MenuItemRadio,
            Action::Checkbox(..) => Role::MenuItemCheckBox,
            Action::Label => Role::Label,
        }
    }

    fn enabled(&self) -> bool {
        !self.row.disabled && !matches!(self.action, Action::Label)
    }

    fn height(&self, style: &MenuStyle) -> Pixels {
        if matches!(self.action, Action::Label) {
            px(28.)
        } else {
            style
                .row_height
                .unwrap_or(px(if self.row.leading.is_some() { 36. } else { 32. }))
        }
    }
}

/// Optional popup presentation shared by command menus and choice fields.
/// Dimensions are logical pixels. The default preserves the native theme.
#[derive(Clone, Debug, Default)]
pub struct MenuStyle {
    /// For custom triggers, replace the default focus shadow with a 2 px
    /// foreground outline, 2 px outside a shape with this corner radius.
    pub trigger_outline_radius: Option<Pixels>,
    /// Keep non-interactive leading artwork in the closing preview. Factories
    /// must capture only display data, never commands or editable controls.
    pub keep_leading: bool,
    /// Replaces the 180 px floor. The trigger remains a minimum unless capped.
    pub min_width: Option<Pixels>,
    /// Takes precedence over both minimum widths. The viewport always wins.
    pub max_width: Option<Pixels>,
    /// Align right edges instead of left edges.
    pub align_end: bool,
    /// Horizontal shift and extra distance away from the trigger, after flipping.
    pub anchor_offset: gpui::Point<Pixels>,
    /// Minimum space to leave at the horizontal window edges (default 8).
    pub edge_margin: Option<Pixels>,
    /// Paint the border behind the panel, outside its layout.
    pub overlay_border: bool,
    /// Replace the large shadow. An empty list removes it.
    pub shadows: Option<Vec<BoxShadow>>,
    /// Leave rows inactive on pointer open until movement or keyboard navigation.
    pub defer_pointer_highlight: bool,
    /// Does not change the height of group headings.
    pub row_height: Option<Pixels>,
    pub font_family: Option<SharedString>,
    pub text_size: Option<Pixels>,
    pub text_weight: Option<FontWeight>,
    pub line_height: Option<Pixels>,
    pub secondary_size: Option<Pixels>,
    pub heading_color: Option<Hsla>,
    pub heading_line_height: Option<Pixels>,
    /// Use a drawn dot or check of this size in place of the font glyph.
    pub indicator_size: Option<Pixels>,
    pub indicator_color: Option<Hsla>,
}

struct Menu {
    style: MenuStyle,
    id: ElementId,
    stack: OverlayStack,
    theme: Theme,
    focus: Option<FocusHandle>,
    disabled: bool,
    entries: Vec<Entry>,
    aria_label: Option<SharedString>,
    observer: Option<BoundsObserver>,
}

impl Menu {
    fn new(id: impl Into<ElementId>, stack: OverlayStack) -> Self {
        Self {
            id: id.into(),
            stack,
            style: Default::default(),
            theme: Theme::default(),
            focus: None,
            disabled: false,
            entries: Vec::new(),
            aria_label: None,
            observer: None,
        }
    }
}

/// A button that opens a list of commands. The popup closes and restores
/// focus before the command runs, so a command can open a dialog.
#[derive(IntoElement)]
pub struct DropdownMenu {
    menu: Menu,
    trigger: Option<AnyElement>,
    label: Option<SharedString>,
    variant: ButtonVariant,
    size: ButtonSize,
}

impl DropdownMenu {
    pub fn new(id: impl Into<ElementId>, stack: OverlayStack) -> Self {
        Self {
            menu: Menu::new(id, stack),
            trigger: None,
            label: None,
            variant: ButtonVariant::Outline,
            size: ButtonSize::Default,
        }
    }
    pub fn style(mut self, style: MenuStyle) -> Self {
        self.menu.style = style;
        self
    }
    pub fn theme(mut self, theme: Theme) -> Self {
        self.menu.theme = theme;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.menu.disabled = disabled;
        self
    }
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.menu.focus = Some(focus.clone());
        self
    }
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// Replace the button with custom, non-interactive content. The menu
    /// supplies focus, activation, and popup placement. Use `aria_label`
    /// for an icon-only trigger.
    pub fn trigger(mut self, element: impl IntoElement) -> Self {
        self.trigger = Some(element.into_any_element());
        self
    }
    pub fn aria_label(mut self, name: impl Into<SharedString>) -> Self {
        self.menu.aria_label = Some(name.into());
        self
    }
    pub fn observe_bounds(mut self, observer: &BoundsObserver) -> Self {
        self.menu.observer = Some(observer.clone());
        self
    }
    /// Insert a heading skipped by keyboard navigation and typeahead.
    pub fn group_label(mut self, label: impl Into<SharedString>) -> Self {
        self.menu.entries.push(Entry {
            row: MenuRow::new(label),
            action: Action::Label,
        });
        self
    }
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }
    pub fn item(
        self,
        label: impl Into<SharedString>,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.row(MenuRow::new(label), run)
    }
    pub fn disabled_item(self, label: impl Into<SharedString>) -> Self {
        self.row(MenuRow::new(label).disabled(true), |_, _| {})
    }
    pub fn row(mut self, row: MenuRow, run: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.menu.entries.push(Entry {
            row,
            action: Action::Run(Box::new(run)),
        });
        self
    }
    /// A controlled radio choice. Set `checked` on the current choice only.
    /// Selecting it again closes the menu without invoking `run`.
    pub fn radio_item(
        mut self,
        row: MenuRow,
        checked: bool,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.menu.entries.push(Entry {
            row,
            action: Action::Radio(checked, Box::new(run)),
        });
        self
    }
    /// A controlled checkable command. Toggle the app's value in `run`.
    pub fn checkbox_item(
        mut self,
        row: MenuRow,
        checked: bool,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.menu.entries.push(Entry {
            row,
            action: Action::Checkbox(checked, Box::new(run)),
        });
        self
    }
}

/// A single choice field. Without `value` the selected value persists by ID.
/// With `value`, the app should update the supplied value in `on_change`.
#[derive(IntoElement)]
pub struct Select {
    menu: Menu,
    trigger: Option<Box<dyn FnOnce(bool) -> AnyElement>>,
    value: Option<SharedString>,
    default_value: Option<SharedString>,
    placeholder: Option<SharedString>,
    on_change: Option<Change>,
    size: ControlSize,
    invalid: bool,
}

impl Select {
    pub fn new(id: impl Into<ElementId>, stack: OverlayStack) -> Self {
        Self {
            menu: Menu::new(id, stack),
            trigger: None,
            value: None,
            default_value: None,
            placeholder: None,
            on_change: None,
            size: ControlSize::Default,
            invalid: false,
        }
    }
    pub fn style(mut self, style: MenuStyle) -> Self {
        self.menu.style = style;
        self
    }
    pub fn theme(mut self, theme: Theme) -> Self {
        self.menu.theme = theme;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.menu.disabled = disabled;
        self
    }
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.menu.focus = Some(focus.clone());
        self
    }
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
    pub fn placeholder(mut self, label: impl Into<SharedString>) -> Self {
        self.placeholder = Some(label.into());
        self
    }
    /// Replace the entire field, including its arrow. Supply non-interactive
    /// content reflecting the current value. Select owns focus and activation.
    pub fn trigger(self, element: impl IntoElement) -> Self {
        let child = element.into_any_element();
        self.trigger_with(move |_| child)
    }
    /// Build custom content each render with the current expanded state.
    pub fn trigger_with<E: IntoElement>(
        mut self,
        render: impl FnOnce(bool) -> E + 'static,
    ) -> Self {
        self.trigger = Some(Box::new(move |open| render(open).into_any_element()));
        self
    }
    /// Name the control separately from its selected value.
    pub fn aria_label(mut self, name: impl Into<SharedString>) -> Self {
        self.menu.aria_label = Some(name.into());
        self
    }
    pub fn observe_bounds(mut self, observer: &BoundsObserver) -> Self {
        self.menu.observer = Some(observer.clone());
        self
    }
    /// Insert a heading skipped by keyboard navigation and typeahead.
    pub fn group_label(mut self, label: impl Into<SharedString>) -> Self {
        self.menu.entries.push(Entry {
            row: MenuRow::new(label),
            action: Action::Label,
        });
        self
    }
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }
    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.default_value = Some(value.into());
        self
    }
    pub fn option(self, value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        self.option_row(value, MenuRow::new(label))
    }
    pub fn disabled_option(
        self,
        value: impl Into<SharedString>,
        label: impl Into<SharedString>,
    ) -> Self {
        self.option_row(value, MenuRow::new(label).disabled(true))
    }
    pub fn option_row(mut self, value: impl Into<SharedString>, row: MenuRow) -> Self {
        self.menu.entries.push(Entry {
            row,
            action: Action::Pick(value.into()),
        });
        self
    }
    pub fn on_change(
        mut self,
        change: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Box::new(change));
        self
    }
}

#[derive(Default)]
struct Navigation {
    active: Option<usize>,
    query: String,
    typed: Option<Instant>,
}

impl Navigation {
    fn step(&mut self, entries: &[Entry], backwards: bool) {
        self.query.clear();
        let n = entries.len();
        self.active = self.active.filter(|&i| i < n);
        let start = self
            .active
            .map_or(0, |i| if backwards { n - i } else { i + 1 });
        self.active = (start..start + n)
            .map(|i| if backwards { n - 1 - i % n } else { i % n })
            .find(|&i| entries[i].enabled());
    }

    fn search(&mut self, entries: &[Entry], text: &str, now: Instant) {
        if self
            .typed
            .is_none_or(|last| now.duration_since(last) >= Duration::from_secs(1))
        {
            self.query.clear();
        }
        self.typed = Some(now);
        let text = text.to_lowercase();
        // Repeated single letters cycle, a longer prefix includes the current row.
        if self.query == text {
            self.query.clear();
        }
        let start = self
            .active
            .map_or(0, |i| i + usize::from(self.query.is_empty()));
        self.query.push_str(&text);
        let n = entries.len();
        if let Some(i) = (start..start + n).map(|i| i % n).find(|&i| {
            entries[i].enabled() && entries[i].row.label.to_lowercase().starts_with(&self.query)
        }) {
            self.active = Some(i);
        }
    }
}

struct TriggerState {
    focus: FocusHandle,
    anchor: Bounds<Pixels>,
    value: Option<SharedString>,
    popup_focus: Option<FocusHandle>,
    // The rendered trigger owns this configuration. A weak link avoids a
    // cycle and revokes commands when the trigger leaves the tree.
    current: std::rc::Weak<Trigger>,
}

struct Trigger {
    menu: Menu,
    state: Entity<TriggerState>,
    focus: FocusHandle,
    selected: Option<SharedString>,
    controlled: bool,
    change: Option<Change>,
    select: bool,
}

impl Trigger {
    fn new(
        menu: Menu,
        default_value: Option<SharedString>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let state =
            window.use_keyed_state((menu.id.clone(), "trigger"), cx, |_, cx| TriggerState {
                focus: cx.focus_handle().tab_stop(true),
                anchor: Bounds::default(),
                value: default_value,
                popup_focus: None,
                current: Default::default(),
            });
        let focus = menu
            .focus
            .clone()
            .map(|focus| focus.tab_stop(!menu.disabled))
            .unwrap_or_else(|| state.read(cx).focus.clone());
        Self {
            menu,
            state,
            focus,
            selected: None,
            controlled: false,
            change: None,
            select: false,
        }
    }

    fn expanded(&self, window: &Window, cx: &App) -> bool {
        self.state
            .read(cx)
            .popup_focus
            .as_ref()
            .is_some_and(|focus| focus.is_focused(window))
    }

    fn custom(
        self: Rc<Self>,
        child: AnyElement,
        label: SharedString,
        window: &Window,
        cx: &mut App,
    ) -> AnyElement {
        let menu = &self.menu;
        let id = if menu.disabled {
            (menu.id.clone(), "disabled").into()
        } else {
            menu.id.clone()
        };
        let t = menu.theme;
        let click = self.clone();
        let button = div()
            .id(id)
            .flex()
            .role(if self.select {
                Role::ComboBox
            } else {
                Role::Button
            })
            .aria_label(menu.aria_label.clone().unwrap_or_else(|| label.clone()))
            .aria_expanded(self.expanded(window, cx))
            .when(self.select, |el| el.w_full().aria_value(label))
            .when(menu.disabled, |el| el.opacity(0.5).cursor_not_allowed())
            .when(!menu.disabled, |el| {
                el.tab_index(0)
                    .track_focus(&self.focus)
                    .cursor_pointer()
                    .when(menu.style.trigger_outline_radius.is_none(), |el| {
                        el.focus_visible(move |s| s.shadow(vec![t.focus_ring(false)]))
                    })
                    .when_some(menu.style.trigger_outline_radius, |el, radius| {
                        el.when(
                            self.focus.is_focused(window) && window.last_input_was_keyboard(),
                            |el| {
                                el.child(
                                    div()
                                        .absolute()
                                        .inset(px(-4.))
                                        .rounded(radius.max(px(0.)) + px(4.))
                                        .border_2()
                                        .border_color(t.foreground),
                                )
                            },
                        )
                    })
                    .on_click(move |event, w, cx| {
                        click.open(false, !matches!(event, ClickEvent::Keyboard(_)), w, cx)
                    })
            })
            .child(if self.select {
                measured(child, menu.observer.as_ref(), Part::SelectValue)
            } else {
                child
            });
        self.wrap(button, cx)
    }

    fn wrap(self: Rc<Self>, child: impl IntoElement, cx: &mut App) -> AnyElement {
        self.state
            .update(cx, |s, _| s.current = Rc::downgrade(&self));
        let state = self.state.clone();
        div()
            .flex()
            .when(self.select, |el| el.w_full())
            .on_children_prepainted(move |bounds, window, cx| {
                state.update(cx, |s, _| {
                    if s.anchor != bounds[0] {
                        s.anchor = bounds[0];
                        if s.popup_focus.as_ref().is_some_and(|f| f.is_focused(window)) {
                            window.request_animation_frame();
                        }
                    }
                });
            })
            .on_key_down(move |event, window, cx| {
                let stroke = &event.keystroke;
                if !stroke.modifiers.modified() && matches!(stroke.key.as_str(), "down" | "up") {
                    cx.stop_propagation();
                    window.prevent_default();
                    self.open(stroke.key == "up", false, window, cx);
                }
            })
            .child(child)
            .into_any_element()
    }

    fn open(self: &Rc<Self>, backwards: bool, pointer: bool, window: &mut Window, cx: &mut App) {
        if self.menu.disabled
            || self
                .menu
                .entries
                .iter()
                .all(|e| matches!(e.action, Action::Label))
        {
            return;
        }
        let mut nav = Navigation {
            active: self
                .menu
                .entries
                .iter()
                .position(|item| item.enabled() && item.matches(self.selected.as_ref())),
            ..Default::default()
        };
        if nav.active.is_none() {
            nav.step(&self.menu.entries, backwards);
        }
        let scroll = ScrollHandle::new();
        if let Some(i) = nav.active {
            scroll.scroll_to_item(i);
        }
        if pointer && self.menu.style.defer_pointer_highlight {
            nav.active = None;
        }
        let popup = Rc::new(Popup {
            state: self.state.clone(),
            nav: cx.new(|_| nav),
            scroll,
        });
        let keys = popup.clone();
        self.menu.stack.push(
            self.focus.clone(),
            LayerKind::Menu,
            move |event, window, cx| keys.key(event, window, cx),
            move |_, transition, window, cx| popup.render(transition, window, cx),
            window,
            cx,
        );
        // The host focuses the new layer synchronously, before the next
        // trigger render. Keep the active field halo while focus is there.
        self.state.update(cx, |s, cx| {
            s.popup_focus = window
                .focused(cx)
                .filter(|handle| self.menu.stack.is_top(handle, cx));
            cx.notify();
        });
    }
}

impl RenderOnce for DropdownMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let trigger = Rc::new(Trigger::new(self.menu, None, window, cx));
        let label = self.label.unwrap_or_else(|| crate::LabelKey::Menu.text(cx));
        if let Some(child) = self.trigger {
            return trigger.custom(child, label, window, cx);
        }
        let icon = matches!(
            self.size,
            ButtonSize::Icon | ButtonSize::IconLg | ButtonSize::IconSm | ButtonSize::IconXs
        );
        let click = trigger.clone();
        let button = Button::new(trigger.menu.id.clone())
            .theme(trigger.menu.theme)
            .variant(self.variant)
            .size(self.size)
            .label(label)
            .when_some(trigger.menu.aria_label.clone(), |el, name| {
                el.aria_label(name)
            })
            .disabled(trigger.menu.disabled)
            .track_focus(&trigger.focus)
            .when(!icon, |el| {
                el.child(if trigger.expanded(window, cx) {
                    "▴"
                } else {
                    "▾"
                })
            })
            .on_click(move |event, window, cx| {
                click.open(false, !matches!(event, ClickEvent::Keyboard(_)), window, cx)
            });
        trigger.wrap(button, cx)
    }
}

impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut field = Trigger::new(self.menu, self.default_value, window, cx);
        field.select = true;
        field.controlled = self.value.is_some();
        field.selected = self.value.or_else(|| field.state.read(cx).value.clone());
        field.change = self.on_change;
        let trigger = Rc::new(field);
        let t = trigger.menu.theme;
        let selected = trigger
            .menu
            .entries
            .iter()
            .find(|item| item.matches(trigger.selected.as_ref()));
        let label = selected.map_or_else(
            || {
                self.placeholder
                    .unwrap_or_else(|| crate::LabelKey::Select.text(cx))
            },
            |item| item.row.label.clone(),
        );
        let expanded = trigger.expanded(window, cx);
        if let Some(render) = self.trigger {
            return trigger.custom(render(expanded), label, window, cx);
        }
        let active = expanded || trigger.focus.is_focused(window);
        let tint = if active { t.primary } else { t.destructive };
        let click = trigger.clone();
        let id = if trigger.menu.disabled {
            (trigger.menu.id.clone(), "disabled").into()
        } else {
            trigger.menu.id.clone()
        };
        let display = label.clone();
        let button = div()
            .id(id)
            .on_prepaint(move |rect, w, cx| {
                super::preview::record(cx, w, rect, super::preview::Kind::Select, || display)
            })
            .role(Role::ComboBox)
            .aria_label(label.clone())
            .when_some(trigger.menu.aria_label.clone(), |el, name| {
                el.aria_label(name).aria_value(label.clone())
            })
            .aria_expanded(expanded)
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .h(px(if self.size == ControlSize::Sm {
                36.
            } else {
                44.
            }))
            .px(px(if self.size == ControlSize::Sm {
                10.
            } else {
                12.
            }))
            .text_size(px(if self.size == ControlSize::Sm {
                14.
            } else {
                15.
            }))
            .text_color(if selected.is_some() {
                t.foreground
            } else {
                t.muted_foreground
            })
            .font(theme::sans())
            .rounded_full()
            .bg(t.card)
            .border_1()
            .border_color(t.border)
            .child(measured(
                div().truncate().child(label),
                trigger.menu.observer.as_ref(),
                Part::SelectValue,
            ))
            .child(if expanded { "▴" } else { "▾" })
            .when(trigger.menu.disabled, |el| {
                el.bg(t.muted).opacity(0.8).cursor_not_allowed()
            })
            .when(!trigger.menu.disabled, |el| {
                el.when(active || self.invalid, |el| {
                    el.border_color(tint).shadow(vec![
                        BoxShadow::new(px(0.), px(0.), tint.opacity(0.1)).spread_radius(px(4.)),
                    ])
                })
                .tab_index(0)
                .track_focus(&trigger.focus)
                .cursor_pointer()
                .on_click(move |event, window, cx| {
                    click.open(false, !matches!(event, ClickEvent::Keyboard(_)), window, cx)
                })
            });
        trigger.wrap(button, cx)
    }
}

struct Popup {
    state: Entity<TriggerState>,
    nav: Entity<Navigation>,
    scroll: ScrollHandle,
}

impl Popup {
    fn activate(&self, i: usize, window: &mut Window, cx: &mut App) {
        let state = self.state.read(cx);
        let Some(trigger) = state.current.upgrade() else {
            return;
        };
        let Some(entry) = trigger.menu.entries.get(i) else {
            return;
        };
        if trigger.menu.disabled
            || !entry.enabled()
            || !trigger.focus.is_rendered(window)
            || !state
                .popup_focus
                .as_ref()
                .is_some_and(|f| trigger.menu.stack.is_top(f, cx))
        {
            return;
        }
        let anchor = state.anchor;
        trigger.menu.stack.close(window, cx);
        match &entry.action {
            Action::Run(run) | Action::Checkbox(_, run) | Action::Radio(false, run) => {
                at_trigger(anchor, window, cx, run)
            }
            Action::Pick(value) if !entry.matches(trigger.selected.as_ref()) => {
                if !trigger.controlled {
                    trigger.state.update(cx, |s, cx| {
                        s.value = Some(value.clone());
                        cx.notify();
                    });
                }
                if let Some(change) = &trigger.change {
                    at_trigger(anchor, window, cx, |w, cx| change(value.clone(), w, cx));
                }
            }
            Action::Pick(_) | Action::Label | Action::Radio(true, _) => {}
        }
    }

    fn key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let stroke = &event.keystroke;
        let mods = stroke.modifiers;
        if mods.control || mods.platform || mods.alt {
            return;
        }
        let key = stroke.key.as_str();
        let Some(trigger) = self.state.read(cx).current.upgrade() else {
            return;
        };
        let entries = &trigger.menu.entries;
        match key {
            "enter" | "space" => {
                if !event.is_held
                    && let Some(i) = self.nav.read(cx).active
                {
                    self.activate(i, window, cx);
                }
            }
            "tab" => {}
            "up" | "down" | "home" | "end" => self.nav.update(cx, |nav, _| {
                if matches!(key, "home" | "end") {
                    nav.active = None;
                }
                nav.step(entries, matches!(key, "up" | "end"));
            }),
            _ => {
                let text = stroke.key_char.as_deref().unwrap_or(key);
                if text.chars().count() != 1 || text.chars().any(char::is_control) {
                    return;
                }
                self.nav
                    .update(cx, |nav, _| nav.search(entries, text, Instant::now()));
            }
        }
        cx.stop_propagation();
        window.prevent_default();
        if let Some(i) = self.nav.read(cx).active {
            self.scroll.scroll_to_item(i);
        }
        window.refresh();
    }

    fn render(
        self: &Rc<Self>,
        transition: &Transition,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let Some(trigger) = self.state.read(cx).current.upgrade() else {
            return div().into_any_element();
        };
        let menu = &trigger.menu;
        self.nav.update(cx, |nav, _| {
            if nav
                .active
                .is_some_and(|i| menu.entries.get(i).is_none_or(|e| !e.enabled()))
            {
                nav.active = None;
                nav.query.clear();
            }
        });
        let select = trigger.select;
        let t = menu.theme;
        let anchor = trigger.state.read(cx).anchor;
        let style = &menu.style;
        let viewport = window.viewport_size();
        let margin = style
            .edge_margin
            .unwrap_or(px(8.))
            .clamp(px(0.), viewport.width / 2.);
        let available = viewport.width - margin * 2.;
        let max = style
            .max_width
            .unwrap_or(available)
            .clamp(px(0.), available);
        let min = anchor
            .size
            .width
            .max(style.min_width.unwrap_or(px(180.)))
            .min(max);
        let max = if select { min } else { max };
        let align_end = style.align_end;
        let offset = style.anchor_offset;
        let overlay = style.overlay_border;
        let mut target = anchor;
        target.origin.y -= offset.y;
        target.size.height += offset.y * 2.;
        let height = menu
            .entries
            .iter()
            .fold(px(if overlay { 8. } else { 10. }), |h, e| {
                h + e.height(style)
            });
        let bounds = place_popup(target, size(min, height), viewport);
        let active = self.nav.read(cx).active;
        let p = transition.progress(window, cx);
        let origin = move |width: Pixels, amount: f32| {
            let left = if align_end {
                anchor.right() - width
            } else {
                anchor.left()
            };
            let x = (left + offset.x).clamp(margin, (viewport.width - margin - width).max(margin));
            let dx = (anchor.center().x - x - width / 2.) * 0.1;
            let dy = if bounds.top() >= anchor.bottom() {
                px(-12.)
            } else {
                px(12.)
            };
            point(x + dx * (1. - amount), bounds.top() + dy * (1. - amount))
        };
        let font = style.font_family.clone();
        let text_size = style.text_size.unwrap_or(px(14.));
        let text_weight = style.text_weight;
        let line_height = style.line_height;
        let paint_panel = move |el: gpui::Div, shadows: &Option<Vec<BoxShadow>>| {
            let panel = el.border_1().border_color(t.border).bg(t.popover);
            match shadows {
                Some(shadows) => panel.shadow(shadows.clone()),
                None => panel.shadow_lg(),
            }
        };
        let shadows = style.shadows.clone();
        let surface = move |amount: f32| {
            div()
                .relative()
                .min_w(min)
                .max_w(max)
                .h(bounds.size.height)
                .opacity(amount)
                .flex()
                .flex_col()
                .rounded(px(theme::RADIUS_LG))
                .when(!overlay, |el| paint_panel(el.p(px(4.)), &shadows))
                .text_color(t.popover_foreground)
                .font(theme::sans())
                .when_some(font.clone(), |el, name| el.font_family(name))
                .text_size(text_size)
                .when_some(text_weight, |el, weight| el.font_weight(weight))
                .when_some(line_height, |el, height| el.line_height(height))
        };
        let shadows = style.shadows.clone();
        let skin = move || {
            div().absolute().inset_0().child(paint_panel(
                div().absolute().inset_0().rounded(px(theme::RADIUS_LG)),
                &shadows,
            ))
        };
        // Exit frames have no commands, live entries or trigger references.
        struct RowPreview {
            leading: Option<Rc<dyn Fn(bool) -> AnyElement>>,
            label: SharedString,
            secondary: Option<SharedString>,
            height: Pixels,
            disabled: bool,
            selected: bool,
            role: Role,
        }
        let labels: Vec<_> = menu
            .entries
            .iter()
            .map(|e| RowPreview {
                leading: if style.keep_leading {
                    e.row.leading.clone()
                } else {
                    None
                },
                label: e.row.label.clone(),
                secondary: e.row.secondary.clone(),
                height: e.height(style),
                disabled: e.row.disabled,
                selected: e.matches(trigger.selected.as_ref()),
                role: e.role(),
            })
            .collect();

        let secondary_size = style.secondary_size.unwrap_or(px(12.));
        let heading_color = style.heading_color;
        let heading_line = style.heading_line_height;
        let indicator_size = style.indicator_size;
        let indicator_color = style.indicator_color;
        let row = move |i: usize,
                        data: &RowPreview,
                        leading: Option<AnyElement>,
                        observer: Option<&BoundsObserver>| {
            let check = matches!(data.role, Role::MenuItemRadio | Role::MenuItemCheckBox);
            let rich = leading.is_some() || data.secondary.is_some() || check;
            let custom_check =
                select && indicator_size.is_some() && data.role == Role::ListBoxOption;
            let mark = || {
                let radio = data.role == Role::MenuItemRadio;
                let color = indicator_color.unwrap_or(if active == Some(i) {
                    t.accent_foreground
                } else {
                    t.popover_foreground
                });
                let glyph = if let Some(side) = indicator_size {
                    if radio {
                        div().size(side).rounded_full().bg(color).into_any_element()
                    } else {
                        canvas(
                            |_, _, _| (),
                            move |b, _, w, _| {
                                let at = |x: f32, y: f32| {
                                    b.origin + point(side * (x / 24.), side * (y / 24.))
                                };
                                let mut path = gpui::PathBuilder::stroke(side / 12.);
                                path.move_to(at(4., 12.));
                                path.line_to(at(9., 17.));
                                path.line_to(at(20., 6.));
                                if let Ok(path) = path.build() {
                                    w.paint_path(path, color);
                                }
                            },
                        )
                        .size(side)
                        .into_any_element()
                    }
                } else {
                    div()
                        .when_some(indicator_color, |el, color| el.text_color(color))
                        .child(if radio { "●" } else { "✓" })
                        .into_any_element()
                };
                measured(glyph, observer, Part::MenuIndicator(i))
            };
            let value = div()
                .flex()
                .items_center()
                .min_w_0()
                .gap(px(8.))
                .children(leading)
                .child(div().truncate().child(data.label.clone()))
                .when_some(data.secondary.clone(), |el, detail| {
                    el.child(measured(
                        div()
                            .truncate()
                            .text_size(secondary_size)
                            .text_color(t.muted_foreground)
                            .child(detail),
                        observer,
                        Part::MenuSecondary(i),
                    ))
                });
            div()
                .relative()
                .flex()
                .items_center()
                .when(!rich, |el| el.justify_between())
                .when(rich, |el| el.gap(px(8.)))
                .flex_none()
                .h(data.height)
                .px(px(8.))
                .when(data.role != Role::Label || !overlay, |el| {
                    el.rounded(px(theme::RADIUS_MD))
                })
                .when(active == Some(i), |el| {
                    el.bg(t.accent).text_color(t.accent_foreground)
                })
                .when(data.disabled, |el| el.opacity(0.5))
                .when(data.role == Role::Label, |el| {
                    el.text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .when_some(heading_color, |el, c| el.text_color(c))
                        .when_some(heading_line, |el, h| el.line_height(h))
                })
                .when(check, |el| {
                    el.child(
                        div()
                            .w(indicator_size.unwrap_or_default().max(px(16.)))
                            .flex_none()
                            .when(indicator_size.is_some(), |d| {
                                d.flex().items_center().justify_center()
                            })
                            .when(data.selected, |d| d.child(mark())),
                    )
                })
                .when(custom_check, |el| {
                    el.pr(px(16.) + indicator_size.unwrap())
                        .when(data.selected, |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .right(px(8.))
                                    .top_0()
                                    .bottom_0()
                                    .flex()
                                    .items_center()
                                    .child(mark()),
                            )
                        })
                })
                .child(measured(value, observer, Part::MenuValue(i)))
                .when(data.selected && !check && !custom_check, |el| {
                    el.when(rich, |el| el.child(div().flex_1())).child(mark())
                })
        };
        let rows = menu
            .entries
            .iter()
            .zip(&labels)
            .enumerate()
            .map(|(i, (entry, data))| {
                let click = self.clone();
                let hover = self.nav.clone();
                let element = row(
                    i,
                    data,
                    entry.row.leading.as_ref().map(|make| make(false)),
                    menu.observer.as_ref(),
                )
                .id(i)
                .role(data.role)
                .aria_label(data.label.clone())
                .when_some(data.secondary.clone(), |el, text| el.aria_description(text))
                .when(data.role == Role::ListBoxOption, |el| {
                    el.aria_selected(data.selected)
                })
                .when(
                    matches!(data.role, Role::MenuItemRadio | Role::MenuItemCheckBox),
                    |el| el.aria_toggled(data.selected.into()),
                )
                .when(active == Some(i), |el| el.aria_active_descendant())
                .when(entry.enabled(), |el| {
                    el.on_mouse_move(move |_, window, cx| {
                        if hover.read(cx).active != Some(i) {
                            hover.update(cx, |nav, _| nav.active = Some(i));
                            window.refresh();
                        }
                    })
                    .on_click(move |_, window, cx| click.activate(i, window, cx))
                });
                let part = match data.role {
                    Role::Label => Part::MenuLabel(i),
                    Role::ListBoxOption => Part::SelectItem(i),
                    _ => Part::MenuItem(i),
                };
                let item = measured(element, menu.observer.as_ref(), part);
                if active == Some(i) {
                    measured(item, menu.observer.as_ref(), Part::MenuHighlight(i))
                } else {
                    item
                }
            });
        let popup = surface(p).occlude();
        let role = if select { Role::ListBox } else { Role::Menu };
        let id = (menu.id.clone(), "popup");
        let mut popup = if overlay {
            let group = div()
                .flex()
                .flex_col()
                .min_h_0()
                .id(id)
                .role(role)
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .children(rows);
            let rows = if labels.iter().all(|e| e.role == Role::MenuItemRadio) {
                measured(group, menu.observer.as_ref(), Part::MenuRadioGroup)
            } else {
                group.into_any_element()
            };
            popup
                .child(measured(skin(), menu.observer.as_ref(), Part::MenuSkin))
                .child(measured(
                    div().flex().flex_col().min_h_0().p(px(4.)).child(rows),
                    menu.observer.as_ref(),
                    Part::MenuPanel,
                ))
                .into_any_element()
        } else {
            popup
                .id(id)
                .role(role)
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .children(rows)
                .into_any_element()
        };
        popup = measured(
            popup,
            menu.observer.as_ref(),
            if select {
                Part::SelectSurface
            } else {
                Part::MenuSurface
            },
        );
        // Lay out the real rows once at max-content width, including arbitrary
        // leading elements. Constrain before placing so edge clamping uses the
        // final width. Keep that width during exit without retaining callbacks.
        let width = Rc::new(std::cell::Cell::new(min));
        let measured_width = width.clone();
        let placed = canvas(
            move |_, window, cx| {
                let size = popup.layout_as_root(
                    size(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
                    window,
                    cx,
                );
                measured_width.set(size.width);
                popup.prepaint_at(origin(size.width, p), window, cx);
                popup
            },
            |_, mut popup, window, cx| popup.paint(window, cx),
        )
        .absolute()
        .inset_0();
        let scroll = self.scroll.clone();
        transition.record(move |remaining| {
            let amount = remaining * p;
            let pos = origin(width.get(), amount);
            surface(amount)
                .absolute()
                .left(pos.x)
                .top(pos.y)
                .w(width.get())
                .when(overlay, |el| el.child(skin()).p(px(4.)))
                .overflow_hidden()
                .child(
                    div()
                        .flex_none()
                        .relative()
                        .top(scroll.offset().y)
                        .children(labels.iter().enumerate().map(|(i, data)| {
                            row(i, data, data.leading.as_ref().map(|make| make(true)), None)
                        })),
                )
                .into_any_element()
        });
        let stack = menu.stack.clone();
        div()
            .absolute()
            .inset_0()
            .occlude()
            .child(div().absolute().inset_0().on_mouse_down(
                MouseButton::Left,
                move |_, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    stack.close(window, cx);
                },
            ))
            .child(placed)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "linux")]
    use crate::window_tests::{draw, key, run};

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requires a Linux display"]
    fn dropdown_defaults_and_grouped_radio_navigation() {
        let focus = Rc::new(std::cell::OnceCell::new());
        let read_focus = focus.clone();
        let changed = Rc::new(std::cell::Cell::new(false));
        let read_changed = changed.clone();
        run(
            move |w, cx| {
                let (host, stack) = crate::OverlayHost::new(w, cx);
                let menu = DropdownMenu::new("commands", stack.clone()).item("Save", |_, _| {});
                assert_eq!(menu.variant, ButtonVariant::Outline);
                assert_eq!(menu.size, ButtonSize::Default);
                assert!(menu.trigger.is_none() && menu.menu.aria_label.is_none());
                assert!(menu.menu.observer.is_none());
                let entries = menu
                    .group_label("Display")
                    .radio_item(MenuRow::new("Detail").secondary("Full"), true, |_, _| {})
                    .radio_item(MenuRow::new("Basic").disabled(true), false, |_, _| {})
                    .checkbox_item(MenuRow::new("Show bars"), true, |_, _| {})
                    .menu
                    .entries;
                assert!(!entries[0].matches(None));
                assert!(entries[2].matches(None));
                assert!(entries[4].matches(None));
                let mut nav = Navigation::default();
                nav.search(&entries, "d", Instant::now());
                assert_eq!(nav.active, Some(2));
                nav.step(&entries, false);
                assert_eq!(nav.active, Some(4));
                nav.step(&entries, false);
                nav.step(&entries, false);
                assert_eq!(nav.active, Some(2));
                let handle = focus
                    .get_or_init(|| cx.focus_handle().tab_stop(true))
                    .clone();
                Box::new(move |_, _| {
                    let changed = changed.clone();
                    div()
                        .size_full()
                        .child(
                            DropdownMenu::new("view", stack.clone())
                                .track_focus(&handle)
                                .trigger(div().child("View"))
                                .aria_label("Choose view")
                                .group_label("Display")
                                .radio_item(MenuRow::new("Basic"), false, move |_, _| {
                                    changed.set(true)
                                })
                                .radio_item(MenuRow::new("Detail"), true, |_, _| {
                                    panic!("already selected")
                                }),
                        )
                        .child(host.clone())
                        .into_any_element()
                })
            },
            move |w, cx| {
                let handle = read_focus.get().unwrap();
                handle.focus(w, cx);
                key(w, cx, "down");
                draw(w, cx);
                key(w, cx, "enter");
                draw(w, cx);
                assert!(handle.is_focused(w));
                assert!(!read_changed.get());
                key(w, cx, "down");
                draw(w, cx);
                key(w, cx, "up");
                key(w, cx, "enter");
                draw(w, cx);
                assert!(read_changed.get());
                assert!(handle.is_focused(w));
            },
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requires a Linux display"]
    fn select_defaults_and_custom_trigger_keyboard_selection() {
        let focus = Rc::new(std::cell::OnceCell::new());
        let selected = Rc::new(std::cell::RefCell::new(None));
        let read_focus = focus.clone();
        let read_selection = selected.clone();
        let expanded = Rc::new(std::cell::Cell::new(false));
        let read_expanded = expanded.clone();
        let pictures = Rc::new(std::cell::Cell::new(0));
        let read_pictures = pictures.clone();
        let bounds = Rc::new(std::cell::RefCell::new(std::collections::HashMap::new()));
        let measured = bounds.clone();
        let observer = BoundsObserver::new(move |part, rect| {
            measured.borrow_mut().insert(part, rect);
        });
        run(
            move |w, cx| {
                let (host, stack) = crate::OverlayHost::new(w, cx);
                let select = Select::new("choice", stack.clone()).option("a", "A");
                assert_eq!(select.size, ControlSize::Default);
                assert!(!select.menu.style.keep_leading);
                assert!(select.menu.style.trigger_outline_radius.is_none());
                assert!(!select.invalid && !select.menu.disabled);
                assert!(select.trigger.is_none() && select.menu.aria_label.is_none());
                assert!(select.menu.observer.is_none());
                assert!(select.value.is_none() && select.default_value.is_none());
                let handle = focus
                    .get_or_init(|| cx.focus_handle().tab_stop(true))
                    .clone();
                Box::new(move |_, _| {
                    let result = selected.clone();
                    let expanded = expanded.clone();
                    let pictures = pictures.clone();
                    div()
                        .size_full()
                        .child(
                            Select::new("choice", stack.clone())
                                .track_focus(&handle)
                                .observe_bounds(&observer)
                                .aria_label("Language")
                                .style(MenuStyle {
                                    keep_leading: true,
                                    trigger_outline_radius: Some(px(20.)),
                                    ..Default::default()
                                })
                                .trigger_with(move |open| {
                                    expanded.set(open);
                                    div().child("Choose")
                                })
                                .group_label("Languages")
                                .option_row(
                                    "ko",
                                    MenuRow::new("한국어").leading_with(move |closing| {
                                        if closing {
                                            pictures.set(pictures.get() + 1);
                                        }
                                        "K"
                                    }),
                                )
                                .on_change(move |value, _, _| *result.borrow_mut() = Some(value)),
                        )
                        .child(host.clone())
                        .into_any_element()
                })
            },
            move |w, cx| {
                let handle = read_focus.get().unwrap();
                handle.focus(w, cx);
                key(w, cx, "enter");
                draw(w, cx);
                {
                    assert!(read_expanded.get());
                    let parts = bounds.borrow();
                    assert!(parts[&Part::SelectValue].size.width > px(0.));
                    assert_eq!(parts[&Part::SelectSurface].size.height, px(74.));
                    assert_eq!(parts[&Part::MenuLabel(0)].size.height, px(28.));
                    assert_eq!(parts[&Part::SelectItem(1)].size.height, px(36.));
                }
                let before = read_pictures.get();
                assert_eq!(before, 0);
                cx.set_reduce_motion(false);
                key(w, cx, "enter");
                draw(w, cx);
                assert!(!read_expanded.get());
                assert!(read_pictures.get() > before);
                let closing = read_pictures.get();
                cx.set_reduce_motion(true);
                draw(w, cx);
                assert_eq!(read_pictures.get(), closing);
                assert_eq!(read_selection.borrow().as_deref(), Some("ko"));
                assert!(handle.is_focused(w));
            },
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requires a Linux display"]
    fn dropdown_fits_the_widest_complete_row() {
        let width = Rc::new(std::cell::Cell::new(px(0.)));
        let read = width.clone();
        let observer = BoundsObserver::new(move |part, bounds| {
            if part == Part::MenuSurface {
                width.set(bounds.size.width);
            }
        });
        let focus = Rc::new(std::cell::OnceCell::new());
        let handle = focus.clone();
        run(
            move |w, cx| {
                let (host, stack) = crate::OverlayHost::new(w, cx);
                let focus = focus
                    .get_or_init(|| cx.focus_handle().tab_stop(true))
                    .clone();
                Box::new(move |_, _| {
                    div()
                        .size_full()
                        .flex()
                        .child(
                            DropdownMenu::new("files", stack.clone())
                                .track_focus(&focus)
                                .observe_bounds(&observer)
                                .item("New", |_, _| {})
                                .radio_item(
                                    MenuRow::new("Document")
                                        .leading(|| div().size(px(48.)))
                                        .secondary("Recently modified"),
                                    true,
                                    |_, _| {},
                                ),
                        )
                        .child(host.clone())
                        .into_any_element()
                })
            },
            move |w, cx| {
                handle.get().unwrap().focus(w, cx);
                key(w, cx, "down");
                draw(w, cx);
                let width = |text: &'static str, size| {
                    let style = gpui::TextStyle {
                        font_family: theme::sans().family,
                        ..Default::default()
                    };
                    w.text_system()
                        .shape_line(text.into(), px(size), &[style.to_run(text.len())], None)
                        .width
                };
                // Border + padding, row insets, indicator, leading and three gaps.
                let expected = px(10. + 16. + 16. + 48. + 24.)
                    + width("Document", 14.)
                    + width("Recently modified", 12.);
                assert!(
                    (read.get() - expected).abs() <= px(2.),
                    "actual {:?}, expected {:?}",
                    read.get(),
                    expected
                );
            },
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requires a Linux display"]
    fn pointer_open_defers_highlighting_but_keys_choose_a_row() {
        use gpui::{MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput};
        let parts = Rc::new(std::cell::RefCell::new(std::collections::HashMap::new()));
        let measured = parts.clone();
        let observer = BoundsObserver::new(move |part, bounds| {
            measured.borrow_mut().insert(part, bounds);
        });
        run(
            move |w, cx| {
                cx.set_reduce_motion(true);
                let (host, stack) = crate::OverlayHost::new(w, cx);
                Box::new(move |_, _| {
                    div()
                        .size_full()
                        .flex()
                        .items_start()
                        .child(
                            DropdownMenu::new("commands", stack.clone())
                                .style(MenuStyle {
                                    min_width: Some(px(120.)),
                                    max_width: Some(px(160.)),
                                    row_height: Some(px(40.)),
                                    indicator_size: Some(px(10.)),
                                    overlay_border: true,
                                    anchor_offset: point(px(20.), px(6.)),
                                    defer_pointer_highlight: true,
                                    ..Default::default()
                                })
                                .trigger(div().size(px(40.)))
                                .aria_label("View")
                                .observe_bounds(&observer)
                                .radio_item(MenuRow::new("List"), false, |_, _| {})
                                .radio_item(
                                    MenuRow::new("Detailed view with metadata"),
                                    true,
                                    |_, _| {},
                                ),
                        )
                        .child(host.clone())
                        .into_any_element()
                })
            },
            move |w, cx| {
                let position = point(px(10.), px(10.));
                w.dispatch_event(
                    PlatformInput::MouseMove(MouseMoveEvent {
                        position,
                        ..Default::default()
                    }),
                    cx,
                );
                w.dispatch_event(
                    PlatformInput::MouseDown(MouseDownEvent {
                        position,
                        button: MouseButton::Left,
                        click_count: 1,
                        ..Default::default()
                    }),
                    cx,
                );
                w.dispatch_event(
                    PlatformInput::MouseUp(MouseUpEvent {
                        position,
                        button: MouseButton::Left,
                        click_count: 1,
                        ..Default::default()
                    }),
                    cx,
                );
                draw(w, cx);
                {
                    let rows = parts.borrow();
                    let popup = rows[&Part::MenuSurface];
                    assert_eq!(popup.origin, point(px(20.), px(50.)));
                    assert_eq!(popup.size, size(px(160.), px(88.)));
                    assert_eq!(rows[&Part::MenuIndicator(1)].size.width, px(10.));
                    assert!(
                        !rows
                            .keys()
                            .any(|part| matches!(part, Part::MenuHighlight(_)))
                    );
                }
                key(w, cx, "down");
                draw(w, cx);
                assert!(parts.borrow().contains_key(&Part::MenuHighlight(0)));
                key(w, cx, "escape");
                draw(w, cx);
                parts.borrow_mut().clear();
                key(w, cx, "enter");
                draw(w, cx);
                assert!(parts.borrow().contains_key(&Part::MenuHighlight(1)));
                let position = parts.borrow()[&Part::MenuItem(0)].center();
                parts.borrow_mut().clear();
                w.dispatch_event(
                    PlatformInput::MouseMove(MouseMoveEvent {
                        position,
                        ..Default::default()
                    }),
                    cx,
                );
                draw(w, cx);
                assert!(parts.borrow().contains_key(&Part::MenuHighlight(0)));
            },
        );
    }

    fn options() -> [Entry; 4] {
        ["Banana", "Blackberry", "Blueberry", "한국어"].map(|label| Entry {
            row: MenuRow::new(label).disabled(label == "Blackberry"),
            action: Action::Pick(label.into()),
        })
    }

    #[test]
    fn arrows_wrap_and_skip_unavailable_rows() {
        let entries = options();
        let mut nav = Navigation::default();
        for (backwards, expected) in [(true, 3), (false, 0), (false, 2), (true, 0)] {
            nav.step(&entries, backwards);
            assert_eq!(nav.active, Some(expected));
        }
        let mut disabled = Navigation::default();
        disabled.step(&entries[1..2], true);
        assert_eq!(disabled.active, None);
        disabled.step(&[], false);
        assert_eq!(disabled.active, None);
    }

    #[test]
    fn search_cycles_extends_and_times_out() {
        let entries = options();
        let mut nav = Navigation::default();
        let now = Instant::now();
        for (text, index) in [("B", 0), ("b", 2), ("b", 0), ("l", 2), ("u", 2)] {
            nav.search(&entries, text, now);
            assert_eq!(nav.active, Some(index));
        }
        nav.search(&entries, "한", now + Duration::from_secs(1));
        assert_eq!(nav.active, Some(3));
    }

    #[test]
    fn selection_identity_uses_values_and_excludes_commands() {
        let value = SharedString::from("ko");
        let mut entry = Entry {
            row: MenuRow::new("한국어"),
            action: Action::Pick(value.clone()),
        };
        assert!(entry.matches(Some(&value)));
        assert!(!entry.matches(Some(&entry.row.label)));
        entry.action = Action::Run(Box::new(|_, _| {}));
        assert!(!entry.matches(Some(&value)));
        assert!(!entry.matches(None));
    }
}
