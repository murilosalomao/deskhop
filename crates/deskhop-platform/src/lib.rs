//! deskhop-platform: translates between operating system input events
//! (as seen by `rdev`) and deskhop protocol messages.

use deskhop_core::{Key, Message, Monitor, MouseButton};
use rdev::{Button, EventType, Key as RdevKey};

#[cfg(windows)]
mod windows_input;
#[cfg(windows)]
pub use windows_input::{cursor_pos, scroll_lock_held, set_cursor_pos, watch_raw_mouse};

#[cfg(windows)]
mod session;
#[cfg(windows)]
pub use session::Session;

/// Asks Windows for the list of connected monitors and where they sit on the
/// virtual desktop. This is the only `unsafe` code in the project so far.
#[cfg(windows)]
pub fn list_monitors() -> Vec<Monitor> {
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
    use windows::core::BOOL;

    /// Windows calls this once per monitor. `data` carries a pointer to our Vec.
    unsafe extern "system" fn collect_monitor(
        _monitor: HMONITOR,
        _hdc: HDC,
        rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        // SAFETY: `data` is the pointer to the Vec we passed below, which is
        // alive for the whole call, and `rect` is valid during the callback.
        let (monitors, rect) = unsafe { (&mut *(data.0 as *mut Vec<Monitor>), *rect) };

        monitors.push(Monitor {
            x: rect.left,
            y: rect.top,
            width: (rect.right - rect.left) as u32,
            height: (rect.bottom - rect.top) as u32,
        });

        BOOL::from(true) // keep enumerating
    }

    let mut monitors: Vec<Monitor> = Vec::new();

    // SAFETY: the callback only touches `monitors`, which outlives the call.
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(collect_monitor),
            LPARAM(&mut monitors as *mut Vec<Monitor> as isize),
        );
    }

    monitors
}

/// Translates an OS event into a protocol message.
/// Returns `None` for events the protocol does not support (yet).
pub fn message_from_event(event: EventType) -> Option<Message> {
    match event {
        EventType::MouseMove { x, y } => Some(Message::MouseMove {
            x: x as i32,
            y: y as i32,
        }),
        EventType::ButtonPress(button) => Some(Message::ButtonPress(button_from_rdev(button)?)),
        EventType::ButtonRelease(button) => {
            Some(Message::ButtonRelease(button_from_rdev(button)?))
        }
        EventType::Wheel { delta_x, delta_y } => Some(Message::Wheel { delta_x, delta_y }),
        EventType::KeyPress(key) => Some(Message::KeyPress(key_from_rdev(key)?)),
        EventType::KeyRelease(key) => Some(Message::KeyRelease(key_from_rdev(key)?)),
    }
}

/// Translates a protocol message into an OS event, ready to be injected.
/// Returns `None` for messages that are not input events (like `Text`).
pub fn event_from_message(message: Message) -> Option<EventType> {
    match message {
        Message::MouseMove { x, y } => Some(EventType::MouseMove {
            x: x as f64,
            y: y as f64,
        }),
        Message::ButtonPress(button) => Some(EventType::ButtonPress(button_to_rdev(button))),
        Message::ButtonRelease(button) => Some(EventType::ButtonRelease(button_to_rdev(button))),
        Message::Wheel { delta_x, delta_y } => Some(EventType::Wheel { delta_x, delta_y }),
        Message::KeyPress(key) => Some(EventType::KeyPress(key_to_rdev(key))),
        Message::KeyRelease(key) => Some(EventType::KeyRelease(key_to_rdev(key))),
        Message::Text(_) | Message::Hello { .. } => None,
    }
}

fn button_from_rdev(button: Button) -> Option<MouseButton> {
    match button {
        Button::Left => Some(MouseButton::Left),
        Button::Right => Some(MouseButton::Right),
        Button::Middle => Some(MouseButton::Middle),
        Button::Unknown(_) => None,
    }
}

fn button_to_rdev(button: MouseButton) -> Button {
    match button {
        MouseButton::Left => Button::Left,
        MouseButton::Right => Button::Right,
        MouseButton::Middle => Button::Middle,
    }
}

