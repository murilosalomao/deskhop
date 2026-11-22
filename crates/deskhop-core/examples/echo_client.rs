//! E2.1: a TCP client that sends one line to the server and prints the reply.
//!
//! Run with: cargo run -p deskhop-core --example echo_client

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;

fn main() {
    // First command-line argument (e.g. "192.168.0.10:4242"), or localhost by default.
    let address = std::env::args()
        .nth(1)
        .unwrap_or("127.0.0.1:4242".to_string());

    let mut stream = TcpStream::connect(&address).expect("could not connect to server");

    writeln!(stream, "hello from the client").expect("could not send message");
    println!("Message sent.");

    // Now wait for the server's reply, one line.
    let mut reader = BufReader::new(stream);
    let mut reply = String::new();
    reader.read_line(&mut reply).expect("could not read reply");

    println!("reply: {}", reply.trim());
}
