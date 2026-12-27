//! Binary settings and tri-state selection. The built-in label shares the
//! control's hit target, accessible name and tab stop. A stable ID retains
//! the default value across renders. Supplying `checked` gives the app control.

use crate::{Theme, glass::Motion, motion::Spring, theme};
use gpui::{
    AnyElement, App, Bounds, ClickEvent, ElementId, FocusHandle, FontWeight, KeyboardButton,
    MouseButton, MouseMoveEvent, PathBuilder, Pixels, Role, SharedString, Toggled, Window, canvas,
    div, fill, point, prelude::*, px,
};
use std::{rc::Rc, time::Instant};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CheckState {
    #[default]
    Unchecked,
    Checked,
    Indeterminate,
}

impl From<bool> for CheckState {
    fn from(value: bool) -> Self {
        if value {
            Self::Checked
        } else {
            Self::Unchecked
        }
    }
}

impl CheckState {
    fn toggled(self) -> Toggled {
        match self {
            Self::Indeterminate => Toggled::Mixed,
            Self::Checked => true.into(),
            Self::Unchecked => false.into(),
        }
    }

    fn next(self) -> bool {
        self != Self::Checked
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub enum ControlSize {
    #[default]
    Default,
    Sm,
}

#[derive(Clone, Copy)]
struct Geometry {
    width: f32,
    height: f32,
    thumb: (f32, f32),
    travel: f32,
}

impl ControlSize {
    fn geometry(self) -> Geometry {
        match self {
            Self::Default => Geometry {
                width: 46.,
                height: 20.,
                thumb: (25., 16.),
                travel: 17.,
            },
            Self::Sm => Geometry {
                width: 36.,
                height: 16.,
                thumb: (20., 13.),
                travel: 13.,
            },
        }
    }
}

impl Geometry {
    fn center(self, progress: f32, rtl: bool) -> f32 {
        let offset = (progress - 0.5) * self.travel;
        self.width / 2. + if rtl { -offset } else { offset }
    }
}

/// A draggable binary setting. Keyboard users can press Space or Enter.
pub type Switch = Toggle<bool>;
/// A selection box. Space or a click changes an indeterminate value to checked.
pub type Checkbox = Toggle<CheckState>;

type OnChange<V> = Rc<dyn Fn(V, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Toggle<V: Copy + From<bool> + Into<CheckState> + 'static> {
    id: ElementId,
    switch: bool,
    theme: Theme,
    size: ControlSize,
    checked: Option<V>,
    default_checked: V,
    disabled: bool,
    invalid: bool,
    rtl: bool,
    reduced: bool,
    glass: bool,
    stripes: bool,
    label: Option<SharedString>,
    aria_label: Option<SharedString>,
    focus: Option<FocusHandle>,
    on_change: Option<OnChange<V>>,
    checked_icon: Option<AnyElement>,
    unchecked_icon: Option<AnyElement>,
}

impl Switch {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self::build(id, true)
    }
    /// Add contrasting track stripes to make refraction visible.
    pub fn striped(mut self, striped: bool) -> Self {
        self.stripes = striped;
        self
    }
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }
    pub fn checked_icon(mut self, icon: impl IntoElement) -> Self {
        self.checked_icon = Some(icon.into_any_element());
        self
    }
    pub fn unchecked_icon(mut self, icon: impl IntoElement) -> Self {
        self.unchecked_icon = Some(icon.into_any_element());
        self
    }
}

impl Checkbox {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self::build(id, false)
    }
}

