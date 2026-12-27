//! Settings navigation. Rows use normal tab order and GPUI's keyboard click
//! dispatch. Routing and link handling belong to the application.
use crate::{Button, ButtonSize, ButtonVariant, Theme, motion, theme};
use gpui::{
    AnyElement, App, Bounds, ClickEvent, ElementId, Entity, FocusHandle, FontWeight, Hsla,
    MouseButton, PathBuilder, Pixels, Role, SharedString, Window, canvas, div, fill, point,
    prelude::*, px,
};
use std::{cell::Cell, collections::HashMap, f32::consts::FRAC_PI_2, rc::Rc, time::Instant};

const PANEL_EASE: [f32; 4] = [0.32, 0.72, 0., 1.];
const COLOR_EASE: [f32; 4] = [0.4, 0., 0.2, 1.];

#[derive(Default)]
struct Tween {
    start: Option<Instant>,
    from: f32,
    target: f32,
}

impl Tween {
    // Sample the previous curve before changing direction, including reversals
    // between frames. First render and reduced motion have no entrance effect.
    fn sample(
        &mut self,
        target: f32,
        now: Instant,
        duration: f32,
        ease: [f32; 4],
        reduced: bool,
    ) -> f32 {
        let value = if let Some(start) = self.start
            && !reduced
            && self.from != self.target
        {
            let elapsed = now.duration_since(start).as_secs_f32();
            if elapsed >= duration {
                self.target
            } else {
                self.from
                    + (self.target - self.from) * motion::cubic_bezier(elapsed / duration, ease)
            }
        } else if reduced || self.start.is_none() {
            target
        } else {
            self.target
        };
        if self.start.is_none() || target != self.target || reduced {
            self.from = value;
            self.target = target;
            self.start = Some(now);
        }
        value
    }

    fn animate(
        &mut self,
        target: f32,
        duration: f32,
        ease: [f32; 4],
        window: &Window,
        cx: &App,
    ) -> f32 {
        let value = self.sample(target, Instant::now(), duration, ease, cx.reduce_motion());
        if value != target {
            window.request_animation_frame();
        }
        value
    }
}

fn chevron(angle: f32, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let (sin, cos) = angle.sin_cos();
            let at = |x: f32, y: f32| {
                bounds.center() + point(px(x * cos - y * sin), px(y * cos + x * sin))
            };
            let mut path = PathBuilder::stroke(px(1.5));
            path.move_to(at(-2., -4.));
            path.line_to(at(2., 0.));
            path.line_to(at(-2., 4.));
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(16.))
    .flex_none()
}

#[derive(Default)]
struct Highlight {
    hovered: bool,
    pressed: bool,
    fade: Tween,
}

