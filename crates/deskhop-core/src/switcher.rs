//! Decides which machine owns the pointer. Pure logic: no operating system calls.
//!
//! While the pointer is on the local machine, it is followed by its absolute position.
//! Once it crosses into the remote machine, it is followed by relative movement
//! (how far the mouse physically moved), because the local pointer is frozen.

use crate::layout::{Layout, RemoteStep};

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
    /// place the remote pointer at (x, y), in the remote machine's coordinates.
    Enter { x: i32, y: i32 },
    /// The remote pointer moved to (x, y), in the remote machine's coordinates.
    MoveRemote { x: i32, y: i32 },
    /// The pointer came back: unfreeze the local pointer and place it at (x, y),
    /// in the local machine's coordinates.
    Leave { x: i32, y: i32 },
}

/// Tracks the pointer across two machines.
#[derive(Debug)]
pub struct Switcher {
    layout: Layout,
    side: Side,
    /// Where the remote pointer is, in the shared space (only meaningful on `Side::Remote`).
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

    /// Replaces the layout. The pointer goes back to the local machine, so the position
    /// it had on the old layout can never be wrong on the new one.
    pub fn set_layout(&mut self, layout: Layout) {
        self.layout = layout;
        self.side = Side::Local;
    }

    /// Feed the local pointer position. Only matters while the pointer is local:
    /// it detects the pointer reaching a remote screen.
    pub fn local_moved(&mut self, x: i32, y: i32) -> Action {
        if self.side != Side::Local {
            return Action::None;
        }

        match self.layout.enter_remote(x, y) {
            Some((remote_x, remote_y)) => {
                self.side = Side::Remote;
                self.remote = (x, y);
                Action::Enter {
                    x: remote_x,
                    y: remote_y,
                }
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

        match self.layout.step_remote(self.remote, dx, dy) {
            RemoteStep::Leave { x, y } => {
                self.side = Side::Local;
                Action::Leave { x, y }
            }
            RemoteStep::Move { x, y } => {
                self.remote = (x, y);
                let (remote_x, remote_y) = self.layout.to_remote((x, y));
                Action::MoveRemote {
                    x: remote_x,
                    y: remote_y,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Monitor;

    /// Local: 2560x1080 at (0, 0) and 1920x1080 at (2560, 264). Remote: a 1366x768 laptop
    /// placed to the right of the second monitor, with its top at y = 0.
    fn switcher() -> Switcher {
        let local = vec![
            Monitor { x: 0, y: 0, width: 2560, height: 1080 },
            Monitor { x: 2560, y: 264, width: 1920, height: 1080 },
        ];
        let remote = vec![Monitor { x: 0, y: 0, width: 1366, height: 768 }];
        Switcher::new(Layout::new(&local, &remote, (4480, 0)).unwrap())
    }

    /// A switcher that has already crossed into the laptop, at (0, 500) on the laptop.
    fn entered() -> Switcher {
        let mut switcher = switcher();
        assert_eq!(switcher.local_moved(4480, 500), Action::Enter { x: 0, y: 500 });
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
    fn reaching_the_remote_screen_enters_the_remote_machine() {
        let switcher = entered();
        assert_eq!(switcher.side(), Side::Remote);
    }

    #[test]
    fn pushing_against_an_edge_where_the_screens_do_not_touch_stays_local() {
        let mut switcher = switcher();
        assert_eq!(switcher.local_moved(2560, 100), Action::None);
        assert_eq!(switcher.side(), Side::Local);
    }

    #[test]
    fn relative_movement_moves_the_remote_pointer() {
        let mut switcher = entered();
        assert_eq!(switcher.raw_moved(10, 5), Action::MoveRemote { x: 10, y: 505 });
        assert_eq!(switcher.raw_moved(10, 5), Action::MoveRemote { x: 20, y: 510 });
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
    fn moving_back_over_a_local_screen_leaves_the_remote_machine() {
        let mut switcher = entered();
        assert_eq!(switcher.raw_moved(-1, 0), Action::Leave { x: 4479, y: 500 });
        assert_eq!(switcher.side(), Side::Local);
    }

    #[test]
    fn the_pointer_cannot_leave_where_the_screens_do_not_touch() {
        let mut switcher = switcher();
        assert_eq!(switcher.local_moved(4480, 100), Action::Enter { x: 0, y: 100 });

        // At y = 100 there is no local screen beside the laptop.
        assert_eq!(switcher.raw_moved(-1, 0), Action::MoveRemote { x: 0, y: 100 });
        assert_eq!(switcher.side(), Side::Remote);
    }

    #[test]
    fn local_movement_is_ignored_while_remote() {
        let mut switcher = entered();
        assert_eq!(switcher.local_moved(4480, 500), Action::None);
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
    fn changing_the_layout_brings_the_pointer_back_and_uses_the_new_layout() {
        let mut switcher = entered();

        // The laptop moves below the first monitor.
        let local = vec![
            Monitor { x: 0, y: 0, width: 2560, height: 1080 },
            Monitor { x: 2560, y: 264, width: 1920, height: 1080 },
        ];
        let remote = vec![Monitor { x: 0, y: 0, width: 1366, height: 768 }];
        switcher.set_layout(Layout::new(&local, &remote, (300, 1080)).unwrap());

        assert_eq!(switcher.side(), Side::Local);
        assert_eq!(switcher.local_moved(4480, 500), Action::None);
        assert_eq!(switcher.local_moved(300, 1080), Action::Enter { x: 0, y: 0 });
    }

    #[test]
    fn coming_back_does_not_enter_the_remote_machine_again() {
        let mut switcher = entered();
        assert_eq!(switcher.raw_moved(-1, 0), Action::Leave { x: 4479, y: 500 });
        assert_eq!(switcher.local_moved(4479, 500), Action::None);
        assert_eq!(switcher.side(), Side::Local);
    }
}