impl<V: Copy + From<bool> + Into<CheckState> + 'static> Toggle<V> {
    fn build(id: impl Into<ElementId>, switch: bool) -> Self {
        Self {
            id: id.into(),
            switch,
            theme: Theme::default(),
            size: ControlSize::Default,
            checked: None,
            default_checked: V::from(false),
            disabled: false,
            invalid: false,
            rtl: false,
            reduced: false,
            glass: true,
            stripes: false,
            label: None,
            aria_label: None,
            focus: None,
            on_change: None,
            checked_icon: None,
            unchecked_icon: None,
        }
    }

    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }
    pub fn checked(mut self, checked: impl Into<V>) -> Self {
        self.checked = Some(checked.into());
        self
    }
    pub fn default_checked(mut self, checked: impl Into<V>) -> Self {
        self.default_checked = checked.into();
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
    /// Enable the optical lens independently of other motion (on by default).
    pub fn glass(mut self, enabled: bool) -> Self {
        self.glass = enabled;
        self
    }
    pub fn reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced = reduced;
        self
    }
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }
    /// Supply a persistent handle. Enabled controls register it as a tab stop.
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }
    pub fn on_change(mut self, callback: impl Fn(V, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(callback));
        self
    }
}

#[derive(Default)]
struct State {
    value: CheckState,
    lens: Motion,
    pop: Spring,
    previous: Option<Instant>,
}

impl State {
    fn new(value: CheckState, switch: bool) -> Self {
        let mut state = Self {
            value,
            ..Self::default()
        };
        if switch {
            state.lens.sync_switch(value == CheckState::Checked, true);
        }
        state.pop.set(f32::from(value != CheckState::Unchecked));
        state
    }

    fn advance(&mut self, switch: bool, cancel: bool, reduced: bool, glass: bool) -> bool {
        let now = Instant::now();
        let dt = self
            .previous
            .map_or(1. / 60., |t| now.duration_since(t).as_secs_f32().min(0.1));
        if cancel {
            self.lens.release(true, false);
        }
        if switch {
            self.lens
                .sync_switch(self.value == CheckState::Checked, false);
        }
        let mut moving = self.lens.advance(dt, !switch, glass, reduced);
        if !switch {
            let target = f32::from(self.value != CheckState::Unchecked);
            if reduced {
                self.pop.set(target);
            } else {
                moving |= self.pop.step(target, dt, 520., 26., 0.8);
            }
        }
        self.previous = moving.then_some(now);
        moving
    }

    fn release(&mut self, switch: bool, inside: bool) -> Option<bool> {
        if !self.lens.is_pressed() {
            return None;
        }
        let next = if switch {
            self.lens.release_switch()
        } else if self.lens.release(true, inside) {
            self.value.next()
        } else {
            return None;
        };
        (CheckState::from(next) != self.value).then_some(next)
    }

    fn paint_checkbox(&self, bounds: Bounds<Pixels>, theme: Theme, window: &mut Window) {
        let side = f32::from(bounds.size.width);
        let pop = self.pop.value.max(0.);
        let radius = if side > 16. { 6. } else { 5. };
        if pop > 0. {
            let inset = px(side * 0.225 * (1. - pop));
            let bg = theme.primary.opacity((pop / 0.35).min(1.));
            window.paint_quad(fill(bounds.inset(inset), bg).corner_radii(px(radius)));
        }
        let tint = if self.value == CheckState::Unchecked {
            theme.card
        } else {
            theme.primary
        };
        self.lens.paint_button(bounds, tint, window);
        if self.value == CheckState::Unchecked || pop <= 0. {
            return;
        }
        let unit = side * 0.78 / 24.;
        let at =
            |x: f32, y: f32| bounds.center() + point(px((x - 12.) * unit), px((y - 12.) * unit));
        let mut path = PathBuilder::stroke(px(3.5 * unit));
        let fraction = pop.min(1.);
        if self.value == CheckState::Indeterminate {
            path.move_to(at(6., 12.));
            path.line_to(at(6. + 12. * fraction, 12.));
        } else {
            let length = fraction * 14.;
            let first = length.min(4.5);
            path.move_to(at(5., 12.5));
            path.line_to(at(5. + first, 12.5 + first));
            if length > first {
                path.line_to(at(5. + length, 17. - (length - first)));
            }
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, theme.primary_foreground);
        }
    }
}

