//! The window's buttons on Windows and Linux (`caption.rs`), out of sight until the pointer is at the window's top edge.
//! Then the page's card goes down to make room for them. The page in it is covered from above and not made
//! smaller, so nothing on it moves.

use std::cell::Cell;
use std::collections::HashMap;
use std::time::Instant;

use ardia_state::WindowId;
use ardia_state::model::EffectiveLayout;
use ardia_theme::layout::PEEK_EDGE_STRIP;
use gpui::{
    AnyElement, DispatchPhase, InteractiveElement, IntoElement, MouseExitEvent, MouseMoveEvent, ParentElement, Styled,
    Window, canvas, div, prelude::*,
};

use super::caption::{BUTTON, HEIGHT, buttons, moves, on};
use crate::content::web_slot::page_hole;
use crate::scale::{logical_point, px};
use crate::sidebar::motion_clock;
use crate::sidebar::tab_strip::PeekState;
use crate::window::caption_buttons::{Control, captions, corner_room, platform};
use crate::window::chrome::Chrome;
use crate::window::layout::{ChromeLayout, Rect};
use crate::window::place_at::PlaceAt;

/// How far under the buttons the pointer may go before they leave.
const SLACK: f32 = 6.0;
/// The least of the top edge that brings them, where the page has no frame.
const EDGE: f32 = 4.0;

crate::window::forget::window_state! {
    static BARS: HashMap<WindowId, PeekState>;
}

thread_local! {
    /// How far down the card is in the window that is being drawn.
    static DROP: Cell<f32> = const { Cell::new(0.0) };
}

fn with_bar<R>(window: &WindowId, body: impl FnOnce(&mut PeekState) -> R) -> R {
    BARS.with_borrow_mut(|bars| body(bars.entry(window.clone()).or_default()))
}

/// How much of the top edge brings them at least, and whether the page is cut there. Linux gives the window the pointer
/// over a page as it is. Windows gives it only where the page's own window is cut, and the cut is seen. So it is as
/// little as can be hit: one point where the screen's edge stops the pointer, and else what Ardia cuts at a side.
fn edge(windows: bool, maximized: bool) -> (f32, bool) {
    match (windows, maximized) {
        (false, _) => (EDGE, false),
        (true, true) => (1.0, true),
        (true, false) => (PEEK_EDGE_STRIP, true),
    }
}

/// The room they take at the end of a row of tabs that slides out, as at the end of one that stays.
pub fn strip_room(layout: &ChromeLayout) -> f32 {
    if !on() || !layout.strip_hidden() {
        return 0.0;
    }
    corner_room(captions(platform(), false, layout.window_frame).len())
}

/// Whether the buttons are out of sight until they are wanted.
fn hides(layout: &ChromeLayout) -> bool {
    layout.layout != EffectiveLayout::TopStrip
        && layout.strip.is_none()
        && !layout.window_frame.full_screen
        && !layout.page_full_screen
        && !(layout.trailing && layout.sidebar.is_some())
}

/// Before anything is placed on the card: takes it as far down as the buttons are out.
pub fn lower(layout: &mut ChromeLayout, id: &WindowId, window: &Window) {
    let share = if on() && hides(layout) {
        share(id, motion_clock::now(), window)
    } else {
        // Or they would be out again once the pointer has long gone.
        BARS.with_borrow_mut(|bars| bars.remove(id));
        0.0
    };
    let drop = drop_at(layout.card.y, share);
    DROP.set(drop);
    layout.card = moved(layout.card, drop);
}

fn share(id: &WindowId, now: Instant, window: &Window) -> f32 {
    let (share, running) = with_bar(id, |bar| {
        bar.tick(now);
        bar.drawn = if motion_clock::still() { bar.target() } else { bar.value(now) };
        (bar.drawn, bar.running(now))
    });
    if running {
        window.request_animation_frame();
    }
    share
}

fn drop_at(rest: f32, share: f32) -> f32 {
    ((HEIGHT - rest).max(0.0) * share.clamp(0.0, 1.0)).round()
}

/// Its top edge down, or up, and its foot where it was.
fn moved(card: Rect, down: f32) -> Rect {
    Rect { y: card.y + down, h: (card.h - down).max(0.0), ..card }
}

/// The layout with the card up, which is what the page keeps the size of.
pub fn rested(layout: &ChromeLayout) -> ChromeLayout {
    ChromeLayout { card: moved(layout.card, -dropped()), ..*layout }
}

/// How far that is, in the window that is being drawn.
pub fn dropped() -> f32 {
    DROP.get()
}

