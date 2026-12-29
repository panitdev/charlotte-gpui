use gpui::{
    AnyElement, App, Div, ElementId, FocusHandle, FontWeight, Window, div, prelude::*, relative,
};
use gpui_component::ElementExt;

/// A field caption. Pass the same focus handle to the editor and the label.
#[derive(IntoElement)]
pub struct Label {
    id: ElementId,
    content: Div,
    caption: Option<gpui::SharedString>,
    target: Option<FocusHandle>,
    disabled: bool,
}

impl Label {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            content: div()
                .flex()
                .items_center()
                .gap_2()
                .text_sm()
                .line_height(relative(1.))
                .font_weight(FontWeight::MEDIUM),
            caption: None,
            target: None,
            disabled: false,
        }
    }

    pub fn for_control(mut self, target: &FocusHandle) -> Self {
        self.target = Some(target.clone());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl ParentElement for Label {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        for mut el in elements {
            if self.caption.is_none() {
                self.caption = el
                    .downcast_mut::<gpui::SharedString>()
                    .cloned()
                    .or_else(|| el.downcast_mut::<&'static str>().map(|s| (*s).into()));
            }
            self.content.extend([el]);
        }
    }
}

impl RenderOnce for Label {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let label = self
            .content
            .id(self.id)
            .when_some(self.caption, |el, text| {
                el.on_prepaint(move |rect, w, cx| {
                    super::preview::record(cx, w, rect, super::preview::Kind::Caption, || text)
                })
            });
        if self.disabled {
            return label.opacity(0.5).cursor_not_allowed();
        }
        label.when_some(self.target, |el, target| {
            el.cursor_pointer()
                .on_click(move |_, window, cx| target.focus(window, cx))
        })
    }
}
