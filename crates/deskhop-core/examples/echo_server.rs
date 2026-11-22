//! E2.1: a TCP server that prints every line it receives and echoes it back.
//!
//! Run with: cargo run -p deskhop-core --example echo_server

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

fn main() {
    // First command-line argument, or localhost only by default.
    // Use "0.0.0.0:4242" to accept connections from other machines.
    let address = std::env::args()
        .nth(1)
        .unwrap_or("127.0.0.1:4242".to_string());

    let listener = TcpListener::bind(&address).expect("could not bind to the address");
    println!("Listening on {address}");
    open_connection(&listener);
}

fn open_connection(listener: &TcpListener) {
    loop {
        println!("Waiting for a connection on port 4242...");

        // `accept` blocks until someone connects.
        let (stream, address) = listener.accept().expect("could not accept connection");
        println!("Connected: {address}");

        // `BufReader::new(stream)` takes ownership of `stream`, so we make a
        // second handle to the same connection first, to write replies with.
        let mut writer = stream.try_clone().expect("could not clone the connection");

        // Read the incoming bytes line by line.
        let reader = BufReader::new(stream);
        for line in reader.lines() {
            match line {
                Ok(text) => {
                    println!("received: {text}");
                    writeln!(writer, "echo: {text}").expect("could not send reply");
                }
                Err(error) => {
                    eprintln!("read error: {error}");
                    break;
                }
            }
        }
        println!("Connection closed.");
    }
}
