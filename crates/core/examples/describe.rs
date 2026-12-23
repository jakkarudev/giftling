//! Prints what the app reads from gift files, one JSON object per line: `describe <file>...`
fn main() {
    for path in std::env::args().skip(1) {
        let read = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| event_core::Gift::parse(&b));
        match read {
            Ok(gift) => println!("{}", serde_json::json!({ "file": path, "title": gift.title, "contents": gift.contents })),
            Err(why) => eprintln!("{path}: {why}"),
        }
    }
}
