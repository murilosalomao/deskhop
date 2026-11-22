//! E2.3 (part 2): captures local input events and sends them over TCP.
//!
//! WARNING: do NOT run this against a receiver on the same machine. The receiver
//! injects events, this program captures them and sends them again: an endless loop.
//!
//! Run with: cargo run -p deskhop-platform --example remote_sender -- 192.168.3.13:4244

use deskhop_platform::message_from_event;
use rdev::listen;
use std::io::Write;
use std::net::TcpStream;

fn main() {
    let address = std::env::args()
        .nth(1)
        .unwrap_or("127.0.0.1:4244".to_string());

    let mut stream = TcpStream::connect(&address).expect("could not connect to the receiver");
    println!("Connected to {address}. Press Ctrl+C in this terminal to stop.");

    // The closure takes ownership of `stream` (`move`) and runs once per event.
    let result = listen(move |event| {
        if let Some(message) = message_from_event(event.event_type) {
            if let Err(error) = writeln!(stream, "{}", message.encode()) {
                eprintln!("could not send: {error}");
            }
        }
    });

    if let Err(error) = result {
        eprintln!("failed to listen for events: {error:?}");
    }
}
