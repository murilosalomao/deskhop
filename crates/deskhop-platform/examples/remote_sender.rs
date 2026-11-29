//! E2.3 (part 2): captures local input events and sends them over TCP.
//!
//! WARNING: do NOT run this against a receiver on the same machine. The receiver
//! injects events, this program captures them and sends them again: an endless loop.
//!
//! Run with: cargo run -p deskhop-platform --example remote_sender -- 192.168.1.50:4244

use deskhop_core::layout::{Layout, default_remote_origin};
use deskhop_core::Message;
use deskhop_platform::{list_monitors, message_from_event};
use rdev::{listen, EventType, Key};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::mpsc;
use std::thread;

/// Which machine the pointer currently belongs to.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Local,
    Remote,
}

fn main() {
    let address = std::env::args()
        .nth(1)
        .unwrap_or("127.0.0.1:4244".to_string());

    let mut stream = TcpStream::connect(&address).expect("could not connect to the receiver");

    // Send small packets right away instead of waiting to batch them (Nagle's algorithm).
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
        Ok(other) => {
            eprintln!("expected a Hello, got {other:?}");
            std::process::exit(1);
        }
        Err(error) => {
            eprintln!("invalid hello {reply:?}: {error}");
            std::process::exit(1);
        }
    };
    println!("Receiver monitors: {receiver_monitors:?}");

    // The receiver sits to the right of this machine.
    let origin = default_remote_origin(&list_monitors(), &receiver_monitors)
        .expect("both machines need at least one monitor");
    let layout = Layout::new(&list_monitors(), &receiver_monitors, origin)
        .expect("both machines need at least one monitor");

    // A queue between the input hook and the network thread.
    let (sender, receiver) = mpsc::channel::<Message>();

    // Network thread: owns the stream and the receiving end of the queue.
    // It sleeps until a message arrives, then writes it to the network.
    thread::spawn(move || {
        for message in receiver {
            let line = format!("{}\n", message.encode());

            if let Err(error) = stream.write_all(line.as_bytes()) {
                eprintln!("connection lost: {error}");
                std::process::exit(1);
            }
        }
    });

    let mut forwarding: bool = false;
    let mut side = Side::Local;

    // The hook closure owns `sender`, `forwarding` and `side` (`move`) and runs once per event.
    // It must return quickly: it only puts messages in the queue.
    let result = listen(move |event| {
        // Step 3.2: only WATCH for the pointer crossing the edge. Nothing is redirected yet.
        if let EventType::MouseMove { x, y } = event.event_type {
            let touching_edge = layout.enter_remote(x as i32, y as i32);

            match (side, touching_edge) {
                (Side::Local, Some((rx, ry))) => {
                    println!("ENTER remote at ({rx}, {ry}) [raw pointer: {x}, {y}]");
                    side = Side::Remote;
                }
                (Side::Remote, None) => {
                    println!("LEAVE: back on the local screen");
                    side = Side::Local;
                }
                _ => {}
            }
        }

        if event.event_type == EventType::KeyPress(Key::ScrollLock) {
            forwarding = !forwarding;
            println!("Forwarding: {}", if forwarding { "ON" } else { "OFF" });
            return;
        }

        if !forwarding {
            return;
        }

        if let Some(message) = message_from_event(event.event_type) {
            if sender.send(message).is_err() {
                eprintln!("network thread stopped");
                std::process::exit(1);
            }
        }
    });

    if let Err(error) = result {
        eprintln!("failed to listen for events: {error:?}");
    }
}
