//! Finds Bible references in typed text ("jn 3:16-18", "1 cor 13") and in speech
//! ("first corinthians chapter thirteen verse four", "Yohanna sura uku aya goma sha shida").

use crate::books::{book, BOOKS};
use crate::text::fold;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reference {
    pub book: u8,
    pub chapter: u16,
    pub verse: Option<u16>,
    pub verse_end: Option<u16>,
}

impl Reference {
    pub fn label(&self, hausa: bool) -> String {
        let name = book(self.book).map(|b| if hausa { b.hausa } else if b.id == 19 { "Psalm" } else { b.name }).unwrap_or("?");
        match (self.verse, self.verse_end) {
            (Some(v), Some(e)) if e > v => format!("{name} {}:{v}-{e}", self.chapter),
            (Some(v), _) => format!("{name} {}:{v}", self.chapter),
            _ => format!("{name} {}", self.chapter),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Word(String),
    Num(u16),
    Colon,
    Dash,
}

fn tokenize(input: &str) -> Vec<Tok> {
    let folded = fold(input);
    let mut out = Vec::new();
    let mut chars = folded.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() {
            let mut n: u32 = 0;
            while let Some(d) = chars.peek().and_then(|c| c.to_digit(10)) {
                n = (n * 10 + d).min(9999);
                chars.next();
            }
            // "1st", "2nd", "3rd" read as plain numbers
            let rest: String = chars.clone().take(2).collect();
            if matches!(rest.as_str(), "st" | "nd" | "rd") && !chars.clone().nth(2).is_some_and(|c| c.is_alphabetic()) {
                chars.next();
                chars.next();
            }
            out.push(Tok::Num(n as u16));
        } else if c.is_alphabetic() {
            let mut w = String::new();
            while let Some(&c) = chars.peek() {
                if !c.is_alphabetic() { break; }
                w.push(c);
                chars.next();
            }
            out.push(Tok::Word(w));
        } else {
            match c {
                ':' | '.' if !out.is_empty() => out.push(Tok::Colon),
                '-' | '–' | '—' => out.push(Tok::Dash),
                _ => {}
            }
            chars.next();
        }
    }
    out
}

fn unit(w: &str) -> Option<u16> {
    Some(match w {
        "one" | "daya" | "farko" | "fari" => 1, "two" | "biyu" => 2, "three" | "uku" => 3, "four" | "hudu" => 4, "five" | "biyar" => 5,
        "six" | "shida" => 6, "seven" | "bakwai" => 7, "eight" | "takwas" => 8, "nine" | "tara" => 9,
        _ => return None,
    })
}
fn teen(w: &str) -> Option<u16> {
    Some(match w {
        "ten" => 10, "eleven" => 11, "twelve" => 12, "thirteen" => 13, "fourteen" => 14, "fifteen" => 15,
        "sixteen" => 16, "seventeen" => 17, "eighteen" => 18, "nineteen" => 19,
        _ => return None,
    })
}
fn tens(w: &str) -> Option<u16> {
    Some(match w {
        "twenty" | "ashirin" => 20, "thirty" | "talatin" => 30, "forty" | "fourty" | "arbain" => 40,
        "fifty" | "hamsin" => 50, "sixty" | "sittin" => 60, "seventy" | "sabain" => 70,
        "eighty" | "tamanin" => 80, "ninety" | "casain" => 90,
        _ => return None,
    })
}

/// "chapter fourth", "verse twenty-second": a chapter or verse said as an ordinal, not a count.
/// First, second and third are left alone — they already mean something else here ("verse"
/// misheard as "first", or the book order in "First Corinthians").
fn ordinal_unit(w: &str) -> Option<u16> {
    Some(match w { "fourth" => 4, "fifth" => 5, "sixth" => 6, "seventh" => 7, "eighth" => 8, "ninth" => 9, _ => return None })
}
fn ordinal_teen(w: &str) -> Option<u16> {
    Some(match w {
        "tenth" => 10, "eleventh" => 11, "twelfth" => 12, "thirteenth" => 13, "fourteenth" => 14, "fifteenth" => 15,
        "sixteenth" => 16, "seventeenth" => 17, "eighteenth" => 18, "nineteenth" => 19,
        _ => return None,
    })
}
fn ordinal_tens(w: &str) -> Option<u16> {
    Some(match w {
        "twentieth" => 20, "thirtieth" => 30, "fortieth" => 40, "fiftieth" => 50,
        "sixtieth" => 60, "seventieth" => 70, "eightieth" => 80, "ninetieth" => 90,
        _ => return None,
    })
}

fn word(t: &[Tok], i: usize) -> Option<&str> {
    match t.get(i) { Some(Tok::Word(w)) => Some(w), _ => None }
}

/// Reads one number starting at `i`; returns the value and the next index.
/// Hausa puts "ta" or "na" before an ordinal: "sura ta daya", "Zabura ta 23".
fn number(t: &[Tok], i: usize) -> Option<(u16, usize)> {
    if matches!(word(t, i), Some("ta" | "na")) { return plain_number(t, i + 1); }
    plain_number(t, i)
}

fn plain_number(t: &[Tok], i: usize) -> Option<(u16, usize)> {
    if let Some(Tok::Num(n)) = t.get(i) { return Some((*n, i + 1)); }
    let w = word(t, i)?;
    let below_hundred = |i: usize| -> Option<(u16, usize)> {
        let w = word(t, i)?;
        if let Some(n) = teen(w).or_else(|| ordinal_teen(w)) { return Some((n, i + 1)); }
        // Hausa: goma sha shida = 16
        if w == "goma" {
            if word(t, i + 1) == Some("sha") {
                if let Some(u) = word(t, i + 2).and_then(unit) { return Some((10 + u, i + 3)); }
            }
            return Some((10, i + 1));
        }
        if let Some(n) = tens(w) {
            if let Some(u) = word(t, i + 1).and_then(|w| unit(w).or_else(|| ordinal_unit(w))) { return Some((n + u, i + 2)); }
            if word(t, i + 1) == Some("da") {
                if let Some(u) = word(t, i + 2).and_then(unit) { return Some((n + u, i + 3)); }
            }
            return Some((n, i + 1));
        }
        if let Some(n) = ordinal_tens(w) { return Some((n, i + 1)); }
        unit(w).or_else(|| ordinal_unit(w)).map(|u| (u, i + 1))
    };
    let hundred = |base: u16, mut j: usize| -> (u16, usize) {
        if matches!(word(t, j), Some("and") | Some("da")) && below_hundred(j + 1).is_some() { j += 1; }
        match below_hundred(j) { Some((n, k)) => (base + n, k), None => (base, j) }
    };
    if w == "dari" { return Some(hundred(100, i + 1)); }
    if matches!(w, "a" | "one") && word(t, i + 1) == Some("hundred") { return Some(hundred(100, i + 2)); }
    if w == "hundred" { return Some(hundred(100, i + 1)); }
    below_hundred(i)
}

struct Name { words: Vec<String>, number: Option<u8>, book: u8 }

fn names() -> &'static Vec<Name> {
    static NAMES: OnceLock<Vec<Name>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut v: Vec<Name> = Vec::new();
        for b in &BOOKS {
            let num = b.name.as_bytes()[0].is_ascii_digit().then(|| b.name.as_bytes()[0] - b'0');
            let strip = |s: &str| if num.is_some() { s.trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ').to_string() } else { s.to_string() };
            let mut all = vec![strip(b.name), strip(b.hausa)];
            all.extend(b.aliases.iter().map(|a| a.to_string()));
            for a in all {
                let words: Vec<String> = fold(&a).split_whitespace().map(str::to_string).collect();
                if !v.iter().any(|n: &Name| n.words == words && n.book == b.id) { v.push(Name { words, number: num, book: b.id }); }
            }
        }
        // Longest names first, so "song of solomon" beats "song".
        v.sort_by_key(|n| std::cmp::Reverse((n.words.len(), n.words.iter().map(String::len).sum::<usize>())));
        v
    })
}

