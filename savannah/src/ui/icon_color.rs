//! A profile's own colour for the app's icon: a switch under its theme, and with it on the icon
//! as it will look, its colour and how vivid that is (`iconColors`). Without it the icon follows
//! the theme, where Ardia's own setting has it do so. It sits inside Ardia's `theme_editor`.

use std::sync::Mutex;
use std::time::Duration;

use super::*;
use crate::primitives::tokens::type_size;
use ardia_theme::savannah::icon::{self, IconColor};

const TILE: f32 = 60.0;
const TITLES: f32 = 62.0;
/// The Dock's icon is drawn when a slider has rested this long, not at every step.
const REST: Duration = Duration::from_millis(180);
const VIVID: f32 = 100.0;

/// What a slider has been moved to and isn't in the settings yet: whose, and which move it was.
static MOVED: Mutex<Option<(String, IconColor, u64)>> = Mutex::new(None);

fn moved(profile: &str) -> Option<(IconColor, u64)> {
    let moved = MOVED.lock().ok()?;
    let (whose, color, turn) = moved.as_ref()?;
    (whose == profile).then_some((*color, *turn))
}

/// Shows `color` in the editor at once, and has the settings keep it when nothing newer comes.
fn slide(profile: &str, color: IconColor, window: &mut Window, cx: &mut App) {
    let Ok(mut slot) = MOVED.lock() else { return };
    let before = slot.take();
    let turn = before.as_ref().map_or(0, |(.., turn)| turn + 1);
    if let Some((whose, color, _)) = before.filter(|(whose, ..)| whose != profile) {
        icon::set_own(&whose, color);
    }
    *slot = Some((profile.to_owned(), color, turn));
    drop(slot);
    window.refresh();
    let profile = profile.to_owned();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(REST).await;
        if moved(&profile) == Some((color, turn)) {
            settle(&profile);
            cx.update(|cx| cx.refresh_windows());
        }
    })
    .detach();
}

/// Keeps what a slider was moved to, if anything.
fn settle(profile: &str) {
    if let Some((color, _)) = moved(profile) {
        icon::set_own(profile, color);
        if let Ok(mut slot) = MOVED.lock() {
            *slot = None;
        }
    }
}

/// Whether this is the editor of a Space that is there. The setup of a new one keeps to its theme.
pub(super) fn opened(e: &ThemeEditor) -> bool {
    #[cfg(not(test))]
    let opened = ardia_theme::savannah::on(|_| true);
    #[cfg(test)]
    let opened = tests::OFFERED.get();
    opened && !e.subject.is_empty() && !e.id.starts_with("onboarding")
}

/// Only a Mac's Dock takes a colour.
fn offered(e: &ThemeEditor) -> bool {
    opened(e) && cfg!(target_os = "macos")
}

pub(super) fn titled(title: &'static str, p: &Palette, control: AnyElement) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(space::M))
        .child(div().flex_none().w(px(TITLES)).child(label(title, p)))
        .child(div().relative().flex_1().min_w_0().child(control))
}

fn tile(accent: RgbaColor, dark: bool) -> Arc<Image> {
    let svg = icon::dock_tile(accent, dark, TILE as u32 * 3);
    Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()))
}

fn sliders(e: &ThemeEditor, color: IconColor) -> AnyElement {
    let slider = |key: &str, title: &'static str, value: f32, shown: String, p: &Palette, set: fn(&mut IconColor, f32)| {
        let profile = e.subject.clone();
        Slider::new(format!("{}-icon-{key}", e.id), value, p)
            .contained()
            .keyboard(title, shown)
            .on_change(move |value, window, cx| {
                let stored = ardia_theme::savannah::get().icon_color(&profile);
                let mut next = moved(&profile).map(|(color, _)| color).or(stored).unwrap_or(color);
                set(&mut next, value);
                slide(&profile, next, window, cx);
            })
    };
    let paint = hsla(color.accent());
    let on_rainbow = crate::savannah::hue::knob(color.accent(), &e.p);
    let filled = Palette { form_accent: paint, ..e.p };
    let hue = slider("hue", "Color", color.hue / 360.0, format!("{:.0}°", color.hue), &on_rainbow, |c, v| {
        c.hue = v * 360.0;
    });
    let vivid = slider("vivid", "Vividness", color.vivid / VIVID, format!("{:.0}%", color.vivid), &filled, |c, v| {
        c.vivid = v * VIVID;
    });
    let hue = div().relative().child(crate::savannah::hue::rainbow()).child(hue);
    div()
        .flex()
        .items_center()
        .gap(px(space::ML))
        .child(
            img(tile(color.accent(), (e.shown)(&e.theme).dark))
                .debug_selector(|| "icon-color-tile".into())
                .flex_none()
                .size(px(TILE)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(space::S))
                .child(titled("Color", &e.p, hue.into_any_element()))
                .child(titled("Vividness", &e.p, vivid.into_any_element())),
        )
        .into_any_element()
}

