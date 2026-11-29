//! A running connection to a receiver: handshake, network thread, input hook and raw mouse.
//!
//! This is the sender side that used to live in the `edge_sender` example, so that both
//! the example and the layout editor window can use it.

use crate::{list_monitors, message_from_event, scroll_lock_held, set_cursor_pos, watch_raw_mouse};
use deskhop_core::layout::{Layout, default_remote_origin};
use deskhop_core::switcher::{Action, Side, Switcher};
use deskhop_core::{Message, Monitor};
use rdev::{EventType, Key, grab};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

/// Raw sensor counts to remote pixels. Tune this if the remote pointer feels too fast or slow.
const SENSITIVITY: f64 = 1.0;

/// A connection to a receiver, with the pointer able to cross into its screens.
///
/// Starting one freezes the local pointer whenever it is on the receiver, so keep the
/// emergency exit in mind: ScrollLock always forces the pointer back.
pub struct Session {
    switcher: Arc<Mutex<Switcher>>,
    local_monitors: Vec<Monitor>,
    remote_monitors: Vec<Monitor>,
    origin: Mutex<(i32, i32)>,
    connected: Arc<AtomicBool>,
}

impl Session {
    /// Connects to the receiver at `address`, exchanges the monitor lists, and starts
    /// forwarding. `origin` is where the top-left corner of the receiver's screens sits on
    /// this machine's desktop; `None` puts them against the right side of the local screens.
    pub fn connect(address: &str, origin: Option<(i32, i32)>) -> Result<Session, String> {
        let mut stream = TcpStream::connect(address)
            .map_err(|error| format!("could not connect to {address}: {error}"))?;
        stream.set_nodelay(true).map_err(|error| error.to_string())?;

        // Handshake: introduce ourselves first, then read the receiver's hello.
        let local_monitors = list_monitors();
        let hello = Message::Hello {
            monitors: local_monitors.clone(),
        };
        stream
            .write_all(format!("{}\n", hello.encode()).as_bytes())
            .map_err(|error| format!("could not send hello: {error}"))?;

        let mut reader = BufReader::new(stream.try_clone().map_err(|error| error.to_string())?);
        let mut reply = String::new();
        reader
            .read_line(&mut reply)
            .map_err(|error| format!("could not read the receiver's hello: {error}"))?;

        let remote_monitors = match Message::decode(reply.trim()) {
            Ok(Message::Hello { monitors }) => monitors,
            other => return Err(format!("expected a Hello from the receiver, got {other:?}")),
        };

        let origin = match origin {
            Some(origin) => origin,
            None => default_remote_origin(&local_monitors, &remote_monitors)
                .ok_or("both machines need at least one monitor")?,
        };
        let layout = Layout::new(&local_monitors, &remote_monitors, origin)
            .ok_or("both machines need at least one monitor")?;

        let switcher = Arc::new(Mutex::new(Switcher::new(layout)));
        let connected = Arc::new(AtomicBool::new(true));

        // Network thread: owns the stream and writes every queued message to it.
        let (sender, queue) = mpsc::channel::<Message>();
        {
            let connected = Arc::clone(&connected);
            thread::spawn(move || {
                for message in queue {
                    let line = format!("{}\n", message.encode());

                    if let Err(error) = stream.write_all(line.as_bytes()) {
                        eprintln!("connection lost: {error}");
                        connected.store(false, Ordering::SeqCst);
                        break;
                    }
                }
            });
        }

        // Emergency exit that does not depend on the input hook: poll the ScrollLock key
        // directly. If anything goes wrong with the hook, this still gives the pointer back.
        {
            let switcher = Arc::clone(&switcher);

            thread::spawn(move || {
                let mut was_held = false;

                loop {
                    let held = scroll_lock_held();
                    if held && !was_held {
                        switcher.lock().unwrap().reset();
                        eprintln!("[deskhop] ScrollLock: pointer forced back to this machine.");
                    }
                    was_held = held;

                    thread::sleep(Duration::from_millis(20));
                }
            });
        }

        // Raw mouse thread: while the pointer is remote, it moves the remote pointer.
        {
            let switcher = Arc::clone(&switcher);
            let connected = Arc::clone(&connected);
            let sender = sender.clone();
            let first_input_seen = AtomicBool::new(false);

            watch_raw_mouse(move |dx, dy| {
                if !first_input_seen.swap(true, Ordering::SeqCst) {
                    eprintln!("[deskhop] raw mouse input is arriving.");
                }

                if !connected.load(Ordering::SeqCst) {
                    return;
                }

                let dx = (dx as f64 * SENSITIVITY).round() as i32;
                let dy = (dy as f64 * SENSITIVITY).round() as i32;
                let action = switcher.lock().unwrap().raw_moved(dx, dy);

                match action {
                    Action::MoveRemote { x, y } => {
                        let _ = sender.send(Message::MouseMove { x, y });
                    }
                    Action::Leave { x, y } => {
                        eprintln!("[deskhop] LEAVE: back on this machine at ({x}, {y}).");
                        if let Err(error) = set_cursor_pos(x, y) {
                            eprintln!("could not place the pointer: {error}");
                        }
                    }
                    Action::Enter { .. } | Action::None => {}
                }
            })?;
        }

        // Input hook: detects the crossing, freezes the local pointer while remote,
        // and forwards the mouse buttons and wheel.
        {
            let switcher = Arc::clone(&switcher);
            let connected = Arc::clone(&connected);

            thread::spawn(move || {
                eprintln!("[deskhop] input hook starting.");
                let result = grab(move |event| {
                    // Without a connection there is nowhere to send input: never swallow it.
                    if !connected.load(Ordering::SeqCst) {
                        switcher.lock().unwrap().reset();
                        return Some(event);
                    }

                    // Emergency exit, checked before anything else.
                    if event.event_type == EventType::KeyPress(Key::ScrollLock) {
                        switcher.lock().unwrap().reset();
                        println!("Emergency exit: pointer forced back to this machine.");
                        return Some(event);
                    }

                    let mut switcher = switcher.lock().unwrap();

                    match event.event_type {
                        EventType::MouseMove { x, y } => {
                            if let Action::Enter { x, y } = switcher.local_moved(x as i32, y as i32)
                            {
                                eprintln!("[deskhop] ENTER: remote pointer at ({x}, {y}).");
                                let _ = sender.send(Message::MouseMove { x, y });
                            }

                            // While remote, swallow the move: the local pointer stays frozen.
                            if switcher.side() == Side::Remote {
                                None
                            } else {
                                Some(event)
                            }
                        }

                        EventType::ButtonPress(_)
                        | EventType::ButtonRelease(_)
                        | EventType::Wheel { .. }
                            if switcher.side() == Side::Remote =>
                        {
                            if let Some(message) = message_from_event(event.event_type) {
                                let _ = sender.send(message);
                            }
                            None
                        }

                        _ => Some(event),
                    }
                });

                if let Err(error) = result {
                    eprintln!("failed to grab input events: {error:?}");
                }
            });
        }

        Ok(Session {
            switcher,
            local_monitors,
            remote_monitors,
            origin: Mutex::new(origin),
            connected,
        })
    }

    /// The monitors of this machine.
    pub fn local_monitors(&self) -> &[Monitor] {
        &self.local_monitors
    }

    /// The monitors of the receiver, as it reported them.
    pub fn remote_monitors(&self) -> &[Monitor] {
        &self.remote_monitors
    }

    /// Where the top-left corner of the receiver's screens sits on this machine's desktop.
    pub fn remote_origin(&self) -> (i32, i32) {
        *self.origin.lock().unwrap()
    }

    /// Moves the receiver's screens to a new position. The pointer goes back to this
    /// machine, and crossing follows the new layout from now on.
    pub fn set_remote_origin(&self, origin: (i32, i32)) {
        if let Some(layout) = Layout::new(&self.local_monitors, &self.remote_monitors, origin) {
            self.switcher.lock().unwrap().set_layout(layout);
            *self.origin.lock().unwrap() = origin;
        }
    }

    /// Which machine the pointer is on right now.
    pub fn side(&self) -> Side {
        self.switcher.lock().unwrap().side()
    }

    /// False once the connection to the receiver is lost.
    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }
}