fn ordinal(t: &[Tok], i: usize) -> Option<u8> {
    match t.get(i)? {
        Tok::Num(n @ 1..=3) => Some(*n as u8),
        Tok::Word(w) => match w.as_str() {
            "first" | "one" | "i" | "daya" | "fari" | "farko" => Some(1),
            "second" | "two" | "ii" | "biyu" => Some(2),
            "third" | "three" | "iii" | "uku" => Some(3),
            _ => None,
        },
        _ => None,
    }
}

/// Matches a book name at `i`. `typing` also accepts unfinished names ("phile" → Philemon).
fn match_book(t: &[Tok], i: usize, typing: bool) -> Option<(u8, usize)> {
    if !typing {
        for (w, b) in HEARD_AS {
            let k = i + w.len();
            if !w.iter().enumerate().all(|(n, x)| word(t, i + n) == Some(x)) { continue; }
            if is_chapter(word(t, k)) && heard_number(t, k + 1).is_some() { return Some((b, k)); }
            // No "chapter" said, but a chapter and a verse number follow right away: "rumours three twenty three".
            if let Some((_, k2)) = heard_number(t, k) { if heard_number(t, k2).is_some() { return Some((b, k)); } }
        }
    }
    // "Korintiyawa ta farko", "Yohanna ta uku sura daya": Hausa names the book first, then which one.
    if let Some(n) = names().iter().find(|n| n.number.is_some() && n.words.iter().enumerate().all(|(k, w)| word(t, i + k) == Some(w))) {
        let k = i + n.words.len();
        if matches!(word(t, k), Some("ta" | "na")) {
            if let Some(o) = ordinal(t, k + 1) {
                let only_numbered = !names().iter().any(|m| m.number.is_none() && m.words == n.words);
                // Without "sura", "Yohanna ta uku" is John chapter 3, not 3 John.
                if only_numbered || is_chapter(word(t, k + 2)) {
                    if let Some(m) = names().iter().find(|m| m.number == Some(o) && m.words == n.words) { return Some((m.book, k + 2)); }
                }
            }
        }
    }
    let (num, mut start) = match ordinal(t, i) { Some(n) => (Some(n), i + 1), None => (None, i) };
    // "first book of samuel", "second letter to timothy"
    if num.is_some() && !typing {
        while matches!(word(t, start), Some("book" | "letter" | "epistle" | "of" | "to" | "the")) { start += 1; }
    }
    let hit = names().iter().find(|n| n.number == num && n.words.iter().enumerate().all(|(k, w)| word(t, start + k) == Some(w)));
    if let Some(n) = hit { return Some((n.book, start + n.words.len())); }
    let w = word(t, start)?;
    if typing {
        if w.len() >= 2 {
            if let Some(b) = names().iter().filter(|n| n.number == num && n.words[0].starts_with(w)).map(|n| n.book).min() {
                return Some((b, start + 1));
            }
        }
    } else if w.len() >= 7 {
        // One wrong letter from the recogniser in a long name: "corintians", "galations".
        if let Some(n) = names().iter().find(|n| n.number == num && n.words.len() == 1 && n.words[0].len() >= 7 && within_one_edit(w, &n.words[0])) {
            return Some((n.book, start + 1));
        }
    }
    None
}

