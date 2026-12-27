//! Card sections own their horizontal padding. The outer card owns vertical spacing.
use crate::{Theme, theme::RADIUS_XL};
use gpui::{AnyElement, App, Div, FontWeight, Window, div, prelude::*, px};

#[derive(IntoElement)]
pub struct Card {
    body: Div,
    theme: Theme,
}

impl Default for Card {
    fn default() -> Self {
        Self::new()
    }
}

impl Card {
    pub fn new() -> Self {
        Self {
            body: div()
                .flex()
                .flex_col()
                .gap_6()
                .py_6()
                .border_1()
                .rounded(px(RADIUS_XL))
                .shadow_sm(),
            theme: Theme::default(),
        }
    }

    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    /// The title and description share one column. The action stays at the top right.
    pub fn header(title: impl IntoElement) -> CardHeader {
        CardHeader {
            title: title.into_any_element(),
            description: None,
            action: None,
            theme: Theme::default(),
            divider: false,
        }
    }

    pub fn content() -> Div {
        div().px_6()
    }

    pub fn footer() -> Div {
        div().flex().items_center().px_6()
    }

    pub fn divided_footer(theme: Theme) -> Div {
        Self::footer()
            .pt_6()
            .border_t_1()
            .border_color(theme.border)
    }
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.body.extend(elements);
    }
}

impl Styled for Card {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        self.body.style()
    }
}

impl RenderOnce for Card {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.body
            .bg(self.theme.card)
            .text_color(self.theme.card_foreground)
            .border_color(self.theme.border)
    }
}

#[derive(IntoElement)]
pub struct CardHeader {
    title: AnyElement,
    description: Option<AnyElement>,
    action: Option<AnyElement>,
    theme: Theme,
    divider: bool,
}

impl CardHeader {
    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    pub fn description(mut self, description: impl IntoElement) -> Self {
        self.description = Some(description.into_any_element());
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }

    pub fn divider(mut self, divider: bool) -> Self {
        self.divider = divider;
        self
    }
}

impl RenderOnce for CardHeader {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let copy = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(gpui::relative(1.))
                    .child(self.title),
            )
            .when_some(self.description, |el, text| {
                el.child(
                    div()
                        .text_sm()
                        .text_color(self.theme.muted_foreground)
                        .child(text),
                )
            });
        div()
            .flex()
            .items_start()
            .gap(px(6.))
            .px_6()
            .when(self.divider, |el| {
                el.pb_6().border_b_1().border_color(self.theme.border)
            })
            .child(copy)
            .when_some(self.action, |el, action| {
                el.child(div().flex_none().child(action))
            })
    }
}
