//! E1.2 (step 2): move the mouse pointer smoothly along a line.
//!
//! Run with: cargo run -p deskhop-platform --example inject_events

use rdev::{simulate, Button, EventType, Key};
use std::{thread, time::Duration};

fn main() {
    // Jump to the starting point.
    move_to(280.0, 280.0);
    click(Button::Left);
    write_word("banana 123");
    
    // drag(Button::Left);
    // move_square(300, 300, 600, 600);

    println!("Done.");
}

fn write_word(word: &str) {
    for c in word.chars() {
        if let Some(key) = key_from_char(c) {
            press_key(key);
            // thread::sleep(Duration::from_millis(50));
        } else {
            eprintln!("No key for character {c:?}");
        }
    }
}

fn press_key(key: Key) {
    send(EventType::KeyPress(key));
    // thread::sleep(Duration::from_millis(50));
    send(EventType::KeyRelease(key));
}

fn drag(button: Button) {
    send(EventType::ButtonPress(button));
    thread::sleep(Duration::from_millis(50));
    move_to(350.0, 350.0);
    send(EventType::ButtonRelease(button));
}

fn click(button: Button) {
    send(EventType::ButtonPress(button));
    // thread::sleep(Duration::from_millis(50));
    send(EventType::ButtonRelease(button));
}

fn move_square(x1: i32, y1: i32, x2: i32, y2: i32) {
    move_horizontally(x1, x2, y1);
    move_vertically(y1, y2, x2);
    move_horizontally(x2, x1, y2);
    move_vertically(y2, y1, x1);
}

fn move_horizontally(from_x: i32, to_x: i32, y: i32) {
    let steps = (to_x - from_x).abs();
    let dir = if to_x >= from_x { 1 } else { -1 };
    for i in 0..=steps {
        let x = from_x + i * dir;
        move_to(x as f64, y as f64);
        thread::sleep(Duration::from_millis(2));
    }
}

fn move_vertically(from_y: i32, to_y: i32, x: i32) {
    let steps = (to_y - from_y).abs();
    let dir = if to_y >= from_y { 1 } else { -1 };
    for i in 0..=steps {
        let y = from_y + i * dir;
        move_to(x as f64, y as f64);
        thread::sleep(Duration::from_millis(2));
    }
}

fn move_to(x: f64, y: f64) {
    send(EventType::MouseMove { x, y });
}

fn key_from_char(c: char) -> Option<Key> {
    match c {
        'a' => Some(Key::KeyA),
        'b' => Some(Key::KeyB),
        'c' => Some(Key::KeyC),
        'd' => Some(Key::KeyD),
        'e' => Some(Key::KeyE),
        'f' => Some(Key::KeyF),
        'g' => Some(Key::KeyG),
        'h' => Some(Key::KeyH),
        'i' => Some(Key::KeyI),
        'j' => Some(Key::KeyJ),
        'k' => Some(Key::KeyK),
        'l' => Some(Key::KeyL),
        'm' => Some(Key::KeyM),
        'n' => Some(Key::KeyN),
        'o' => Some(Key::KeyO),
        'p' => Some(Key::KeyP),
        'q' => Some(Key::KeyQ),
        'r' => Some(Key::KeyR),
        's' => Some(Key::KeyS),
        't' => Some(Key::KeyT),
        'u' => Some(Key::KeyU),
        'v' => Some(Key::KeyV),
        'w' => Some(Key::KeyW),
        'x' => Some(Key::KeyX),
        'y' => Some(Key::KeyY),
        'z' => Some(Key::KeyZ),
        '0' => Some(Key::Num0),
        '1' => Some(Key::Num1),
        '2' => Some(Key::Num2),
        '3' => Some(Key::Num3),
        '4' => Some(Key::Num4),
        '5' => Some(Key::Num5),
        '6' => Some(Key::Num6),
        '7' => Some(Key::Num7),
        '8' => Some(Key::Num8),
        '9' => Some(Key::Num9),
        ' ' => Some(Key::Space),
        _ => None,
    }
}

fn send(event: EventType) {
    if let Err(error) = simulate(&event) {
        eprintln!("Failed to simulate event: {error:?}");
    }
}
