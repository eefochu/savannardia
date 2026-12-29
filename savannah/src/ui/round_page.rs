//! The page's round corners. Behind it is Ardia's card, white or black, which has the same corners: its smooth edge
//! would show around the page's as a bright or a dark line. So it is rounder behind a page, on every system.
//!
//! On Windows the page isn't in Ardia's own picture: it is a window of the engine's over it, which shows Ardia
//! only where Ardia cuts it. So its corners are cut out of it here. Elsewhere Ardia rounds it. A cut is whole
//! pixels: those that are mostly outside the curve.

use ardia_theme::layout::CARD_INSET;
use gpui::{
    AnyElement, App, Bounds, Hsla, IntoElement, Pixels, Styled, Window, canvas, point, size,
};

use super::{caption::on, reveal::dropped};
use crate::content::web_slot::{SlotCorners, record_drawn_hole};
use crate::scale::px;
use crate::window::chrome::Chrome;

/// How round the page is, in a frame as wide as it starts out.
const PAGE: f32 = 10.0;
/// How much of a pixel may be outside the curve and still be the page's.
const LET: f32 = 0.5;
/// How much rounder the card is than the page over it, so that no pixel of its edge is outside the page's.
const TUCKED: f32 = 4.0;

/// Ardia rounds the page by the window's corner less the frame. The corners Windows and Linux have would leave it square.
pub fn window_corner(measured: f32, scale: f32) -> f32 {
    let corner = measured / scale;
    if on() { enough(corner) } else { corner }
}

/// In the interface's own points, as the frame is.
fn enough(corner: f32) -> f32 {
    corner.max(CARD_INSET + PAGE)
}

/// Some of a corner's rows, and how far in the page begins there.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Step {
    row: u32,
    rows: u32,
    inset: u32,
}

/// The corner of a page as round as that, in pixels, from its end in.
fn steps(round: f32) -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::new();
    for row in 0..round.max(0.0).ceil() as u32 {
        let rise = (round - row as f32 - LET).max(0.0);
        let reach = (round * round - rise * rise).max(0.0).sqrt();
        let inset = (round - reach - LET).ceil().max(0.0) as u32;
        match steps.last_mut() {
            _ if inset == 0 => break,
            Some(last) if last.inset == inset => last.rows += 1,
            _ => steps.push(Step { row, rows: 1, inset }),
        }
    }
    steps
}

/// Both corners of an end, the top one or the bottom one, of a page there. All in pixels.
fn end([left, top, right, bottom]: [f32; 4], round: f32, foot: bool) -> Vec<[f32; 4]> {
    let round = round.min((right - left) / 2.0).min((bottom - top) / 2.0);
    let of = |step: Step| {
        let (row, rows, inset) = (step.row as f32, step.rows as f32, step.inset as f32);
        let y = if foot { bottom - row - rows } else { top + row };
        [[left, y, inset, rows], [right - inset, y, inset, rows]]
    };
    steps(round).into_iter().flat_map(of).collect()
}

/// How round what is behind a page as round as that is.
pub fn behind(round: f32) -> f32 {
    if cfg!(test) || round <= 0.0 { round } else { round + TUCKED }
}

/// Paints the card. Its top end is the toolbar's, where there is one, and Ardia's own pages are drawn on it.
pub fn card<E: Styled>(card: E, c: &Chrome, colour: Hsla) -> E {
    let round = c.layout.frame.radius;
    let page = c.active.is_some_and(|tab| crate::pages::InternalPage::of(&tab.url).is_none());
    let foot = if page { behind(round) } else { round };
    let top = if c.layout.toolbar > 0.0 { round } else { foot };
    card.rounded_t(px(top)).rounded_b(px(foot)).bg(colour)
}

/// How round the part of a page is that something drawn over it takes, in pixels. The engine takes every pixel the
/// curve touches, on Linux most of all, and the card would show in those that are hardly covered.
pub fn hole(round: f64) -> f64 {
    let round = round.max(0.0);
    if cfg!(test) || round == 0.0 { round } else { round + if cfg!(target_os = "linux") { 2.0 } else { 1.0 } }
}

