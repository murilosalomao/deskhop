//! E3.3b (step 1): the Raw Input code now lives in the library; this just uses it.
//!
//! Prints the physical mouse movement summed every half second. Does not block or
//! change anything. Exits by itself after 20 seconds.
//!
//! Run with: cargo run -p deskhop-platform --example raw_input_test

#[cfg(not(windows))]
fn main() {
    println!("This experiment only works on Windows.");
}

#[cfg(windows)]
fn main() {
    use deskhop_platform::watch_raw_mouse;
    use std::sync::atomic::{AtomicI64, Ordering};
    use std::time::Duration;

    // The callback may run on another thread, so the totals are atomics in statics.
    static DX: AtomicI64 = AtomicI64::new(0);
    static DY: AtomicI64 = AtomicI64::new(0);

    watch_raw_mouse(|dx, dy| {
        DX.fetch_add(dx as i64, Ordering::SeqCst);
        DY.fetch_add(dy as i64, Ordering::SeqCst);
    })
    .expect("could not watch the raw mouse");

    println!("Watching raw mouse movement. Move the mouse; auto-exit in 20 seconds.");

    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(500));
        let dx = DX.swap(0, Ordering::SeqCst);
        let dy = DY.swap(0, Ordering::SeqCst);
        if dx != 0 || dy != 0 {
            println!("moved dx={dx} dy={dy}");
        }
    }
}
