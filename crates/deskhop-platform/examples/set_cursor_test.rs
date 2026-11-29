//! E3.3b (step 1): moves the real pointer to a few absolute positions.
//!
//! Run with: cargo run -p deskhop-platform --example set_cursor_test

#[cfg(not(windows))]
fn main() {
    println!("This experiment only works on Windows.");
}

#[cfg(windows)]
fn main() {
    use deskhop_platform::set_cursor_pos;
    use std::time::Duration;

    for (x, y) in [(500, 500), (1000, 500), (1000, 800), (500, 800)] {
        println!("moving the pointer to ({x}, {y})");
        if let Err(error) = set_cursor_pos(x, y) {
            eprintln!("could not move the pointer: {error}");
        }
        std::thread::sleep(Duration::from_millis(800));
    }
}
