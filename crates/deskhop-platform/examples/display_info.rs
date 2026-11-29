//! E3.1 (step 1): print the size of the screen as the OS reports it to us.
//!
//! Run with: cargo run -p deskhop-platform --example display_info

use rdev::display_size;

fn main() {
    match display_size() {
        Ok((width, height)) => println!("screen size: {width} x {height}"),
        Err(error) => eprintln!("could not read the screen size: {error:?}"),
    }
}
