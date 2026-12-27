//! Settings navigation. Rows use normal tab order and GPUI's keyboard click
//! dispatch. Routing and link handling belong to the application.
use crate::{Button, ButtonSize, ButtonVariant, Theme, motion, theme};
use gpui::{
    AnyElement, App, ClickEvent, ElementId, FocusHandle, FontWeight, Hsla, Role, SharedString,
    Window, div, prelude::*, px,
};
use std::{collections::HashMap, rc::Rc, time::Instant};

type Select = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Default, IntoElement)]
pub struct ActionRowGroup {
    theme: Theme,
    rows: Vec<AnyElement>,
}
impl ActionRowGroup {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }
}
impl ParentElement for ActionRowGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.rows.extend(elements);
    }
}
impl RenderOnce for ActionRowGroup {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let t = self.theme;
        div()
            .w_full()
            .flex()
            .flex_col()
            .rounded(px(18.))
            .overflow_hidden()
            .border_1()
            .border_color(t.border.opacity(0.6))
            .bg(t.card)
            .children(self.rows.into_iter().enumerate().map(move |(i, row)| {
                div()
                    .when(i > 0, |d| {
                        d.border_t_1().border_color(t.border.opacity(0.5))
                    })
                    .child(row)
            }))
    }
}

#[derive(IntoElement)]
pub struct ActionRow {
    id: ElementId,
    label: SharedString,
    theme: Theme,
    icon: Option<AnyElement>,
    tint: Option<Hsla>,
    description: Option<SharedString>,
    chevron: bool,
    destructive: bool,
    disabled: bool,
    focus: Option<FocusHandle>,
    select: Option<Select>,
}
impl ActionRow {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            theme: Theme::default(),
            icon: None,
            tint: None,
            description: None,
            chevron: false,
            destructive: false,
            disabled: false,
            focus: None,
            select: None,
        }
    }
    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }
    pub fn icon_tint(mut self, tint: Hsla) -> Self {
        self.tint = Some(tint);
        self
    }
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = Some(text.into());
        self
    }
    pub fn chevron(mut self, show: bool) -> Self {
        self.chevron = show;
        self
    }
    pub fn destructive(mut self, value: bool) -> Self {
        self.destructive = value;
        self
    }
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }
    pub fn on_select(
        mut self,
        select: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.select = Some(Box::new(select));
        self
    }
}
impl RenderOnce for ActionRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let t = self.theme;
        let (fg, hover) = if self.destructive {
            (t.destructive, t.destructive.opacity(0.1))
        } else {
            (t.card_foreground, t.accent.opacity(0.5))
        };
        let tint = self.tint.or(self.destructive.then_some(fg));
        let id = if self.disabled {
            (self.id, "disabled").into()
        } else {
            self.id
        };
        let row = div()
            .id(id)
            .role(Role::Button)
            .aria_label(self.label.clone())
            .when_some(self.description.clone(), |row, d| row.aria_description(d))
            .w_full()
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(16.))
            .py(px(12.))
            .font(theme::sans())
            .text_size(px(14.))
            .text_color(fg)
            .when_some(self.icon, |row, icon| {
                row.child(
                    div()
                        .flex_none()
                        .size(px(32.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(theme::RADIUS_LG))
                        .text_size(px(20.))
                        .text_color(tint.unwrap_or(fg))
                        .bg(tint.map_or(t.muted, |c| c.opacity(0.1)))
                        .child(icon),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(self.label),
                    )
                    .when_some(self.description, |d, text| {
                        d.child(
                            div()
                                .truncate()
                                .text_size(px(12.))
                                .text_color(t.muted_foreground)
                                .child(text),
                        )
                    }),
            )
            .when(self.chevron, |d| {
                d.child(
                    div()
                        .text_size(px(18.))
                        .text_color(t.muted_foreground)
                        .child("›"),
                )
            });
        if self.disabled {
            return row.opacity(0.5).cursor_not_allowed();
        }
        row.tab_index(0)
            .cursor_pointer()
            .when_some(self.focus, |d, f| d.track_focus(&f))
            .hover(move |s| s.bg(hover))
            .focus_visible(move |s| s.bg(hover))
            .on_click(move |event, w, cx| {
                if let Some(select) = &self.select {
                    select(event, w, cx)
                }
            })
    }
}

