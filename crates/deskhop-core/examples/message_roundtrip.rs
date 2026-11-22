//! E2.2 (step 1): turn a Message into JSON text and back, without any network.
//!
//! Run with: cargo run -p deskhop-core --example message_roundtrip

use deskhop_core::Message;

fn main() {
    let original = Message::MouseMove { x: 300, y: 450 };

    // Message -> JSON text
    let json = serde_json::to_string(&original).expect("could not serialize");
    println!("as JSON: {json}");

    // JSON text -> Message
    let decoded: Message = serde_json::from_str(&json).expect("could not deserialize");
    println!("decoded: {decoded:?}");

    // Try the other variant too.
    let text = Message::Text("hello".to_string());
    println!(
        "as JSON: {}",
        serde_json::to_string(&text).expect("could not serialize")
    );
}