/// The page, cut off where the card begins, also where it is a window of its own.
pub fn below(page: impl IntoElement, layout: &ChromeLayout) -> AnyElement {
    let drop = dropped();
    if drop <= 0.0 {
        return page.into_any_element();
    }
    let seen = layout.page();
    let round = if layout.toolbar > 0.0 { 0.0 } else { super::round_page::behind(layout.frame.radius) };
    let covered = Rect { y: seen.y - drop, h: drop, ..seen };
    div()
        .place_at(Rect::new(0.0, 0.0, layout.width, layout.height))
        .child(div().overflow_hidden().rounded_t(px(round)).window_slice(seen, layout.width, layout.height, page))
        .child(div().place_at(covered).child(page_hole(0.0)))
        .into_any_element()
}

/// The part of the window's top the buttons belong to, which is all of it beside the sidebar.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Top {
    left: f32,
    right: f32,
    edge: f32,
}

impl Top {
    fn of(layout: &ChromeLayout, least: f32) -> Top {
        let card = layout.unreserved_card;
        let (left, right) = (card.x, layout.width);
        let (left, right) = match layout.peek {
            // That one has them.
            Some(_) if layout.trailing => (left, left),
            Some(peek) => (left.max(peek.right()), right),
            None => (left, right),
        };
        Top { left, right: right.max(left), edge: card.y.max(least) }
    }

    fn holds(&self, [x, y]: [f32; 2], height: f32) -> bool {
        (self.left..self.right).contains(&x) && (0.0..height).contains(&y)
    }

    /// Whether the pointer there brings the buttons, and whether it keeps them.
    fn meets(&self, at: [f32; 2]) -> [bool; 2] {
        [self.holds(at, self.edge), self.holds(at, HEIGHT + SLACK)]
    }
}

/// What the pointer does to the buttons. True when something is to be drawn.
fn pointer(bar: &mut PeekState, top: Top, at: [f32; 2], dragging: bool, now: Instant) -> bool {
    let [brings, keeps] = top.meets(at);
    if brings && !dragging && !bar.out {
        bar.show(now);
        return true;
    }
    bar.pointer_moved(keeps, false, now)
}

/// The buttons in the window's corner, and what watches for the pointer.
pub(super) fn bar(c: &Chrome, shown: Vec<Control>) -> Vec<AnyElement> {
    let layout = c.layout;
    if !hides(layout) {
        return Vec::new();
    }
    let (least, cuts) = edge(cfg!(target_os = "windows"), shown.contains(&Control::Restore));
    let top = Top::of(layout, least);
    let share = with_bar(&c.window.id, |bar| bar.drawn);
    // The edge is over the page, or the page would have the pointer there, or a hidden sidebar's edge in the corner.
    let mut out = vec![
        watch(c.window.id.clone(), top),
        moves(div().id("caption-edge"))
            .place_at(Rect::new(top.left, 0.0, top.right - top.left, top.edge))
            .occlude()
            .when(cuts && top.edge > layout.unreserved_card.y, |edge| edge.child(page_hole(0.0)))
            .into_any_element(),
    ];
    if share > 0.0 && top.right > top.left {
        let row = Rect::new(top.left, 0.0, top.right - top.left, layout.unreserved_card.y + dropped());
        let first = row.w - BUTTON * shown.len() as f32;
        out.push(
            moves(div().id("caption-bar"))
                .debug_selector(|| "caption-bar".into())
                .place_at(row)
                .overflow_hidden()
                .occlude()
                .opacity(share)
                .children(buttons(c, shown, first, HEIGHT, 0.0))
                .into_any_element(),
        );
    }
    out
}

