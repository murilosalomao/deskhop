//! deskhop-core: protocol and logic that does not depend on the operating system.

use serde::{Deserialize, Serialize};

/// A message sent between two deskhop machines.
#[derive(Debug, Serialize, Deserialize)]
pub enum Message {
    /// The pointer moved to an absolute position.
    MouseMove { x: i32, y: i32 },
    /// A line of text (useful for testing the connection).
    Text(String),
}
