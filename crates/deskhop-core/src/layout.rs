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
