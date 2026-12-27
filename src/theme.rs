//! Charlotte's semantic colors and dimensions at a 16px root size.
//! The sRGB values are stored here so builds need no CSS or source checkout.

use gpui::{BoxShadow, Font, FontFallbacks, Hsla, black, font, hsla, px, rgb, white};
use std::sync::LazyLock;

pub const RADIUS_SM: f32 = 6.;
pub const RADIUS_MD: f32 = 8.;
pub const RADIUS_LG: f32 = 10.;
pub const RADIUS_XL: f32 = 14.;
pub const BORDER_WIDTH: f32 = 1.;
pub const RING_WIDTH: f32 = 3.;

/// Storybook uses the system UI stack when no Geist variable is supplied.
pub fn sans() -> Font {
    static FONT: LazyLock<Font> = LazyLock::new(|| Font {
        fallbacks: Some(FontFallbacks::from_fonts(vec![
            "Noto Sans".into(),
            "Noto Sans CJK KR".into(),
            "sans-serif".into(),
        ])),
        ..Font::default()
    });
    FONT.clone()
}

pub fn mono() -> Font {
    static FONT: LazyLock<Font> = LazyLock::new(|| Font {
        fallbacks: Some(FontFallbacks::from_fonts(vec![
            "Noto Sans Mono".into(),
            "monospace".into(),
        ])),
        ..font("SFMono-Regular")
    });
    FONT.clone()
}

/// Button drop shadow. The outline variant uses 4% opacity, solid fills use 10%.
pub fn shadow(opacity: f32) -> BoxShadow {
    BoxShadow::new(px(0.), px(1.), black().opacity(opacity)).blur_radius(px(2.))
}

const fn gray(byte: u8) -> Hsla {
    hsla(0., 0., byte as f32 / 255., 1.)
}

const NEUTRAL_50: Hsla = gray(250);
const NEUTRAL_100: Hsla = gray(245);
const NEUTRAL_200: Hsla = gray(229);
const NEUTRAL_400: Hsla = gray(161);
const NEUTRAL_500: Hsla = gray(115);
const NEUTRAL_800: Hsla = gray(38);
const NEUTRAL_900: Hsla = gray(23);
const NEUTRAL_950: Hsla = gray(10);
const RED_600: u32 = 0xe7000b;
const RED_400: u32 = 0xff6467;
const BLUE_700: u32 = 0x1447e6;

/// Each field corresponds to a custom property in `packages/theme/theme.css`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Theme {
    pub is_dark: bool,
    pub background: Hsla,
    pub foreground: Hsla,
    pub card: Hsla,
    pub card_foreground: Hsla,
    pub popover: Hsla,
    pub popover_foreground: Hsla,
    pub primary: Hsla,
    pub primary_foreground: Hsla,
    pub secondary: Hsla,
    pub secondary_foreground: Hsla,
    pub muted: Hsla,
    pub muted_foreground: Hsla,
    pub accent: Hsla,
    pub accent_foreground: Hsla,
    pub destructive: Hsla,
    pub border: Hsla,
    pub input: Hsla,
    pub ring: Hsla,
    pub sidebar: Hsla,
    pub sidebar_foreground: Hsla,
    pub sidebar_primary: Hsla,
    pub sidebar_primary_foreground: Hsla,
    pub sidebar_accent: Hsla,
    pub sidebar_accent_foreground: Hsla,
    pub sidebar_border: Hsla,
    pub sidebar_ring: Hsla,
}

impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}

impl Theme {
    /// Customize any palette tokens, starting with a complete light or dark theme.
    pub fn customize(mut self, edit: impl FnOnce(&mut Self)) -> Self {
        edit(&mut self);
        self
    }

    pub fn light() -> Self {
        Self {
            is_dark: false,
            background: white(),
            foreground: NEUTRAL_950,
            card: white(),
            card_foreground: NEUTRAL_950,
            popover: white(),
            popover_foreground: NEUTRAL_950,
            primary: NEUTRAL_900,
            primary_foreground: NEUTRAL_50,
            secondary: NEUTRAL_100,
            secondary_foreground: NEUTRAL_900,
            muted: NEUTRAL_100,
            muted_foreground: NEUTRAL_500,
            accent: NEUTRAL_100,
            accent_foreground: NEUTRAL_900,
            destructive: rgb(RED_600).into(),
            border: NEUTRAL_200,
            input: NEUTRAL_200,
            ring: NEUTRAL_400,
            sidebar: NEUTRAL_50,
            sidebar_foreground: NEUTRAL_950,
            sidebar_primary: NEUTRAL_900,
            sidebar_primary_foreground: NEUTRAL_50,
            sidebar_accent: NEUTRAL_100,
            sidebar_accent_foreground: NEUTRAL_900,
            sidebar_border: NEUTRAL_200,
            sidebar_ring: NEUTRAL_400,
        }
    }

