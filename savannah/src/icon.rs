//! The app's icon as the app itself draws it: the dunes and the sun of
//! `savannah/icons/savannah.icon`, in the colours of a profile. Pictures of the
//! choices in Settings are made beforehand, by `savannah/icons/make.py`.

use crate::color::{Oklab, RgbaColor, from_oklab};
use serde_json::{Value, json};

use crate::winter_icon::{SQUIRCLE_PATH, WinterMarkLayer};

mod shape;

/// What a choice is called. The ids are Ardia's, so one made before still counts.
pub fn name(id: &str) -> &'static str {
    match id.strip_suffix("-flat").unwrap_or(id) {
        "midnight" => "Night",
        "daylight" => "Noon",
        "plum" => "Dusk",
        "ocean" => "Dawn",
        "mono" => "Mono",
        "noir" => "Ember",
        _ => "Default",
    }
}

/// The colour a profile has picked for its icon. Switched off it is only remembered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconColor {
    pub on: bool,
    /// In degrees, evenly spaced to the eye.
    pub hue: f32,
    /// From grey to as colourful as the icon itself, in hundredths.
    pub vivid: f32,
}

impl IconColor {
    pub(super) fn from_json(color: &Value) -> Option<Self> {
        let number = |key: &str| color.get(key)?.as_f64().map(|value| value as f32);
        Some(Self {
            on: color.get("on")?.as_bool()?,
            hue: number("hue")?.clamp(0.0, 360.0),
            vivid: number("vivid").unwrap_or(100.0).clamp(0.0, 100.0),
        })
    }

    /// What the switch starts from: the colour the icon has in this profile's theme.
    pub fn of(accent: RgbaColor) -> Self {
        let Oklab { a, b, .. } = accent.to_oklab();
        let vivid = (a.hypot(b) / FULL * 100.0).min(100.0).round();
        Self { on: false, hue: b.atan2(a).to_degrees().rem_euclid(360.0).round(), vivid }
    }

    pub fn accent(self) -> RgbaColor {
        let (sin, cos) = self.hue.to_radians().sin_cos();
        let chroma = FULL * self.vivid / 100.0;
        RgbaColor::from_oklab(Oklab { l: 0.72, a: chroma * cos, b: chroma * sin }, 1.0)
    }
}

/// Keeps `color` for one profile's icon.
pub fn set_own(profile: &str, color: IconColor) -> bool {
    let IconColor { on, hue, vivid } = color;
    super::update(|doc| {
        super::child(doc, "iconColors")[profile] = json!({ "on": on, "hue": hue.round(), "vivid": vivid.round() });
    })
}

/// What the Dock's icon is tinted with in `profile`: its own colour, or else its theme's where
/// Ardia's setting has the icon follow that. Elsewhere than on a Mac nothing takes a tint.
pub fn seed(
    profile: &str,
    follows: bool,
    dark: bool,
    theme: impl FnOnce() -> Option<(RgbaColor, bool)>,
) -> Option<(RgbaColor, bool)> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    match super::get().icon_color(profile).filter(|color| color.on) {
        Some(color) => Some((color.accent(), dark)),
        None => follows.then(theme).flatten(),
    }
}

/// Two ends of a gradient, from top to bottom.
struct Ramp(String, String);

struct Colours {
    plate: Ramp,
    back: Ramp,
    front: Ramp,
    sun: Ramp,
    edge: f32,
    shade: f32,
}

/// How much of the sunlight the land keeps in a Space's colour, so it still belongs to its sun.
const SUNLIGHT: f32 = 0.12;
/// The least chroma that colours the icon fully.
const FULL: f32 = 0.12;

/// A Space's colour laid over the plate and the dunes. Every colour stays as light as it looks to
/// the eye, so no Space comes out neon or murky, and a grey Space leaves next to no colour.
pub struct SpaceTint {
    a: f32,
    b: f32,
    strength: f32,
}

impl SpaceTint {
    pub fn new(accent: RgbaColor) -> Self {
        let Oklab { a, b, .. } = accent.to_oklab();
        let chroma = a.hypot(b).max(1e-6);
        Self { a: a / chroma, b: b / chroma, strength: 0.85 * (chroma / FULL).min(1.0) }
    }

