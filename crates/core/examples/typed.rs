//! What the search box makes of each line of text.
use lectern_core::{hausa, reference::{find_spoken, parse_typed}};
fn main() {
    for l in std::io::stdin().lines().map_while(Result::ok) {
        println!("{l:52} typed: {:22} spoken: {}", parse_typed(&l).map_or("-".into(), |r| r.label(true)), find_spoken(&l).pop().map(|f| f.reference).or_else(|| hausa::find(&l)).map_or("-".into(), |r| r.label(true)));
    }
}
