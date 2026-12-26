//! Tries a real OBS: cargo run -p lectern-stream --example obs -- <port> <password> <scene>
use lectern_stream::obs::{Address, Obs};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let o = Obs::start(Address { port: a[0].parse().unwrap(), password: a[1].clone(), ..Default::default() }, |s| println!("{}", serde_json::to_string(&s).unwrap()));
    std::thread::sleep(std::time::Duration::from_secs(2));
    if let Some(s) = a.get(2) { o.scene(s); }
    std::thread::sleep(std::time::Duration::from_secs(2));
}
