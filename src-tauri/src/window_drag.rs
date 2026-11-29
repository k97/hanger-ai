//! Window dragging from the title band.
//!
//! Tauri's own path (`data-tauri-drag-region` → drag.js → `start_dragging`)
//! was patchy on macOS: on 2026-11-28, 30 real presses in the band all reached
//! the page and all asked for a drag, and the window moved on 8. tao's
//! `drag_window` hands `NSApp.currentEvent` to `performWindowDragWithEvent:`,
//! but the request arrives over async IPC, after the press was dispatched, so
//! there is no current event or it is a later one, and the Window Server
//! starts nothing (tao#1371; tao 0.38.0 is unchanged).
//!
//! Two fixes others shipped for the same race, combined. A local event
//! monitor keeps the genuine mouse-down as AppKit delivers it, before the
//! webview sees it (tarwin/tinyjsapp#92), and hands it to the Window Server if
//! the pointer has not moved yet. Caching alone was not enough: in Karthik's
//! own drags on 2026-11-28, 6 of 7 still did nothing, because the Window
//! Server starts a drag only while the pointer is where it was pressed, and a
//! hand moves at once. So once the pointer has gone and the window has not,
//! the monitor moves the window itself, following each drag event until the
//! release (egoist/mygo#765). A release clears everything, so a late request
//! after a quick click moves nothing.

/// Whether the primary button is down in an `NSEvent.pressedMouseButtons`
/// mask, where bit 0 is the left button.
pub fn left_button_held(pressed_mouse_buttons: usize) -> bool {
    pressed_mouse_buttons & 1 == 1
}

/// How far, in points, the pointer may have travelled from the press and
/// still hand the press to the Window Server: past this, it no longer starts
/// a drag (egoist/mygo#765 measured the same 1 pt).
pub const NATIVE_SLOP: f64 = 1.0;

/// How far the pointer must travel, with the window still where it was,
/// before this module moves the window itself (mygo#765 uses 3 pt).
pub const TAKE_OVER_AFTER: f64 = 3.0;

/// Whether the Window Server can still start the drag: the pointer is within
/// `NATIVE_SLOP` of where the press landed.
pub fn native_drag_can_start(press: (f64, f64), now: (f64, f64)) -> bool {
    distance(press, now) <= NATIVE_SLOP
}

/// Whether to move the window by hand: drag events are still reaching the
/// app, the window has not moved since the press, and the pointer has gone
/// past `TAKE_OVER_AFTER` — so the Window Server did not start the drag.
pub fn should_take_over(press: (f64, f64), now: (f64, f64), origin_at_press: (f64, f64), origin_now: (f64, f64)) -> bool {
    origin_now == origin_at_press && distance(press, now) > TAKE_OVER_AFTER
}

/// Where the window goes when moved by hand: its origin at the press, plus
/// how far the pointer has travelled since. Screen points, either axis.
pub fn followed_origin(press: (f64, f64), now: (f64, f64), origin_at_press: (f64, f64)) -> (f64, f64) {
    (origin_at_press.0 + now.0 - press.0, origin_at_press.1 + now.1 - press.1)
}

/// Keep a window moved by hand from tucking its title band under the menu
/// bar, which the native drag prevents. AppKit's y grows upward, so the
/// window's top edge is `origin.1 + frame_height`, and `visible_top` is the top
/// of the screen's `visibleFrame` (menu bar and notch excluded). Only y is
/// clamped, and only from above: the left, right and bottom are left alone so
/// the window is never trapped on-screen.
pub fn below_menu_bar(origin: (f64, f64), frame_height: f64, visible_top: f64) -> (f64, f64) {
    (origin.0, origin.1.min(visible_top - frame_height))
}

/// A screen frame as (x, y, width, height), AppKit screen points.
pub type Frame = (f64, f64, f64, f64);

/// The index of the frame the pointer is on. Edges count as inside: dragging
/// up past the menu bar pins the pointer exactly on the top edge, the case the
/// clamp exists for. A pointer on none (a gap between displays) takes the
/// nearest frame, the first listed (the main screen) on a tie.
pub fn frame_under(point: (f64, f64), frames: &[Frame]) -> Option<usize> {
    // Distance to a closed rectangle is 0 anywhere on it, edges included.
    let gap = |f: &Frame| {
        let dx = (f.0 - point.0).max(point.0 - (f.0 + f.2)).max(0.0);
        let dy = (f.1 - point.1).max(point.1 - (f.1 + f.3)).max(0.0);
        dx.hypot(dy)
    };
    let mut best: Option<(usize, f64)> = None;
    for (i, f) in frames.iter().enumerate() {
        let d = gap(f);
        if best.is_none_or(|(_, b)| d < b) {
            best = Some((i, d));
        }
    }
    best.map(|(i, _)| i)
}

fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::RefCell;
    use std::ptr::NonNull;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::Message;
    use objc2_app_kit::{NSEvent, NSEventMask, NSEventType, NSScreen, NSWindow};
    use objc2_foundation::NSPoint;

    /// The press being held, cached as AppKit delivered it.
    struct Press {
        event: Retained<NSEvent>,
        at: (f64, f64),
    }

    /// A window drag in progress, started by `start_window_drag`.
    struct Drag {
        window: Retained<NSWindow>,
        press_at: (f64, f64),
        origin_at_press: (f64, f64),
        by_hand: bool,
    }

    thread_local! {
        // Main thread only: the monitor's handler and the command both run there.
        static PRESS: RefCell<Option<Press>> = const { RefCell::new(None) };
        static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) };
        static MONITOR: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
    }

    fn pointer() -> (f64, f64) {
        let p = NSEvent::mouseLocation();
        (p.x, p.y)
    }

    fn origin(window: &NSWindow) -> (f64, f64) {
        let o = window.frame().origin;
        (o.x, o.y)
    }

    /// The top of the visible area of the screen under the pointer, in screen
    /// points. The pointer's screen rather than the window's: a window dragged
    /// up onto a display above is still mostly on the lower one, and the lower
    /// screen's limit would stop it at the seam.
    fn visible_top_under(point: (f64, f64)) -> Option<f64> {
        let mtm = objc2::MainThreadMarker::new()?;
        let screens = NSScreen::screens(mtm);
        let frames: Vec<super::Frame> = screens
            .iter()
            .map(|s| {
                let f = s.frame();
                (f.origin.x, f.origin.y, f.size.width, f.size.height)
            })
            .collect();
        let v = screens.objectAtIndex(super::frame_under(point, &frames)?).visibleFrame();
        Some(v.origin.y + v.size.height)
    }

    /// Follow one drag event: once the Window Server has evidently not taken
    /// the drag, move the window with the pointer until the release.
    fn follow(drag: &mut Drag) {
        let now = pointer();
        if !drag.by_hand
            && super::should_take_over(drag.press_at, now, drag.origin_at_press, origin(&drag.window))
        {
            drag.by_hand = true;
        }
        if drag.by_hand {
            let wanted = super::followed_origin(drag.press_at, now, drag.origin_at_press);
            let (x, y) = match visible_top_under(now) {
                Some(top) => super::below_menu_bar(wanted, drag.window.frame().size.height, top),
                None => wanted,
            };
            drag.window.setFrameOrigin(NSPoint::new(x, y));
        }
    }

    /// Install the press monitor. Call once, on the main thread.
    pub fn install_press_monitor() {
        let handler = RcBlock::new(|event: NonNull<NSEvent>| -> *mut NSEvent {
            // SAFETY: AppKit passes the handler a live event for the call.
            let seen = unsafe { event.as_ref() };
            let kind = seen.r#type();
            if kind == NSEventType::LeftMouseDown {
                PRESS.with(|p| *p.borrow_mut() = Some(Press { event: seen.retain(), at: pointer() }));
                DRAG.with(|d| *d.borrow_mut() = None);
            } else if kind == NSEventType::LeftMouseDragged {
                DRAG.with(|d| {
                    if let Some(drag) = d.borrow_mut().as_mut() {
                        follow(drag);
                    }
                });
            } else if kind == NSEventType::LeftMouseUp {
                PRESS.with(|p| *p.borrow_mut() = None);
                DRAG.with(|d| *d.borrow_mut() = None);
            }
            event.as_ptr()
        });
        let mask = NSEventMask(
            NSEventMask::LeftMouseDown.0 | NSEventMask::LeftMouseDragged.0 | NSEventMask::LeftMouseUp.0,
        );
        // SAFETY: the handler returns the event it was given, never null-or-dangling.
        let monitor = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &handler) };
        MONITOR.with(|m| *m.borrow_mut() = monitor);
    }

    /// Drag `window` from the press still being held in it, if any: through
    /// the Window Server while the pointer has not moved, and by hand once
    /// it has (the drag events then follow it, in `follow`).
    pub fn drag_from_held_press(window: &NSWindow) {
        if !super::left_button_held(NSEvent::pressedMouseButtons()) {
            return;
        }
        let Some((event, press_at)) = PRESS.with(|p| p.borrow().as_ref().map(|p| (p.event.clone(), p.at))) else {
            return;
        };
        if event.windowNumber() != window.windowNumber() {
            return;
        }
        let mut drag = Drag {
            window: window.retain(),
            press_at,
            origin_at_press: origin(window),
            by_hand: false,
        };
        if super::native_drag_can_start(press_at, pointer()) {
            window.performWindowDragWithEvent(&event);
        } else {
            follow(&mut drag);
        }
        DRAG.with(|d| *d.borrow_mut() = Some(drag));
    }
}

#[cfg(target_os = "macos")]
pub use macos::install_press_monitor;