fn key_from_rdev(key: RdevKey) -> Option<Key> {
    match key {
        RdevKey::KeyA => Some(Key::A),
        RdevKey::KeyB => Some(Key::B),
        RdevKey::KeyC => Some(Key::C),
        RdevKey::KeyD => Some(Key::D),
        RdevKey::KeyE => Some(Key::E),
        RdevKey::KeyF => Some(Key::F),
        RdevKey::KeyG => Some(Key::G),
        RdevKey::KeyH => Some(Key::H),
        RdevKey::KeyI => Some(Key::I),
        RdevKey::KeyJ => Some(Key::J),
        RdevKey::KeyK => Some(Key::K),
        RdevKey::KeyL => Some(Key::L),
        RdevKey::KeyM => Some(Key::M),
        RdevKey::KeyN => Some(Key::N),
        RdevKey::KeyO => Some(Key::O),
        RdevKey::KeyP => Some(Key::P),
        RdevKey::KeyQ => Some(Key::Q),
        RdevKey::KeyR => Some(Key::R),
        RdevKey::KeyS => Some(Key::S),
        RdevKey::KeyT => Some(Key::T),
        RdevKey::KeyU => Some(Key::U),
        RdevKey::KeyV => Some(Key::V),
        RdevKey::KeyW => Some(Key::W),
        RdevKey::KeyX => Some(Key::X),
        RdevKey::KeyY => Some(Key::Y),
        RdevKey::KeyZ => Some(Key::Z),
        RdevKey::Num0 => Some(Key::Num0),
        RdevKey::Num1 => Some(Key::Num1),
        RdevKey::Num2 => Some(Key::Num2),
        RdevKey::Num3 => Some(Key::Num3),
        RdevKey::Num4 => Some(Key::Num4),
        RdevKey::Num5 => Some(Key::Num5),
        RdevKey::Num6 => Some(Key::Num6),
        RdevKey::Num7 => Some(Key::Num7),
        RdevKey::Num8 => Some(Key::Num8),
        RdevKey::Num9 => Some(Key::Num9),
        RdevKey::Space => Some(Key::Space),
        _ => None,
    }
}

fn key_to_rdev(key: Key) -> RdevKey {
    match key {
        Key::A => RdevKey::KeyA,
        Key::B => RdevKey::KeyB,
        Key::C => RdevKey::KeyC,
        Key::D => RdevKey::KeyD,
        Key::E => RdevKey::KeyE,
        Key::F => RdevKey::KeyF,
        Key::G => RdevKey::KeyG,
        Key::H => RdevKey::KeyH,
        Key::I => RdevKey::KeyI,
        Key::J => RdevKey::KeyJ,
        Key::K => RdevKey::KeyK,
        Key::L => RdevKey::KeyL,
        Key::M => RdevKey::KeyM,
        Key::N => RdevKey::KeyN,
        Key::O => RdevKey::KeyO,
        Key::P => RdevKey::KeyP,
        Key::Q => RdevKey::KeyQ,
        Key::R => RdevKey::KeyR,
        Key::S => RdevKey::KeyS,
        Key::T => RdevKey::KeyT,
        Key::U => RdevKey::KeyU,
        Key::V => RdevKey::KeyV,
        Key::W => RdevKey::KeyW,
        Key::X => RdevKey::KeyX,
        Key::Y => RdevKey::KeyY,
        Key::Z => RdevKey::KeyZ,
        Key::Num0 => RdevKey::Num0,
        Key::Num1 => RdevKey::Num1,
        Key::Num2 => RdevKey::Num2,
        Key::Num3 => RdevKey::Num3,
        Key::Num4 => RdevKey::Num4,
        Key::Num5 => RdevKey::Num5,
        Key::Num6 => RdevKey::Num6,
        Key::Num7 => RdevKey::Num7,
        Key::Num8 => RdevKey::Num8,
        Key::Num9 => RdevKey::Num9,
        Key::Space => RdevKey::Space,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_move_drops_the_decimals() {
        let message = message_from_event(EventType::MouseMove { x: 300.7, y: 450.2 });
        assert_eq!(message, Some(Message::MouseMove { x: 300, y: 450 }));
    }

    #[test]
    fn a_key_press_travels_both_ways() {
        let message = message_from_event(EventType::KeyPress(RdevKey::KeyQ)).unwrap();
        assert_eq!(message, Message::KeyPress(Key::Q));

        let event = event_from_message(message).unwrap();
        assert_eq!(event, EventType::KeyPress(RdevKey::KeyQ));
    }

    #[test]
    fn unsupported_keys_and_text_are_ignored() {
        assert_eq!(message_from_event(EventType::KeyPress(RdevKey::Alt)), None);
        assert_eq!(event_from_message(Message::Text("hi".to_string())), None);
    }
}
