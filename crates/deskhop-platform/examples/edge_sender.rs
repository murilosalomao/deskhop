//! E3.3b: the pointer crosses from this machine into the receiver by touching the screen edge.
//!
//! While the pointer is on the receiver, the local pointer is frozen and the mouse
//! (movement, buttons, wheel) drives the remote pointer. The keyboard is NOT forwarded
//! yet (that is step 3.5), so it keeps working locally and you can always press Ctrl+C.
//!
//! EMERGENCY EXIT: press ScrollLock to force the pointer back to this machine.
//!
//! WARNING: do NOT run this against a receiver on the same machine.
//!
//! Run with: cargo run -p deskhop-platform --example edge_sender -- 192.168.1.50:4244
//!
//! By default the receiver's screens are placed against the right side of this machine's
//! screens. To put them somewhere else, add the position of their top-left corner in this
//! machine's coordinates (it should touch this machine's screens), for example below the
//! first monitor of a 2560x1080 desktop: ... -- 192.168.1.50:4244 300,1080

#[cfg(not(windows))]
fn main() {
    println!("This example only works on Windows.");
}

#[cfg(windows)]
fn main() {
    use deskhop_core::Message;
    use deskhop_core::layout::{Layout, default_remote_origin};
    use deskhop_core::switcher::{Action, Side, Switcher};
    use deskhop_platform::{list_monitors, message_from_event, set_cursor_pos, watch_raw_mouse};
    use rdev::{grab, EventType, Key};
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpStream;
    use std::sync::{Arc, Mutex, mpsc};
    use std::thread;

    /// Raw sensor counts to remote pixels. Tune this if the remote pointer feels too fast or slow.
    const SENSITIVITY: f64 = 1.0;

    let address = std::env::args()
        .nth(1)
        .unwrap_or("127.0.0.1:4244".to_string());

    let mut stream = TcpStream::connect(&address).expect("could not connect to the receiver");
    stream.set_nodelay(true).expect("could not set TCP_NODELAY");
    println!("Connected to {address}.");

    // Handshake: introduce ourselves first, then read the receiver's hello.
    let hello = Message::Hello {
        monitors: list_monitors(),
    };
    let line = format!("{}\n", hello.encode());
    stream
        .write_all(line.as_bytes())
        .expect("could not send hello");

    let mut reader = BufReader::new(stream.try_clone().expect("could not clone the connection"));
    let mut reply = String::new();
    reader
        .read_line(&mut reply)
        .expect("could not read the receiver's hello");

    let receiver_monitors = match Message::decode(reply.trim()) {
        Ok(Message::Hello { monitors }) => monitors,
        other => {
            eprintln!("expected a Hello, got {other:?}");
            std::process::exit(1);
        }
    };
    println!("Receiver monitors: {receiver_monitors:?}");

    // Where the receiver's screens sit, in this machine's coordinates: the second command
    // line argument ("X,Y", the top-left corner of the receiver's screens), or by default
    // against the right side of this machine's screens.
    let origin = match std::env::args().nth(2) {
        Some(text) => {
            let parsed = text.split_once(',').and_then(|(x, y)| {
                Some((x.trim().parse::<i32>().ok()?, y.trim().parse::<i32>().ok()?))
            });

            match parsed {
                Some(origin) => origin,
                None => {
                    eprintln!("expected the position as X,Y (for example 4480,0), got {text:?}");
                    std::process::exit(1);
                }
            }
        }
        None => default_remote_origin(&list_monitors(), &receiver_monitors)
            .expect("both machines need at least one monitor"),
    };
    println!("The receiver's screens start at {origin:?} on this machine's desktop.");

    let layout = Layout::new(&list_monitors(), &receiver_monitors, origin)
        .expect("both machines need at least one monitor");

    // Network thread: owns the stream and writes every queued message to it.
    let (sender, queue) = mpsc::channel::<Message>();
    thread::spawn(move || {
        for message in queue {
            let line = format!("{}\n", message.encode());

            if let Err(error) = stream.write_all(line.as_bytes()) {
                eprintln!("connection lost: {error}");
                std::process::exit(1);
            }
        }
    });

    // Shared by the raw mouse thread and the input hook.
    let switcher = Arc::new(Mutex::new(Switcher::new(layout)));

    // Raw mouse thread: while the pointer is remote, it moves the remote pointer.
    {
        let switcher = Arc::clone(&switcher);
        let sender = sender.clone();

        watch_raw_mouse(move |dx, dy| {
            let dx = (dx as f64 * SENSITIVITY).round() as i32;
            let dy = (dy as f64 * SENSITIVITY).round() as i32;
            let action = switcher.lock().unwrap().raw_moved(dx, dy);

            match action {
                Action::MoveRemote { x, y } => {
                    let _ = sender.send(Message::MouseMove { x, y });
                }
                Action::Leave { x, y } => {
                    println!("LEAVE: back on this machine at ({x}, {y})");
                    if let Err(error) = set_cursor_pos(x, y) {
                        eprintln!("could not place the pointer: {error}");
                    }
                }
                Action::Enter { .. } | Action::None => {}
            }
        })
        .expect("could not watch the raw mouse");
    }

    println!("Push the pointer against the right edge to cross. ScrollLock = emergency exit.");

    // Input hook: detects the crossing, freezes the local pointer while remote,
    // and forwards the mouse buttons and wheel.
    let result = grab(move |event| {
        if event.event_type == EventType::KeyPress(Key::ScrollLock) {
            switcher.lock().unwrap().reset();
            println!("Emergency exit: pointer forced back to this machine.");
            return Some(event);
        }

        let mut switcher = switcher.lock().unwrap();

        match event.event_type {
            EventType::MouseMove { x, y } => {
                if let Action::Enter { x, y } = switcher.local_moved(x as i32, y as i32) {
                    println!("ENTER: remote pointer at ({x}, {y})");
                    let _ = sender.send(Message::MouseMove { x, y });
                }

                // While remote, swallow the move: the local pointer stays frozen.
                if switcher.side() == Side::Remote {
                    None
                } else {
                    Some(event)
                }
            }

            EventType::ButtonPress(_) | EventType::ButtonRelease(_) | EventType::Wheel { .. }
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
}
