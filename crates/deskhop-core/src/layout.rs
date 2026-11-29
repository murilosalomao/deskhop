//! Screen layout math. Pure functions: no operating system calls here.

use crate::Monitor;

/// How close to an edge (in pixels) the pointer must be to count as touching it.
const EDGE: i32 = 1;

/// A rectangle of pixels. `right` and `bottom` are exclusive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }

    /// True if the two rectangles share any area. Rectangles that only touch
    /// along an edge do not intersect.
    pub fn intersects(&self, other: &Rect) -> bool {
        self.left < other.right
            && other.left < self.right
            && self.top < other.bottom
            && other.top < self.bottom
    }
}

impl Monitor {
    /// The area this monitor covers.
    pub fn rect(&self) -> Rect {
        Rect {
            left: self.x,
            top: self.y,
            right: self.x + self.width as i32,
            bottom: self.y + self.height as i32,
        }
    }
}

/// How close (in pixels) two edges must be to snap into alignment.
const ALIGN_SNAP: i32 = 80;

/// Where to drop a screen of `width` x `height` so it sits against the local screens,
/// like dragging a monitor in the Windows display settings.
///
/// `desired` is the top-left corner where the user is holding the screen. The result is
/// the nearest position that touches an edge of one of the `local` screens without
/// overlapping any of them, with edges aligned when they are close.
pub fn snap_to_edges(local: &[Rect], width: i32, height: i32, desired: (i32, i32)) -> (i32, i32) {
    let mut best: Option<((i32, i32), i64)> = None;

    for screen in local {
        // Keeping the dragged screen touching this one means its position along the
        // shared edge must leave at least one pixel of overlap.
        let y = desired
            .1
            .clamp(screen.top - height + 1, screen.bottom - 1);
        let y = align(y, height, screen.top, screen.bottom);
        let x = desired.0.clamp(screen.left - width + 1, screen.right - 1);
        let x = align(x, width, screen.left, screen.right);

        let candidates = [
            (screen.right, y),         // to the right of it
            (screen.left - width, y),  // to the left of it
            (x, screen.bottom),        // below it
            (x, screen.top - height),  // above it
        ];

        for (candidate_x, candidate_y) in candidates {
            let area = Rect {
                left: candidate_x,
                top: candidate_y,
                right: candidate_x + width,
                bottom: candidate_y + height,
            };
            if local.iter().any(|other| other.intersects(&area)) {
                continue;
            }

            let dx = (candidate_x - desired.0) as i64;
            let dy = (candidate_y - desired.1) as i64;
            let distance = dx * dx + dy * dy;

            if best.is_none_or(|(_, best_distance)| distance < best_distance) {
                best = Some(((candidate_x, candidate_y), distance));
            }
        }
    }

    best.map(|(position, _)| position).unwrap_or(desired)
}

/// Aligns the span `[start, start + size)` with the start or the end of `[low, high)`
/// when it is close to either; otherwise leaves it alone.
fn align(start: i32, size: i32, low: i32, high: i32) -> i32 {
    if (start - low).abs() <= ALIGN_SNAP {
        low
    } else if (start + size - high).abs() <= ALIGN_SNAP {
        high - size
    } else {
        start
    }
}

/// The smallest rectangle that contains every monitor, or `None` if there are none.
pub fn bounds(monitors: &[Monitor]) -> Option<Rect> {
    let first = monitors.first()?;
    let mut rect = Rect {
        left: first.x,
        top: first.y,
        right: first.x + first.width as i32,
        bottom: first.y + first.height as i32,
    };

    for monitor in monitors {
        rect.left = rect.left.min(monitor.x);
        rect.top = rect.top.min(monitor.y);
        rect.right = rect.right.max(monitor.x + monitor.width as i32);
        rect.bottom = rect.bottom.max(monitor.y + monitor.height as i32);
    }

    Some(rect)
}

/// Two machines side by side: the remote one sits to the right of the local one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub local: Rect,
    pub remote: Rect,
}

impl Layout {
    /// Builds a layout from the monitors of both machines.
    pub fn new(local: &[Monitor], remote: &[Monitor]) -> Option<Layout> {
        Some(Layout {
            local: bounds(local)?,
            remote: bounds(remote)?,
        })
    }

    /// If the pointer (in local coordinates) touches the right edge of the local
    /// screens, returns where it should appear on the remote machine.
    ///
    /// The vertical position is kept, but clamped to the remote screen height.
    pub fn enter_remote(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        if x < self.local.right - EDGE {
            return None;
        }

        let offset = (y - self.local.top).clamp(0, self.remote.height() - 1);
        // One pixel inside, so it does not immediately count as touching the edge again.
        Some((self.remote.left + EDGE, self.remote.top + offset))
    }