fn within_one_edit(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len().abs_diff(b.len()) > 1 { return false; }
    let p = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let s = a[p..].iter().rev().zip(b[p..].iter().rev()).take_while(|(x, y)| x == y).count();
    a.len().max(b.len()) - p - s <= 1
}

fn alike(w: &str) -> Option<u16> {
    Some(match w { "for" | "fore" => 4, "to" | "too" => 2, "won" => 1, "ate" | "eat" => 8, "nigh" | "knight" | "nights" | "night" => 9, "sex" => 6, "tree" => 3, "fife" => 5, _ => return None })
}

/// Books whose names are also everyday names or words. These need clearer evidence.
const EVERYDAY: [u8; 17] = [4, 7, 8, 9, 10, 11, 12, 18, 22, 27, 41, 42, 43, 44, 59, 60, 62];

/// Ways the recogniser writes a book name it didn't catch. Only trusted when
/// "chapter" and a number come right after.
const HEARD_AS: [(&[&str], u8); 11] = [
    (&["as", "a"], 23), (&["i", "say", "a"], 23), (&["isaya"], 23), (&["is", "a", "year"], 23), (&["a", "few"], 40), (&["math", "you"], 40),
    (&["some"], 19), (&["he", "brews"], 58), (&["job"], 18), (&["rumours"], 45), (&["romance"], 45),
];