/// Start a window drag from the press the user is still holding.
///
/// A sync command, so Tauri runs it on the main thread, which AppKit needs.
#[tauri::command]
pub fn start_window_drag(window: tauri::WebviewWindow) {
    #[cfg(target_os = "macos")]
    {
        if objc2::MainThreadMarker::new().is_none() {
            return;
        }
        let Ok(ns_window) = window.ns_window() else {
            return;
        };
        // SAFETY: tao's NSWindow for this window, alive as long as it is; we
        // are on the main thread (checked above), which AppKit requires.
        let ns_window = unsafe { &*(ns_window as *const objc2_app_kit::NSWindow) };
        macos::drag_from_held_press(ns_window);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = window.start_dragging();
    }
}

#[cfg(test)]
mod tests {
    use super::{below_menu_bar, followed_origin, frame_under, left_button_held, native_drag_can_start, should_take_over};

    #[test]
    fn the_native_drag_starts_only_while_the_pointer_is_still_at_the_press() {
        assert!(native_drag_can_start((100.0, 200.0), (100.0, 200.0)));
        assert!(native_drag_can_start((100.0, 200.0), (100.5, 199.5)));
        assert!(!native_drag_can_start((100.0, 200.0), (102.0, 200.0)));
        assert!(!native_drag_can_start((100.0, 200.0), (100.0, 190.0)));
    }

    #[test]
    fn take_over_when_the_pointer_has_left_and_the_window_has_not() {
        let o = (300.0, 400.0);
        assert!(should_take_over((100.0, 200.0), (110.0, 200.0), o, o));
        assert!(should_take_over((100.0, 200.0), (100.0, 196.0), o, o));
    }

    #[test]
    fn do_not_take_over_a_drag_the_window_server_is_running() {
        assert!(!should_take_over((100.0, 200.0), (130.0, 200.0), (300.0, 400.0), (330.0, 400.0)));
    }

    #[test]
    fn do_not_take_over_before_the_pointer_has_really_moved() {
        let o = (300.0, 400.0);
        assert!(!should_take_over((100.0, 200.0), (102.0, 201.0), o, o));
    }

    #[test]
    fn the_window_follows_the_pointer_from_where_it_was_pressed() {
        assert_eq!(followed_origin((100.0, 200.0), (150.0, 170.0), (300.0, 400.0)), (350.0, 370.0));
        assert_eq!(followed_origin((100.0, 200.0), (100.0, 200.0), (300.0, 400.0)), (300.0, 400.0));
    }

    #[test]
    fn a_pointer_on_a_frames_top_edge_is_on_that_frame() {
        let main = (0.0, 0.0, 1000.0, 800.0);
        assert_eq!(frame_under((500.0, 800.0), &[main]), Some(0));
        assert_eq!(frame_under((1000.0, 400.0), &[main]), Some(0));
        assert_eq!(frame_under((0.0, 0.0), &[main]), Some(0));
    }

    #[test]
    fn a_pointer_on_no_frame_takes_the_nearest_then_the_first() {
        let main = (0.0, 0.0, 1000.0, 800.0);
        let right = (1100.0, 0.0, 1000.0, 800.0);
        assert_eq!(frame_under((1090.0, 400.0), &[main, right]), Some(1));
        assert_eq!(frame_under((1050.0, 400.0), &[main, right]), Some(0));
        assert_eq!(frame_under((500.0, 900.0), &[main, right]), Some(0));
        assert_eq!(frame_under((500.0, 900.0), &[]), None);
    }

    #[test]
    fn the_left_button_alone_counts_as_held() {
        assert!(left_button_held(0b1));
    }

    #[test]
    fn the_left_button_with_others_counts_as_held() {
        assert!(left_button_held(0b111));
    }

    #[test]
    fn other_buttons_without_the_left_do_not() {
        assert!(!left_button_held(0));
        assert!(!left_button_held(0b10));
        assert!(!left_button_held(0b100));
    }

    // AppKit screen coordinates: y grows upward, so the menu bar sits above
    // `visible_top` (the top of the screen's visibleFrame).

    #[test]
    fn a_fast_drag_past_the_top_stops_with_the_band_under_the_menu_bar_line() {
        // A 700 tall window whose origin the pointer asks for at y 900, on a
        // screen whose visible area ends at 875: its top edge would be 1600.
        assert_eq!(below_menu_bar((300.0, 900.0), 700.0, 875.0), (300.0, 175.0));
    }

    #[test]
    fn a_window_whose_top_is_exactly_the_visible_top_is_not_moved() {
        assert_eq!(below_menu_bar((300.0, 175.0), 700.0, 875.0), (300.0, 175.0));
    }

    #[test]
    fn left_right_and_bottom_are_not_trapped() {
        // Mostly off the left edge, off the right edge and below the screen:
        // none of these tucks the band under the menu bar, so none is touched.
        assert_eq!(below_menu_bar((-900.0, 100.0), 700.0, 875.0), (-900.0, 100.0));
        assert_eq!(below_menu_bar((5000.0, 100.0), 700.0, 875.0), (5000.0, 100.0));
        assert_eq!(below_menu_bar((300.0, -650.0), 700.0, 875.0), (300.0, -650.0));
    }

    #[test]
    fn only_y_is_ever_changed() {
        assert_eq!(below_menu_bar((-123.0, 2000.0), 700.0, 875.0).0, -123.0);
    }
}