type Change = Box<dyn Fn(bool, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Collapsible {
    id: ElementId,
    label: SharedString,
    theme: Theme,
    open: Option<bool>,
    default_open: bool,
    full_width: bool,
    disabled: bool,
    change: Option<Change>,
    children: Vec<AnyElement>,
}

impl Collapsible {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            theme: Theme::default(),
            open: None,
            default_open: false,
            full_width: false,
            disabled: false,
            change: None,
            children: vec![],
        }
    }
    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }
    pub fn open(mut self, value: bool) -> Self {
        self.open = Some(value);
        self
    }
    pub fn default_open(mut self, value: bool) -> Self {
        self.default_open = value;
        self
    }
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }
    pub fn full_width(mut self, value: bool) -> Self {
        self.full_width = value;
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Box::new(change));
        self
    }
}
impl ParentElement for Collapsible {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

struct Disclosure {
    own: bool,
    target: bool,
    start: Instant,
    from: f32,
    height: f32,
    width: f32,
}
impl Disclosure {
    fn progress(&mut self, open: bool, now: Instant, reduced: bool) -> f32 {
        let duration = if self.target { 0.25 } else { 0.2 };
        let fraction = motion::ease(now.duration_since(self.start).as_secs_f32() / duration);
        let value = self.from + (f32::from(self.target) - self.from) * fraction;
        if open != self.target || reduced {
            self.target = open;
            self.start = now;
            self.from = if reduced { f32::from(open) } else { value };
        }
        if reduced { self.from } else { value }
    }
}
impl RenderOnce for Collapsible {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = self.theme;
        let now = Instant::now();
        let target = self.open.unwrap_or(self.default_open);
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| Disclosure {
            own: self.default_open,
            target,
            start: now,
            from: f32::from(target),
            height: 0.,
            width: 0.,
        });
        let open = self.open.unwrap_or(state.read(cx).own);
        let reduced = cx.reduce_motion();
        let progress = state.update(cx, |s, _| s.progress(open, now, reduced));
        if progress != f32::from(open) {
            window.request_animation_frame();
        }
        let width = state.read(cx).width;
        let height = state.read(cx).height;
        let measure = state.clone();
        let body = state.clone();
        let content = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .when(self.full_width && width > 48., |d| {
                d.w(px(width - 48.)).justify_between()
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.label.clone()),
            )
            .child(
                div()
                    .text_color(t.muted_foreground)
                    .child(if open { "⌃" } else { "⌄" }),
            );
        let trigger = Button::new("trigger")
            .theme(t)
            .size(ButtonSize::Lg)
            .variant(ButtonVariant::Ghost)
            .aria_label(self.label)
            .full_width(true)
            .disabled(self.disabled)
            .child(content)
            .on_click(move |_, window, cx| {
                if self.open.is_none() {
                    state.update(cx, |s, cx| {
                        s.own = !open;
                        cx.notify()
                    });
                }
                if let Some(change) = &self.change {
                    change(!open, window, cx);
                }
            });
        div()
            .w_full()
            .flex()
            .flex_col()
            .bg(t.card)
            .border_1()
            .border_color(t.border)
            .rounded(px(23.))
            .when(!open, |d| d.shadow(vec![theme::shadow(0.04)]))
            .on_children_prepainted(move |bounds, _, cx| {
                let width = f32::from(bounds[0].size.width);
                if measure.read(cx).width != width {
                    measure.update(cx, |s, cx| {
                        s.width = width;
                        cx.notify()
                    });
                }
            })
            .id(self.id)
            .aria_expanded(open)
            .child(trigger)
            .when(open || progress > 0., |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .opacity(progress)
                        .when(progress < 1., |d| d.h(px(height * progress)))
                        .on_children_prepainted(move |bounds, _, cx| {
                            body.update(cx, |s, _| s.height = bounds[0].size.height.into());
                        })
                        .child(
                            div()
                                .flex_none()
                                .relative()
                                .top(px((progress - 1.) * 4.))
                                .px(px(16.))
                                .pb(px(16.))
                                .children(self.children),
                        ),
                )
            })
    }
}

