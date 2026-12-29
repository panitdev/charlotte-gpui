//! Pill buttons with a fixed hit area during lens movement. Submit and link
//! actions belong to the app. Use a descriptive aria_label for icon buttons.

use std::{f32::consts::TAU, time::Instant};

use gpui::{
    AnyElement, App, ClickEvent, Edges, ElementId, FocusHandle, FontWeight, Hsla, MouseButton,
    MouseMoveEvent, PathBuilder, Pixels, Role, SharedString, Window, canvas, div, point,
    prelude::*, px, transparent_black, white,
};

use crate::{
    glass::Motion,
    motion::Spring,
    theme::{self, Theme},
};
use gpui_component::ElementExt;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum ButtonVariant {
    #[default]
    Default,
    Destructive,
    Outline,
    Secondary,
    Ghost,
    Link,
}

impl ButtonVariant {
    fn colors(self, t: Theme, hover: bool) -> (Hsla, Hsla) {
        let tint = |color: Hsla, alpha| if hover { color.opacity(alpha) } else { color };
        match self {
            Self::Default => (tint(t.primary, 0.9), t.primary_foreground),
            Self::Destructive => (tint(t.destructive, 0.9), white()),
            Self::Outline => (t.card, t.foreground),
            Self::Secondary => (tint(t.secondary, 0.85), t.secondary_foreground),
            Self::Ghost => (
                if hover { t.muted } else { transparent_black() },
                t.foreground,
            ),
            Self::Link => (transparent_black(), t.primary),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum ButtonSize {
    #[default]
    Default,
    Xs,
    Sm,
    Lg,
    Icon,
    IconXs,
    IconSm,
    IconLg,
}

impl ButtonSize {
    fn height(self) -> f32 {
        match self {
            Self::Xs | Self::IconXs => 32.,
            Self::Sm | Self::IconSm => 36.,
            Self::Default | Self::Icon => 40.,
            Self::Lg | Self::IconLg => 44.,
        }
    }

    fn padding(self, icon: bool) -> f32 {
        let (normal, with_icon) = match self {
            Self::Xs => (12., 10.),
            Self::Sm => (16., 14.),
            Self::Default => (20., 16.),
            Self::Lg => (24., 20.),
            _ => (0., 0.),
        };
        if icon { with_icon } else { normal }
    }

    fn square(self) -> bool {
        matches!(
            self,
            Self::Icon | Self::IconXs | Self::IconSm | Self::IconLg
        )
    }
}

/// Overrides for a button's size and disabled appearance. Unset values follow
/// the variant, size and icon. Height includes padding and border.
#[derive(Clone, Copy, Debug, Default)]
pub struct ButtonStyle {
    pub borderless: bool,
    pub padding: Option<Edges<Pixels>>,
    pub height: Option<Pixels>,
    pub disabled_background: Option<Hsla>,
    pub disabled_foreground: Option<Hsla>,
    pub disabled_opacity: Option<f32>,
}

type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A controlled button. Keep the ID stable across loading and label changes.
/// Children are placed after the optional leading icon and label.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    theme: Theme,
    variant: ButtonVariant,
    size: ButtonSize,
    style: ButtonStyle,
    shadows: Option<Vec<gpui::BoxShadow>>,
    label: Option<SharedString>,
    aria_label: Option<SharedString>,
    icon: Option<AnyElement>,
    children: Vec<AnyElement>,
    full_width: bool,
    disabled: bool,
    loading: bool,
    loading_text: Option<SharedString>,
    animate_width: bool,
    reduced_motion: bool,
    glass: bool,
    focus: Option<FocusHandle>,
    on_click: Option<OnClick>,
}

impl ParentElement for Button {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Button {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            theme: Theme::default(),
            variant: ButtonVariant::Default,
            size: ButtonSize::Default,
            style: ButtonStyle::default(),
            shadows: None,
            label: None,
            aria_label: None,
            icon: None,
            children: Vec::new(),
            full_width: false,
            disabled: false,
            loading: false,
            loading_text: None,
            animate_width: false,
            reduced_motion: false,
            glass: true,
            focus: None,
            on_click: None,
        }
    }

    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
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
    pub fn style(mut self, style: ButtonStyle) -> Self {
        self.style = style;
        self
    }

    /// Replace the variant's drop shadows. Accepts both inset and outer
    /// shadows. An empty list removes them. Keyboard focus keeps its ring.
    pub fn shadows(mut self, shadows: Vec<gpui::BoxShadow>) -> Self {
        self.shadows = Some(shadows);
        self
    }

    fn metrics(&self) -> (Pixels, Edges<Pixels>, bool) {
        let horizontal = px(if self.variant == ButtonVariant::Link {
            0.
        } else {
            self.size.padding(self.icon.is_some())
        });
        (
            self.style.height.unwrap_or(px(self.size.height())),
            self.style.padding.unwrap_or(Edges {
                left: horizontal,
                right: horizontal,
                ..Default::default()
            }),
            self.variant == ButtonVariant::Outline && !self.style.borderless,
        )
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }
    pub fn full_width(mut self, full_width: bool) -> Self {
        self.full_width = full_width;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }
    pub fn loading_text(mut self, text: impl Into<SharedString>) -> Self {
        self.loading_text = Some(text.into());
        self
    }
    /// Spring between measured content widths. Full-width and square buttons keep their size.
    pub fn animate_width(mut self, animate: bool) -> Self {
        self.animate_width = animate;
        self
    }
    /// Enable the optical lens independently of other motion (on by default).
    pub fn glass(mut self, enabled: bool) -> Self {
        self.glass = enabled;
        self
    }
    pub fn reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced_motion = reduced;
        self
    }
    /// Supply a persistent handle. Enabled controls register it as a tab stop.
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }
    pub fn on_click(
        mut self,
        callback: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(callback));
        self
    }

    fn enabled(&self) -> bool {
        !self.disabled && !self.loading
    }
}

