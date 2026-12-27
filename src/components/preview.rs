//! A dismissed body can own arbitrary event handlers and editors.
//! Record only geometry and display text, never a callback, editor or focus handle.
use crate::Theme;
use gpui::{App, Bounds, Div, FontWeight, Pixels, SharedString, div, prelude::*, px};
use gpui_component::ElementExt;
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Default)]
pub(super) struct Preview(Rc<RefCell<Vec<Field>>>);

struct Recording(Preview);
impl gpui::Global for Recording {}

pub(super) enum Kind {
    Caption,
    Input,
    Select,
    Textarea,
}
struct Field {
    rect: Bounds<Pixels>,
    kind: Kind,
    text: SharedString,
}

// Prepaint visits siblings in order. Bracket the body with zero-layout
// canvases, so neither adjacent panels nor controls behind it are recorded.
impl Preview {
    pub fn body(self, parent: gpui::Stateful<Div>, body: gpui::AnyElement) -> gpui::Stateful<Div> {
        parent
            .on_prepaint(move |_, _, cx| cx.set_global(Recording(self)))
            .child(body)
            .on_prepaint(|_, _, cx| {
                if cx.has_global::<Recording>() {
                    cx.remove_global::<Recording>();
                }
            })
    }

    pub fn draw(&self, panel: Bounds<Pixels>, t: Theme) -> Div {
        let data = self.0.borrow();
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .children(data.iter().map(|field| {
                let p = field.rect.origin - panel.origin;
                let row = div()
                    .absolute()
                    .left(p.x)
                    .top(p.y)
                    .w(field.rect.size.width)
                    .h(field.rect.size.height)
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .text_size(px(14.));
                match field.kind {
                    Kind::Caption => row
                        .font_weight(FontWeight::MEDIUM)
                        .child(field.text.clone()),
                    _ => row
                        .border_1()
                        .border_color(t.border)
                        .rounded_full()
                        .bg(t.card)
                        .when(matches!(field.kind, Kind::Textarea), |el| {
                            el.rounded(px(crate::theme::RADIUS_MD)).items_start().pt_2()
                        })
                        .px_3()
                        .text_size(px(15.))
                        .justify_between()
                        .child(div().truncate().child(field.text.clone()))
                        .when(matches!(field.kind, Kind::Select), |el| el.child("▾")),
                }
            }))
    }
}

pub(super) fn record(
    cx: &App,
    rect: Bounds<Pixels>,
    kind: Kind,
    text: impl FnOnce() -> SharedString,
) {
    if let Some(Recording(preview)) = cx.try_global::<Recording>() {
        preview.0.borrow_mut().push(Field {
            rect,
            kind,
            text: text(),
        });
    }
}
