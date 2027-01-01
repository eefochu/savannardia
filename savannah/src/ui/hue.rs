//! Colours in a row, to slide along: the icon's colour (`icon_color.rs`) and the glass's (`glass.rs`).

use ardia_theme::RgbaColor;
use ardia_theme::savannah::icon::IconColor;
use gpui::{IntoElement, ParentElement, Styled, div, linear_color_stop, linear_gradient, prelude::*};

use crate::look::Palette;
use crate::primitives::theme_bridge::hsla;
use crate::scale::px;

const PIECES: usize = 24;

/// Every hue at the strength the icon has it.
pub fn rainbow() -> impl IntoElement {
    track(|at| IconColor { on: true, hue: at * 360.0, vivid: 100.0 }.accent())
}

/// Behind a slider in a `relative` box, from its one end, 0, to the other, 1.
pub fn track(color: impl Fn(f32) -> RgbaColor + 'static) -> impl IntoElement {
    let piece_at = move |piece: usize| hsla(color(piece as f32 / PIECES as f32));
    div()
        .absolute()
        .left_0()
        .right_0()
        .top(px(6.0))
        .h(px(8.0))
        .flex()
        .children((0..PIECES).map(move |piece| {
            div()
                .flex_1()
                .h_full()
                .when(piece == 0, |this| this.rounded_l_full())
                .when(piece == PIECES - 1, |this| this.rounded_r_full())
                .bg(linear_gradient(
                    90.0,
                    linear_color_stop(piece_at(piece), 0.0),
                    linear_color_stop(piece_at(piece + 1), 1.0),
                ))
        }))
}

/// What the slider on it is drawn with: only its knob, in the colour picked.
pub fn knob(color: RgbaColor, p: &Palette) -> Palette {
    let clear = gpui::transparent_black();
    Palette { switch_off: clear, form_accent: clear, knob: hsla(color), ..*p }
}
