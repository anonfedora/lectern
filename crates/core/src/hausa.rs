//! Finds a reference in Hausa that the recogniser wrote by ear.
//!
//! It often loses word breaks and swaps close sounds: "budi matasura daya aya yaya"
//! for "buɗe Matta sura ɗaya aya ɗaya". A reference always has the same shape, so we
//! look for the reading of that shape that sounds most like what was written:
//!
//! ```text
//! BOOK  [sura]  NUMBER  aya  NUMBER  [zuwa NUMBER]
//! ```

use crate::books::BOOKS;
use crate::reference::Reference;
use crate::text::fold;
use std::sync::OnceLock;

/// Letters only, no breaks, doubled letters single, and sounds the recogniser mixes up made equal.
fn sound(s: &str) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for c in fold(s).chars().filter(char::is_ascii_alphabetic) {
        let c = match c { 'l' => 'r', 'v' | 'f' | 'p' => 'f', 'q' | 'c' => 'k', 'z' => 's', 'j' => 'y', 'o' => 'u', 'e' => 'i', c => c } as u8;
        if out.last() != Some(&c) { out.push(c); }
    }
    out
}

fn say(n: u16) -> Vec<String> {
    const U: [&str; 10] = ["", "daya", "biyu", "uku", "hudu", "biyar", "shida", "bakwai", "takwas", "tara"];
    const T: [&str; 10] = ["", "goma", "ashirin", "talatin", "arbain", "hamsin", "sittin", "sabain", "tamanin", "casain"];
    match n {
        1 => vec!["daya".into(), "farko".into()],
        2..=9 => vec![U[n as usize].into()],
        10 => vec!["goma".into()],
        11..=19 => vec![format!("gomasha{}", U[n as usize - 10]), format!("sha{}", U[n as usize - 10])],
        20..=99 => vec![if n % 10 == 0 { T[n as usize / 10].into() } else { format!("{}da{}", T[n as usize / 10], U[n as usize % 10]) }],
        100 => vec!["dari".into()],
        _ => say(n - 100).into_iter().map(|s| format!("darida{s}")).collect(),
    }
}

struct Say { sound: Vec<u8>, id: u16 }

fn numbers() -> &'static [Say] {
    static N: OnceLock<Vec<Say>> = OnceLock::new();
    N.get_or_init(|| (1..=176u16).flat_map(|n| say(n).into_iter().flat_map(move |s| [Say { sound: sound(&s), id: n }, Say { sound: sound(&format!("ta{s}")), id: n }])).collect())
}

fn books() -> &'static [Say] {
    static B: OnceLock<Vec<Say>> = OnceLock::new();
    B.get_or_init(|| {
        let mut v = vec![];
        for b in &BOOKS {
            let other: &[&str] = match b.id { 1 => &["farawa"], 21 => &["mai hadishi"], 40 => &["matta", "matiyu"], 44 => &["ayyukan"], 32 => &["yunana"], 59 => &["yakubu"], 65 => &["yahuza"], 66 => &["ruuya", "wahayi"], 5 => &["maimaitawa"], _ => &[] };
            for n in std::iter::once(b.hausa).chain(other.iter().copied()) {
                match n.split_once(' ').filter(|(d, _)| d.len() == 1 && d.as_bytes()[0].is_ascii_digit()) {
                    Some((d, name)) => for which in match d { "1" => &["farko", "daya"][..], "2" => &["biyu"], _ => &["uku"] } {
                        for link in ["ta", "na"] { v.push(Say { sound: sound(&format!("{name}{link}{which}")), id: b.id as u16 }); }
                    },
                    None => v.push(Say { sound: sound(n), id: b.id as u16 }),
                }
            }
        }
        v
    })
}

/// Cheapest way to turn `want` into some stretch of `text` that starts at 0. Returns (edits, where it ends).
fn at_start(want: &[u8], text: &[u8]) -> (usize, usize) {
    let text = &text[..text.len().min(want.len() + 3)];
    let mut row: Vec<usize> = (0..=text.len()).collect();
    for (i, w) in want.iter().enumerate() {
        let mut diag = row[0];
        row[0] = i + 1;
        for (j, t) in text.iter().enumerate() {
            let next = (diag + (w != t) as usize).min(row[j] + 1).min(row[j + 1] + 1);
            diag = row[j + 1];
            row[j + 1] = next;
        }
    }
    // Among equals, take the longest: it leaves less unexplained.
    (0..row.len()).map(|j| (row[j], j)).min_by_key(|&(c, j)| (c, std::cmp::Reverse(j))).unwrap_or((want.len(), 0))
}

/// The same, for a stretch that ends where `text` ends. Returns (edits, where it starts).
fn at_end(want: &[u8], text: &[u8]) -> (usize, usize) {
    let w: Vec<u8> = want.iter().rev().copied().collect();
    let tail = text.len().saturating_sub(want.len() + 3);
    let t: Vec<u8> = text[tail..].iter().rev().copied().collect();
    let (c, n) = at_start(&w, &t);
    (c, text.len() - n)
}

fn close(edits: usize, len: usize) -> bool { edits * 100 <= len * 34 }

/// Sound explained, less three for every miss. "goma sha shida" beats the "goma" inside it.
fn worth(len: usize, edits: usize) -> i32 { len as i32 - 3 * edits as i32 }