/// Stable keys identify rows independently of their labels. Use distinct keys
/// across the sidebar, including items nested in other panels.
#[derive(Default)]
pub struct SidebarItem {
    pub key: SharedString,
    pub label: SharedString,
    pub icon: Option<AnyElement>,
    pub active: bool,
    pub badge: Option<AnyElement>,
    pub actions: Option<AnyElement>,
    pub muted: bool,
    pub default_open: bool,
    pub children: Vec<SidebarItem>,
    pub submenu: Vec<SidebarSection>,
}
impl SidebarItem {
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            ..Self::default()
        }
    }
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }
    pub fn active(mut self, value: bool) -> Self {
        self.active = value;
        self
    }
    fn contains_active(&self) -> bool {
        self.active
            || self.children.iter().any(|c| c.active)
            || self
                .submenu
                .iter()
                .flat_map(|s| &s.items)
                .any(Self::contains_active)
    }
    fn highlighted(&self, showing_children: bool) -> bool {
        if showing_children {
            self.active
        } else {
            self.contains_active()
        }
    }
}
#[derive(Default)]
pub struct SidebarSection {
    pub label: Option<SharedString>,
    pub collapsible: bool,
    pub default_closed: bool,
    pub separator: bool,
    pub items: Vec<SidebarItem>,
}
impl SidebarSection {
    pub fn new(items: Vec<SidebarItem>) -> Self {
        Self {
            items,
            ..Self::default()
        }
    }
}

/// Leave this inside the sidebar or supply it via `Sidebar::state` to control
/// the rail, panel path and disclosures together.
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct SidebarState {
    pub collapsed: bool,
    pub path: Vec<SharedString>,
    pub expanded: HashMap<SharedString, bool>,
    pub sections: HashMap<SharedString, bool>,
}
impl SidebarState {
    fn select(&mut self, key: &SharedString, inline: bool, panel: bool) {
        if inline || panel {
            self.collapsed = false;
        }
        if inline {
            self.expanded.insert(key.clone(), true);
        }
        if panel {
            self.path.push(key.clone());
        }
    }
    // Resolve the path against live items. Stop at the closest surviving panel.
    fn resolve(
        &mut self,
        mut sections: Vec<SidebarSection>,
    ) -> (Option<SharedString>, Vec<SidebarSection>) {
        let mut title = None;
        for (depth, key) in self.path.iter().enumerate() {
            let Some(item) = sections
                .iter_mut()
                .flat_map(|s| &mut s.items)
                .find(|i| &i.key == key && !i.submenu.is_empty())
            else {
                self.path.truncate(depth);
                break;
            };
            title = Some(item.label.clone());
            sections = std::mem::take(&mut item.submenu);
        }
        (title, sections)
    }
}
type StateChange = Rc<dyn Fn(SidebarState, &mut Window, &mut App)>;
type Navigate = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Sidebar {
    id: ElementId,
    theme: Theme,
    sections: Vec<SidebarSection>,
    state: Option<SidebarState>,
    change: Option<StateChange>,
    navigate: Option<Navigate>,
    collapsible: bool,
    default_collapsed: bool,
    width: f32,
    footer: Option<(SharedString, Select)>,
}
impl Sidebar {
    pub fn new(id: impl Into<ElementId>, sections: Vec<SidebarSection>) -> Self {
        Self {
            id: id.into(),
            theme: Theme::default(),
            sections,
            state: None,
            change: None,
            navigate: None,
            collapsible: false,
            default_collapsed: false,
            width: 268.,
            footer: None,
        }
    }
    pub fn theme(mut self, t: Theme) -> Self {
        self.theme = t;
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(60.);
        self
    }
    pub fn collapsible(mut self, enabled: bool) -> Self {
        self.collapsible = enabled;
        self
    }
    pub fn default_collapsed(mut self, collapsed: bool) -> Self {
        self.default_collapsed = collapsed;
        self
    }
    pub fn state(mut self, state: SidebarState) -> Self {
        self.state = Some(state);
        self
    }
    pub fn on_change(
        mut self,
        callback: impl Fn(SidebarState, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(callback));
        self
    }
    pub fn on_select(
        mut self,
        callback: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.navigate = Some(Rc::new(callback));
        self
    }
    pub fn new_action(
        mut self,
        label: impl Into<SharedString>,
        callback: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.footer = Some((label.into(), Box::new(callback)));
        self
    }
}