    /// If the pointer (in remote coordinates) touches the left edge of the remote
    /// screens, returns where it should appear on the local machine.
    pub fn leave_remote(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        if x > self.remote.left + EDGE - 1 {
            return None;
        }

        let offset = (y - self.remote.top).clamp(0, self.local.height() - 1);
        Some((self.local.right - EDGE - 1, self.local.top + offset))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_monitors() -> Vec<Monitor> {
        vec![
            Monitor { x: 0, y: 0, width: 2560, height: 1080 },
            Monitor { x: 2560, y: 264, width: 1920, height: 1080 },
        ]
    }

    fn laptop() -> Vec<Monitor> {
        vec![Monitor { x: 0, y: 0, width: 1366, height: 768 }]
    }

    fn one_screen() -> Vec<Rect> {
        vec![Rect { left: 0, top: 0, right: 1920, bottom: 1080 }]
    }

    #[test]
    fn touching_rectangles_do_not_intersect() {
        let a = Rect { left: 0, top: 0, right: 100, bottom: 100 };
        let b = Rect { left: 100, top: 0, right: 200, bottom: 100 };
        let c = Rect { left: 99, top: 0, right: 200, bottom: 100 };
        assert!(!a.intersects(&b));
        assert!(a.intersects(&c));
    }

    #[test]
    fn a_screen_dropped_near_the_right_edge_snaps_beside_it() {
        // y = 200 is far enough from both the top and the bottom to stay as it is.
        let snapped = snap_to_edges(&one_screen(), 1366, 768, (1950, 200));
        assert_eq!(snapped, (1920, 200));
    }

    #[test]
    fn a_screen_dropped_near_the_top_aligns_with_the_top() {
        let snapped = snap_to_edges(&one_screen(), 1366, 768, (1950, 30));
        assert_eq!(snapped, (1920, 0));
    }

    #[test]
    fn a_screen_dropped_close_to_the_bottom_aligns_with_the_bottom() {
        // 300 + 768 = 1068 is within the snap distance of the bottom edge (1080).
        let snapped = snap_to_edges(&one_screen(), 1366, 768, (1950, 300));
        assert_eq!(snapped, (1920, 312));
    }

    #[test]
    fn a_screen_dropped_far_away_snaps_to_the_nearest_corner_without_overlap() {
        // Far below and to the right: it ends up under the screen, as close as possible.
        let snapped = snap_to_edges(&one_screen(), 1366, 768, (1950, 5000));
        assert_eq!(snapped, (1919, 1080));
    }

    #[test]
    fn a_screen_dropped_below_snaps_under_it() {
        let snapped = snap_to_edges(&one_screen(), 1366, 768, (300, 1100));
        assert_eq!(snapped, (300, 1080));
    }

    #[test]
    fn a_screen_dropped_to_the_left_snaps_beside_it() {
        let snapped = snap_to_edges(&one_screen(), 1366, 768, (-1400, 200));
        assert_eq!(snapped, (-1366, 200));
    }

    #[test]
    fn a_dragged_screen_never_overlaps_the_local_screens() {
        let local: Vec<Rect> = two_monitors().iter().map(Monitor::rect).collect();

        // Dropped right on top of the second monitor.
        let (x, y) = snap_to_edges(&local, 1366, 768, (2600, 500));
        let placed = Rect { left: x, top: y, right: x + 1366, bottom: y + 768 };

        assert!(local.iter().all(|screen| !screen.intersects(&placed)));
    }

    #[test]
    fn bounds_cover_all_monitors() {
        let rect = bounds(&two_monitors()).unwrap();
        assert_eq!(rect, Rect { left: 0, top: 0, right: 4480, bottom: 1344 });
    }

    #[test]
    fn no_monitors_means_no_bounds() {
        assert_eq!(bounds(&[]), None);
    }

    #[test]
    fn touching_the_right_edge_enters_the_remote_screen() {
        let layout = Layout::new(&two_monitors(), &laptop()).unwrap();
        assert_eq!(layout.enter_remote(4479, 300), Some((1, 300)));
    }

    #[test]
    fn the_vertical_position_is_clamped_to_the_remote_height() {
        let layout = Layout::new(&two_monitors(), &laptop()).unwrap();
        assert_eq!(layout.enter_remote(4479, 1200), Some((1, 767)));
    }

    #[test]
    fn the_middle_of_the_screen_does_not_enter() {
        let layout = Layout::new(&two_monitors(), &laptop()).unwrap();
        assert_eq!(layout.enter_remote(4000, 300), None);
    }

    #[test]
    fn touching_the_left_edge_of_the_remote_screen_comes_back() {
        let layout = Layout::new(&two_monitors(), &laptop()).unwrap();
        assert_eq!(layout.leave_remote(0, 300), Some((4478, 300)));
    }

    #[test]
    fn crossing_does_not_bounce_back_immediately() {
        let layout = Layout::new(&two_monitors(), &laptop()).unwrap();

        let (x, y) = layout.enter_remote(4479, 300).unwrap();
        assert_eq!(layout.leave_remote(x, y), None);

        let (x, y) = layout.leave_remote(0, 300).unwrap();
        assert_eq!(layout.enter_remote(x, y), None);
    }
}