/// Cuts the corners out of the page it is laid over.
pub fn cut(corners: SlotCorners) -> Option<AnyElement> {
    let pane = crate::window::panes::drawing_pane();
    let parts = crate::window::parts::enclosing_parts();
    let over = move |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
        let scale = window.scale_factor();
        let mut page = bounds;
        if dropped() > 0.0 {
            page = page.intersect(&Bounds::from_corners(
                point(bounds.left(), window.content_mask().bounds.top()),
                bounds.bottom_right(),
            ));
        }
        let pixels = |at: Pixels| (f32::from(at) * scale).round();
        let page = [page.left(), page.top(), page.right(), page.bottom()].map(pixels);
        let round = |corner: f32| f32::from(px(corner)) * scale;
        let tops = end(page, round(corners.top), false);
        for [x, y, w, h] in tops.into_iter().chain(end(page, round(corners.bottom), true)) {
            let at = |value: f32| gpui::px(value / scale);
            let hole = Bounds::new(point(at(x), at(y)), size(at(w), at(h)));
            record_drawn_hole(window, hole, 0.0, pane, &parts);
        }
    };
    cfg!(all(target_os = "windows", not(test))).then(|| canvas(over, |_, (), _, _| {}).absolute().inset_0().into_any_element())
}

/// Where the page is: also under what `reveal::below` covers of it, or its window would be made smaller.
pub fn whole(page: Bounds<Pixels>, seen: Bounds<Pixels>) -> Bounds<Pixels> {
    under(page, seen, px(dropped()))
}

fn under(page: Bounds<Pixels>, seen: Bounds<Pixels>, covered: Pixels) -> Bounds<Pixels> {
    if seen.is_empty() {
        return seen;
    }
    let top = seen.top().min(page.top().max(seen.top() - covered));
    Bounds::from_corners(point(seen.left(), top), seen.bottom_right())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_is_as_round_at_every_size_of_the_interface() {
        for scale in [0.8, 1.0, 1.25, 1.5, 2.0] {
            for measured in [0.0, 8.0, 16.0] {
                assert!(enough(measured / scale) - CARD_INSET >= PAGE, "{measured} at {scale}");
            }
            assert_eq!(enough(window_corner(8.0, scale)) - CARD_INSET, PAGE, "at {scale}");
        }
    }

    #[test]
    fn a_corner_is_cut_less_with_each_row_and_never_past_its_curve() {
        for round in [2.0, 6.0, 10.0, 12.5, 15.0, 20.0] {
            let steps = steps(round);
            assert!(!steps.is_empty());
            assert!(steps.windows(2).all(|two| two[1].inset < two[0].inset));
            assert!(steps.windows(2).all(|two| two[1].row == two[0].row + two[0].rows));
            assert!(steps.iter().all(|step| step.inset as f32 <= round.ceil()));
            // The pixel the page begins with is inside the curve, by its middle at least.
            for step in &steps {
                for row in step.row..step.row + step.rows {
                    let (x, y) = (round - step.inset as f32 - 0.5, round - row as f32 - 0.5);
                    assert!(x.max(0.0).hypot(y.max(0.0)) <= round, "{round}: row {row}");
                }
            }
        }
        assert!(steps(0.0).is_empty());
    }

    #[test]
    fn both_ends_are_cut_at_the_page_s_edges() {
        let page = [20.0, 10.0, 120.0, 90.0];
        for foot in [false, true] {
            let cuts = end(page, 10.0, foot);
            assert!(cuts.iter().any(|[x, ..]| *x == 20.0));
            assert!(cuts.iter().any(|[x, _, w, _]| x + w == 120.0));
            let edge = if foot { 90.0 } else { 10.0 };
            assert!(cuts.iter().any(|[_, y, _, h]| if foot { y + h == edge } else { *y == edge }));
        }
    }

    #[test]
    fn a_covered_page_keeps_its_window_and_another_part_of_it_cut_off_does_not() {
        let at = |top: f32, bottom: f32| {
            Bounds::from_corners(point(gpui::px(9.0), gpui::px(top)), point(gpui::px(99.0), gpui::px(bottom)))
        };
        assert_eq!(under(at(9.0, 80.0), at(34.0, 80.0), gpui::px(25.0)), at(9.0, 80.0));
        assert_eq!(under(at(9.0, 80.0), at(9.0, 80.0), gpui::px(25.0)), at(9.0, 80.0));
        assert_eq!(under(at(9.0, 80.0), at(34.0, 70.0), gpui::px(0.0)), at(34.0, 70.0));
    }
}
