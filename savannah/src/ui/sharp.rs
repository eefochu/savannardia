//! The marks of the sidebar's own button, back, forward, reload, stop, » and the menu on whole pixels, as the
//! window's buttons in `caption.rs` are. Ardia's lines are wider than a pixel and stand between two, which only
//! shows where a mark is few pixels large: on Windows and Linux with nothing enlarged. Anywhere else they stay Ardia's.

use gpui::{Hsla, IntoElement, SharedString, Styled, TransformationMatrix, canvas};

use crate::primitives::icons::Icon;
use crate::scale::px;

/// How many pixels large the marks are that are drawn here: those of the row, and the menu's.
const SIDE: f32 = 16.0;
const MENU: f32 = 14.0;

macro_rules! mark {
    ($side:literal, $body:literal) => {
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 "##, $side, " ", $side,
            r##"" fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round">"##, $body, "</svg>"
        )
    };
}

const SIDEBAR_LEFT: &str = mark!(16, r##"<g stroke-linecap="butt"><rect x="1.5" y="2.5" width="13" height="11" rx="2"/><path d="M6.5 3v10M3 5.5h2M3 7.5h2"/></g>"##);
const SIDEBAR_RIGHT: &str = mark!(16, r##"<g stroke-linecap="butt"><rect x="1.5" y="2.5" width="13" height="11" rx="2"/><path d="M9.5 3v10M11 5.5h2M11 7.5h2"/></g>"##);
const BACK: &str = mark!(16, r##"<path d="M10.5 3.5l-5 5 5 5" stroke-width="1.2"/>"##);
const FORWARD: &str = mark!(16, r##"<path d="M5.5 3.5l5 5-5 5" stroke-width="1.2"/>"##);
const RELOAD: &str = mark!(16, r##"<path d="M13.5 8A5.5 5.5 0 1 1 11.9 4.1L13.5 5.5" stroke-width="1.1"/><path d="M13.5 2v3.5H10" stroke-linecap="butt"/>"##);
const STOP: &str = mark!(16, r##"<path d="M3.5 3.5l9 9M12.5 3.5l-9 9" stroke-width="1.2"/>"##);
const MORE: &str = mark!(16, r##"<path d="M3.5 4.5l4 4-4 4M8.5 4.5l4 4-4 4" stroke-width="1.2"/>"##);
const DOTS: &str = mark!(14, r##"<g fill="#000" stroke="none"><rect x="2" y="6" width="2" height="2" rx=".6"/><rect x="6" y="6" width="2" height="2" rx=".6"/><rect x="10" y="6" width="2" height="2" rx=".6"/></g>"##);

/// The » where it isn't that few pixels large. Ardia has none.
const LARGE_MORE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 14" fill="none" stroke="#000" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"><path d="M3 3.5L6.5 7 3 10.5M7.5 3.5L11 7l-3.5 3.5"/></svg>"##;

fn applies(pixels: f32, side: f32) -> bool {
    !cfg!(any(test, target_os = "macos")) && fits(pixels, side)
}

fn fits(pixels: f32, side: f32) -> bool {
    (pixels - side).abs() < 0.01
}

/// The name and the drawing of `icon` where it is `pixels` large.
pub fn drawing(icon: Icon, pixels: f32) -> (&'static str, &'static str) {
    ours(icon).filter(|(side, ..)| applies(pixels, *side)).map_or((icon.key(), icon.svg()), |(_, key, svg)| (key, svg))
}

fn ours(icon: Icon) -> Option<(f32, &'static str, &'static str)> {
    Some(match icon {
        Icon::SidebarLeft => (SIDE, "savannah:sidebar.left", SIDEBAR_LEFT),
        Icon::SidebarRight => (SIDE, "savannah:sidebar.right", SIDEBAR_RIGHT),
        Icon::ChevronLeft => (SIDE, "savannah:back", BACK),
        Icon::ChevronRight => (SIDE, "savannah:forward", FORWARD),
        Icon::Reload => (SIDE, "savannah:reload", RELOAD),
        Icon::Ellipsis => (MENU, "savannah:menu", DOTS),
        _ => return None,
    })
}

/// How large stop is and its drawing, beside a reload that is `reload` points large and would have a stop of `ardias`.
pub fn stop(reload: f32, ardias: f32, scale: f32) -> (f32, &'static str) {
    if applies(f32::from(px(reload)) * scale, SIDE) { (reload, STOP) } else { (ardias, Icon::XMark.svg()) }
}

pub fn more(size: f32, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let (key, svg) = if applies(f32::from(bounds.size.width) * window.scale_factor(), SIDE) {
                ("savannah:more", MORE)
            } else {
                ("savannah:more.large", LARGE_MORE)
            };
            let key = SharedString::new_static(key);
            if let Err(error) = window.paint_svg(bounds, key, Some(svg.as_bytes()), TransformationMatrix::unit(), color, cx) {
                log::debug!("» failed to paint: {error}");
            }
        },
    )
    .flex_none()
    .size(px(size))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICONS: [Icon; 6] =
        [Icon::SidebarLeft, Icon::SidebarRight, Icon::ChevronLeft, Icon::ChevronRight, Icon::Reload, Icon::Ellipsis];

    /// How much of each pixel is covered, from the picture twice as large that is drawn on the screen.
    fn covered(svg: &str, side: usize) -> Vec<Vec<f32>> {
        let drawn = crate::winter_icon::rasterize_svg_rgba(svg, 2 * side as u32).unwrap();
        let at = |x: usize, y: usize| f32::from(drawn.get_pixel(x as u32, y as u32).0[3]) / 255.0;
        let pixel = |x, y| (at(2 * x, 2 * y) + at(2 * x + 1, 2 * y) + at(2 * x, 2 * y + 1) + at(2 * x + 1, 2 * y + 1)) / 4.0;
        (0..side).map(|y| (0..side).map(|x| pixel(x, y)).collect()).collect()
    }

    #[test]
    fn straight_lines_fill_one_pixel_and_leave_the_next_ones_alone() {
        let sidebar = covered(SIDEBAR_LEFT, 16);
        let row: Vec<bool> = sidebar[10].iter().map(|share| *share > 0.99).collect();
        assert_eq!(row.iter().enumerate().filter(|(_, full)| **full).map(|(x, _)| x).collect::<Vec<_>>(), [1, 6, 14]);
        assert!(sidebar[10].iter().all(|share| *share < 0.01 || *share > 0.99), "{:?}", sidebar[10]);
        let reload = covered(RELOAD, 16);
        assert!(reload[2][13] > 0.99 && reload[2][14] < 0.01 && reload[6][11] < 0.01);
        let dots = covered(DOTS, 14);
        assert!(dots[6].iter().all(|share| *share < 0.01 || *share > 0.9), "{:?}", dots[6]);
    }

    #[test]
    fn slanted_lines_go_through_the_middle_of_their_pixels() {
        for (svg, tip) in [(BACK, 5), (FORWARD, 10), (MORE, 7), (MORE, 12)] {
            let drawn = covered(svg, 16);
            assert!(drawn[8][tip] > 0.75, "{tip}: {}", drawn[8][tip]);
            for (away, x) in (1..8).flat_map(|away| (0..16).map(move |x| (away, x))) {
                assert!((drawn[8 - away][x] - drawn[8 + away][x]).abs() < 0.02, "{x} {away} isn't even");
            }
        }
    }

    #[test]
    fn the_two_sidebars_and_the_two_arrows_mirror_each_other() {
        for (left, right) in [(SIDEBAR_LEFT, SIDEBAR_RIGHT), (BACK, FORWARD)] {
            let (left, right) = (covered(left, 16), covered(right, 16));
            for y in 0..16 {
                for x in 0..16 {
                    // A round corner isn't rounded to the same number on both sides.
                    assert!((left[y][x] - right[y][15 - x]).abs() < 0.05, "{x} {y}");
                }
            }
        }
    }

    #[test]
    fn only_a_mark_of_that_many_pixels_is_ours() {
        for icon in ICONS {
            let (side, key, svg) = ours(icon).unwrap();
            assert!(covered(svg, side as usize).iter().flatten().any(|share| *share > 0.7), "{key}");
            assert!(fits(side, side) && !fits(side * 1.25, side) && !fits(side * 2.0, side));
            assert_eq!(drawing(icon, side), (icon.key(), icon.svg()), "Ardia's own tests see its own");
        }
        assert!(ours(Icon::Plus).is_none());
    }
}
