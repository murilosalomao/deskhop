//! E2.2 (step 2): a client that sends a few JSON-encoded Messages.
//!
//! Run with: cargo run -p deskhop-core --example message_client

use deskhop_core::Message;
use std::io::Write;
use std::net::TcpStream;

fn main() {
    let mut stream = TcpStream::connect("127.0.0.1:4243").expect("could not connect to server");

    send(&mut stream, &Message::Text("hello".to_string()));
    send(&mut stream, &Message::MouseMove { x: 300, y: 450 });

    // Not a valid Message on purpose: the server should survive it.
    writeln!(stream, "this is not json").expect("could not send");

    send(&mut stream, &Message::MouseMove { x: 10, y: 20 });
    println!("Messages sent.");
}

/// Serializes a message to one line of JSON and writes it to the connection.
fn send(stream: &mut TcpStream, message: &Message) {
    let json = serde_json::to_string(message).expect("could not serialize");
    writeln!(stream, "{json}").expect("could not send");
}
