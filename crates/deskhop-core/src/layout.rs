//! Screen layout math. Pure functions: no operating system calls here.
//!
//! All screens live in one shared coordinate space. The local screens keep the coordinates
//! Windows gives them; the remote screens are moved into that space by an offset, so they
//! can sit on any side of the local ones.

use crate::Monitor;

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

    /// True if the point is inside the rectangle.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    /// True if the two rectangles share any area. Rectangles that only touch
    /// along an edge do not intersect.
    pub fn intersects(&self, other: &Rect) -> bool {
        self.left < other.right
            && other.left < self.right
            && self.top < other.bottom
            && other.top < self.bottom
    }

    /// The point of this rectangle that is closest to (x, y).
    fn closest_point_to(&self, x: i32, y: i32) -> (i32, i32) {
        (
            x.clamp(self.left, self.right - 1),
            y.clamp(self.top, self.bottom - 1),
        )
    }

    fn moved_by(&self, dx: i32, dy: i32) -> Rect {
        Rect {
            left: self.left + dx,
            top: self.top + dy,
            right: self.right + dx,
            bottom: self.bottom + dy,
        }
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

/// The smallest rectangle that contains every monitor, or `None` if there are none.
pub fn bounds(monitors: &[Monitor]) -> Option<Rect> {
    let first = monitors.first()?;
    let mut rect = first.rect();

    for monitor in monitors {
        let other = monitor.rect();
        rect.left = rect.left.min(other.left);
        rect.top = rect.top.min(other.top);
        rect.right = rect.right.max(other.right);
        rect.bottom = rect.bottom.max(other.bottom);
    }

    Some(rect)
}

/// What happened when the remote pointer was moved. Positions are in the shared space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RemoteStep {
    /// The pointer is now at (x, y), still on a remote screen.
    Move { x: i32, y: i32 },
    /// The pointer moved onto a local screen, at (x, y).
    Leave { x: i32, y: i32 },
}

/// Where the screens of both machines sit, in one shared coordinate space.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    local: Vec<Rect>,
    /// The remote screens, already moved into the shared space.
    remote: Vec<Rect>,
    /// Add this to a position on the remote machine to get the shared position.
    offset: (i32, i32),
}

impl Layout {
    /// Builds a layout. `remote_origin` is where the top-left corner of the remote machine's
    /// screens (taken together) sits in the shared space.
    pub fn new(
        local: &[Monitor],
        remote: &[Monitor],
        remote_origin: (i32, i32),
    ) -> Option<Layout> {
        bounds(local)?;
        let remote_bounds = bounds(remote)?;
        let offset = (
            remote_origin.0 - remote_bounds.left,
            remote_origin.1 - remote_bounds.top,
        );

        Some(Layout {
            local: local.iter().map(Monitor::rect).collect(),
            remote: remote
                .iter()
                .map(|monitor| monitor.rect().moved_by(offset.0, offset.1))
                .collect(),
            offset,
        })
    }

    pub fn local(&self) -> &[Rect] {
        &self.local
    }

    pub fn remote(&self) -> &[Rect] {
        &self.remote
    }

    /// A position on the remote machine, in the shared space.
    pub fn to_shared(&self, remote_position: (i32, i32)) -> (i32, i32) {
        (
            remote_position.0 + self.offset.0,
            remote_position.1 + self.offset.1,
        )
    }

    /// A position in the shared space, on the remote machine.
    pub fn to_remote(&self, shared_position: (i32, i32)) -> (i32, i32) {
        (
            shared_position.0 - self.offset.0,
            shared_position.1 - self.offset.1,
        )
    }

    /// If the local pointer, at (x, y) in the shared space, is on a remote screen, returns
    /// where that is on the remote machine.
    ///
    /// The hook reports the position the mouse tried to reach, which can be just past the
    /// edge of the local screens: that is how pushing against an edge lands on the screen next to it.
    pub fn enter_remote(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        self.remote
            .iter()
            .any(|screen| screen.contains(x, y))
            .then(|| self.to_remote((x, y)))
    }

    /// Moves the remote pointer, at `from` in the shared space, by (dx, dy).
    ///
    /// Landing on a local screen leaves the remote machine. Landing anywhere else keeps the
    /// pointer on the nearest remote screen, so it cannot cross where the screens do not touch.
    pub fn step_remote(&self, from: (i32, i32), dx: i32, dy: i32) -> RemoteStep {
        let target = (from.0 + dx, from.1 + dy);

        if self
            .local
            .iter()
            .any(|screen| screen.contains(target.0, target.1))
        {
            return RemoteStep::Leave {
                x: target.0,
                y: target.1,
            };
        }

        let (x, y) = self
            .remote
            .iter()
            .map(|screen| screen.closest_point_to(target.0, target.1))
            .min_by_key(|(x, y)| {
                let (distance_x, distance_y) = ((x - target.0) as i64, (y - target.1) as i64);
                distance_x * distance_x + distance_y * distance_y
            })
            .unwrap_or(from);

        RemoteStep::Move { x, y }
    }
}

