use gpui::{App, Global, SharedString};

/// Built-in visible and accessibility text. Applications supply their own
/// content, including placeholders and validation messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LabelKey {
    Menu,
    Select,
    Close,
    Cancel,
    SortedAscending,
    SortedDescending,
    Unsorted,
    Loading,
    EmptyTable,
    #[cfg(feature = "labs")]
    Back,
    #[cfg(feature = "labs")]
    ExpandSidebar,
    #[cfg(feature = "labs")]
    CollapseSidebar,
    #[cfg(feature = "labs")]
    Collapse,
    #[cfg(feature = "labs")]
    Pending,
    #[cfg(feature = "labs")]
    Running,
    #[cfg(feature = "labs")]
    Success,
    #[cfg(feature = "labs")]
    Error,
    #[cfg(feature = "labs")]
    Thinking,
    #[cfg(feature = "labs")]
    Responding,
    #[cfg(feature = "labs")]
    Stop,
    #[cfg(feature = "labs")]
    Send,
    #[cfg(feature = "labs")]
    Message,
    #[cfg(feature = "labs")]
    JumpToLatest,
    #[cfg(feature = "labs")]
    NewReplies(usize),
}

struct Labels(Box<dyn Fn(LabelKey) -> Option<SharedString>>);
impl Global for Labels {}

/// Install a translator for every window. Return `None` to use the English
/// default for a key. Per-component overrides take precedence.
pub fn set_labels(cx: &mut App, translate: impl Fn(LabelKey) -> Option<SharedString> + 'static) {
    cx.set_global(Labels(Box::new(translate)));
    cx.refresh_windows();
}

impl LabelKey {
    pub(crate) fn text(self, cx: &App) -> SharedString {
        cx.try_global::<Labels>()
            .and_then(|labels| (labels.0)(self))
            .unwrap_or_else(|| match self {
                LabelKey::Menu => "Menu".into(),
                LabelKey::Select => "Select".into(),
                LabelKey::Close => "Close".into(),
                LabelKey::Cancel => "Cancel".into(),
                LabelKey::SortedAscending => "Sorted ascending".into(),
                LabelKey::SortedDescending => "Sorted descending".into(),
                LabelKey::Unsorted => "Unsorted".into(),
                LabelKey::Loading => "Loading".into(),
                LabelKey::EmptyTable => "Nothing here yet".into(),
                #[cfg(feature = "labs")]
                LabelKey::Back => "Back".into(),
                #[cfg(feature = "labs")]
                LabelKey::ExpandSidebar => "Expand sidebar".into(),
                #[cfg(feature = "labs")]
                LabelKey::CollapseSidebar => "Collapse sidebar".into(),
                #[cfg(feature = "labs")]
                LabelKey::Collapse => "Collapse".into(),
                #[cfg(feature = "labs")]
                LabelKey::Pending => "Pending".into(),
                #[cfg(feature = "labs")]
                LabelKey::Running => "Running".into(),
                #[cfg(feature = "labs")]
                LabelKey::Success => "Success".into(),
                #[cfg(feature = "labs")]
                LabelKey::Error => "Error".into(),
                #[cfg(feature = "labs")]
                LabelKey::Thinking => "Thinking".into(),
                #[cfg(feature = "labs")]
                LabelKey::Responding => "Responding".into(),
                #[cfg(feature = "labs")]
                LabelKey::Stop => "Stop".into(),
                #[cfg(feature = "labs")]
                LabelKey::Send => "Send".into(),
                #[cfg(feature = "labs")]
                LabelKey::Message => "Message the agent".into(),
                #[cfg(feature = "labs")]
                LabelKey::JumpToLatest => "Jump to latest".into(),
                #[cfg(feature = "labs")]
                LabelKey::NewReplies(count) => format!("New replies ({count})").into(),
            })
    }
}