#[derive(Default)]
struct ButtonState {
    lens: Motion,
    bounds: gpui::Bounds<gpui::Pixels>,
    hovered: bool,
    lift: Spring,
    slide: Spring,
    angle: f32,
    width: Spring,
    target: Option<f32>,
    previous_frame: Option<Instant>,
}

impl ButtonState {
    // GPUI clears on_hover on the first mouse move with a button down.
    // Keep the same surface beneath the lens until the pointer is released.
    fn highlighted(&self) -> bool {
        self.hovered || self.lens.is_pressed()
    }

    fn release_pointer(&mut self, inside: bool) {
        if self.lens.is_pressed() {
            self.lens.release(true, inside);
            self.hovered = inside;
        }
    }

    fn measure(&mut self, width: f32) -> bool {
        if self.target.is_none() {
            self.width.set(width);
        }
        self.target = Some(width);
        self.width.value != width
    }

    fn advance(&mut self, button: &Button, reduced: bool, dt: f32) -> bool {
        self.lens.dark = button.theme.is_dark;
        let glass = button.glass && button.variant != ButtonVariant::Link;
        if !button.enabled() {
            self.lens.release(true, false);
            self.hovered = false;
        }
        let mut moving = self.lens.advance(dt, true, glass, reduced);
        let loading = f32::from(button.loading);
        if reduced {
            self.lift.set(0.);
            self.slide.set(loading);
            self.angle = 0.;
            self.target = None;
            return false;
        }
        moving |= self
            .lift
            .step(f32::from(self.highlighted()), dt, 600., 30., 1.);
        moving |= self.slide.step(loading, dt, 350., 18., 1.);
        if let Some(target) = self.target {
            moving |= self.width.step(target, dt, 350., 35., 1.);
        }
        if button.loading {
            self.angle = (self.angle + TAU * dt) % TAU;
        }
        moving || button.loading
    }
}

