//! Closing previews contain only display data. Never hold the live body,
//! an editor, a focus handle or a command across dismissal.
use crate::Theme;
use gpui::{App, Bounds, Div, FontWeight, Pixels, SharedString, Window, div, prelude::*, px};
use gpui_component::ElementExt;
use std::{cell::RefCell, rc::Rc};

#[derive(Clone)]
pub(super) struct Preview {
    full: bool,
    pictures: Rc<RefCell<Vec<Picture>>>,
}

struct Recording(Preview);
impl gpui::Global for Recording {}

pub(super) enum Kind {
    Caption,
    Input,
    Select,
    Textarea,
}

struct Picture {
    rect: Bounds<Pixels>,
    mask: Bounds<Pixels>,
    paint: Box<dyn Fn(Theme) -> Div>,
}

// Prepaint visits siblings in order. Bracket the body (or the entire
// content) so controls behind it and adjacent panels are never recorded.
impl Preview {
    pub fn new(full: bool) -> Self {
        Self {
            full,
            pictures: Default::default(),
        }
    }

    pub fn begin(self, parent: gpui::Stateful<Div>) -> gpui::Stateful<Div> {
        parent.on_prepaint(move |_, _, cx| cx.set_global(Recording(self)))
    }

    pub fn end(parent: gpui::Stateful<Div>) -> gpui::Stateful<Div> {
        parent.on_prepaint(|_, _, cx| {
            if cx.has_global::<Recording>() {
                cx.remove_global::<Recording>();
            }
        })
    }

    fn push(&self, rect: Bounds<Pixels>, w: &Window, paint: impl Fn(Theme) -> Div + 'static) {
        let mask = w.content_mask().bounds;
        if mask.intersects(&rect) {
            self.pictures.borrow_mut().push(Picture {
                rect,
                mask,
                paint: Box::new(paint),
            });
        }
    }

    pub fn draw(&self, panel: Bounds<Pixels>, t: Theme) -> Div {
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .children(self.pictures.borrow().iter().map(|picture| {
                let p = picture.mask.origin - panel.origin;
                let inside = picture.rect.origin - picture.mask.origin;
                div()
                    .absolute()
                    .left(p.x)
                    .top(p.y)
                    .w(picture.mask.size.width)
                    .h(picture.mask.size.height)
                    .overflow_hidden()
                    .child(
                        (picture.paint)(t)
                            .absolute()
                            .m_0()
                            .left(inside.x)
                            .top(inside.y)
                            .w(picture.rect.size.width)
                            .h(picture.rect.size.height),
                    )
            }))
    }
}

/// A passive visual for a dialog with `preview_content(true)`. Build it only
/// from owned display values. Place handlers, IDs and focus on the *result*
/// so they unmount immediately and are never rebuilt on a closing frame.
/// For example, `dialog_picture(|| div().child("Details")).id("details")`.
pub fn dialog_picture(render: impl Fn() -> Div + 'static) -> Div {
    dialog_preview(render(), render)
}

/// Replace a live element with a passive picture during dismissal. The
/// factory must follow the same restrictions as [dialog_picture]. This is
/// useful for selectable text, or for replacing sensitive text with bullets.
pub fn dialog_preview(mut live: Div, render: impl Fn() -> Div + 'static) -> Div {
    let borders = live.style().border_widths.clone();
    live.on_prepaint(move |rect, w, cx| {
        let rect = rect.extend(gpui::Edges {
            left: borders.left.unwrap_or_default().to_pixels(w.rem_size()),
            top: borders.top.unwrap_or_default().to_pixels(w.rem_size()),
            right: borders.right.unwrap_or_default().to_pixels(w.rem_size()),
            bottom: borders.bottom.unwrap_or_default().to_pixels(w.rem_size()),
        });
        picture(cx, w, rect, render)
    })
}

pub(super) fn picture(
    cx: &App,
    w: &Window,
    rect: Bounds<Pixels>,
    render: impl Fn() -> Div + 'static,
) {
    if let Some(Recording(preview)) = cx.try_global::<Recording>()
        && preview.full
    {
        let text = w.text_style();
        preview.push(rect, w, move |_| {
            render()
                .font(text.font())
                .text_color(text.color)
                .text_size(text.font_size)
                .line_height(text.line_height)
        });
    }
}

pub(super) fn record(
    cx: &App,
    w: &Window,
    rect: Bounds<Pixels>,
    kind: Kind,
    text: impl FnOnce() -> SharedString,
) {
    if let Some(Recording(preview)) = cx.try_global::<Recording>() {
        let text = text();
        let rect = if preview.full && !matches!(kind, Kind::Caption) {
            rect.dilate(px(1.))
        } else {
            rect
        };
        preview.push(rect, w, move |t| {
            let row = div()
                .flex()
                .items_center()
                .overflow_hidden()
                .text_size(px(14.));
            match kind {
                Kind::Caption => row.font_weight(FontWeight::MEDIUM).child(text.clone()),
                _ => row
                    .border_1()
                    .border_color(t.border)
                    .rounded_full()
                    .bg(t.card)
                    .when(matches!(kind, Kind::Textarea), |el| {
                        el.rounded(px(crate::theme::RADIUS_MD)).items_start().pt_2()
                    })
                    .px_3()
                    .text_size(px(15.))
                    .justify_between()
                    .child(div().truncate().child(text.clone()))
                    .when(matches!(kind, Kind::Select), |el| el.child("▾")),
            }
        });
    }
}
