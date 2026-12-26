//! Pipe text in, see which references are found: echo "john three sixteen" | cargo run --example detect
use lectern_core::reference::find_spoken;
fn main() {
    for l in std::io::stdin().lines().map_while(Result::ok) {
        println!("{}", find_spoken(&l).iter().map(|f| f.reference.label(false)).collect::<Vec<_>>().join(", "));
    }
}
