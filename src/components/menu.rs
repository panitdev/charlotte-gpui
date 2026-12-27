//! Commands and single-value choices share navigation and positioning. The
//! overlay owns keyboard focus while a row reports the active descendant.
use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    AnyElement, App, Bounds, BoxShadow, ElementId, Entity, FocusHandle, KeyDownEvent, MouseButton,
    Pixels, Role, ScrollHandle, SharedString, Window, div, prelude::*, px, size,
};

use super::{Button, ButtonSize, ButtonVariant, ControlSize};
use crate::{
    overlay::{LayerKind, OverlayStack, Transition, at_trigger, place_popup},
    theme::{self, Theme},
};
use gpui_component::ElementExt;

type Command = Box<dyn Fn(&mut Window, &mut App)>;
type Change = Box<dyn Fn(SharedString, &mut Window, &mut App)>;

struct Entry {
    label: SharedString,
    action: Action,
    disabled: bool,
}

enum Action {
    Run(Command),
    Pick(SharedString),
}

impl Entry {
    fn matches(&self, selected: Option<&SharedString>) -> bool {
        matches!(&self.action, Action::Pick(value) if Some(value) == selected)
    }
}

struct Menu {
    id: ElementId,
    stack: OverlayStack,
    theme: Theme,
    focus: Option<FocusHandle>,
    disabled: bool,
    entries: Vec<Entry>,
}

impl Menu {
    fn new(id: impl Into<ElementId>, stack: OverlayStack) -> Self {
        Self {
            id: id.into(),
            stack,
            theme: Theme::default(),
            focus: None,
            disabled: false,
            entries: Vec::new(),
        }
    }
}

/// A button that opens a list of commands. The popup closes and restores
/// focus before the command runs, so a command can open a dialog.
#[derive(IntoElement)]
pub struct DropdownMenu {
    menu: Menu,
    label: Option<SharedString>,
    variant: ButtonVariant,
    size: ButtonSize,
}

impl DropdownMenu {
    pub fn new(id: impl Into<ElementId>, stack: OverlayStack) -> Self {
        Self {
            menu: Menu::new(id, stack),
            label: None,
            variant: ButtonVariant::Outline,
            size: ButtonSize::Default,
        }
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
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }
    pub fn item(
        mut self,
        label: impl Into<SharedString>,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.menu.entries.push(Entry {
            label: label.into(),
            action: Action::Run(Box::new(run)),
            disabled: false,
        });
        self
    }
    pub fn disabled_item(mut self, label: impl Into<SharedString>) -> Self {
        self.menu.entries.push(Entry {
            label: label.into(),
            action: Action::Run(Box::new(|_, _| {})),
            disabled: true,
        });
        self
    }
}

