//! The pointer crosses from this machine into the receiver by pushing it against a screen edge.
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
//!
//! The layout editor (`cargo run -p deskhop-app -- 192.168.1.50:4244`) does the same and
//! lets you drag the receiver's screens instead of typing their position.

#[cfg(not(windows))]
fn main() {
    println!("This example only works on Windows.");
}

#[cfg(windows)]
fn main() {
    use deskhop_core::layout::parse_position;
    use deskhop_platform::Session;
    use std::time::Duration;

    let address = std::env::args()
        .nth(1)
        .unwrap_or("127.0.0.1:4244".to_string());

    let origin = match std::env::args().nth(2) {
        Some(text) => match parse_position(&text) {
            Some(origin) => Some(origin),
            None => {
                eprintln!("expected the position as X,Y (for example 4480,0), got {text:?}");
                std::process::exit(1);
            }
        },
        None => None,
    };

    let session = Session::connect(&address, origin).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(1);
    });

    println!("Connected to {address}.");
    println!("Receiver monitors: {:?}", session.remote_monitors());
    println!(
        "The receiver's screens start at {:?} on this machine's desktop.",
        session.remote_origin()
    );
    println!("Push the pointer against the edge to cross. ScrollLock = emergency exit.");

    // Everything runs on background threads; just wait here until the connection is lost.
    while session.is_connected() {
        std::thread::sleep(Duration::from_millis(500));
    }

    eprintln!("Connection lost.");
    std::process::exit(1);
}