/// Reads a position written as "X,Y", for example "4480,0" or "-1366, 100".
pub fn parse_position(text: &str) -> Option<(i32, i32)> {
    let (x, y) = text.split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

/// Where to put the remote screens by default: against the local screens, to the right.
pub fn default_remote_origin(local: &[Monitor], remote: &[Monitor]) -> Option<(i32, i32)> {
    let local_bounds = bounds(local)?;
    let remote_bounds = bounds(remote)?;
    let local_rects: Vec<Rect> = local.iter().map(Monitor::rect).collect();

    Some(snap_to_edges(
        &local_rects,
        remote_bounds.width(),
        remote_bounds.height(),
        (local_bounds.right, local_bounds.top),
    ))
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

#[cfg(test)]
mod tests {
    use super::*;

    /// This machine: 2560x1080 at (0, 0) and 1920x1080 at (2560, 264).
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

    /// The laptop placed to the right of the second monitor, top at y = 0.
    fn laptop_on_the_right() -> Layout {
        Layout::new(&two_monitors(), &laptop(), (4480, 0)).unwrap()
    }

    // --- rectangles and bounds ---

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
    fn a_point_is_inside_a_rectangle_except_on_its_right_and_bottom_edges() {
        let rect = Rect { left: 0, top: 0, right: 10, bottom: 10 };
        assert!(rect.contains(0, 0));
        assert!(rect.contains(9, 9));
        assert!(!rect.contains(10, 5));
        assert!(!rect.contains(5, 10));
        assert!(!rect.contains(-1, 5));
    }

    #[test]
    fn touching_rectangles_do_not_intersect() {
        let a = Rect { left: 0, top: 0, right: 100, bottom: 100 };
        let b = Rect { left: 100, top: 0, right: 200, bottom: 100 };
        let c = Rect { left: 99, top: 0, right: 200, bottom: 100 };
        assert!(!a.intersects(&b));
        assert!(a.intersects(&c));
    }

    // --- entering the remote machine ---

    #[test]
    fn pushing_past_the_edge_onto_the_remote_screen_enters_it() {
        // The hook reports x = 4480: one pixel past the second monitor, on the laptop.
        let layout = laptop_on_the_right();
        assert_eq!(layout.enter_remote(4480, 500), Some((0, 500)));
    }

    #[test]
    fn the_middle_of_a_local_screen_does_not_enter() {
        assert_eq!(laptop_on_the_right().enter_remote(4000, 500), None);
    }

    #[test]
    fn pushing_against_an_edge_where_the_screens_do_not_touch_does_not_enter() {
        // x = 2560 at y = 100 is past the first monitor, but nothing is there.
        assert_eq!(laptop_on_the_right().enter_remote(2560, 100), None);
    }

    #[test]
    fn the_remote_machine_can_be_on_the_left() {
        let layout = Layout::new(&two_monitors(), &laptop(), (-1366, 100)).unwrap();
        assert_eq!(layout.enter_remote(-1, 150), Some((1365, 50)));
    }

    #[test]
    fn the_remote_machine_can_be_below() {
        let layout = Layout::new(&two_monitors(), &laptop(), (300, 1080)).unwrap();
        assert_eq!(layout.enter_remote(300, 1080), Some((0, 0)));
    }

    #[test]
    fn a_remote_machine_with_two_monitors_is_entered_through_either() {
        let remote = vec![
            Monitor { x: 0, y: 0, width: 1366, height: 768 },
            Monitor { x: 1366, y: 100, width: 1920, height: 1080 },
        ];
        let layout = Layout::new(&two_monitors(), &remote, (4480, 0)).unwrap();

        // Both remote monitors count as screens.
        assert_eq!(layout.enter_remote(4480, 150), Some((0, 150)));
        assert_eq!(layout.enter_remote(4480 + 1400, 150), Some((1400, 150)));

        // The corner above the second remote monitor (it starts at y = 100) is not a screen.
        assert_eq!(layout.enter_remote(4480 + 1400, 50), None);
    }

    // --- moving the remote pointer ---

    #[test]
    fn moving_inside_the_remote_screen_stays_remote() {
        let layout = laptop_on_the_right();
        // Remote position (0, 500) is (4480, 500) in the shared space.
        assert_eq!(
            layout.step_remote((4480, 500), 10, 5),
            RemoteStep::Move { x: 4490, y: 505 }
        );
    }

    #[test]
    fn the_remote_pointer_is_held_inside_the_remote_screens() {
        let layout = laptop_on_the_right();
        assert_eq!(
            layout.step_remote((4480, 500), 5000, 5000),
            RemoteStep::Move { x: 4480 + 1365, y: 767 }
        );
    }

    #[test]
    fn moving_back_onto_a_local_screen_leaves() {
        let layout = laptop_on_the_right();
        assert_eq!(
            layout.step_remote((4480, 500), -1, 0),
            RemoteStep::Leave { x: 4479, y: 500 }
        );
    }

    #[test]
    fn moving_back_where_the_screens_do_not_touch_stays_remote() {
        // At y = 100 there is no local screen next to the laptop (the second monitor
        // starts at y = 264), so the pointer cannot go back through there.
        let layout = laptop_on_the_right();
        assert_eq!(
            layout.step_remote((4480, 100), -1, 0),
            RemoteStep::Move { x: 4480, y: 100 }
        );
    }

    #[test]
    fn leaving_does_not_enter_again_at_once() {
        let layout = laptop_on_the_right();
        let RemoteStep::Leave { x, y } = layout.step_remote((4480, 500), -1, 0) else {
            panic!("expected to leave");
        };
        assert_eq!(layout.enter_remote(x, y), None);
    }

    // --- default placement and snapping ---

    #[test]
    fn positions_are_read_from_text() {
        assert_eq!(parse_position("4480,0"), Some((4480, 0)));
        assert_eq!(parse_position(" -1366 , 100 "), Some((-1366, 100)));
        assert_eq!(parse_position("4480"), None);
        assert_eq!(parse_position("a,b"), None);
        assert_eq!(parse_position(""), None);
    }

    #[test]
    fn by_default_the_remote_screens_go_to_the_right() {
        let origin = default_remote_origin(&two_monitors(), &laptop()).unwrap();
        assert_eq!(origin, (4480, 0));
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
}