/// A single choice field. Without `value` the selected value persists by ID.
/// With `value`, the app should update the supplied value in `on_change`.
#[derive(IntoElement)]
pub struct Select {
    menu: Menu,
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
            value: None,
            default_value: None,
            placeholder: None,
            on_change: None,
            size: ControlSize::Default,
            invalid: false,
        }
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
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }
    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.default_value = Some(value.into());
        self
    }
    pub fn option(self, value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        self.add(value.into(), label.into(), false)
    }
    pub fn disabled_option(
        self,
        value: impl Into<SharedString>,
        label: impl Into<SharedString>,
    ) -> Self {
        self.add(value.into(), label.into(), true)
    }
    fn add(mut self, value: SharedString, label: SharedString, disabled: bool) -> Self {
        self.menu.entries.push(Entry {
            label,
            action: Action::Pick(value),
            disabled,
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
            .find(|&i| !entries[i].disabled);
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
            !entries[i].disabled && entries[i].label.to_lowercase().starts_with(&self.query)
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

    fn wrap(self: Rc<Self>, child: impl IntoElement, cx: &mut App) -> impl IntoElement {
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
                    self.open(stroke.key == "up", window, cx);
                }
            })
            .child(child)
    }

    fn open(self: &Rc<Self>, backwards: bool, window: &mut Window, cx: &mut App) {
        if self.menu.disabled || self.menu.entries.is_empty() {
            return;
        }
        let mut nav = Navigation {
            active: self
                .menu
                .entries
                .iter()
                .position(|item| !item.disabled && item.matches(self.selected.as_ref())),
            ..Default::default()
        };
        if nav.active.is_none() {
            nav.step(&self.menu.entries, backwards);
        }
        let scroll = ScrollHandle::new();
        if let Some(i) = nav.active {
            scroll.scroll_to_item(i);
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
        let icon = matches!(
            self.size,
            ButtonSize::Icon | ButtonSize::IconLg | ButtonSize::IconSm | ButtonSize::IconXs
        );
        let click = trigger.clone();
        let button = Button::new(trigger.menu.id.clone())
            .theme(trigger.menu.theme)
            .variant(self.variant)
            .size(self.size)
            .label(self.label.unwrap_or_else(|| crate::LabelKey::Menu.text(cx)))
            .disabled(trigger.menu.disabled)
            .track_focus(&trigger.focus)
            .when(!icon, |el| {
                el.child(if trigger.expanded(window, cx) {
                    "▴"
                } else {
                    "▾"
                })
            })
            .on_click(move |_, window, cx| click.open(false, window, cx));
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
            |item| item.label.clone(),
        );
        let expanded = trigger.expanded(window, cx);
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
            .on_prepaint(move |rect, _, cx| {
                super::preview::record(cx, rect, super::preview::Kind::Select, || display)
            })
            .role(Role::ComboBox)
            .aria_label(label.clone())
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
            .child(div().truncate().child(label))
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
                .on_click(move |_, window, cx| click.open(false, window, cx))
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
            || entry.disabled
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
            Action::Run(run) => at_trigger(anchor, window, cx, run),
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
            Action::Pick(_) => {}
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
                .is_some_and(|i| menu.entries.get(i).is_none_or(|e| e.disabled))
            {
                nav.active = None;
                nav.query.clear();
            }
        });
        let select = trigger.select;
        let t = menu.theme;
        let anchor = trigger.state.read(cx).anchor;
        let bounds = place_popup(
            anchor,
            size(
                anchor.size.width.max(px(180.)),
                px(10. + 32. * menu.entries.len() as f32),
            ),
            window.viewport_size(),
        );
        let active = self.nav.read(cx).active;
        let p = transition.progress(window, cx);
        let dy = if bounds.top() >= anchor.bottom() {
            px(-12.)
        } else {
            px(12.)
        };
        let dx = (anchor.center().x - bounds.center().x) * 0.1;
        let surface = move |amount: f32| {
            div()
                .absolute()
                .left(bounds.left() + dx * (1. - amount))
                .top(bounds.top() + dy * (1. - amount))
                .w(bounds.size.width)
                .h(bounds.size.height)
                .opacity(amount)
                .flex()
                .flex_col()
                .p(px(4.))
                .rounded(px(theme::RADIUS_LG))
                .border_1()
                .border_color(t.border)
                .shadow_lg()
                .bg(t.popover)
                .text_color(t.popover_foreground)
                .text_size(px(14.))
                .font(theme::sans())
        };
        let row = move |i: usize, label: SharedString, disabled: bool, selected: bool| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .flex_none()
                .h(px(32.))
                .px(px(8.))
                .rounded(px(theme::RADIUS_MD))
                .when(active == Some(i), |el| {
                    el.bg(t.accent).text_color(t.accent_foreground)
                })
                .when(disabled, |el| el.opacity(0.5))
                .child(div().truncate().child(label))
                .when(selected, |el| el.child("✓"))
        };
        let labels: Vec<_> = menu
            .entries
            .iter()
            .map(|e| {
                (
                    e.label.clone(),
                    e.disabled,
                    e.matches(trigger.selected.as_ref()),
                )
            })
            .collect();
        let scroll = self.scroll.clone();
        transition.record(move |remaining| {
            surface(remaining * p)
                .overflow_hidden()
                .child(
                    div()
                        .flex_none()
                        .relative()
                        .top(scroll.offset().y)
                        .children(labels.iter().enumerate().map(
                            |(i, (label, disabled, selected))| {
                                row(i, label.clone(), *disabled, *selected)
                            },
                        )),
                )
                .into_any_element()
        });
        let rows = menu.entries.iter().enumerate().map(|(i, entry)| {
            let click = self.clone();
            let hover = self.nav.clone();
            let selected = entry.matches(trigger.selected.as_ref());
            row(i, entry.label.clone(), entry.disabled, selected)
                .id(i)
                .role(if select {
                    Role::ListBoxOption
                } else {
                    Role::MenuItem
                })
                .aria_label(entry.label.clone())
                .when(select, |el| el.aria_selected(selected))
                .when(active == Some(i), |el| el.aria_active_descendant())
                .when(!entry.disabled, |el| {
                    el.on_mouse_move(move |_, window, cx| {
                        if hover.read(cx).active != Some(i) {
                            hover.update(cx, |nav, _| nav.active = Some(i));
                            window.refresh();
                        }
                    })
                    .on_click(move |_, window, cx| click.activate(i, window, cx))
                })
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
            .child(
                surface(p)
                    .id((menu.id.clone(), "popup"))
                    .role(if select { Role::ListBox } else { Role::Menu })
                    .occlude()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(rows),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> [Entry; 4] {
        ["Banana", "Blackberry", "Blueberry", "한국어"].map(|label| Entry {
            label: label.into(),
            action: Action::Pick(label.into()),
            disabled: label == "Blackberry",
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
            label: "한국어".into(),
            action: Action::Pick(value.clone()),
            disabled: false,
        };
        assert!(entry.matches(Some(&value)));
        assert!(!entry.matches(Some(&entry.label)));
        entry.action = Action::Run(Box::new(|_, _| {}));
        assert!(!entry.matches(Some(&value)));
        assert!(!entry.matches(None));
    }
}
