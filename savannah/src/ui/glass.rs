//! The tint of the sidebar's glass, for each Space: its colour, the theme's or one picked, and how
//! strong it is (`glassTints`). It is set in the theme editor (`glass_tint.rs`), and Ardia's one
//! slider for all of them, whose strength a Space has until it is given its own, is out of Settings.

use std::sync::atomic::{AtomicU32, Ordering};

use ardia_state::profiles::Profile;
use ardia_theme::savannah::GlassTint;
use ardia_theme::{RgbaColor, Theme};

/// Ardia's setting, in hundredths, as the last Space was drawn with it: the editor can't ask for it.
static ARDIAS: AtomicU32 = AtomicU32::new(0);

pub fn ardias() -> f32 {
    ARDIAS.load(Ordering::Relaxed) as f32
}

/// Whether Ardia's Settings still show this row about glass.
pub fn keeps(row: &str) -> bool {
    row != "appearance.glassTint" || !super::on(|_| true)
}

fn of(profile: Option<&Profile>) -> Option<GlassTint> {
    super::get().glass_tint(profile?.id.as_str())
}

/// `theme` with the colour picked for the glass of its Space.
pub fn coloured(theme: Theme, profile: Option<&Profile>, incognito: bool) -> Theme {
    let tint = of(profile).filter(|_| !incognito);
    Theme { glass: tint.filter(|tint| tint.own).map(GlassTint::colour), ..theme }
}

/// How strong the tint is, from 0 to 1.
pub fn strength(ardias: f32, profile: Option<&Profile>, incognito: bool) -> f32 {
    if profile.is_some() {
        ARDIAS.store((ardias * 100.0).round() as u32, Ordering::Relaxed);
    }
    of(profile).filter(|_| !incognito).map_or(ardias, |tint| tint.strength / 100.0)
}

/// How much thicker a colour picked lies on the glass at full strength: at Ardia's, black is grey.
const THICKER: f32 = 0.45;

/// Ardia's glass, `made` of its resting colour and the one it is tinted towards.
pub fn tinted(theme: &Theme, tint: f32, made: impl FnOnce(RgbaColor) -> RgbaColor) -> RgbaColor {
    let Some(picked) = theme.glass else {
        return made(theme.hue());
    };
    let glass = made(picked);
    glass.with_alpha((glass.a + THICKER * tint * tint).min(1.0))
}

#[cfg(test)]
mod tests {
    use ardia_theme::ThemeFamily;

    use super::*;
    use crate::primitives::glass::{GlassState, control_glass_tint};

    #[test]
    fn the_glass_takes_the_colour_picked_and_black_is_dark() {
        let picked = |shade| GlassTint { own: true, hue: 120.0, vivid: 80.0, shade, strength: 80.0 }.colour();
        for dark in [true, false] {
            let plain = Theme::preset(ThemeFamily::Incognito, dark);
            let green = Theme { glass: Some(picked(50.0)), ..plain.clone() };
            let black = Theme { glass: Some(picked(0.0)), ..plain.clone() };
            let glass = |theme| control_glass_tint(theme, GlassState::Rest, 0.8);
            let shown = glass(&green);
            assert!(shown.g > shown.r && shown.g > shown.b, "{shown:?}");
            assert!(shown.a > glass(&plain).a);
            let over = glass(&black).over(RgbaColor::WHITE);
            assert!(over.r < 0.65, "{over:?}");
            let none = |theme| control_glass_tint(theme, GlassState::Rest, 0.0);
            assert_eq!(none(&black), none(&plain));
            assert_eq!(green.sidebar_ink().glass, green.glass);
        }
    }
}