/// A number straight after "chapter" or "verse", where the recogniser often writes the
/// everyday word that sounds the same: "verse for", "chapter to", "verse ate".
fn heard_number(t: &[Tok], i: usize) -> Option<(u16, usize)> {
    if let Some((n, k)) = number(t, i) {
        // "twenty ate" is 28
        if n >= 20 && n % 10 == 0 { if let Some(u) = word(t, k).and_then(alike).filter(|u| *u == 8) { return Some((n + u, k + 1)); } }
        return Some((n, k));
    }
    word(t, i).and_then(alike).map(|n| (n, i + 1))
}

fn is_chapter(w: Option<&str>) -> bool { w.is_some_and(|w| w.len() >= 6 && within_one_edit(w, "chapter") || w == "chatter") || matches!(w, Some("chapter" | "chapters" | "ch" | "sura" | "surah" | "babi")) }
fn is_verse(w: Option<&str>) -> bool { matches!(w, Some("verse" | "verses" | "v" | "vs" | "aya" | "ayar" | "ayoyi")) }

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Found {
    pub reference: Reference,
    /// True when both chapter and verse were given, or the speaker said "chapter".
    pub certain: bool,
    #[serde(skip)]
    end: usize,
}

fn reference_at(t: &[Tok], i: usize, typing: bool) -> Option<Found> {
    let (id, mut j) = match_book(t, i, typing)?;
    let b = book(id)?;
    let mut said_chapter = false;
    if matches!(t.get(j), Some(Tok::Colon)) { j += 1; } // "Jn. 3:16"
    if matches!(word(t, j), Some("the")) && is_chapter(word(t, j + 1)) { j += 1; }
    if is_chapter(word(t, j)) { said_chapter = true; j += 1; }
    let one_chapter = b.chapters == 1;
    if one_chapter && is_verse(word(t, j)) {
        let (v, k) = heard_number(t, j + 1)?;
        return Some(Found { reference: Reference { book: id, chapter: 1, verse: Some(v), verse_end: None }, certain: true, end: k });
    }
    // "revelation to verse five", "philippians for thirteen", "romans a twenty eight"
    let blurred = (!typing && !said_chapter).then(|| word(t, j)).flatten().and_then(|w| if w == "a" { Some(8) } else { alike(w) })
        .filter(|_| is_verse(word(t, j + 1)) && number(t, j + 2).is_some() || !EVERYDAY.contains(&id) && number(t, j + 1).is_some() && word(t, j + 1) != Some("a"))
        .map(|n| (n, j + 1));
    let (mut chapter, mut j) = match if let Some(b) = blurred { Some(b) } else if said_chapter { heard_number(t, j) } else { number(t, j) } {
        Some(x) => x,
        None if typing => return (j == t.len()).then(|| Found { reference: Reference { book: id, chapter: 1, verse: None, verse_end: None }, certain: false, end: j }),
        None => return None,
    };
    // "psalm one nineteen verse five" means 119:5
    if chapter < 10 {
        if let Some((n, k)) = number(t, j) {
            let joined = chapter * 100 + n;
            if n >= 10 && is_verse(word(t, k)) && joined <= b.chapters as u16 { chapter = joined; j = k; }
        }
    }
    let mut verse = None;
    let mut k = j;
    while matches!(t.get(k), Some(Tok::Colon)) || matches!(word(t, k), Some("and" | "from" | "da")) && is_verse(word(t, k + 1)) { k += 1; }
    // "verse" is sometimes heard as "first", or as an everyday word it merely sounds like -
    // "for", "forsis", even the two words "was his" - so it's only trusted this way with a
    // number right after, same as the book-name look-alikes above.
    let plural = matches!(word(t, k), Some("verses" | "ayoyi"));
    let said_verse = is_verse(word(t, k)) || !typing && matches!(word(t, k), Some("first" | "worse" | "verses" | "versus" | "vers" | "for" | "fore" | "forsis")) && number(t, k + 1).is_some();
    let said_verse_2 = !typing && !said_verse && matches!(word(t, k), Some("was")) && matches!(word(t, k + 1), Some("his")) && number(t, k + 2).is_some();
    if said_verse { k += 1; } else if said_verse_2 { k += 2; }
    let said_verse = said_verse || said_verse_2;
    if let Some((v, n)) = if said_verse || !typing && number(t, k).is_some() { heard_number(t, k) } else { number(t, k) } { verse = Some(v); j = n; }
    // Jude 9 means verse 9
    if one_chapter && verse.is_none() && chapter > 1 { verse = Some(chapter); chapter = 1; }
    if chapter == 0 || chapter > b.chapters as u16 || verse == Some(0) { return None; }
    let mut verse_end = None;
    if let Some(v) = verse {
        let mut k = j;
        let joiner = matches!(t.get(k), Some(Tok::Dash)) || matches!(word(t, k), Some("to" | "through" | "till" | "until" | "zuwa" | "har" | "and" | "da"));
        if !joiner && plural {
            // "verses sixteen seventeen"
            if let Some((e, n)) = number(t, k) { if e > v { verse_end = Some(e); j = n; } }
        }
        if joiner {
            let and = matches!(word(t, k), Some("and" | "da"));
            k += 1;
            if is_verse(word(t, k)) { k += 1; }
            if let Some((e, n)) = number(t, k) {
                if e > v && (!and || e == v + 1) { verse_end = Some(e); j = n; }
            }
        }
    }
    Some(Found { certain: verse.is_some() || said_chapter, reference: Reference { book: id, chapter, verse, verse_end }, end: j })
}

