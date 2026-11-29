//! deskhop-core: protocol and logic that does not depend on the operating system.

use serde::{Deserialize, Serialize};

pub mod layout;
pub mod switcher;

/// A mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

/// A keyboard key. Starts with letters, digits and space; more will be added.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Key {
    A, B, C, D, E, F, G, H, I, J, K, L, M,
    N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    Num0, Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9,
    Space,
}

/// One physical screen, placed on the machine's virtual desktop.
///
/// `x` and `y` are the top-left corner, in pixels. The main monitor usually
/// starts at (0, 0); others are placed around it, and can have negative or
/// offset coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Monitor {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// A message sent between two deskhop machines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Message {
    /// Sent when a connection starts: the monitors of the machine that sends it.
    Hello { monitors: Vec<Monitor> },
    /// The pointer moved to an absolute position.
    MouseMove { x: i32, y: i32 },
    /// A mouse button was pressed.
    ButtonPress(MouseButton),
    /// A mouse button was released.
    ButtonRelease(MouseButton),
    /// The wheel was scrolled.
    Wheel { delta_x: i64, delta_y: i64 },
    /// A key was pressed.
    KeyPress(Key),
    /// A key was released.
    KeyRelease(Key),
    /// A line of text (useful for testing the connection).
    Text(String),
}

impl Message {
    /// Encodes the message as one line of JSON (without the trailing newline).
    pub fn encode(&self) -> String {
        serde_json::to_string(self).expect("a Message can always be serialized")
    }

    /// Decodes one line of JSON into a message.
    pub fn decode(line: &str) -> Result<Message, serde_json::Error> {
        serde_json::from_str(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_message_survives_a_json_round_trip() {
        let messages = [
            Message::MouseMove { x: 300, y: 450 },
            Message::ButtonPress(MouseButton::Left),
            Message::ButtonRelease(MouseButton::Right),
            Message::Wheel { delta_x: 0, delta_y: -1 },
            Message::KeyPress(Key::A),
            Message::KeyRelease(Key::Num7),
            Message::Text("hello".to_string()),
            Message::Hello {
                monitors: vec![
                    Monitor { x: 0, y: 0, width: 2560, height: 1080 },
                    Monitor { x: 2560, y: 264, width: 1920, height: 1080 },
                ],
            },
        ];

        for original in messages {
            let json = serde_json::to_string(&original).unwrap();
            let decoded: Message = serde_json::from_str(&json).unwrap();
            assert_eq!(original, decoded);
        }
    }
}
