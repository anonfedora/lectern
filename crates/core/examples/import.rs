//! Checks whether a Bible file can be read: cargo run --example import -- file.xml
fn main() {
    for f in std::env::args().skip(1) {
        match lectern_core::formats::bible(&[f.clone().into()]) {
            Ok(b) => println!("{f}: {} ({}), {}, {} verses. John 3:16: {}", b.version.name, b.version.code, b.version.language, b.verses.len(),
                b.verses.iter().find(|v| (v.book, v.chapter, v.verse) == (43, 3, 16)).map(|v| v.text.as_str()).unwrap_or("missing")),
            Err(e) => println!("{f}: {e}"),
        }
    }
}
