//! E2.3 (part 2): captures local input events and sends them over TCP.
//!
//! WARNING: do NOT run this against a receiver on the same machine. The receiver
//! injects events, this program captures them and sends them again: an endless loop.
//!
//! Run with: cargo run -p deskhop-platform --example remote_sender -- 192.168.3.13:4244

use deskhop_core::Message;
use deskhop_platform::message_from_event;
use rdev::{listen, EventType, Key};
use std::io::Write;
use std::net::TcpStream;
use std::sync::mpsc;
use std::thread;

fn main() {
    let address = std::env::args()
        .nth(1)
        .unwrap_or("127.0.0.1:4244".to_string());

    let mut stream = TcpStream::connect(&address).expect("could not connect to the receiver");

    // Send small packets right away instead of waiting to batch them (Nagle's algorithm).
    stream.set_nodelay(true).expect("could not set TCP_NODELAY");
    println!("Connected to {address}. Forwarding is OFF: press ScrollLock to toggle. Ctrl+C to quit.");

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

    // The hook closure owns `sender` and `forwarding` (`move`) and runs once per event.
    // It must return quickly: it only puts messages in the queue.
    let result = listen(move |event| {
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