impl<V: Copy + From<bool> + Into<CheckState> + 'static> RenderOnce for Toggle<V> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let switch = self.switch;
        let rtl = self.rtl;
        let g = self.size.geometry();
        let theme = self.theme;
        let reduced = self.reduced || cx.reduce_motion();
        let controlled = self.checked.map(Into::into);
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| {
            State::new(
                controlled.unwrap_or_else(|| self.default_checked.into()),
                switch,
            )
        });
        let (value, progress) = state.update(cx, |state, _| {
            if let Some(value) = controlled {
                state.value = value;
            }
            state.lens.dark = theme.is_dark;
            state.lens.stripes = self.stripes;
            if state.advance(
                switch,
                self.disabled || !window.is_window_active(),
                reduced,
                self.glass,
            ) {
                window.request_animation_frame();
            }
            (state.value, state.lens.progress())
        });
        let center = g.center(progress, rtl);
        let paint = state.clone();
        let surface = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let state = paint.read(cx);
                if switch {
                    let base = if theme.is_dark {
                        theme.input.opacity(0.8)
                    } else {
                        theme.input
                    };
                    let track = base.blend(theme.primary.opacity(progress.clamp(0., 1.)));
                    let thumb = if !theme.is_dark {
                        theme.background
                    } else if value == CheckState::Checked {
                        theme.primary_foreground
                    } else {
                        theme.foreground
                    };
                    state
                        .lens
                        .paint_switch(bounds, center, g.thumb, track, thumb, window);
                } else {
                    state.paint_checkbox(bounds, theme, window);
                }
                if state.lens.is_pressed() {
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                        if phase.capture() {
                            paint.update(cx, |state, cx| {
                                if event.dragging() {
                                    state
                                        .lens
                                        .drag_scaled(event.position, !switch, g.travel, rtl);
                                } else {
                                    state.lens.release(true, false);
                                }
                                cx.notify();
                            });
                        }
                    });
                }
            },
        )
        .absolute()
        .inset_0();
        let on = value == CheckState::Checked;
        let icon = if on {
            self.checked_icon
        } else {
            self.unchecked_icon
        };
        let control = div()
            .relative()
            .flex_none()
            .w(px(if switch { g.width } else { g.height }))
            .h(px(g.height))
            .when_else(
                switch,
                |el| el.rounded_full(),
                |el| {
                    el.rounded(px(if g.height == 20. { 6. } else { 5. }))
                        .bg(if theme.is_dark {
                            theme.input.opacity(0.3)
                        } else {
                            theme.card
                        })
                        .shadow(vec![theme::shadow(0.04)])
                        .when(value == CheckState::Unchecked, |el| {
                            el.border_1()
                                .border_color(theme.border)
                                .when(!self.disabled, |el| {
                                    el.hover(|style| {
                                        style.border_color(theme.foreground.opacity(0.3))
                                    })
                                })
                        })
                },
            )
            .when(self.invalid, |el| el.shadow(vec![theme.focus_ring(true)]))
            .child(surface)
            .when_some(icon, |el, icon| {
                let side = g.thumb.1 * 0.62;
                el.child(
                    div()
                        .absolute()
                        .left(px(center - side / 2.))
                        .top(px((g.height - side) / 2.))
                        .size(px(side))
                        .text_size(px(side))
                        .line_height(px(side))
                        .text_color(if on {
                            theme.primary
                        } else {
                            theme.muted_foreground
                        })
                        .child(icon),
                )
            });
        let id = if self.disabled {
            (self.id, "disabled").into()
        } else {
            self.id
        };
        let row = div()
            .id(id)
            .flex()
            .items_center()
            .gap_3()
            .rounded_md()
            .role(if switch { Role::Switch } else { Role::CheckBox })
            .aria_toggled(value.toggled())
            .when_some(
                self.aria_label.or_else(|| self.label.clone()),
                |el, name| el.aria_label(name),
            )
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.foreground)
            .when(rtl, |el| el.flex_row_reverse())
            .child(control)
            .children(self.label);
        if self.disabled {
            // Keep the dispatch path until Tab leaves a newly disabled control.
            return row
                .when_some(self.focus.filter(|f| f.is_focused(window)), |el, f| {
                    el.track_focus(&f.tab_stop(false))
                })
                .opacity(0.5)
                .cursor_not_allowed();
        }

        // Switch releases own the decision, including releases beyond the
        // track. Never dispatch the synthesized mouse click a second time.
        let down = state.clone();
        let activate = move |inside: Option<bool>, window: &mut Window, cx: &mut App| {
            if inside.is_some() && !state.read(cx).lens.is_pressed() {
                return;
            }
            let change = state.update(cx, |s, cx| {
                let next = if let Some(inside) = inside {
                    s.release(switch, inside)
                } else {
                    s.lens.flash = if switch { 0.22 } else { 0.18 };
                    Some(s.value.next())
                };
                if controlled.is_none()
                    && let Some(next) = next
                {
                    s.value = next.into();
                }
                cx.notify();
                next
            });
            if let (Some(next), Some(callback)) = (change, &self.on_change) {
                callback(V::from(next), window, cx);
            }
        };
        let up = activate.clone();
        let outside = activate.clone();
        row.tab_index(0)
            .when_some(self.focus, |el, focus| {
                el.track_focus(&focus.tab_stop(true))
            })
            .cursor_pointer()
            .focus_visible(|style| style.shadow(vec![theme.focus_ring(self.invalid)]))
            .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                down.update(cx, |s, cx| {
                    s.lens.press(event.position);
                    cx.notify();
                })
            })
            .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                up(Some(true), window, cx)
            })
            .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
                outside(Some(false), window, cx)
            })
            .on_click(move |event, window, cx| match event {
                ClickEvent::Mouse(_) => (),
                ClickEvent::Keyboard(key)
                    if !switch && matches!(key.button, KeyboardButton::Enter) => {}
                _ => activate(None, window, cx),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirrored_drag_respects_both_sizes_and_reduced_motion() {
        for size in [ControlSize::Sm, ControlSize::Default] {
            let g = size.geometry();
            assert!(g.center(0., true) > g.center(1., true));
            assert_eq!(g.center(0., true), g.center(1., false));
            for rtl in [false, true] {
                let mut state = State::new(CheckState::Unchecked, true);
                let at = |x| point(px(g.center(x, rtl)), px(0.));
                state.lens.press(at(0.));
                state.lens.drag_scaled(at(0.6), false, g.travel, rtl);
                assert_eq!(state.release(true, false), Some(true));
                state.value = CheckState::Checked;
                assert!(!state.advance(true, false, true, true));
                assert_eq!(state.lens.progress(), 1.);
                state.lens.press(at(1.));
                state.lens.drag_scaled(at(0.75), false, g.travel, rtl);
                assert_eq!(state.release(true, true), None);
                state.lens.press(at(0.75));
                state.lens.drag_scaled(at(0.), false, g.travel, rtl);
                // Becoming disabled during a drag cancels the pending change.
                assert!(!state.advance(true, true, true, true));
                assert_eq!(state.release(true, true), None);
                assert_eq!(state.lens.progress(), 1.);
            }
        }
    }

    #[test]
    fn mixed_activation_outside_release_and_disabling() {
        let mut state = State::new(CheckState::Indeterminate, false);
        assert_eq!(state.value.toggled(), Toggled::Mixed);
        state.lens.press(Default::default());
        assert_eq!(state.release(false, false), None);
        state.lens.press(Default::default());
        assert_eq!(state.release(false, true), Some(true));
        state.lens.press(Default::default());
        assert!(!state.advance(false, true, true, true));
        assert_eq!(state.release(false, true), None);
        assert!(!CheckState::Checked.next());
    }
}