/// Words people put before a reference: "open Matthew…", "mu buɗe littafin Matta…".
const LEAD: [&str; 40] = ["open", "read", "show", "find", "go", "turn", "please", "let", "us", "lets", "now", "me", "to", "the", "a", "book", "gospel", "letter", "of", "in", "with", "your", "bible", "bibles",
    "bude", "budo", "budi", "karanta", "nuna", "duba", "je", "mu", "ku", "don", "allah", "yanzu", "littafin", "littafi", "wasika", "bisharar"];

/// Parses what an operator typed. The reference must start the text, after any "open" or "buɗe".
pub fn parse_typed(input: &str) -> Option<Reference> {
    let mut t = tokenize(input);
    let lead = t.iter().take_while(|x| matches!(x, Tok::Word(w) if LEAD.contains(&w.as_str()))).count();
    if lead > 0 {
        t.drain(..lead);
        // "let us jo…" is still a word search. With "open" in front, wait for a number.
        if !(1..t.len()).any(|i| number(&t, i).is_some()) { return None; }
    }
    let f = reference_at(&t, 0, true)?;
    // Anything left over means this is a word search, not a reference.
    (f.end == t.len() || matches!(t[f.end..], [Tok::Colon] | [Tok::Dash])).then_some(f.reference)
}