fn spinner(angle: f32, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let at = |a: f32| bounds.center() + point(px(6.5 * a.cos()), px(6.5 * a.sin()));
            let mut path = PathBuilder::stroke(px(1.5));
            path.move_to(at(angle));
            path.arc_to(
                point(px(6.5), px(6.5)),
                px(0.),
                true,
                true,
                at(angle + TAU * 0.78),
            );
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(16.))
    .flex_none()
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let enabled = self.enabled();
        let reduced = self.reduced_motion || cx.reduce_motion();
        let animate = self.animate_width && !reduced && !self.size.square() && !self.full_width;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| {
            let mut state = ButtonState::default();
            state.slide.set(f32::from(self.loading));
            state
        });
        let (hover, lift, slide, angle, width) = state.update(cx, |state, _| {
            let now = Instant::now();
            let dt = state
                .previous_frame
                .map_or(1. / 60., |t| now.duration_since(t).as_secs_f32().min(0.1));
            if !window.is_window_active() {
                state.release_pointer(false);
            }
            if !animate {
                state.target = None;
            }
            let moving = state.advance(&self, reduced, dt);
            state.previous_frame = moving.then_some(now);
            if moving {
                window.request_animation_frame();
            }
            (
                state.highlighted(),
                state.lift.value,
                state.slide.value,
                state.angle,
                state.target.map(|_| state.width.value),
            )
        });

        let theme = self.theme;
        let variant = self.variant;
        let (bg, fg) = variant.colors(theme, hover);
        let link = variant == ButtonVariant::Link;
        let small = self.size == ButtonSize::Xs;
        let (height, padding, border) = self.metrics();
        let height = f32::from(height);
        let (bg, fg) = if enabled {
            (bg, fg)
        } else {
            (
                self.style.disabled_background.unwrap_or(bg),
                self.style.disabled_foreground.unwrap_or(fg),
            )
        };
        let text = self.loading_text.clone().filter(|_| self.loading);
        let replace_content = text.is_some() || (self.loading && self.size.square());
        let name = self
            .aria_label
            .or_else(|| text.clone())
            .or_else(|| self.label.clone());
        let label = text.or_else(|| self.label.clone());
        let preview_label = label.clone();
        // The outgoing label slides under the clip while the new one enters.
        // Arbitrary child elements may only be consumed once per frame.
        let outgoing = if self.loading {
            self.label
        } else {
            self.loading_text.or(self.label)
        };
        let offset = (f32::from(self.loading) - slide) * height;
        let row = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .relative()
            .top(px(offset))
            .map(|el| crate::padded(el, padding))
            .when(self.loading, |row| row.child(spinner(angle, fg)))
            .when_some(self.icon.filter(|_| !replace_content), |row, icon| {
                row.child(
                    div()
                        .size(px(16.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon),
                )
            })
            .children(label)
            .when(!replace_content, |row| row.children(self.children));
        // Measure the unshrunk row inside the clip, independent of the current
        // animated width. This includes arbitrary GPUI children and font fallbacks.
        let clip = div()
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .h_full()
            .when(animate, |el| {
                let state = state.clone();
                el.on_children_prepainted(move |bounds, window, cx| {
                    if state.update(cx, |s, _| s.measure(bounds[0].size.width.into())) {
                        window.request_animation_frame();
                    }
                })
            })
            .when_some(width, |el, w| el.w(px(w)))
            .child(row)
            .when(offset != 0., |clip| {
                let y = (f32::from(!self.loading) - slide) * height;
                clip.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .h_full()
                        .top(px(y))
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(8.))
                        .when(!self.loading, |row| row.child(spinner(angle, fg)))
                        .children(outgoing),
                )
            });

        let paint_state = state.clone();
        let lens = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let lens = &paint_state.read(cx).lens;
                lens.paint_button(bounds, bg, window);
                if lens.is_pressed() {
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                        if phase.capture() {
                            paint_state.update(cx, |state, cx| {
                                if event.dragging() {
                                    state.lens.drag(event.position, true);
                                } else {
                                    state.release_pointer(false);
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

        // A disabled frame must also discard GPUI's pending mouse/key
        // down. The motion state above stays keyed to the original ID.
        let id = if enabled {
            self.id
        } else {
            (self.id, "disabled").into()
        };
        let mut root = div()
            .id(id)
            .role(Role::Button)
            .when_some(name, |el, name| el.aria_label(name))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(height))
            .top(px(-lift))
            .bg(bg)
            .text_color(fg)
            .font(theme::sans())
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(if small { 12. } else { 14. }))
            .whitespace_nowrap()
            .when(!link, |el| el.rounded_full().child(lens))
            .when(self.size.square(), |el| el.w(px(height)))
            .when(self.full_width, |el| el.w_full());

        root = match variant {
            ButtonVariant::Outline => {
                root.when(border, |el| el.border_1())
                    .border_color(if hover {
                        theme.foreground.opacity(0.3)
                    } else {
                        theme.border
                    })
            }
            ButtonVariant::Link if hover => root.underline(),
            _ => root,
        };
        let shadows = self.shadows.unwrap_or_else(|| match variant {
            ButtonVariant::Default | ButtonVariant::Destructive => vec![theme::shadow(0.1)],
            ButtonVariant::Outline => vec![theme::shadow(0.04)],
            _ => Vec::new(),
        });
        // Record the shell before any custom label or icon, so the latter
        // can supply a separate dialog_picture over the fill.
        let opacity = if enabled {
            1.
        } else {
            self.style.disabled_opacity.unwrap_or(0.5).clamp(0., 1.)
        };
        let measure = state.clone();
        root = root
            .shadow(shadows)
            .on_prepaint(move |rect, w, cx| {
                if enabled {
                    measure.update(cx, |s, _| s.bounds = rect);
                }
                let rect = if border { rect.dilate(px(1.)) } else { rect };
                super::preview::picture(cx, w, rect, move || {
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(bg)
                        .opacity(opacity)
                        .when(!link, |el| el.rounded_full())
                        .when(border, |el| el.border_1().border_color(theme.border))
                        .children(preview_label.clone())
                });
            })
            .child(clip);
        if !enabled {
            // Keep the dispatch path until Tab leaves a newly disabled control.
            return root
                .when_some(self.focus.filter(|f| f.is_focused(window)), |el, f| {
                    el.track_focus(&f.tab_stop(false))
                })
                .opacity(opacity)
                .cursor_not_allowed();
        }

        let hover_state = state.clone();
        let down = state.clone();
        let up = state.clone();
        let outside = state.clone();
        // GPUI turns a matching unmodified Enter/Space release into one click.
        // Neither key-down repeats nor the lens pointer handlers run the action.
        root.tab_index(0)
            .when_some(self.focus, |el, focus| {
                el.track_focus(&focus.tab_stop(true))
            })
            .cursor_pointer()
            .focus_visible(move |style| {
                style.shadow(vec![
                    theme.focus_ring(variant == ButtonVariant::Destructive),
                ])
            })
            .active(|style| style.opacity(0.9))
            .on_hover(move |hovered, _, cx| {
                hover_state.update(cx, |state, cx| {
                    state.hovered = *hovered;
                    cx.notify();
                })
            })
            .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                down.update(cx, |state, cx| {
                    state.lens.press(event.position);
                    cx.notify();
                })
            })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                up.update(cx, |state, cx| {
                    state.release_pointer(true);
                    cx.notify();
                })
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                outside.update(cx, |state, cx| {
                    if state.lens.is_pressed() {
                        state.release_pointer(false);
                        cx.notify();
                    }
                })
            })
            .on_click(move |event, window, cx| {
                if matches!(event, ClickEvent::Keyboard(_)) {
                    state.update(cx, |state, cx| {
                        state.lens.flash = 0.18;
                        cx.notify();
                    });
                }
                if let Some(callback) = &self.on_click {
                    crate::overlay::at_trigger(state.read(cx).bounds, window, cx, |w, cx| {
                        callback(event, w, cx)
                    });
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_motion_keeps_ghost_fill_and_lift_until_release() {
        let button = Button::new("ghost").variant(ButtonVariant::Ghost);
        for theme in [Theme::light(), Theme::dark()] {
            for inside in [true, false] {
                let mut state = ButtonState {
                    hovered: true,
                    ..Default::default()
                };
                state.lift.set(1.);
                state.lens.press(point(px(10.), px(10.)));
                let initial = button.variant.colors(theme, state.highlighted());
                state.lens.drag(point(px(11.), px(10.)), true);
                state.hovered = false;
                state.advance(&button, false, 1. / 60.);
                assert_eq!(button.variant.colors(theme, state.highlighted()), initial);
                assert_eq!(state.lift.value, 1.);
                state.release_pointer(inside);
                assert_eq!(state.highlighted(), inside);
            }
        }
    }

    #[test]
    fn icon_sizes_are_square_and_follow_text_sizes() {
        use ButtonSize::*;
        for (text, icon, height) in [
            (Xs, IconXs, 32.),
            (Sm, IconSm, 36.),
            (Default, Icon, 40.),
            (Lg, IconLg, 44.),
        ] {
            assert_eq!(text.height(), height);
            assert_eq!(icon.height(), height);
            assert!(!text.square() && icon.square());
            assert!(text.padding(true) < text.padding(false));
            assert_eq!(icon.padding(true), 0.);
        }
    }

    #[test]
    fn disabled_and_loading_cancel_the_press_and_remove_activation() {
        for button in [
            Button::new("a").disabled(true),
            Button::new("b").loading(true),
        ] {
            assert!(!button.enabled());
            let mut state = ButtonState::default();
            state.lens.press(point(px(0.), px(0.)));
            state.advance(&button, false, 1. / 60.);
            assert!(!state.lens.is_pressed());
            assert_eq!(state.angle > 0., button.loading);
        }
        assert!(Button::new("b").enabled());
    }

    #[test]
    fn width_can_reverse_during_loading_then_settle() {
        let mut state = ButtonState::default();
        let button = Button::new("save").animate_width(true);
        assert!(!state.measure(92.));
        assert!(state.measure(150.));
        let button = button.loading(true);
        assert!(state.advance(&button, false, 1. / 60.));
        assert!((92. ..150.).contains(&state.width.value));
        assert!(state.measure(92.));
        let button = button.loading(false);
        for _ in 0..120 {
            if !state.advance(&button, false, 1. / 60.) {
                assert_eq!(state.width.value, 92.);
                assert_eq!(state.slide.value, 0.);
                return;
            }
        }
        panic!("button never settled");
    }

    #[test]
    fn reduced_motion_uses_a_static_loading_indicator_and_natural_width() {
        let mut state = ButtonState::default();
        let button = Button::new("save").loading(true);
        state.measure(80.);
        state.measure(124.);
        assert!(!state.advance(&button, true, 1. / 60.));
        assert_eq!(state.target, None);
        assert_eq!(state.slide.value, 1.);
        assert_eq!(state.angle, 0.);
    }
}

#[cfg(test)]
mod style_tests {
    use super::*;
    #[test]
    fn custom_metrics_override_only_requested_defaults() {
        let button = Button::new("action")
            .variant(ButtonVariant::Outline)
            .size(ButtonSize::Lg);
        assert_eq!(
            button.metrics(),
            (
                px(44.),
                Edges {
                    left: px(24.),
                    right: px(24.),
                    ..Default::default()
                },
                true
            )
        );
        assert!(button.shadows.is_none());
        let shadow = gpui::BoxShadow::new(px(0.), px(1.), white()).inset();
        let button = button.shadows(vec![shadow.clone()]);
        assert_eq!(button.shadows.as_deref(), Some([shadow].as_slice()));
        let button = button.style(ButtonStyle {
            borderless: true,
            height: Some(px(38.)),
            padding: Some(px(7.).into()),
            ..Default::default()
        });
        assert_eq!(button.metrics(), (px(38.), px(7.).into(), false));
    }
}
