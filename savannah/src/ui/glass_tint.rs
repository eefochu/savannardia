//! The tint of the glass in a Space's sidebar, under its theme (`glass.rs`): whose colour it is, the
//! colour, and how strong. It sits inside Ardia's `theme_editor`.

use super::icon_color::{opened, titled};
use super::*;
use crate::primitives::controls::Segmented;
use crate::primitives::tokens::type_size;
use crate::savannah::hue::{knob, track};
use ardia_theme::savannah::GlassTint;

/// What a colour is seen at when it is picked while the tint is off.
const SEEN: f32 = 70.0;

fn keep(profile: &str, tint: GlassTint) {
    let tint = GlassTint { hue: tint.hue.round(), vivid: tint.vivid.round(), shade: tint.shade.round(), strength: tint.strength.round(), ..tint };
    if ardia_theme::savannah::get().glass_tint(profile) != Some(tint) {
        ardia_theme::savannah::set_glass_tint(profile, tint);
    }
}

fn current(e: &ThemeEditor) -> GlassTint {
    ardia_theme::savannah::get().glass_tint(&e.subject).unwrap_or_else(|| {
        let strength = crate::savannah::glass::ardias();
        GlassTint::of(e.theme.accent(), strength)
    })
}

/// `current` with the colour picked, or the theme's again.
fn picked(current: GlassTint, own: bool) -> GlassTint {
    let strength = if own && current.strength < 1.0 { SEEN } else { current.strength };
    GlassTint { own, strength, ..current }
}

pub(super) fn section(e: &ThemeEditor) -> Option<AnyElement> {
    if !opened(e) || !e.p.glass {
        return None;
    }
    let tint = current(e);
    let slider = |key: &str, title: &'static str, value: f32, shown: String, p: &Palette, set: fn(&mut GlassTint, f32)| {
        let profile = e.subject.clone();
        Slider::new(format!("{}-glass-{key}", e.id), value, p)
            .contained()
            .keyboard(title, shown)
            .on_change(move |value, window, _| {
                let mut next = ardia_theme::savannah::get().glass_tint(&profile).unwrap_or(tint);
                set(&mut next, value);
                keep(&profile, next);
                window.refresh();
            })
    };
    let along = |key: &str, title: &'static str, name: &'static str, value: f32, shown: String, seen: fn(GlassTint) -> GlassTint, set: fn(&mut GlassTint, f32)| {
        let base = seen(tint);
        let row = track(move |at| {
            let mut tint = base;
            set(&mut tint, at);
            tint.colour()
        });
        let control = slider(key, name, value, shown, &knob(base.colour(), &e.p), set);
        titled(title, &e.p, div().relative().child(row).child(control).into_any_element()).into_any_element()
    };
    let percent = |value: f32| format!("{value:.0}%");
    let color = tint.own.then(|| {
        [
            along("hue", "Color", "Glass color", tint.hue / 360.0, format!("{:.0}°", tint.hue), |t| GlassTint { vivid: 100.0, shade: 50.0, ..t }, |t, v| t.hue = v * 360.0),
            along("vivid", "Vividness", "Glass vividness", tint.vivid / 100.0, percent(tint.vivid), |t| GlassTint { shade: t.shade.clamp(25.0, 75.0), ..t }, |t, v| t.vivid = v * 100.0),
            along("shade", "Shade", "Glass shade", tint.shade / 100.0, percent(tint.shade), |t| t, |t, v| t.shade = v * 100.0),
        ]
    });
    let strength = slider("strength", "Glass tint strength", tint.strength / 100.0, percent(tint.strength), &e.p, |t, v| {
        t.strength = v * 100.0;
    });
    let profile = e.subject.clone();
    let whose = Segmented::new(SharedString::from(format!("{}-glass-own", e.id)), usize::from(tint.own), &e.p)
        .label("Glass tint")
        .selector("glass-tint-own")
        .option("Theme", None)
        .option("Custom", None)
        .on_select(move |index, window, _| {
            keep(&profile, picked(tint, index == 1));
            window.refresh();
        });
    let about = div()
        .text_size(px(type_size::caption()))
        .text_color(e.p.text_secondary)
        .child("Colors the sidebar's glass.");
    Some(
        div()
            .debug_selector(|| "glass-tint".into())
            .w_full()
            .flex()
            .flex_col()
            .gap(px(space::M))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(space::M))
                    .child(div().min_w_0().child(label("Glass tint", &e.p)).child(about))
                    .child(div().flex_none().child(whose)),
            )
            .children(color.into_iter().flatten())
            .child(titled("Strength", &e.p, strength.into_any_element()))
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_picked_while_the_tint_is_off_can_be_seen() {
        let off = GlassTint { own: false, hue: 20.0, vivid: 50.0, shade: 50.0, strength: 0.0 };
        assert_eq!(picked(off, true), GlassTint { own: true, strength: SEEN, ..off });
        let faint = GlassTint { strength: 30.0, ..off };
        assert_eq!(picked(faint, true).strength, 30.0);
        assert_eq!(picked(off, false), off);
    }
}
