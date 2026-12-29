//! The window's buttons on Windows and Linux: as large as Windows' own, in its own corner. They are out of sight
//! until the pointer is at the window's top edge (`reveal.rs`). With the tabs along the top they are always there, at
//! the end of that row, and they come and go with a row that is hidden. In a sidebar on the right (`right.rs`) they
//! are always there too. The menu stays at the head of the sidebar.

use std::rc::Rc;

use ardia_state::settings::WindowButtons;
use ardia_theme::layout::lights;
use ardia_theme::tokens::{icon_button::TOOLBAR, radius};
use gpui::{
    AnyElement, InteractiveElement, IntoElement, MouseButton, ParentElement, StatefulInteractiveElement, Styled,
    WindowControlArea, div, prelude::*,
};

use crate::msg::Msg;
use crate::primitives::a11y::Accessible;
use crate::scale::px;
use crate::sidebar::header::{INDICATOR_X, TOOLS_PITCH, titlebar_press};
use crate::sidebar::tab_strip::with_peek;
use crate::window::caption_buttons::{
    CloseWith, Control, Metrics, Placement, Spot, close_hover_fill, close_pressed_fill, press_caption, style,
};
use crate::window::chrome::Chrome;
use crate::window::layout::Rect;
use crate::window::place_at::PlaceAt;

/// Not where lights are chosen (`lights.rs`), nor on a Mac. Ardia's own tests are of its own look.
pub fn on() -> bool {
    !cfg!(any(test, target_os = "macos"))
        && (cfg!(target_os = "windows") || style() != WindowButtons::TrafficLights)
}

/// A button of Windows' own, and its mark.
pub const BUTTON: f32 = 46.0;
pub(super) const HEIGHT: f32 = 34.0;
const MARK: f32 = 10.0;
/// The sidebar's menu, and the buttons of a small window.
const MENU_MARK: f32 = 14.0;

/// On whole points, so that they are sharp on a screen that isn't a dense one.
const MINIMIZE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" fill="none" stroke="#000"><path d="M0 5.5h10"/></svg>"##;
const MAXIMIZE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" fill="none" stroke="#000"><rect x=".5" y=".5" width="9" height="9" rx="1.2"/></svg>"##;
const RESTORE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" fill="none" stroke="#000"><rect x=".5" y="2.5" width="7" height="7" rx="1.2"/><path d="M2.5 .5h5a2 2 0 0 1 2 2v5"/></svg>"##;
const CLOSE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" fill="none" stroke="#000" stroke-linecap="round"><path d="M.5 .5l9 9M9.5 .5l-9 9"/></svg>"##;

/// Which buttons Ardia draws, and where: the menu in the sidebar, and `shown` only beside tabs along the top.
pub fn placed(spot: Spot, shown: Vec<Control>) -> Placement {
    Placement {
        spot: if matches!(spot, Spot::Bare | Spot::BareToolbar) { Vec::new() } else { vec![Control::Menu] },
        corner: if spot == Spot::Strip { shown } else { Vec::new() },
        ..Placement::default()
    }
}

/// The menu's, as large as the buttons beside it.
pub fn metrics() -> Metrics {
    Metrics {
        button: TOOLBAR.box_size,
        height: TOOLBAR.box_size,
        pitch: TOOLS_PITCH,
        lead: 0.0,
        glyph: MENU_MARK,
        radius: radius::toolbar(),
    }
}

/// The room the buttons take at the end of the tabs.
pub fn corner_metrics() -> Metrics {
    Metrics { button: BUTTON, height: HEIGHT, pitch: BUTTON, lead: 0.0, glyph: MARK, radius: 0.0 }
}

/// The middle of the sidebar's own button, next to the menu and not to three more buttons.
pub fn toggle_x(ardias: f32) -> f32 {
    if on() { lights::ARC_CENTER[0] + TOOLS_PITCH } else { ardias }
}

/// How much further along than Ardia has it the profile's name starts.
pub fn overhang() -> f32 {
    if on() { lights::X + TOOLBAR.box_size / 2.0 - INDICATOR_X } else { 0.0 }
}

