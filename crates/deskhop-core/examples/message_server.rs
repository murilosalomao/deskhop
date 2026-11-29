//! E2.2 (step 2): a server that receives JSON-encoded Messages and reacts to each one.
//!
//! Run with: cargo run -p deskhop-core --example message_server

use deskhop_core::Message;
use std::io::{BufRead, BufReader};
use std::net::TcpListener;

fn main() {
    let listener = TcpListener::bind("127.0.0.1:4243").expect("could not bind port 4243");
    start(&listener);
}

fn start(listener: &TcpListener) {
    loop {
        println!("Waiting for a connection on port 4243...");
        let (stream, address) = listener.accept().expect("could not accept connection");
        println!("Connected: {address}");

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

/// Decodes one line of JSON and reacts to the message inside it.
fn handle_line(text: &str) {
    match serde_json::from_str::<Message>(text) {
        Ok(Message::MouseMove { x, y }) => println!("move the pointer to ({x}, {y})"),
        Ok(Message::ButtonPress(button)) => println!("button pressed: {button:?}"),
        Ok(Message::ButtonRelease(button)) => println!("button released: {button:?}"),
        Ok(Message::Wheel { delta_x, delta_y }) => println!("scroll by ({delta_x}, {delta_y})"),
        Ok(Message::KeyPress(key)) => println!("key pressed: {key:?}"),
        Ok(Message::KeyRelease(key)) => println!("key released: {key:?}"),
        Ok(Message::Text(content)) => println!("text: {content}"),
        Ok(Message::Hello { monitors }) => println!("hello with {} monitor(s): {monitors:?}", monitors.len()),

        // A bad message must not crash the server: report it and keep going.
        Err(error) => eprintln!("ignoring invalid message {text:?}: {error}"),
    }
}
