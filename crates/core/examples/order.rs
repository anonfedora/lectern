//! Writes the printable page for a saved service: cargo run --example order -- service.json out.html "Sunday 27 December 2026"
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let s = serde_json::from_slice(&std::fs::read(&a[0]).unwrap()).unwrap();
    std::fs::write(&a[1], lectern_core::service::printable(&s, &a[2])).unwrap();
}