    pub fn over(&self, colour: RgbaColor) -> RgbaColor {
        let Oklab { l, a, b } = colour.to_oklab();
        let chroma = a.hypot(b) * self.strength * (1.0 - SUNLIGHT);
        let (a, b) = (self.a * chroma + a * SUNLIGHT, self.b * chroma + b * SUNLIGHT);
        let at = |part: f32| {
            let [r, g, b] = from_oklab([l, a * part, b * part].map(f64::from));
            let fits = [r, g, b].iter().all(|c| (-0.0005..=1.0005).contains(c));
            (fits, RgbaColor { r: r as f32, g: g as f32, b: b as f32, a: colour.a })
        };
        let (fits, whole) = at(1.0);
        if fits {
            return whole;
        }
        let (mut least, mut most) = (0.0, 1.0);
        for _ in 0..7 {
            let middle = (least + most) / 2.0;
            if at(middle).0 { least = middle } else { most = middle }
        }
        at(least).1
    }
}

/// The icon's own colours by day or by night, in a Space's colour. The sun stays a sun.
fn colours(accent: RgbaColor, dark: bool) -> Colours {
    let [plate, back, front, sun] = if dark { shape::NIGHT } else { shape::DAY };
    let tint = SpaceTint::new(accent);
    let land = |[top, foot]: [u32; 2]| {
        let hex = |colour| tint.over(RgbaColor::hex(colour)).to_hex_rgb();
        Ramp(hex(top), hex(foot))
    };
    let [top, foot] = match (accent.to_hsl().s < 0.06, dark) {
        (true, true) => [0xe4e4e4, 0x7c7c7c],
        (true, false) => [0xa2a2a2, 0x6a6a6a],
        _ => sun,
    };
    Colours {
        plate: land(plate),
        back: land(back),
        front: land(front),
        sun: Ramp(RgbaColor::hex(top).to_hex_rgb(), RgbaColor::hex(foot).to_hex_rgb()),
        edge: if dark { 0.30 } else { 0.55 },
        shade: if dark { 0.45 } else { 0.28 },
    }
}

fn gradient(id: &str, Ramp(top, foot): &Ramp, [from, to]: [i32; 2]) -> String {
    format!(
        r##"<linearGradient id="{id}" x1="0" y1="{from}" x2="0" y2="{to}" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="{top}"/><stop offset="1" stop-color="{foot}"/></linearGradient>"##
    )
}

impl Colours {
    /// What the layers are filled with.
    fn fills(&self) -> String {
        [
            gradient("sun", &self.sun, shape::SUN_REACH),
            gradient("back", &self.back, shape::BACK_REACH),
            gradient("front", &self.front, shape::FRONT_REACH),
            format!(
                r##"<linearGradient id="edge" x1="0" y1="0" x2="0" y2="1024" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#fff" stop-opacity="{}"/><stop offset="1" stop-color="#fff" stop-opacity="{}"/></linearGradient>"##,
                self.edge,
                self.edge * 0.6
            ),
            format!(
                r##"<filter id="shade" x="-20%" y="-20%" width="140%" height="150%"><feDropShadow dx="0" dy="10" stdDeviation="16" flood-color="#000" flood-opacity="{}"/></filter>"##,
                self.shade
            ),
        ]
        .concat()
    }
}

fn layer(layer: WinterMarkLayer) -> String {
    let (path, fill) = match layer {
        WinterMarkLayer::Sun => (shape::SUN, "sun"),
        WinterMarkLayer::Back => (shape::BACK, "back"),
        WinterMarkLayer::Front => (shape::FRONT, "front"),
    };
    format!(
        r##"<path d="{path}" fill="url(#{fill})" filter="url(#shade)"/><path d="{path}" stroke="url(#edge)" stroke-width="4"/>"##
    )
}

const LAYERS: [WinterMarkLayer; 3] =
    [WinterMarkLayer::Sun, WinterMarkLayer::Back, WinterMarkLayer::Front];

/// The whole icon, to the edge of its plate.
pub fn tile(accent: RgbaColor, dark: bool, size: u32) -> String {
    drawn(&colours(accent, dark), size)
}

/// The same as the Dock has it, whose sun is never grey.
pub fn dock_tile(accent: RgbaColor, dark: bool, size: u32) -> String {
    let [.., [top, foot]] = if dark { shape::NIGHT } else { shape::DAY };
    let hex = |colour| RgbaColor::hex(colour).to_hex_rgb();
    drawn(&Colours { sun: Ramp(hex(top), hex(foot)), ..colours(accent, dark) }, size)
}

