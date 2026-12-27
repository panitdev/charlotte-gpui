#![doc = include_str!("../README.md")]

pub mod components;
pub mod glass;
pub mod motion;
pub mod overlay;
pub mod text;
pub mod theme;

pub use components::{
    AlertDialog, Button, ButtonSize, ButtonVariant, Card, CardHeader, CellAlign, CheckState,
    Checkbox, Dialog, DropdownMenu, Input, Label, Select, SortDirection, Switch, Table,
    TableColumn, TableDensity, TableRow, TableVariant, Textarea, ToggleSize,
};
pub use overlay::{OverlayHost, OverlayStack};
pub use text::{InputState, TextEvent, TextareaState};
pub use theme::Theme;

/// Experimental components available with the `labs` feature.
#[cfg(feature = "labs")]
pub mod labs;

/// Wrap the top-level view in this root to provide keyboard navigation and editor services.
pub use gpui_component::Root;

/// Call once at startup before constructing text fields. Apps already initializing
/// gpui-component can skip this and call `Theme::apply` directly.
pub fn init(cx: &mut gpui::App) {
    gpui_component::init(cx);
    Theme::light().apply(cx);
}

#[cfg(all(test, target_os = "linux"))]
mod window_tests;