struct Panel {
    t: Theme,
    state: SidebarState,
    change: StateChange,
    navigate: Option<Navigate>,
}
impl Panel {
    fn row(&self, item: SidebarItem, nested: bool) -> AnyElement {
        let t = self.t;
        let rail = self.state.collapsed;
        let inline = !nested && !item.children.is_empty();
        let panel = !nested && !item.submenu.is_empty();
        let open = inline
            && !rail
            && self
                .state
                .expanded
                .get(&item.key)
                .copied()
                .unwrap_or(item.default_open);
        let active = item.highlighted(open);
        let color = if active {
            t.sidebar_foreground
        } else if item.muted {
            t.muted_foreground
        } else {
            t.sidebar_foreground.opacity(0.8)
        };
        let mut next = self.state.clone();
        next.select(&item.key, inline, panel);
        let change = self.change.clone();
        let navigate = self.navigate.clone();
        let key = item.key.clone();
        let main = div()
            .id("main")
            .role(Role::Button)
            .aria_label(item.label.clone())
            .aria_selected(item.active)
            .tab_index(0)
            .cursor_pointer()
            .rounded_full()
            .flex()
            .items_center()
            .flex_1()
            .min_w_0()
            .h_full()
            .focus_visible(move |s| s.shadow(vec![t.focus_ring(false)]))
            .gap(px(12.))
            .px(px(12.))
            .when_some(item.icon, |d, i| {
                d.child(
                    div()
                        .flex_none()
                        .size(px(16.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(t.muted_foreground)
                        .child(i),
                )
            })
            .when(!rail, |d| {
                d.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(item.label.clone()),
                )
                .children(item.badge)
                .when(panel, |d| d.child("›"))
            })
            .on_click(move |_, w, cx| {
                if let Some(select) = &navigate {
                    select(&key, w, cx);
                }
                if inline || panel {
                    change(next.clone(), w, cx);
                }
            });
        let row = div()
            .flex()
            .h(px(36.))
            .items_center()
            .rounded_full()
            .text_color(color)
            .when(active, |d| d.bg(t.sidebar_foreground.opacity(0.09)))
            .when(!active, |d| {
                d.hover(move |s| {
                    s.bg(t.sidebar_foreground.opacity(0.055))
                        .text_color(t.sidebar_foreground)
                })
            })
            .child(main)
            .when(!rail, |d| d.children(item.actions))
            .when(inline && !rail, |d| {
                let change = self.change.clone();
                let mut next = self.state.clone();
                next.expanded.insert(item.key.clone(), !open);
                d.child(
                    div()
                        .id("toggle")
                        .role(Role::Button)
                        .tab_index(0)
                        .cursor_pointer()
                        .aria_expanded(open)
                        .aria_label(item.label)
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(36.))
                        .rounded_full()
                        .focus_visible(move |s| s.shadow(vec![t.focus_ring(false)]))
                        .child(if open { "⌄" } else { "›" })
                        .on_click(move |_, w, cx| change(next.clone(), w, cx)),
                )
            });
        // Materialize before passing children to GPUI, so they own all state.
        let mut group = div().id(item.key).flex_none().child(row);
        if open {
            let mut guide = div()
                .ml(px(20.))
                .pl(px(8.))
                .border_l_1()
                .border_color(t.sidebar_border);
            for child in item.children {
                guide = guide.child(self.row(child, true).into_any_element());
            }
            group = group.child(guide);
        }
        group.into_any_element()
    }
}
impl RenderOnce for Sidebar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = self.theme;
        let stored = window.use_keyed_state(self.id.clone(), cx, |_, _| SidebarState {
            collapsed: self.default_collapsed,
            ..Default::default()
        });
        let controlled = self.state.is_some();
        let mut state = self.state.unwrap_or_else(|| stored.read(cx).clone());
        let (title, sections) = state.resolve(self.sections);
        let rail = state.collapsed;
        let change: StateChange = Rc::new(move |next, w, cx| {
            if !controlled {
                stored.update(cx, |state, cx| {
                    *state = next.clone();
                    cx.notify();
                });
            }
            if let Some(change) = &self.change {
                change(next, w, cx);
            }
        });
        let mut body = div()
            .id("scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(20.))
            .pt(px(12.))
            .pb(px(32.));
        if let Some(title) = title {
            let back = change.clone();
            let mut next = state.clone();
            next.path.pop();
            body = body
                .child(
                    Button::new("back")
                        .theme(t)
                        .size(ButtonSize::Sm)
                        .variant(ButtonVariant::Ghost)
                        .full_width(true)
                        .aria_label("Back")
                        .label(if rail { "←" } else { "←  Back" })
                        .on_click(move |_, w, cx| back(next.clone(), w, cx)),
                )
                .when(!rail, |d| {
                    d.child(
                        div()
                            .px(px(12.))
                            .text_color(t.muted_foreground)
                            .child(title),
                    )
                });
        }
        let panel = Panel {
            t,
            state: state.clone(),
            change: change.clone(),
            navigate: self.navigate,
        };
        for (i, section) in sections.into_iter().enumerate() {
            let mut group = div()
                .id(("section", i))
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(2.))
                .when(i > 0 && section.separator, |d| {
                    d.pt(px(10.)).border_t_1().border_color(t.sidebar_border)
                });
            let mut visible = true;
            if let Some(label) = section.label.filter(|_| !rail) {
                let header = div()
                    .h(px(28.))
                    .px(px(12.))
                    .text_size(px(13.))
                    .text_color(t.muted_foreground)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(label.clone());
                if section.collapsible {
                    visible = state
                        .sections
                        .get(&label)
                        .copied()
                        .unwrap_or(!section.default_closed);
                    let set = change.clone();
                    let mut next = state.clone();
                    next.sections.insert(label.clone(), !visible);
                    group = group.child(
                        header
                            .id("heading")
                            .tab_index(0)
                            .cursor_pointer()
                            .role(Role::Button)
                            .aria_label(label)
                            .aria_expanded(visible)
                            .focus_visible(move |s| s.bg(t.sidebar_accent))
                            .child(if visible { "⌄" } else { "›" })
                            .on_click(move |_, w, cx| set(next.clone(), w, cx)),
                    );
                } else {
                    group = group.child(header);
                }
            }
            if rail && !section.items.iter().any(|i| i.icon.is_some()) {
                continue;
            }
            if visible {
                for item in section
                    .items
                    .into_iter()
                    .filter(|i| !rail || i.icon.is_some())
                {
                    group = group.child(panel.row(item, false));
                }
            }
            body = body.child(group);
        }
        state.collapsed = !rail;
        div()
            .id(self.id)
            .role(Role::Navigation)
            .h_full()
            .w(px(if rail { 60. } else { self.width }))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(4.))
            .px(px(10.))
            .pb(px(10.))
            .bg(t.sidebar)
            .text_color(t.sidebar_foreground)
            .text_size(px(14.))
            .child(body)
            .when_some(self.footer, |d, (label, action)| {
                d.child(
                    Button::new("new")
                        .theme(t)
                        .variant(ButtonVariant::Outline)
                        .size(ButtonSize::Sm)
                        .full_width(true)
                        .aria_label(label.clone())
                        .label(if rail {
                            "+".to_owned()
                        } else {
                            format!("+  {label}")
                        })
                        .on_click(action),
                )
            })
            .when(self.collapsible, |d| {
                d.child(
                    Button::new("rail")
                        .theme(t)
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Sm)
                        .full_width(true)
                        .aria_label(if rail {
                            "Expand sidebar"
                        } else {
                            "Collapse sidebar"
                        })
                        .label(if rail { "»" } else { "«  Collapse" })
                        .on_click(move |_, w, cx| change(state.clone(), w, cx)),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn active_child_moves_highlight_to_parent_only_when_hidden() {
        let parent = SidebarItem {
            children: vec![
                SidebarItem::new("a", "Untitled"),
                SidebarItem::new("b", "Untitled").active(true),
            ],
            ..SidebarItem::new("folder", "Folder")
        };
        assert!(parent.highlighted(false));
        assert!(!parent.highlighted(true));
    }

    #[test]
    fn rail_expands_for_branches_and_falls_back_to_live_parent() {
        let mut state = SidebarState {
            collapsed: true,
            ..Default::default()
        };
        state.select(&"leaf".into(), false, false);
        assert!(state.collapsed);
        state.select(&"account".into(), false, true);
        assert!(!state.collapsed);
        state.select(&"removed".into(), false, true);
        let items = vec![SidebarSection::new(vec![SidebarItem {
            submenu: vec![SidebarSection::new(vec![SidebarItem::new("new", "New")])],
            ..SidebarItem::new("account", "Account")
        }])];
        let (title, sections) = state.resolve(items);
        assert_eq!(title.unwrap(), "Account");
        assert_eq!(state.path.len(), 1);
        assert_eq!(sections[0].items[0].key, "new");
        state.collapsed = true;
        state.select(&"new".into(), true, false);
        assert!(!state.collapsed);
        assert!(state.expanded["new"]);
    }
    #[test]
    fn disclosure_reverses_without_jump_and_reduced_motion_snaps() {
        let start = Instant::now();
        let mut s = Disclosure {
            own: false,
            target: false,
            start,
            from: 0.,
            height: 0.,
            width: 0.,
        };
        assert_eq!(s.progress(true, start, false), 0.);
        let later = start + std::time::Duration::from_millis(45);
        let p = s.progress(true, later, false);
        assert!(p > 0. && p < 1.);
        assert_eq!(s.progress(false, later, false), p);
        assert_eq!(s.progress(false, later, true), 0.);
    }
}