    pub fn dark() -> Self {
        Self {
            is_dark: true,
            background: NEUTRAL_950,
            foreground: NEUTRAL_50,
            card: NEUTRAL_900,
            card_foreground: NEUTRAL_50,
            popover: NEUTRAL_900,
            popover_foreground: NEUTRAL_50,
            primary: NEUTRAL_200,
            primary_foreground: NEUTRAL_900,
            secondary: NEUTRAL_800,
            secondary_foreground: NEUTRAL_50,
            muted: NEUTRAL_800,
            muted_foreground: NEUTRAL_400,
            accent: NEUTRAL_800,
            accent_foreground: NEUTRAL_50,
            destructive: rgb(RED_400).into(),
            border: white().opacity(0.10),
            input: white().opacity(0.15),
            ring: NEUTRAL_500,
            sidebar: NEUTRAL_900,
            sidebar_foreground: NEUTRAL_50,
            sidebar_primary: rgb(BLUE_700).into(),
            sidebar_primary_foreground: NEUTRAL_50,
            sidebar_accent: NEUTRAL_800,
            sidebar_accent_foreground: NEUTRAL_50,
            sidebar_border: white().opacity(0.10),
            sidebar_ring: NEUTRAL_500,
        }
    }

    /// Sync app-wide editor colors when the app changes its palette.
    /// Call outside render. The underlying editing engine shares a global theme.
    /// Initialize once with [crate::init] or `gpui_component::init` first.
    ///
    /// # Panics
    /// Panics if the gpui-component theme has not been initialized.
    pub fn apply(self, cx: &mut gpui::App) {
        use gpui_component::{Theme as EditorTheme, ThemeMode};
        let mode = if self.is_dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        if EditorTheme::global(cx).mode != mode {
            EditorTheme::change(mode, None, cx);
        }
        EditorTheme::update(cx, |theme| {
            let colors = &mut theme.colors;
            colors.background = self.background;
            colors.foreground = self.foreground;
            colors.primary = self.primary;
            colors.primary_foreground = self.primary_foreground;
            colors.muted = self.muted;
            colors.muted_foreground = self.muted_foreground;
            colors.caret = self.foreground;
            colors.selection = self.primary.opacity(0.20);
            colors.border = self.border;
            colors.input = self.input;
            colors.ring = self.ring;
        });
    }

    pub fn focus_ring(&self, destructive: bool) -> BoxShadow {
        let color = if destructive {
            self.destructive
                .opacity(if self.is_dark { 0.4 } else { 0.2 })
        } else {
            self.ring.opacity(0.5)
        };
        BoxShadow::new(px(0.), px(0.), color).spread_radius(px(RING_WIDTH))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Convert OKLCH via OKLab and linear sRGB. Only the stored results ship.
    fn oklch(lightness: f64, chroma: f64, degrees: f64, alpha: f32) -> Hsla {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let (a, b) = (chroma * cos, chroma * sin);
        let l = (lightness + 0.3963377774 * a + 0.2158037573 * b).powi(3);
        let m = (lightness - 0.1055613458 * a - 0.0638541728 * b).powi(3);
        let s = (lightness - 0.0894841775 * a - 1.2914855480 * b).powi(3);
        let channel = |linear: f64| {
            let encoded = if linear <= 0.0031308 {
                12.92 * linear
            } else {
                1.055 * linear.powf(1. / 2.4) - 0.055
            };
            (255. * encoded.clamp(0., 1.)).round() as u32
        };
        let r = channel(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s);
        let g = channel(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s);
        let b = channel(-0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s);
        Hsla::from(rgb(r << 16 | g << 8 | b)).opacity(alpha)
    }

    #[test]
    fn palette_matches_css_and_preserves_alpha() {
        let light = Theme::light();
        let dark = Theme::dark();
        for (token, value) in [
            (light.background, 1.),
            (light.foreground, 0.145),
            (light.primary, 0.205),
            (light.primary_foreground, 0.985),
            (light.secondary, 0.97),
            (light.border, 0.922),
            (dark.secondary, 0.269),
            (dark.ring, 0.556),
            (dark.muted_foreground, 0.708),
        ] {
            assert_eq!(token, oklch(value, 0., 0., 1.));
        }
        assert_eq!(dark.border, oklch(1., 0., 0., 0.10));
        assert_eq!(dark.input, oklch(1., 0., 0., 0.15));
        assert_eq!(dark.sidebar_border, dark.border);
        assert_eq!(light.sidebar_primary, light.primary);
        assert_eq!(dark.sidebar_primary, oklch(0.488, 0.243, 264.376, 1.));
        // Both reds lie outside sRGB. Clipping matches Chromium 159's
        // sRGB canvas readback (#e7000b and #ff6467).
        assert_eq!(light.destructive, oklch(0.577, 0.245, 27.325, 1.));
        assert_eq!(dark.destructive, oklch(0.704, 0.191, 22.216, 1.));
    }

    #[test]
    fn focus_rings_use_theme_specific_opacity() {
        for (theme, opacity) in [(Theme::light(), 0.2), (Theme::dark(), 0.4)] {
            assert_eq!(theme.focus_ring(false).color, theme.ring.opacity(0.5));
            assert_eq!(
                theme.focus_ring(true).color,
                theme.destructive.opacity(opacity)
            );
            assert_eq!(theme.focus_ring(true).spread_radius, px(3.));
        }
    }
}
