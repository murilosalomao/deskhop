//! E3.3a: experiment. Can we freeze the local mouse and still measure its movement?
//!
//! Press F8 to start capturing. The real pointer should freeze while the mouse events
//! are swallowed. Move the mouse, STOP for about a second, move again, then press F8
//! again: the program prints a report about what the hook saw around each pause.
//!
//! SAFETY: while capturing, mouse events are swallowed. Press F8 again to release.
//! As a last resort the program exits by itself after 40 seconds, which restores the mouse.
//!
//! Run with: cargo run -p deskhop-platform --example grab_test

use rdev::{grab, Event, EventType, Key};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// One mouse event seen while capturing.
struct Sample {
    ms: u128,
    x: f64,
    y: f64,
}

// `grab` takes a `Fn` closure (not `FnMut`), so shared state lives in statics
// that can be changed through a shared reference.
static CAPTURING: AtomicBool = AtomicBool::new(false);
static LAST_POSITION: Mutex<(f64, f64)> = Mutex::new((0.0, 0.0));
static ANCHOR: Mutex<(f64, f64)> = Mutex::new((0.0, 0.0));
static SAMPLES: Mutex<Vec<Sample>> = Mutex::new(Vec::new());
static START: OnceLock<Instant> = OnceLock::new();

/// A pause longer than this (in milliseconds) is reported.
const PAUSE_MS: u128 = 80;

fn main() {
    println!("Press F8 to start/stop capturing. Auto-exit in 40 seconds.");

    // Safety net: whatever happens, give the mouse back.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(40));
        println!("40 seconds passed: exiting.");
        std::process::exit(0);
    });

    if let Err(error) = grab(handle_event) {
        eprintln!("grab failed: {error:?}");
    }
}

/// Returning `Some(event)` lets the event through; `None` swallows it.
fn handle_event(event: Event) -> Option<Event> {
    match event.event_type {
        EventType::KeyPress(Key::F8) => {
            let capturing = !CAPTURING.load(Ordering::SeqCst);
            CAPTURING.store(capturing, Ordering::SeqCst);

            if capturing {
                // The pointer froze at the last position we saw.
                let last = *LAST_POSITION.lock().unwrap();
                *ANCHOR.lock().unwrap() = last;
                SAMPLES.lock().unwrap().clear();
                println!("CAPTURING from ({}, {}). Move, pause, move, then F8.", last.0, last.1);
            } else {
                println!("RELEASED");
                print_report();
            }
            Some(event)
        }

        EventType::MouseMove { x, y } => {
            if !CAPTURING.load(Ordering::SeqCst) {
                *LAST_POSITION.lock().unwrap() = (x, y);
                return Some(event);
            }

            // Record quietly: printing inside the hook would slow it down.
            let ms = START.get_or_init(Instant::now).elapsed().as_millis();
            SAMPLES.lock().unwrap().push(Sample { ms, x, y });

            None // swallow: the real pointer does not move
        }

        _ => Some(event),
    }
}

/// Prints how the raw position behaved, especially right after each pause.
fn print_report() {
    let anchor = *ANCHOR.lock().unwrap();
    let samples = SAMPLES.lock().unwrap();

    println!("{} mouse events captured. Anchor: ({}, {})", samples.len(), anchor.0, anchor.1);

    let describe = |s: &Sample| {
        format!(
            "raw ({}, {})  delta from anchor ({}, {})",
            s.x,
            s.y,
            s.x - anchor.0,
            s.y - anchor.1
        )
    };

    if let Some(first) = samples.first() {
        println!("first event:  {}", describe(first));
    }

    for pair in samples.windows(2) {
        let gap = pair[1].ms - pair[0].ms;
        if gap > PAUSE_MS {
            println!("--- pause of {gap} ms ---");
            println!("  before: {}", describe(&pair[0]));
            println!("  after:  {}", describe(&pair[1]));
        }
    }

    if let Some(last) = samples.last() {
        println!("last event:   {}", describe(last));
    }
}
