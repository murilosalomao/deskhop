//! E3.1 (step 2): list every monitor and where it sits on the virtual desktop.
//!
//! Run with: cargo run -p deskhop-platform --example list_monitors

use deskhop_platform::list_monitors;

fn main() {
    let monitors = list_monitors();
    println!("{} monitor(s) found:", monitors.len());

    for (index, monitor) in monitors.iter().enumerate() {
        println!(
            "  #{index}: {} x {} at ({}, {})",
            monitor.width, monitor.height, monitor.x, monitor.y
        );
    }
}