fn drawn(colours: &Colours, size: u32) -> String {
    let plate = gradient("plate", &colours.plate, [0, 1024]);
    let fills = colours.fills();
    let layers = LAYERS.map(layer).concat();
    let edge = colours.edge;
    format!(
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="{size}" height="{size}" fill="none">"##,
            r##"<defs><clipPath id="tile"><path d="{squircle}"/></clipPath>{plate}{fills}</defs>"##,
            r##"<g clip-path="url(#tile)"><path d="{squircle}" fill="url(#plate)"/>{layers}"##,
            r##"<path d="{squircle}" stroke="#fff" stroke-opacity="{edge}" stroke-width="12"/></g></svg>"##,
        ),
        size = size,
        squircle = SQUIRCLE_PATH,
        plate = plate,
        fills = fills,
        layers = layers,
        edge = edge,
    )
}

/// One layer of the mark on a new tab, which moves them apart. There is no plate, so the dunes are whole.
pub fn mark(accent: RgbaColor, dark: bool, which: WinterMarkLayer) -> String {
    let [x, y, side] = shape::MARK;
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {side} {side}" width="256" height="256" fill="none"><defs>{}</defs>{}</svg>"##,
        colours(accent, dark).fills(),
        layer(which)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_has_its_own_name_in_both_styles() {
        let ids = ["default", "midnight", "daylight", "plum", "ocean", "mono", "noir"];
        let names: std::collections::BTreeSet<_> = ids.iter().map(|id| name(id)).collect();
        assert_eq!(names.len(), ids.len());
        for id in ids {
            assert_eq!(name(&format!("{id}-flat")), name(id));
        }
    }

    #[test]
    fn the_icon_follows_the_profile_and_the_look() {
        let green = RgbaColor::hex(0x34c759);
        let blue = RgbaColor::hex(0x007aff);
        assert_ne!(tile(green, false, 64), tile(blue, false, 64));
        assert_ne!(tile(green, false, 64), tile(green, true, 64));
        assert!(tile(green, false, 64).contains(shape::SUN));
    }

    #[test]
    fn every_space_keeps_the_icon_as_light_and_is_never_louder_than_it() {
        for dark in [false, true] {
            let ramps = if dark { shape::NIGHT } else { shape::DAY };
            for accent in [0x007aff, 0x34c759, 0xaf52de, 0xff2d55, 0xffcc00, 0x30b0c7, 0x8e8e93, 0x000000] {
                let tint = SpaceTint::new(RgbaColor::hex(accent));
                for colour in ramps[..3].iter().flatten() {
                    let (was, now) = (RgbaColor::hex(*colour).to_oklab(), tint.over(RgbaColor::hex(*colour)).to_oklab());
                    assert!((was.l - now.l).abs() < 0.01, "{accent:06x} over {colour:06x}");
                    assert!(now.a.hypot(now.b) <= was.a.hypot(was.b) + 0.002);
                }
            }
        }
    }

    #[test]
    fn a_picked_colour_starts_as_the_themes_and_comes_back_from_the_file() {
        for accent in [0x007aff, 0x34c759, 0xff2d55, 0x30b0c7] {
            let color = IconColor::of(RgbaColor::hex(accent));
            assert!(!color.on);
            let plate = RgbaColor::hex(shape::DAY[1][0]);
            let (themes, picked) = (SpaceTint::new(RgbaColor::hex(accent)), SpaceTint::new(color.accent()));
            let (a, b) = (themes.over(plate).to_oklab(), picked.over(plate).to_oklab());
            assert!((a.a - b.a).hypot(a.b - b.b) < 0.01, "{accent:06x}");
        }
        let read = IconColor::from_json(&json!({ "on": true, "hue": 400, "vivid": -3 }));
        assert_eq!(read, Some(IconColor { on: true, hue: 360.0, vivid: 0.0 }));
        assert_eq!(IconColor::from_json(&json!("blue")), None);
        assert!(IconColor { on: true, hue: 30.0, vivid: 0.0 }.accent().to_hsl().s < 0.02);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn the_theme_colours_the_icon_only_where_it_follows() {
        let theme = || Some((RgbaColor::hex(0x34c759), true));
        assert_eq!(seed("nobody's", true, true, theme), theme());
        assert_eq!(seed("nobody's", false, true, theme), None);
    }
}
