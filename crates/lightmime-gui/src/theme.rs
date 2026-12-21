//! Colours for the window, following the desktop's light or dark preference.
//! Taken from the brand palette in `assets/brand/README.md`.

use gpui::{App, Global, Hsla, SharedString, Window, WindowAppearance, rgb};

/// The brand's Night: the room behind the lights is dark in both appearances.
pub fn night() -> Hsla {
    rgb(0x0c0d18).into()
}

/// The brand's Paper: text on [`night`].
pub fn paper() -> Hsla {
    rgb(0xf4f2ff).into()
}

#[derive(Clone, Copy)]
pub struct Theme {
    /// The panel with the settings.
    pub bg: Hsla,
    /// Tiles, fields and plain buttons on the panel.
    pub surface: Hsla,
    /// Between sections.
    pub divider: Hsla,
    /// Around controls, and the unfilled part of sliders and switches.
    pub border: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    /// Text in the accent colour, with enough contrast on `bg`.
    pub link: Hsla,
    /// The main button; darker than `accent`, so white text on it is readable.
    pub primary: Hsla,
    pub primary_text: Hsla,
    pub knob: Hsla,
    pub danger: Hsla,
    pub danger_bg: Hsla,
}

/// Overrides the desktop's light or dark preference (used for screenshots).
pub struct ForceAppearance(pub WindowAppearance);

impl Global for ForceAppearance {}

impl Theme {
    pub fn of(window: &Window, cx: &App) -> Self {
        let appearance = cx
            .try_global::<ForceAppearance>()
            .map_or_else(|| window.appearance(), |force| force.0);
        match appearance {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::dark(),
            WindowAppearance::Light | WindowAppearance::VibrantLight => Self::light(),
        }
    }

    fn light() -> Self {
        Self {
            bg: rgb(0xffffff).into(),
            surface: rgb(0xf7f5ff).into(),
            divider: rgb(0xe9e6f7).into(),
            border: rgb(0xd3cfeb).into(),
            text: rgb(0x14152a).into(),
            muted: rgb(0x5d5f7d).into(),
            accent: rgb(0x7c5cff).into(),
            link: rgb(0x6341e0).into(),
            primary: rgb(0x6d4cf0).into(),
            primary_text: rgb(0xffffff).into(),
            knob: rgb(0xffffff).into(),
            danger: rgb(0xa81f45).into(),
            danger_bg: rgb(0xfdeaf0).into(),
        }
    }

    fn dark() -> Self {
        Self {
            bg: rgb(0x14152a).into(),
            surface: rgb(0x1c1d33).into(),
            divider: rgb(0x25263f).into(),
            border: rgb(0x363757).into(),
            text: rgb(0xf4f2ff).into(),
            muted: rgb(0xa3a4c4).into(),
            accent: rgb(0x8f74ff).into(),
            link: rgb(0xa78fff).into(),
            primary: rgb(0x6d4cf0).into(),
            primary_text: rgb(0xffffff).into(),
            knob: rgb(0xf4f2ff).into(),
            danger: rgb(0xff9ac9).into(),
            danger_bg: rgb(0x3a1a36).into(),
        }
    }
}

/// The font the window uses. gpui maps its default font to IBM Plex Sans on
/// Linux, which few systems have, so pick an installed UI font instead.
pub struct UiFont(pub SharedString);

impl Global for UiFont {}

impl UiFont {
    pub fn pick(cx: &App) -> Self {
        const PREFERRED: [&str; 9] = [
            "Adwaita Sans",
            "Cantarell",
            "Noto Sans",
            "Inter",
            "Ubuntu",
            "IBM Plex Sans",
            "DejaVu Sans",
            "Liberation Sans",
            "Roboto",
        ];
        let installed = cx.text_system().all_font_names();
        let family = PREFERRED
            .iter()
            .find(|name| installed.iter().any(|font| font == *name))
            .map_or_else(|| ".SystemUIFont".into(), |name| SharedString::from(*name));
        Self(family)
    }
}