/// Finds every reference in a stretch of speech, in the order spoken.
pub fn find_spoken(input: &str) -> Vec<Found> {
    let t = tokenize(input);
    let mut out = Vec::new();
    let mut i = 0;
    while i < t.len() {
        match reference_at(&t, i, false) {
            Some(f) => { i = f.end; out.push(f); }
            None => i += 1,
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Command { NextVerse, PreviousVerse, Version { code: String } }

/// Short spoken instructions at the very end of an utterance.
pub fn find_command(input: &str) -> Option<Command> {
    let f = fold(input);
    let w: Vec<&str> = f.split(|c: char| !c.is_alphanumeric()).filter(|s| !s.is_empty()).collect();
    let ends = |s: &str| { let p: Vec<&str> = s.split(' ').collect(); w.ends_with(&p) };
    if ends("next verse") || ["aya ta gaba", "ayar gaba", "ayar ta gaba", "aya na gaba"].iter().any(|x| ends(x)) { return Some(Command::NextVerse); }
    if ends("previous verse") || ends("verse before") || ["aya ta baya", "ayar baya", "ayar ta baya"].iter().any(|x| ends(x)) { return Some(Command::PreviousVerse); }
    for (say, code) in [("king james", "KJV"), ("king james version", "KJV"), ("berean standard bible", "BSB"),
        ("berean", "BSB"), ("berean bible", "BSB"), ("american standard", "ASV"), ("american standard version", "ASV"), ("hausa", "HAU"), ("hausa bible", "HAU"), ("harshen hausa", "HAU"), ("turanci", "KJV"), ("english", "KJV"), ("housa bible", "HAU"), ("hossi bible", "HAU"), ("house a bible", "HAU"), ("hauser bible", "HAU")] {
        if ["in", "in the", "from the", "a", "da", "cikin"].iter().any(|p| ends(&format!("{p} {say}"))) && w.iter().any(|x| matches!(*x, "read" | "reading" | "switch" | "karanta" | "karantawa" | "bude" | "koma" | "juya")) {
            return Some(Command::Version { code: code.into() });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    fn typed(s: &str) -> String { parse_typed(s).map(|r| r.label(false)).unwrap_or_else(|| "none".into()) }
    fn spoken(s: &str) -> Vec<String> { find_spoken(s).iter().map(|f| f.reference.label(false)).collect() }

    #[test]
    fn typed_references() {
        for (i, o) in [
            ("john 3:16", "John 3:16"), ("jn3:16", "John 3:16"), ("jn 3 16", "John 3:16"), ("Jn. 3.16", "John 3:16"),
            ("1cor13:4-7", "1 Corinthians 13:4-7"), ("1 cor 13", "1 Corinthians 13"), ("2 tim 3:16", "2 Timothy 3:16"),
            ("1st john 1:9", "1 John 1:9"), ("ps 119:105", "Psalm 119:105"), ("rev 2:5", "Revelation 2:5"),
            ("song of songs 2:4", "Song of Solomon 2:4"), ("jude 9", "Jude 1:9"), ("phile 6", "Philemon 1:6"), ("phil 4:13", "Philippians 4:13"),
            ("yohanna 3:16", "John 3:16"), ("zabura 23", "Psalm 23"), ("ru'uya 2:5", "Revelation 2:5"), ("kidaya 6:24", "Numbers 6:24"),
            ("1 korintiyawa 13:4", "1 Corinthians 13:4"), ("yakub 1:5", "James 1:5"), ("john 3:", "John 3"), ("john", "John 1"),
            ("Bude Matta sura 1 aya 1", "Matthew 1:1"), ("Buɗe Mattiyu sura 1 aya 1", "Matthew 1:1"), ("open Matthew chapter 1 vs 1", "Matthew 1:1"),
            ("Matta sura ta daya aya ta daya", "Matthew 1:1"), ("Bude Zabura ta 23", "Psalm 23"), ("mu bude littafin Farawa sura 1", "Genesis 1"),
            ("bude 1 Korintiyawa 13:4", "1 Corinthians 13:4"), ("Bude Korintiyawa ta farko sura 13 aya 4", "1 Corinthians 13:4"),
            ("let us jo", "none"), ("show me thy ways", "none"), ("open thou mine eyes", "none"), ("open mark", "none"),
            ("john 99", "none"), ("love your neighbour", "none"), ("john loved the world", "none"),
        ] { assert_eq!(typed(i), o, "typed: {i}"); }
    }

    #[test]
    fn spoken_references() {
        for (i, o) in [
            ("turn with me to JOHN THREE SIXTEEN and we read", "John 3:16"),
            ("john chapter three verse sixteen", "John 3:16"),
            ("the book of john chapter three and verse sixteen", "John 3:16"),
            ("first corinthians thirteen four", "1 Corinthians 13:4"),
            ("first corinthians chapter thirteen verses four to seven", "1 Corinthians 13:4-7"),
            ("second timothy three sixteen", "2 Timothy 3:16"),
            ("the first letter of john one nine", "1 John 1:9"),
            ("psalm one hundred and nineteen verse one hundred and five", "Psalm 119:105"),
            ("psalm one nineteen verse one hundred five", "Psalm 119:105"),
            ("psalm twenty three verse one", "Psalm 23:1"),
            ("isaiah forty thirty one", "Isaiah 40:31"),
            ("revelation two five", "Revelation 2:5"),
            ("galations five twenty two", "Galatians 5:22"),
            ("romans eight twenty eight and nobody else", "Romans 8:28"),
            ("matthew five verses three and four", "Matthew 5:3-4"),
            ("first corinthians thirteen verse for that love is patient", "1 Corinthians 13:4"),
            ("psalms chapter twenty three first one", "Psalm 23:1"),
            ("genesis one was his one", "Genesis 1:1"), ("some twenty three for one", "Psalm 23:1"), ("matthew one forsis one", "Matthew 1:1"),
            // No number follows "for"/"was his" here, so no verse is guessed - just the chapter.
            ("matthew one forsis the point was clear", "Matthew 1"), ("genesis one was his plan from the start", "Genesis 1"), ("mark one for the record was clear", "Mark 1"),
            ("romans a twenty eight", "Romans 8:28"), ("revelation to verse five", "Revelation 2:5"),
            ("we read from philippians for thirteen", "Philippians 4:13"),
            ("philippians fourth four", "Philippians 4:4"),
            ("genesis twenty fourth verse seventh", "Genesis 24:7"),
            ("rumours three twenty three", "Romans 3:23"), ("romance three twenty three", "Romans 3:23"),
            ("second timothy chapter three verses sixteen seventeen", "2 Timothy 3:16-17"),
            ("as a chapter forty verse thirty one", "Isaiah 40:31"),
            ("please turn with me to john chepter three verse sixteen", "John 3:16"),
            ("romans eight twenty eat", "Romans 8:28"),
            ("joshua one verse nigh be strong", "Joshua 1:9"),
            ("Yohanna sura uku aya goma sha shida", "John 3:16"),
            ("mu bude littafin farawa sura ta daya aya ta daya", "Genesis 1:1"),
            ("bude matta sura daya aya daya", "Matthew 1:1"),
            ("karanta romawa sura ta takwas aya ta ashirin da takwas", "Romans 8:28"),
            ("bude korintiyawa ta farko sura goma sha uku aya hudu", "1 Corinthians 13:4"),
            ("korintiyawa ta biyu sura ta biyar aya ta goma sha bakwai", "2 Corinthians 5:17"),
            ("yohanna ta farko sura ta daya aya ta tara", "1 John 1:9"),
            ("yohanna ta uku aya ta goma sha shida", "John 3:16"),
            ("zabura ta ashirin da uku aya ta daya zuwa ta uku", "Psalm 23:1-3"),
            ("Zabura sura ashirin da uku aya daya", "Psalm 23:1"),
            ("Zabura dari da goma sha tara aya dari da biyar", "Psalm 119:105"),
        ] { assert_eq!(spoken(i), vec![o.to_string()], "spoken: {i}"); }
    }

    #[test]
    fn several_in_one_breath() {
        assert_eq!(spoken("compare john three sixteen with romans five eight"), ["John 3:16", "Romans 5:8"]);
    }

    #[test]
    fn ordinary_talk_is_ignored() {
        for s in ["john was a man sent from god", "mark my words", "the acts of kindness", "he lost his job last year",
            "there are numbers of people here", "i saw james and ruth yesterday", "three men came to the first service", "john for the first time", "john for three years", "ruth to three men", "give it to the hebrews for a season", "he wrote it as a chapter in his book", "yohanna ya zo da mutum uku", "allah daya ne", "mutane biyu suka zo wurin luka", "we walked to acts of worship", "it was his fourth attempt that day", "there were rumours going around the church", "she was reading a romance novel",
            "matthew forsis the point was clear", "genesis was his plan from the start", "mark for the record was a disciple"] {
            assert!(spoken(s).is_empty(), "{s} gave {:?}", spoken(s));
        }
    }

    #[test]
    fn chapter_alone_is_only_certain_when_said() {
        assert!(!find_spoken("john three")[0].certain);
        assert!(find_spoken("john chapter three")[0].certain);
    }

    #[test]
    fn commands() {
        assert_eq!(find_command("let us go to the next verse"), Some(Command::NextVerse));
        assert_eq!(find_command("let me read that in the king james version"), Some(Command::Version { code: "KJV".into() }));
        assert_eq!(find_command("mu je aya ta gaba"), Some(Command::NextVerse));
        assert_eq!(find_command("karanta da hausa"), Some(Command::Version { code: "HAU".into() }));
        assert_eq!(find_command("karanta a turanci"), Some(Command::Version { code: "KJV".into() }));
        assert_eq!(find_command("he was born in the king james"), None);
        assert_eq!(find_command("the next verse tells us why"), None);
    }
}
