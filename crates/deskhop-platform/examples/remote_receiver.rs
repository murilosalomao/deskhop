//! E2.3 (part 1): receives messages over TCP and injects them as real input events.
//!
//! Run with: cargo run -p deskhop-platform --example remote_receiver
//! Listen to other machines: ... --example remote_receiver -- 0.0.0.0:4244

use deskhop_core::Message;
use deskhop_platform::event_from_message;
use rdev::simulate;
use std::io::{BufRead, BufReader};
use std::net::TcpListener;

fn main() {
    let address = std::env::args()
        .nth(1)
        .unwrap_or("127.0.0.1:4244".to_string());

    let listener = TcpListener::bind(&address).expect("could not bind to the address");
    println!("Receiver listening on {address}");

    loop {
        let (stream, peer) = listener.accept().expect("could not accept connection");
        println!("Connected: {peer}");

        for line in BufReader::new(stream).lines() {
            match line {
                Ok(text) => handle_line(&text),
                Err(error) => {
                    eprintln!("read error: {error}");
                    break;
                }
            }
        }

        println!("Connection closed.");
    }
}

/// Decodes one line and, if it is an input event, injects it.
fn handle_line(text: &str) {
    let message = match Message::decode(text) {
        Ok(message) => message,
        Err(error) => {
            eprintln!("ignoring invalid message {text:?}: {error}");
            return;
        }
    };

    if let Some(event) = event_from_message(message) {
        if let Err(error) = simulate(&event) {
            eprintln!("failed to inject {event:?}: {error:?}");
        }
    }
}