pub fn find(text: &str) -> Option<Reference> {
    let s = sound(text);
    // (worth, share missed in %, reference)
    let mut best: Option<(i32, usize, Reference)> = None;
    let mut second = i32::MIN;
    for p in 0..s.len().saturating_sub(3) {
        if &s[p..p + 3] != b"aya" { continue; }
        // "daya aya" can close up to one a, so the first a may belong to the word before.
        for left_end in [p, p + 1] {
            let (left, right) = (&s[..left_end], &s[p + 3..]);
            let verse = numbers().iter().filter_map(|n| { let (c, e) = at_start(&n.sound, right); close(c, n.sound.len()).then_some((worth(n.sound.len(), c), n, c, e)) }).max_by_key(|x| x.0);
            let Some((vw, v, vc, ve)) = verse else { continue };
            for n in numbers().iter().filter(|n| n.id <= 150) {
                let (cc, start) = at_end(&n.sound, left);
                if !close(cc, n.sound.len()) { continue; }
                let before = &left[..start];
                let (sc, sstart) = at_end(b"sura", before);
                for (sw, before) in [(worth(4, sc), &before[..sstart]), (-1, before)] {
                    if sw < -1 || sw == -1 && before.len() == start && sc <= 1 { continue; }
                    for b in books() {
                        if n.id > BOOKS[b.id as usize - 1].chapters as u16 { continue; }
                        let (bc, _) = at_end(&b.sound, before);
                        if !close(bc, b.sound.len()) || b.sound.len() < 5 && bc > 0 { continue; }
                        let len = b.sound.len() + n.sound.len() + v.sound.len();
                        let w = worth(b.sound.len(), bc) + worth(n.sound.len(), cc) + vw + sw;
                        let missed = (bc + cc + vc) * 100 / len;
                        // Without "sura" the shape is weak and turns up in ordinary talk, so it must be nearly perfect.
                        if sw == -1 && (missed > 12 || len < 14 || b.sound.len() < 5) { continue; }
                        let r = Reference { book: b.id as u8, chapter: n.id, verse: Some(v.id), verse_end: through(&right[ve.min(right.len())..], v.id) };
                        let same = |x: &Reference| (x.book, x.chapter, x.verse) == (r.book, r.chapter, r.verse);
                        match &best {
                            Some((bw, _, x)) if *bw >= w => if !same(x) { second = second.max(w) },
                            Some((bw, _, x)) => { if !same(x) { second = second.max(*bw); } best = Some((w, missed, r)); }
                            None => best = Some((w, missed, r)),
                        }
                    }
                }
            }
        }
    }
    // Two readings that sound equally good means we don't know.
    best.filter(|(w, missed, _)| *missed <= 24 && *w > second).map(|b| b.2)
}

fn through(rest: &[u8], from: u16) -> Option<u16> {
    let (c, e) = at_start(&sound("zuwa"), rest);
    if c > 1 || rest.len() < 6 { return None; }
    let mut hits: Vec<(usize, std::cmp::Reverse<usize>, u16)> = numbers().iter().filter(|n| n.id > from).map(|n| { let (c, l) = at_start(&n.sound, &rest[e..]); (c * 100 / n.sound.len(), std::cmp::Reverse(l), n.id) }).collect();
    hits.sort();
    hits.first().filter(|h| h.0 <= 20).map(|h| h.2)
}

#[cfg(test)]
mod tests {
    use super::find;
    fn f(s: &str) -> String { find(s).map(|r| r.label(true)).unwrap_or_else(|| "-".into()) }

    #[test]
    fn well_written_hausa() {
        for (i, o) in [("buɗe matta sura ɗaya aya ɗaya", "Mattiyu 1:1"), ("yohanna sura ta uku aya ta goma sha shida", "Yohanna 3:16"), ("bude korintiyawa ta farko sura goma sha uku aya hudu", "1 Korintiyawa 13:4"),
            ("zabura ta dari da goma sha tara aya ta dari da biyar", "Zabura 119:105"), ("yohanna sura uku aya goma sha shida zuwa goma sha takwas", "Yohanna 3:16-18")] { assert_eq!(f(i), o, "{i}"); }
    }

    /// What the recogniser really wrote for spoken Hausa.
    #[test]
    fn written_by_ear() {
        for (i, o) in [("budi matasura daya aya yaya", "Mattiyu 1:1"), ("muubudi litafi niyohana sura ta uku aya atagu machashida", "Yohanna 3:16"),
            ("aram taroma wasura tatakwas aya tashirinda takwas", "Romawa 8:28"), ("ude sabunatashivinda uku aya tadaya", "Zabura 23:1"),
            ("budi korinti ya watafaa kosula bo mashauku aya ya hudu", "1 Korintiyawa 13:4"), ("udiluka sura biu aya goma", "Luka 2:10")] { assert_eq!(f(i), o, "{i}"); }
    }

    #[test]
    fn ordinary_hausa_is_ignored() {
        for s in ["mujaa yatagaba", "yohannana zourin mutane uku", "Gama Allah ya ƙaunaci duniya sosai", "mun karanta aya daya jiya", ""] { assert_eq!(f(s), "-", "{s}"); }
    }
}