fn watch(id: WindowId, top: Top) -> AnyElement {
    let left = id.clone();
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let (x, y) = logical_point(event.position);
                let dragging = event.pressed_button.is_some() || cx.has_active_drag();
                if with_bar(&id, |bar| pointer(bar, top, [x, y], dragging, motion_clock::now())) {
                    window.refresh();
                }
            });
            window.on_mouse_event(move |_: &MouseExitEvent, phase, window, _| {
                if phase == DispatchPhase::Capture && with_bar(&left, |bar| bar.out) {
                    with_bar(&left, |bar| bar.leave(motion_clock::now()));
                    window.refresh();
                }
            });
        },
    )
    .absolute()
    .size_0()
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window::layout::{LayoutInput, chrome_layout, floating_for_tests};
    use crate::window::motion::PEEK_IN;
    use std::time::Duration;

    fn docked(trailing: bool, inset: f32) -> ChromeLayout {
        chrome_layout(LayoutInput {
            dock: 1.0,
            trailing,
            inset,
            ..LayoutInput::for_tests(EffectiveLayout::ArcSidebar)
        })
    }

    #[test]
    fn the_page_keeps_its_place_and_size_however_far_the_card_is_down() {
        for inset in [0.0, 4.0, 9.0, 12.0] {
            let rest = docked(false, inset);
            for step in 0..=20 {
                let mut layout = rest;
                let drop = drop_at(layout.card.y, step as f32 / 20.0);
                DROP.set(drop);
                layout.card = moved(layout.card, drop);
                assert_eq!(rested(&layout).page(), rest.page());
                assert_eq!(layout.card.bottom(), rest.card.bottom());
                assert!((rest.card.y..=HEIGHT).contains(&layout.card.y));
            }
            assert_eq!(rest.card.y + drop_at(rest.card.y, 1.0), HEIGHT);
        }
        DROP.set(0.0);
    }

    #[test]
    fn the_top_edge_beside_the_sidebar_brings_them_and_the_sidebar_never_does() {
        for (layout, sidebar) in [
            (docked(false, 9.0), docked(false, 9.0).sidebar),
            (docked(false, 0.0), docked(false, 0.0).sidebar),
            (floating_for_tests(false, 1.0), floating_for_tests(false, 1.0).peek),
        ] {
            let (top, sidebar) = (Top::of(&layout, EDGE), sidebar.expect("a sidebar"));
            for x in 0..layout.width as i32 {
                let x = x as f32;
                let beside = !sidebar.contains(x, sidebar.y + 1.0);
                let [brings, keeps] = top.meets([x, 1.0]);
                assert!(beside || !brings && !keeps, "{x} is on the sidebar");
                assert!(!brings || keeps, "{x} brings them and lets them go");
            }
            assert!(top.meets([(top.left + top.right) / 2.0, 0.0])[0]);
            assert_eq!(top.meets([top.right - 1.0, HEIGHT]), [false, true]);
            assert_eq!(top.meets([top.right - 1.0, HEIGHT + SLACK]), [false, false]);
        }
        assert_eq!(Top::of(&docked(false, 9.0), EDGE).right, 1200.0, "as far as the window's own corner");
        assert!(!hides(&docked(true, 9.0)), "a sidebar on the right has them");
        let open = Top::of(&floating_for_tests(true, 1.0), EDGE);
        assert!((0..1360).all(|x| open.meets([x as f32, 1.0]) == [false; 2]), "one that floats there has them too");
        assert_eq!(Top::of(&floating_for_tests(true, 0.0), EDGE).right, 1360.0);
    }

    #[test]
    fn they_stay_while_the_pointer_is_near_and_leave_after_it() {
        let top = Top::of(&docked(false, 9.0), EDGE);
        let (edge, on_them, page) = ([900.0, 2.0], [1150.0, 20.0], [900.0, 300.0]);
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut bar = PeekState::default();
        assert!(!pointer(&mut bar, top, on_them, false, at(0)) && !bar.out, "not from under the edge");
        assert!(!pointer(&mut bar, top, edge, true, at(0)) && !bar.out, "not while something is dragged");
        assert!(pointer(&mut bar, top, edge, false, at(0)) && bar.out);
        assert!(!pointer(&mut bar, top, on_them, false, at(50)), "nothing new to draw");
        assert!(pointer(&mut bar, top, page, false, at(100)));
        assert!(pointer(&mut bar, top, on_them, false, at(150)), "back in time");
        bar.tick(at(5000));
        assert!(bar.out);
        assert!(pointer(&mut bar, top, page, false, at(5000)));
        bar.tick(at(5300));
        assert!(!bar.out && bar.running(at(5300)));
        let gone = at(5300) + PEEK_IN;
        assert!(!bar.running(gone) && bar.value(gone) == 0.0);
    }

    #[test]
    fn a_page_without_a_frame_is_cut_only_on_windows_and_as_little_as_can_be_hit() {
        assert_eq!(edge(false, true), (EDGE, false));
        assert_eq!(edge(false, false), (EDGE, false));
        for maximized in [true, false] {
            let (least, cuts) = edge(true, maximized);
            assert!(cuts && (1.0..EDGE).contains(&least));
            for (inset, at) in [(0.0, least), (9.0, 9.0)] {
                let top = Top::of(&docked(false, inset), least);
                assert_eq!(top.edge, at);
                assert!(top.meets([900.0, 0.0])[0] && !top.meets([900.0, at])[0]);
            }
        }
    }

    #[test]
    fn with_the_tabs_along_the_top_they_belong_to_that_row_also_when_it_is_hidden() {
        for dock in [0.0, 1.0] {
            let layout = chrome_layout(LayoutInput { dock, ..LayoutInput::for_tests(EffectiveLayout::TopStrip) });
            assert_eq!(layout.strip_hidden(), dock == 0.0);
            assert!(!hides(&layout));
        }
    }
}