pub(super) fn section(e: &ThemeEditor) -> Option<AnyElement> {
    if !offered(e) {
        return None;
    }
    let settings = ardia_theme::savannah::get();
    let color = moved(&e.subject)
        .map(|(color, _)| color)
        .or(settings.icon_color(&e.subject))
        .unwrap_or_else(|| IconColor::of(e.theme.accent()));
    let profile = e.subject.clone();
    let switch = Toggle::new(SharedString::from(format!("{}-icon-own", e.id)), color.on, &e.p)
        .native(e.native_form)
        .label("Own app icon color")
        .on_toggle(move |on, window, _| {
            settle(&profile);
            let stored = ardia_theme::savannah::get().icon_color(&profile);
            icon::set_own(&profile, IconColor { on, ..stored.unwrap_or(color) });
            window.refresh();
        });
    let about = div()
        .text_size(px(type_size::caption()))
        .text_color(e.p.text_secondary)
        .child("In the Dock, with the Default icon.");
    Some(
        div()
            .debug_selector(|| "icon-color".into())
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
                    .child(div().min_w_0().child(label("Own app icon color", &e.p)).child(about))
                    .child(div().debug_selector(|| "icon-color-switch".into()).child(switch)),
            )
            .children(color.on.then(|| sliders(e, color)))
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use gpui::{Modifiers, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::tests::support::{Browser, settings_window};

    thread_local! {
        pub(super) static OFFERED: Cell<bool> = const { Cell::new(false) };
    }

    #[gpui::test]
    #[cfg(target_os = "macos")]
    fn a_profile_switched_to_its_own_icon_color_keeps_what_is_picked(cx: &mut TestAppContext) {
        let folder = std::env::temp_dir().join(format!("savannah-icon-color-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        ardia_theme::savannah::read_from(folder.join("savannah.json"));
        OFFERED.set(true);
        let browser = Browser::open(cx);
        let handle = settings_window(cx, browser.host.clone());
        cx.run_until_parked();
        let mut v = VisualTestContext::from_window(handle.into(), cx);
        v.update(|window, _| window.activate_window());
        let pane = v.debug_bounds("settings-pane:Profiles").unwrap().center();
        v.simulate_click(pane, Modifiers::none());
        let card = v.debug_bounds("settings-card").unwrap();
        for _ in 0..12 {
            if v.debug_bounds("icon-color-switch").is_some_and(|at| card.contains(&at.center())) {
                break;
            }
            v.simulate_event(gpui::ScrollEvent {
                position: card.center(),
                delta: gpui::ScrollDelta::Pixels(point(gpui::px(0.), gpui::px(-100.))),
                ..gpui::ScrollEvent::default()
            });
            v.run_until_parked();
        }
        let id = browser.state().profile_order[0].clone();
        let own = || ardia_theme::savannah::get().icon_color(id.as_str());
        assert!(v.debug_bounds("icon-color-tile").is_none());

        let switch = v.debug_bounds("icon-color-switch").unwrap().center();
        v.simulate_click(switch, Modifiers::none());
        v.run_until_parked();
        let first = own().unwrap();
        assert!(first.on && v.debug_bounds("icon-color-tile").is_some());

        let picked = IconColor { hue: 210.0, vivid: 60.0, ..first };
        v.update(|window, cx| slide(id.as_str(), IconColor { hue: 90.0, ..first }, window, cx));
        v.update(|window, cx| slide(id.as_str(), picked, window, cx));
        assert_eq!(own(), Some(first), "not at every step");
        v.executor().advance_clock(REST * 2);
        v.run_until_parked();
        assert_eq!(own(), Some(picked));

        icon::set_own(id.as_str(), IconColor { on: false, ..picked });
        assert_eq!(own(), Some(IconColor { on: false, ..picked }), "off keeps the colour for later");
        OFFERED.set(false);
        let _ = std::fs::remove_dir_all(folder);
    }
}
