//! E1.1: print every mouse/keyboard event the OS reports.
//!
//! Run with: cargo run -p deskhop-platform --example log_events
//! Stop with Ctrl+C in the terminal.

use rdev::{Event, EventType, listen};

fn main() {
    println!("Listening for input events. Press Ctrl+C to quit.");

    // `listen` blocks forever and calls our closure for each event.
    // It returns a Result, so we match on the error case.
    if let Err(error) = listen(handle_event) {
        eprintln!("Failed to listen for events: {error:?}");
    }
}

fn handle_event(event: Event) {
    match event.event_type {
        EventType::MouseMove { x, y } => println!("mouse move  x={x:.0} y={y:.0}"),
        EventType::ButtonPress(button) => println!("button down {button:?}"),
        EventType::ButtonRelease(button) => println!("button up   {button:?}"),
        EventType::Wheel { delta_x, delta_y } => {
            println!("wheel       dx={delta_x} dy={delta_y}")
        }
        EventType::KeyPress(key) => {
            // `event.name` holds the typed character, if any.
            println!("key down    {key:?} name={:?}", event.name)
        }
        EventType::KeyRelease(key) => println!("key up      {key:?}"),
    }
}
