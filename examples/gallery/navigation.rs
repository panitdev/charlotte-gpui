use charlotte_gpui::{
    OverlayStack, Theme,
    labs::{ActionRow, ActionRowGroup, Collapsible, Sidebar, SidebarItem, SidebarSection},
};
use gpui::{Context, FontWeight, SharedString, Window, div, prelude::*, px};

pub struct Navigation {
    pub theme: Theme,
    page: SharedString,
    selected: Option<SharedString>,
}

impl Navigation {
    pub fn new(_: OverlayStack, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self {
            theme: Theme::light(),
            page: "Account".into(),
            selected: None,
        }
    }
}
impl Render for Navigation {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let item = |label: &'static str| SidebarItem::new(label, label).active(self.page == label);
        let sidebar = Sidebar::new(
            "settings-nav",
            vec![
                SidebarSection::new(
                    "account",
                    vec![
                        item("Account")
                            .icon("◎")
                            .children(vec![item("Notifications"), item("Appearance")])
                            .default_open(true),
                        item("Security").icon("◇").submenu(vec![SidebarSection::new(
                            "security",
                            vec![
                                item("Sign-in methods").icon("⌘"),
                                item("Sessions").icon("◷"),
                            ],
                        )]),
                    ],
                ),
                SidebarSection::new(
                    "workspace",
                    vec![item("Billing").icon("▤"), item("Advanced")],
                )
                .label("Workspace")
                .collapsible(true),
            ],
        )
        .theme(t)
        .collapsible(true)
        .on_select(cx.listener(|this, key: &SharedString, _, cx| {
            this.page = if key == "Security" {
                "Sign-in methods".into()
            } else {
                key.clone()
            };
            this.selected = None;
            cx.notify();
        }));
        let rows = match self.page.as_ref() {
            "Notifications" => [
                ("✉", "Email", "Weekly summaries"),
                ("◷", "Reminders", "Upcoming events"),
            ],
            "Appearance" => [
                ("◐", "Theme", "Follow system settings"),
                ("Aa", "Font", "System default"),
            ],
            "Sign-in methods" => [
                ("⌘", "Password", "Change your password"),
                ("◇", "Passkeys", "Unavailable on this device"),
            ],
            "Sessions" => [
                ("▣", "Desktop", "Current session"),
                ("↗", "Sign out", "End this session on this device"),
            ],
            "Billing" => [
                ("▤", "Payment method", "Manage your card"),
                ("◷", "History", "Past invoices"),
            ],
            "Advanced" => [
                ("↓", "Export", "Download your data"),
                ("×", "Delete account", "This cannot be undone"),
            ],
            _ => [
                ("◎", "Profile", "Name, username and email"),
                ("✉", "Contact", "Manage email addresses"),
            ],
        };
        let mut group = ActionRowGroup::new().theme(t);
        for (icon, label, desc) in rows {
            let danger = matches!(label, "Sign out" | "Delete account");
            group = group.child(
                ActionRow::new(label, label)
                    .theme(t)
                    .icon(icon)
                    .description(desc)
                    .chevron(!danger)
                    .destructive(danger)
                    .disabled(label == "Passkeys")
                    .on_select(cx.listener(move |this, _, _, cx| {
                        this.selected = Some(label.into());
                        cx.notify();
                    })),
            );
        }

        let status = self.selected.as_ref().map_or_else(
            || "No action selected".to_owned(),
            |s| format!("Selected {s}"),
        );
        let about = Collapsible::new("details", "About this preview")
            .theme(t)
            .full_width(true)
            .child(
                div()
                    .text_size(px(14.))
                    .text_color(t.muted_foreground)
                    .child("Select a row to preview its action. No account settings will change."),
            );
        let detail = div()
            .flex_1()
            .min_w_0()
            .p(px(28.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                div()
                    .text_size(px(22.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.page.clone()),
            )
            .child(group)
            .child(about)
            .child(
                div()
                    .text_color(t.muted_foreground)
                    .text_size(px(14.))
                    .child(status),
            );
        div()
            .flex()
            .w_full()
            .h(px(420.))
            .rounded(px(18.))
            .overflow_hidden()
            .border_1()
            .border_color(t.border)
            .child(sidebar)
            .child(detail)
    }
}