impl Highlight {
    fn set(state: &Entity<Self>, hover: bool, press: bool, cx: &mut App) {
        state.update(cx, |s, cx| {
            if (s.hovered, s.pressed) != (hover, press) {
                s.hovered = hover;
                s.pressed = press;
                cx.notify();
            }
        })
    }
}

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
    /// Supply a persistent handle. Enabled controls register it as a tab stop.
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = self.theme;
        let (fg, hover) = if self.destructive {
            (t.destructive, t.destructive.opacity(0.1))
        } else {
            (t.card_foreground, t.accent.opacity(0.5))
        };
        let tint = self.tint.or(self.destructive.then_some(fg));
        let id: ElementId = if self.disabled {
            (self.id, "disabled").into()
        } else {
            self.id
        };
        let state = window.use_keyed_state(id.clone(), cx, |_, _| Highlight::default());
        let focus = self.focus.unwrap_or_else(|| {
            window
                .use_keyed_state((id.clone(), "focus"), cx, |_, cx| {
                    cx.focus_handle().tab_stop(true)
                })
                .read(cx)
                .clone()
        });
        let focused = window.last_input_was_keyboard() && focus.is_focused(window);
        let amount = state.update(cx, |s, cx| {
            if !window.is_window_active() {
                s.pressed = false;
                s.hovered = false;
            }
            let target = if s.pressed {
                1.3
            } else {
                f32::from(s.hovered || focused)
            };
            s.fade.animate(target, 0.15, COLOR_EASE, window, cx)
        });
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
            return row
                .when(focus.is_focused(window), |r| {
                    r.track_focus(&focus.tab_stop(false))
                })
                .opacity(0.5)
                .cursor_not_allowed();
        }
        let down = state.clone();
        let up = state.clone();
        let outside = state.clone();
        row.tab_index(0)
            .track_focus(&focus.tab_stop(true))
            .cursor_pointer()
            .bg(Hsla {
                a: hover.a * amount,
                ..hover
            })
            .on_hover(move |hovered, _, cx| {
                if !state.read(cx).pressed {
                    Highlight::set(&state, *hovered, false, cx);
                }
            })
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                Highlight::set(&down, true, true, cx)
            })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                Highlight::set(&up, true, false, cx)
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                if outside.read(cx).pressed {
                    Highlight::set(&outside, false, false, cx);
                }
            })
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
    hovered: bool,
    shadow: Tween,
    rotation: Tween,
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
            hovered: false,
            shadow: Tween::default(),
            rotation: Tween::default(),
            target,
            start: now,
            from: f32::from(target),
            height: 0.,
            width: 0.,
        });
        let open = self.open.unwrap_or(state.read(cx).own);
        let reduced = cx.reduce_motion();
        let (progress, rotation, shadow) = state.update(cx, |s, cx| {
            let depth = if open {
                0.
            } else if s.hovered {
                2.
            } else {
                1.
            };
            (
                s.progress(open, now, reduced),
                s.rotation
                    .animate(f32::from(open), 0.15, COLOR_EASE, window, cx),
                s.shadow.animate(depth, 0.15, COLOR_EASE, window, cx),
            )
        });
        let hover = state.clone();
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
            .child(chevron(
                (1. + 2. * rotation) * FRAC_PI_2,
                t.muted_foreground,
            ));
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
            .when(shadow > 0., |d| {
                d.shadow(vec![
                    gpui::BoxShadow::new(px(0.), px(shadow), gpui::black().opacity(0.04 * shadow))
                        .blur_radius(px(2. + 3. * (shadow - 1.).max(0.))),
                ])
            })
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
            .on_hover(move |hovered, _, cx| {
                hover.update(cx, |s, cx| {
                    s.hovered = *hovered;
                    cx.notify();
                })
            })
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
#[non_exhaustive]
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
    pub fn badge(mut self, value: impl IntoElement) -> Self {
        self.badge = Some(value.into_any_element());
        self
    }
    pub fn actions(mut self, value: impl IntoElement) -> Self {
        self.actions = Some(value.into_any_element());
        self
    }
    pub fn muted(mut self, value: bool) -> Self {
        self.muted = value;
        self
    }
    pub fn default_open(mut self, value: bool) -> Self {
        self.default_open = value;
        self
    }
    pub fn children(mut self, value: Vec<SidebarItem>) -> Self {
        self.children = value;
        self
    }
    pub fn submenu(mut self, value: Vec<SidebarSection>) -> Self {
        self.submenu = value;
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
#[non_exhaustive]
pub struct SidebarSection {
    pub id: SharedString,
    pub label: Option<SharedString>,
    pub collapsible: bool,
    pub default_closed: bool,
    pub separator: bool,
    pub items: Vec<SidebarItem>,
}
impl SidebarSection {
    pub fn label(mut self, value: impl Into<SharedString>) -> Self {
        self.label = Some(value.into());
        self
    }
    pub fn collapsible(mut self, value: bool) -> Self {
        self.collapsible = value;
        self
    }
    pub fn default_closed(mut self, value: bool) -> Self {
        self.default_closed = value;
        self
    }
    pub fn separator(mut self, value: bool) -> Self {
        self.separator = value;
        self
    }

    /// Keep the ID stable across reordering and translation. IDs are local to a panel.
    pub fn new(id: impl Into<SharedString>, items: Vec<SidebarItem>) -> Self {
        Self {
            id: id.into(),
            items,
            ..Self::default()
        }
    }
}

/// Leave this inside the sidebar or supply it via `Sidebar::state` to control
/// the rail, panel path and disclosures together.
#[derive(Default, Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SidebarState {
    pub collapsed: bool,
    pub path: Vec<SharedString>,
    pub expanded: HashMap<SharedString, bool>,
    /// Visibility keyed by (panel path, section ID). An empty path means the root.
    pub sections: HashMap<(Vec<SharedString>, SharedString), bool>,
}
impl SidebarState {
    pub fn collapsed(mut self, value: bool) -> Self {
        self.collapsed = value;
        self
    }
    pub fn path(mut self, value: Vec<SharedString>) -> Self {
        self.path = value;
        self
    }
    pub fn expanded(mut self, id: impl Into<SharedString>, open: bool) -> Self {
        self.expanded.insert(id.into(), open);
        self
    }
    /// Configure a disclosure in the current panel path.
    pub fn section(mut self, id: impl Into<SharedString>, open: bool) -> Self {
        self.sections.insert((self.path.clone(), id.into()), open);
        self
    }
    pub fn section_open(&self, section: &SidebarSection) -> bool {
        self.sections
            .get(&(self.path.clone(), section.id.clone()))
            .copied()
            .unwrap_or(!section.default_closed)
    }
    fn retain_live(
        &mut self,
        tree: &[SidebarSection],
        path: &mut Vec<SharedString>,
        old: &mut Self,
    ) {
        for section in tree {
            if section.collapsible {
                let key = (path.clone(), section.id.clone());
                if let Some(open) = old.sections.remove(&key) {
                    self.sections.insert(key, open);
                }
            }
            for item in &section.items {
                if !item.children.is_empty()
                    && let Some(open) = old.expanded.remove(&item.key)
                {
                    self.expanded.insert(item.key.clone(), open);
                }
                if !item.submenu.is_empty() {
                    path.push(item.key.clone());
                    self.retain_live(&item.submenu, path, old);
                    path.pop();
                }
            }
        }
    }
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
    fn resolve(&mut self, mut sections: &[SidebarSection]) {
        if !self.sections.is_empty() || !self.expanded.is_empty() {
            let mut old = Self {
                sections: std::mem::take(&mut self.sections),
                expanded: std::mem::take(&mut self.expanded),
                ..Default::default()
            };
            self.retain_live(sections, &mut vec![], &mut old);
        }
        for (depth, key) in self.path.iter().enumerate() {
            let Some(item) = sections
                .iter()
                .flat_map(|s| &s.items)
                .find(|i| &i.key == key && !i.submenu.is_empty())
            else {
                self.path.truncate(depth);
                break;
            };
            sections = &item.submenu;
        }
    }
}

