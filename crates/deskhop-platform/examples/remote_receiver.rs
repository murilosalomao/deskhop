//! E2.3 (part 1): receives messages over TCP and injects them as real input events.
//!
//! Run with: cargo run -p deskhop-platform --example remote_receiver
//! Listen to other machines: ... --example remote_receiver -- 0.0.0.0:4244

use deskhop_core::Message;
use deskhop_platform::{event_from_message, list_monitors};
use rdev::simulate;
use std::io::{BufRead, BufReader, Write};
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

        // Handshake: introduce ourselves first, before reading anything.
        // `BufReader::new(stream)` takes ownership, so keep a second handle to write with.
        let mut writer = stream.try_clone().expect("could not clone the connection");
        let hello = Message::Hello {
            monitors: list_monitors(),
        };
        let line = format!("{}\n", hello.encode());
        writer
            .write_all(line.as_bytes())
            .expect("could not send hello");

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

/// Decodes one line. A `Hello` is printed; an input event is injected.
fn handle_line(text: &str) {
    let message = match Message::decode(text) {
        Ok(message) => message,
        Err(error) => {
            eprintln!("ignoring invalid message {text:?}: {error}");
            return;
        }
    };

    if let Message::Hello { monitors } = &message {
        println!("Sender monitors: {monitors:?}");
        return;
    }

    if let Some(event) = event_from_message(message) {
        if let Err(error) = simulate(&event) {
            eprintln!("failed to inject {event:?}: {error:?}");
        }
    }
}
