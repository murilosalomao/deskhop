//! Decides which machine owns the pointer. Pure logic: no operating system calls.
//!
//! While the pointer is on the local machine, it is followed by its absolute position.
//! Once it crosses into the remote machine, it is followed by relative movement
//! (how far the mouse physically moved), because the local pointer is frozen.

use crate::layout::Layout;

/// Which machine the pointer currently belongs to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    Local,
    Remote,
}

/// What the caller must do after feeding the `Switcher` some movement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// Nothing to do.
    None,
    /// The pointer just entered the remote machine: freeze the local pointer and
    /// place the remote pointer at (x, y).
    Enter { x: i32, y: i32 },
    /// The remote pointer moved to (x, y), in the remote machine's coordinates.
    MoveRemote { x: i32, y: i32 },
    /// The pointer came back: unfreeze the local pointer and place it at (x, y).
    Leave { x: i32, y: i32 },
}

/// Tracks the pointer across two machines placed side by side.
#[derive(Debug)]
pub struct Switcher {
    layout: Layout,
    side: Side,
    /// Where the remote pointer is, in remote coordinates (only meaningful on `Side::Remote`).
    remote: (i32, i32),
}

impl Switcher {
    pub fn new(layout: Layout) -> Switcher {
        Switcher {
            layout,
            side: Side::Local,
            remote: (0, 0),
        }
    }

    pub fn side(&self) -> Side {
        self.side
    }

    /// Emergency exit: forces the pointer back to the local machine.
    pub fn reset(&mut self) {
        self.side = Side::Local;
    }

    /// Feed the local pointer position. Only matters while the pointer is local:
    /// it detects the pointer touching the edge that leads to the remote machine.
    pub fn local_moved(&mut self, x: i32, y: i32) -> Action {
        if self.side != Side::Local {
            return Action::None;
        }

        match self.layout.enter_remote(x, y) {
            Some((rx, ry)) => {
                self.side = Side::Remote;
                self.remote = (rx, ry);
                Action::Enter { x: rx, y: ry }
            }
            None => Action::None,
        }
    }

    /// Feed how far the mouse physically moved. Only matters while the pointer is
    /// remote: it moves the remote pointer and detects the way back.
    pub fn raw_moved(&mut self, dx: i32, dy: i32) -> Action {
        if self.side != Side::Remote {
            return Action::None;
        }

        let remote = self.layout.remote;
        let x = (self.remote.0 + dx).min(remote.right - 1);
        let y = (self.remote.1 + dy).clamp(remote.top, remote.bottom - 1);

        if let Some((lx, ly)) = self.layout.leave_remote(x, y) {
            self.side = Side::Local;
            return Action::Leave { x: lx, y: ly };
        }

        self.remote = (x, y);
        Action::MoveRemote { x, y }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Monitor;

    /// Local: two monitors (4480 x 1344 in total). Remote: a 1366 x 768 laptop.
    fn switcher() -> Switcher {
        let local = vec![
            Monitor { x: 0, y: 0, width: 2560, height: 1080 },
            Monitor { x: 2560, y: 264, width: 1920, height: 1080 },
        ];
        let remote = vec![Monitor { x: 0, y: 0, width: 1366, height: 768 }];
        Switcher::new(Layout::new(&local, &remote).unwrap())
    }

    /// A switcher that has already crossed into the remote machine at (1, 300).
    fn entered() -> Switcher {
        let mut switcher = switcher();
        assert_eq!(switcher.local_moved(4479, 300), Action::Enter { x: 1, y: 300 });
        switcher
    }

    #[test]
    fn starts_on_the_local_side() {
        assert_eq!(switcher().side(), Side::Local);
    }

    #[test]
    fn moving_in_the_middle_of_the_screen_does_nothing() {
        let mut switcher = switcher();
        assert_eq!(switcher.local_moved(1000, 500), Action::None);
        assert_eq!(switcher.side(), Side::Local);
    }

    #[test]
    fn touching_the_edge_enters_the_remote_machine() {
        let switcher = entered();
        assert_eq!(switcher.side(), Side::Remote);
    }

    #[test]
    fn relative_movement_moves_the_remote_pointer() {
        let mut switcher = entered();
        assert_eq!(switcher.raw_moved(10, 5), Action::MoveRemote { x: 11, y: 305 });
        assert_eq!(switcher.raw_moved(10, 5), Action::MoveRemote { x: 21, y: 310 });
    }

    #[test]
    fn the_remote_pointer_stays_inside_the_remote_screen() {
        let mut switcher = entered();
        assert_eq!(
            switcher.raw_moved(5000, 5000),
            Action::MoveRemote { x: 1365, y: 767 }
        );
        assert_eq!(
            switcher.raw_moved(0, -5000),
            Action::MoveRemote { x: 1365, y: 0 }
        );
    }

    #[test]
    fn moving_back_to_the_left_edge_leaves_the_remote_machine() {
        let mut switcher = entered();
        assert_eq!(switcher.raw_moved(-1, 0), Action::Leave { x: 4478, y: 300 });
        assert_eq!(switcher.side(), Side::Local);
    }

    #[test]
    fn local_movement_is_ignored_while_remote() {
        let mut switcher = entered();
        assert_eq!(switcher.local_moved(4479, 300), Action::None);
        assert_eq!(switcher.side(), Side::Remote);
    }

    #[test]
    fn relative_movement_is_ignored_while_local() {
        let mut switcher = switcher();
        assert_eq!(switcher.raw_moved(50, 50), Action::None);
    }

    #[test]
    fn reset_forces_the_pointer_back_to_the_local_machine() {
        let mut switcher = entered();
        switcher.reset();
        assert_eq!(switcher.side(), Side::Local);
        assert_eq!(switcher.raw_moved(10, 10), Action::None);
    }

    #[test]
    fn coming_back_does_not_bounce_into_the_remote_machine_again() {
        let mut switcher = entered();
        assert_eq!(switcher.raw_moved(-1, 0), Action::Leave { x: 4478, y: 300 });
        assert_eq!(switcher.local_moved(4478, 300), Action::None);
        assert_eq!(switcher.side(), Side::Local);
    }
}