/// The buttons where they are always there, and what `reveal.rs` has of them.
pub fn bar(c: &Chrome, shown: Vec<Control>) -> Vec<AnyElement> {
    let layout = c.layout;
    if shown.is_empty() {
        return Vec::new();
    }
    let width = BUTTON * shown.len() as f32;
    let at_the_end = |seen: f32| div().place_at(Rect::new(layout.width - width, 0.0, width, seen));
    if layout.strip.is_some() {
        return vec![at_the_end(HEIGHT).children(buttons(c, shown, 0.0, HEIGHT, 0.0)).into_any_element()];
    }
    if layout.strip_hidden() {
        let share = with_peek(&c.window.id, |peek| peek.drawn);
        let seen = layout.strip_cover(share).min(HEIGHT);
        let row = || at_the_end(seen).overflow_hidden().opacity(share).children(buttons(c, shown, 0.0, HEIGHT, 0.0));
        return (share > 0.0).then(|| row().into_any_element()).into_iter().collect();
    }
    let mut out = Vec::new();
    if let Some((place, share, round)) = super::right::buttons(layout) {
        let row = div().place_at(place).opacity(share).children(buttons(c, shown.clone(), 0.0, place.h, round));
        out.push(row.into_any_element());
    }
    out.extend(super::reveal::bar(c, shown));
    out
}

/// In a row from `left`, the last one as round in the corner as what it is in.
pub(super) fn buttons(c: &Chrome, shown: Vec<Control>, left: f32, height: f32, round: f32) -> Vec<AnyElement> {
    let emit = c.emit.clone();
    let close: CloseWith = Rc::new(move |window, cx| {
        emit.send(Msg::command(ardia_state::commands::Command::CloseWindow.id()), window, cx)
    });
    shown
        .into_iter()
        .enumerate()
        .map(|(index, control)| {
            let place = Rect::new(left + index as f32 * BUTTON, 0.0, BUTTON, height);
            button(c, control, place, round, Rc::clone(&close))
        })
        .collect()
}

/// Windows moves the window by these parts itself. On Linux Ardia asks for it.
pub(super) fn moves<T: InteractiveElement>(part: T) -> T {
    let part = part.window_control_area(WindowControlArea::Drag);
    if cfg!(target_os = "windows") {
        return part;
    }
    part.on_mouse_down(MouseButton::Left, |event, window, _| titlebar_press(event, window))
}

/// Windows itself presses it, and so shows its layouts to snap to beside the middle one.
fn button(c: &Chrome, control: Control, place: Rect, round: f32, close: CloseWith) -> AnyElement {
    let selector = control.selector();
    let clicked = Rc::clone(&close);
    let closes = control == Control::Close;
    let (hover, pressed) =
        if closes { (close_hover_fill(), close_pressed_fill()) } else { (c.p.toolbar_hover, c.p.toolbar_pressed) };
    let mark = match control {
        Control::Minimize => MINIMIZE,
        Control::Maximize => MAXIMIZE,
        Control::Restore => RESTORE,
        _ => CLOSE,
    };
    div()
        .id(selector)
        .debug_selector(move || selector.into())
        .group(selector)
        .a11y_button(control.label())
        .on_a11y_action(gpui::accesskit::Action::Click, move |_, window, cx| {
            press_caption(control, &close, window, cx)
        })
        .place_at(place)
        .when(closes, |button| button.rounded_tr(px(round)))
        .occlude()
        .when_some(control.area(), |button, area| button.window_control_area(area))
        .when(!cfg!(target_os = "windows"), |button| {
            button
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| super::lights::press(control, &clicked, window, cx))
        })
        .flex()
        .items_center()
        .justify_center()
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(pressed))
        .child(
            gpui::svg()
                .data(mark.as_bytes())
                .flex_none()
                .size(px(MARK))
                .text_color(c.p.text)
                .when(closes, |mark| {
                    mark.group_hover(selector, |style| style.text_color(gpui::white()))
                }),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_stays_in_the_sidebar_and_the_buttons_are_only_beside_tabs_along_the_top() {
        let all = || vec![Control::Minimize, Control::Maximize, Control::Close];
        for spot in [Spot::ArcSidebar, Spot::DiaSidebar, Spot::Strip, Spot::Bare, Spot::BareToolbar] {
            let placed = placed(spot, all());
            let bare = matches!(spot, Spot::Bare | Spot::BareToolbar);
            assert_eq!(placed.spot == [Control::Menu], !bare, "{spot:?}");
            assert_eq!(placed.corner == all(), spot == Spot::Strip, "{spot:?}");
            assert!(!placed.caption_row && !placed.header_menu && placed.row_end.is_empty());
        }
    }
}