// Extract the deeper panel first so both panels can own their non-cloneable
// elements. Keep the parent marked as a branch, including its active fill.
fn take_panel(
    mut sections: &mut Vec<SidebarSection>,
    path: &[SharedString],
) -> Option<(Option<SharedString>, Vec<SidebarSection>)> {
    let mut title = None;
    for key in path {
        let item = sections
            .iter_mut()
            .flat_map(|s| &mut s.items)
            .find(|i| &i.key == key && !i.submenu.is_empty())?;
        title = Some(item.label.clone());
        item.active |= item
            .submenu
            .iter()
            .flat_map(|s| &s.items)
            .any(SidebarItem::contains_active);
        sections = &mut item.submenu;
    }
    Some((
        title,
        std::mem::replace(sections, vec![SidebarSection::default()]),
    ))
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

#[derive(Default)]
struct Fold {
    height: Rc<Cell<f32>>,
    amount: Tween,
    angle: Tween,
}
impl Fold {
    fn update(&mut self, visible: bool, window: &Window, cx: &App) -> (f32, f32) {
        let target = f32::from(visible);
        (
            self.amount.animate(target, 0.18, PANEL_EASE, window, cx),
            self.angle.animate(target, 0.15, COLOR_EASE, window, cx) * FRAC_PI_2,
        )
    }

    fn clip(&self, amount: f32, child: gpui::Div) -> gpui::Div {
        let height = self.height.clone();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .when(amount < 1., |d| {
                d.h(px(height.get() * amount))
                    .overflow_hidden()
                    .opacity(amount)
            })
            .on_children_prepainted(move |bounds, _, _| height.set(bounds[0].size.height.into()))
            .child(child.flex_none())
    }
}

// Both paths point into the live tree. Reversing a push reuses the same two
// panels and changes only the destination of their shared animation.
struct Slide {
    left: Vec<SharedString>,
    right: Vec<SharedString>,
    position: Tween,
    width: Tween,
}

impl Slide {
    fn new(path: &[SharedString]) -> Self {
        Self {
            left: path.to_vec(),
            right: path.to_vec(),
            position: Tween::default(),
            width: Tween::default(),
        }
    }

    fn advance(&mut self, path: &[SharedString], now: Instant, reduced: bool) -> f32 {
        if path != self.left && path != self.right {
            let current = if self.position.target == 1. {
                &self.right
            } else {
                &self.left
            };
            let forward = path.len() >= current.len();
            (self.left, self.right) = if forward {
                (current.clone(), path.to_vec())
            } else {
                (path.to_vec(), current.clone())
            };
            self.position = Tween::default();
            self.position
                .sample(f32::from(!forward), now, 0.22, PANEL_EASE, true);
        }
        let target = f32::from(path == self.right && self.right != self.left);
        self.position.sample(target, now, 0.22, PANEL_EASE, reduced)
    }
}

#[derive(Default)]
struct Pill {
    visible: bool,
    x: Tween,
    y: Tween,
    width: Tween,
    opacity: Tween,
}

type HoveredRow = Rc<Cell<Option<(Bounds<Pixels>, bool)>>>;

impl Pill {
    fn paint(
        &mut self,
        row: Option<(Bounds<Pixels>, bool)>,
        origin: gpui::Point<Pixels>,
        color: Hsla,
        window: &mut Window,
        cx: &App,
    ) {
        let opacity = self.opacity.animate(
            f32::from(row.is_some_and(|(_, active)| !active)),
            0.2,
            motion::DEFAULT_EASE,
            window,
            cx,
        );
        let target = row
            .map(|(b, _)| {
                [
                    f32::from(b.origin.x - origin.x),
                    f32::from(b.origin.y - origin.y),
                    f32::from(b.size.width),
                ]
            })
            .unwrap_or([self.x.target, self.y.target, self.width.target]);
        let snap = !self.visible && row.is_some();
        self.visible = row.is_some();
        let mut dimensions = [0.; 3];
        for (i, tween) in [&mut self.x, &mut self.y, &mut self.width]
            .into_iter()
            .enumerate()
        {
            if snap {
                *tween = Tween::default();
            }
            dimensions[i] = tween.animate(target[i], 0.2, motion::DEFAULT_EASE, window, cx);
        }
        if opacity > 0. {
            let [x, y, w] = dimensions;
            let bounds = Bounds::new(origin + point(px(x), px(y)), gpui::size(px(w), px(36.)));
            window.paint_quad(fill(bounds, color.opacity(0.055 * opacity)).corner_radii(px(18.)));
        }
    }
}

struct RowMotion {
    focus: FocusHandle,
    hovered: bool,
    active: Tween,
    emphasis: Tween,
    actions: Tween,
    fold: Fold,
    lens: crate::glass::Motion,
    frame: Option<Instant>,
}

fn lens_fill(t: Theme, selected: f32) -> Hsla {
    t.sidebar
        .blend(t.sidebar_foreground.opacity(0.09 * selected))
}
struct Panel {
    exiting: bool,
    hovered: HoveredRow,
    t: Theme,
    state: Rc<SidebarState>,
    change: StateChange,
    navigate: Option<Navigate>,
}
impl Panel {
    fn render(
        &self,
        id: ElementId,
        x: f32,
        title: Option<SharedString>,
        sections: Vec<SidebarSection>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement + use<> {
        let t = self.t;
        let exiting = self.exiting;
        let change = &self.change;
        let state = &self.state;
        let rail = state.collapsed;
        let hovered = &self.hovered;
        let current = hovered.clone();
        let pill = window.use_state(cx, |_, _| Pill::default());
        let mut body = div()
            .id(id)
            .absolute()
            .top_0()
            .left(px(x))
            .size_full()
            .px(px(10.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(20.))
            .pt(px(12.))
            .pb(px(32.))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        pill.update(cx, |p, cx| {
                            p.paint(
                                current.get(),
                                bounds.origin,
                                t.sidebar_foreground,
                                window,
                                cx,
                            )
                        });
                    },
                )
                .absolute()
                .inset_0(),
            );
        if let Some(title) = title {
            let back = change.clone();
            let mut next = (**state).clone();
            next.path.pop();
            body = body
                .child(
                    Button::new("back")
                        .disabled(exiting)
                        .theme(t)
                        .size(ButtonSize::Sm)
                        .variant(ButtonVariant::Ghost)
                        .full_width(true)
                        .aria_label(crate::LabelKey::Back.text(cx))
                        .label(if rail {
                            "←".to_owned()
                        } else {
                            format!("←  {}", crate::LabelKey::Back.text(cx))
                        })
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
        for (i, section) in sections.into_iter().enumerate() {
            let mut group = div()
                .id((ElementId::from("section"), section.id.clone()))
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(2.))
                .when(i > 0 && section.separator, |d| {
                    d.pt(px(10.)).border_t_1().border_color(t.sidebar_border)
                });
            let fold = window.use_keyed_state(
                (ElementId::from("fold"), section.id.clone()),
                cx,
                |_, _| Fold::default(),
            );
            let visible = !section.collapsible || rail || state.section_open(&section);
            let (amount, angle) = fold.update(cx, |f, cx| f.update(visible, window, cx));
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
                    let set = change.clone();
                    let current = state.clone();
                    let id = section.id;
                    group = group.child(
                        header
                            .id("heading")
                            .when(!exiting, |d| d.tab_index(0))
                            .cursor_pointer()
                            .role(Role::Button)
                            .aria_label(label)
                            .aria_expanded(visible)
                            .focus_visible(move |s| s.bg(t.sidebar_accent))
                            .child(chevron(angle, t.muted_foreground))
                            .on_click(move |_, w, cx| {
                                set((*current).clone().section(id.clone(), !visible), w, cx)
                            }),
                    );
                } else {
                    group = group.child(header);
                }
            }
            if rail && !section.items.iter().any(|i| i.icon.is_some()) {
                continue;
            }
            if visible || amount > 0. {
                let mut rows = div().flex().flex_col().gap(px(2.));
                for item in section
                    .items
                    .into_iter()
                    .filter(|i| !rail || i.icon.is_some())
                {
                    rows = rows.child(self.row(item, false, window, cx));
                }
                group = group.child(fold.read(cx).clip(amount, rows));
            }
            body = body.child(group);
        }
        body.when(exiting, |d| d.child(div().absolute().inset_0().occlude()))
    }
    fn row(
        &self,
        item: SidebarItem,
        nested: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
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
        let motion = window.use_keyed_state(item.key.clone(), cx, |_, cx| RowMotion {
            focus: cx.focus_handle(),
            hovered: false,
            active: Tween::default(),
            emphasis: Tween::default(),
            actions: Tween::default(),
            fold: Fold::default(),
            lens: Default::default(),
            frame: None,
        });
        let (focus, highlighted, selected, emphasis, actions, (amount, angle)) =
            motion.update(cx, |s, cx| {
                let now = Instant::now();
                let dt = s.frame.map_or(1. / 60., |last| {
                    now.duration_since(last).as_secs_f32().min(0.1)
                });
                if !window.is_window_active() {
                    s.lens.release(true, false);
                    s.hovered = false;
                }
                s.lens.dark = t.is_dark;
                let moving = s.lens.advance(dt, true, true, cx.reduce_motion());
                s.frame = moving.then_some(now);
                if moving {
                    window.request_animation_frame();
                }
                let highlighted = !self.exiting
                    && if window.last_input_was_keyboard() {
                        s.focus.contains_focused(window, cx)
                    } else {
                        s.hovered || s.lens.is_pressed()
                    };
                (
                    s.focus.clone(),
                    highlighted,
                    s.active
                        .animate(f32::from(active), 0.2, motion::DEFAULT_EASE, window, cx),
                    s.emphasis.animate(
                        f32::from(active || highlighted),
                        0.2,
                        motion::DEFAULT_EASE,
                        window,
                        cx,
                    ),
                    if item.actions.is_some() {
                        s.actions
                            .animate(f32::from(highlighted), 0.15, COLOR_EASE, window, cx)
                    } else {
                        0.
                    },
                    s.fold.update(open, window, cx),
                )
            });
        let color = if item.muted {
            t.muted_foreground
                .blend(t.sidebar_foreground.opacity(emphasis))
        } else {
            t.sidebar_foreground.opacity(0.8 + 0.2 * emphasis)
        };
        let down = motion.clone();
        let up = motion.clone();
        let outside = motion.clone();
        let hover = motion.clone();
        let paint = motion.clone();
        let clicked = motion.clone();
        let pill = self.hovered.clone();
        let current = self.state.clone();
        let change = self.change.clone();
        let navigate = self.navigate.clone();
        let key = item.key.clone();
        let main = div()
            .id("main")
            .role(Role::Button)
            .aria_label(item.label.clone())
            .aria_selected(item.active)
            .when(!self.exiting, |d| d.tab_index(0))
            .cursor_pointer()
            .rounded_full()
            .relative()
            .flex()
            .items_center()
            .flex_1()
            .min_w_0()
            .h_full()
            .focus_visible(move |s| s.shadow(vec![t.focus_ring(false)]))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        paint
                            .read(cx)
                            .lens
                            .paint_button(bounds, lens_fill(t, selected), window);
                    },
                )
                .absolute()
                .inset_0(),
            )
            .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                down.update(cx, |s, cx| {
                    s.lens.press(event.position);
                    cx.notify();
                })
            })
            .on_mouse_move(move |event, _, cx| {
                if hover.read(cx).lens.is_pressed() {
                    hover.update(cx, |s, cx| {
                        s.lens.drag(event.position, true);
                        cx.notify();
                    });
                }
            })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                up.update(cx, |s, cx| {
                    s.lens.release(true, true);
                    s.hovered = true;
                    cx.notify();
                })
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                if outside.read(cx).lens.is_pressed() {
                    outside.update(cx, |s, cx| {
                        s.lens.release(true, false);
                        s.hovered = false;
                        cx.notify();
                    });
                }
            })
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
            .on_click(move |event, w, cx| {
                if matches!(event, ClickEvent::Keyboard(_)) {
                    clicked.update(cx, |s, cx| {
                        s.lens.flash = 0.18;
                        cx.notify();
                    });
                }
                if let Some(select) = &navigate {
                    select(&key, w, cx);
                }
                if inline || panel {
                    let mut next = (*current).clone();
                    next.select(&key, inline, panel);
                    change(next, w, cx);
                }
            });
        let over = motion.clone();
        let row = div()
            .id("surface")
            .relative()
            .track_focus(&focus)
            .flex()
            .h(px(36.))
            .items_center()
            .rounded_full()
            .text_color(color)
            .bg(t.sidebar_foreground.opacity(0.09 * selected))
            .on_hover(move |hovered, _, cx| {
                over.update(cx, |s, cx| {
                    s.hovered = *hovered;
                    cx.notify();
                })
            })
            .when(highlighted, |d| {
                d.child(
                    canvas(
                        move |bounds, _, _| pill.set(Some((bounds, active))),
                        |_, _, _, _| (),
                    )
                    .absolute()
                    .inset_0(),
                )
            })
            .child(main)
            .when(!rail && !self.exiting, |d| {
                d.when_some(item.actions, |d, actions_element| {
                    d.child(div().opacity(actions).child(actions_element))
                })
            })
            .when(inline && !rail, |d| {
                let change = self.change.clone();
                let current = self.state.clone();
                let key = item.key.clone();
                d.child(
                    div()
                        .id("toggle")
                        .role(Role::Button)
                        .when(!self.exiting, |d| d.tab_index(0))
                        .cursor_pointer()
                        .aria_expanded(open)
                        .aria_label(item.label)
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(36.))
                        .rounded_full()
                        .focus_visible(move |s| s.shadow(vec![t.focus_ring(false)]))
                        .child(chevron(angle, t.muted_foreground))
                        .on_click(move |_, w, cx| {
                            change((*current).clone().expanded(key.clone(), !open), w, cx)
                        }),
                )
            });
        // Materialize before passing children to GPUI, so they own all state.
        let mut group = div().id(item.key).flex_none().child(row);
        if open || amount > 0. {
            let mut guide = div()
                .ml(px(20.))
                .pl(px(8.))
                .border_l_1()
                .border_color(t.sidebar_border);
            for child in item.children {
                guide = guide.child(self.row(child, true, window, cx));
            }
            group = group.child(motion.read(cx).fold.clip(amount, guide));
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
        let mut tree = self.sections;
        state.resolve(&tree);
        if !controlled && stored.read(cx) != &state {
            stored.update(cx, |s, _| s.clone_from(&state));
        }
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
        let slide = window.use_keyed_state((self.id.clone(), "slide"), cx, |_, _| {
            Slide::new(&state.path)
        });
        let (width, panels) = slide.update(cx, |slide, cx| {
            let width = slide.width.animate(
                if rail { 60. } else { self.width },
                0.2,
                PANEL_EASE,
                window,
                cx,
            );
            let p = slide.advance(&state.path, Instant::now(), cx.reduce_motion());
            let mut panels = vec![(state.path.clone(), 0.)];
            if p != slide.position.target {
                window.request_animation_frame();
                panels = vec![(slide.left.clone(), -p), (slide.right.clone(), 1. - p)];
                panels.sort_by_key(|(path, _)| std::cmp::Reverse(path.len()));
            }
            (width, panels)
        });
        let mut viewport = div()
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .mx(px(-10.));
        for (path, offset) in panels {
            let Some((title, sections)) = take_panel(&mut tree, &path) else {
                continue;
            };
            let exiting = state.path != path;
            let id = path
                .iter()
                .fold(ElementId::from("root"), |id, key| (id, key.clone()).into());
            let body = window.with_element_namespace(self.id.clone(), |window| {
                window.with_element_namespace(id.clone(), |window| {
                    let panel = Panel {
                        t,
                        state: Rc::new(state.clone().path(path)),
                        change: change.clone(),
                        navigate: self.navigate.clone(),
                        exiting,
                        hovered: HoveredRow::default(),
                    };
                    panel.render(id, offset * width, title, sections, window, cx)
                })
            });
            viewport = viewport.child(body);
        }
        state.collapsed = !rail;
        div()
            .id(self.id)
            .role(Role::Navigation)
            .h_full()
            .w(px(width))
            .overflow_hidden()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(4.))
            .px(px(10.))
            .pb(px(10.))
            .bg(t.sidebar)
            .text_color(t.sidebar_foreground)
            .text_size(px(14.))
            .child(viewport)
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
                            crate::LabelKey::ExpandSidebar.text(cx)
                        } else {
                            crate::LabelKey::CollapseSidebar.text(cx)
                        })
                        .label(if rail {
                            "»".to_owned()
                        } else {
                            format!("«  {}", crate::LabelKey::Collapse.text(cx))
                        })
                        .on_click(move |_, w, cx| change(state.clone(), w, cx)),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rail_width_reverses_midflight_and_settles_exactly() {
        let start = Instant::now();
        let mut width = Tween::default();
        let mut sample = |to, ms, reduced| {
            width.sample(
                to,
                start + std::time::Duration::from_millis(ms),
                0.2,
                PANEL_EASE,
                reduced,
            )
        };
        assert_eq!(sample(268., 0, false), 268.);
        assert_eq!(sample(60., 0, false), 268.);
        let mid = sample(60., 55, false);
        assert!((60. ..268.).contains(&mid));
        assert_eq!(sample(268., 55, false), mid);
        assert_eq!(sample(268., 255, false), 268.);
        assert_eq!(sample(60., 256, true), 60.);
        assert_eq!(sample(60., 257, false), 60.);
    }

    #[test]
    fn sliding_panels_share_position_when_reversing_and_snap_when_reduced() {
        let start = Instant::now();
        let child = ["account".into()];
        let mut slide = Slide::new(&[]);
        assert_eq!(slide.advance(&child, start, false), 0.);
        let later = start + std::time::Duration::from_millis(70);
        let p = slide.advance(&child, later, false);
        assert!(p > 0. && p < 1.);
        assert_eq!(slide.advance(&[], later, false), p);
        assert_eq!(slide.advance(&[], later, true), 0.);
        assert_eq!(slide.advance(&child, later, true), 1.);
        assert_eq!(slide.advance(&[], later, false), 1.);
        assert_eq!(
            slide.advance(&[], later + std::time::Duration::from_millis(220), false),
            0.
        );
    }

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
        let mut items = vec![SidebarSection::new(
            "main",
            vec![SidebarItem {
                submenu: vec![SidebarSection::new(
                    "main",
                    vec![SidebarItem::new("new", "New")],
                )],
                ..SidebarItem::new("account", "Account")
            }],
        )];
        state.resolve(&items);
        let (title, sections) = take_panel(&mut items, &state.path).unwrap();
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
            hovered: false,
            shadow: Tween::default(),
            rotation: Tween::default(),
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

    #[test]
    fn sidebar_sections_are_panel_local() {
        let recent = SidebarSection::new("recent", vec![])
            .label("Recent")
            .collapsible(true);
        let mut state = SidebarState::default();
        state = state.section("recent", false);
        assert!(!state.section_open(&recent));
        state.path.push("other".into());
        assert!(state.section_open(&recent));
    }
    #[test]
    fn sidebar_prunes_departed_keys() {
        let mut state = SidebarState::default();
        state = state.section("recent", false);
        state.expanded.insert("old".into(), true);
        state.resolve(&[]);
        assert!(state.sections.is_empty() && state.expanded.is_empty());
    }
    #[test]
    fn sidebar_lens_keeps_selection() {
        for t in [Theme::light(), Theme::dark()] {
            assert_eq!(
                lens_fill(t, 1.),
                t.sidebar.blend(t.sidebar_foreground.opacity(0.09))
            );
        }
    }
}
