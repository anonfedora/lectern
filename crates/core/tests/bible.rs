//! Runs against the real database when resources/bible.db has been built.
use lectern_core::{bible::Bible, reference::parse_typed};
use std::{path::Path, time::Instant};

fn bible() -> Option<Bible> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/resources/bible.db");
    if !p.exists() { eprintln!("bible.db not built, skipping"); return None; }
    Some(Bible::open(&p).unwrap())
}

#[test]
fn known_verses() {
    let Some(b) = bible() else { return };
    let get = |v: &str, q: &str| { let r = parse_typed(q).unwrap(); b.verse(v, r.book, r.chapter, r.verse.unwrap()).unwrap().unwrap().text };
    assert!(get("KJV", "john 3:16").starts_with("For God so loved the world, that he gave his only begotten Son"));
    assert!(get("KJV", "rev 2:5").starts_with("Remember therefore from whence thou art fallen"));
    assert!(get("HAU", "zabura 23:1").contains("Ubangiji"));
    assert!(get("HAU", "yohanna 3:16").contains("ƙaunaci duniya"));
    assert!(get("BSB", "ps 23:1").contains("shepherd"));
}

#[test]
fn every_version_is_whole() {
    let Some(b) = bible() else { return };
    for v in b.versions().unwrap() {
        for bk in &lectern_core::books::BOOKS {
            for c in 1..=bk.chapters as u16 {
                // The fallback Hausa copy lacks some verses, never a chapter.
                assert!(!b.chapter(&v.code, bk.id, c).unwrap().is_empty(), "{} {} {c} is empty", v.code, bk.name);
            }
            assert!(b.chapter(&v.code, bk.id, bk.chapters as u16 + 1).unwrap().is_empty(), "{} has too many chapters in {}", v.code, bk.name);
        }
    }
}

#[test]
fn search_without_hooks_or_accents() {
    let Some(b) = bible() else { return };
    assert!(b.search("HAU", "kaunaci duniya", 10).unwrap().iter().any(|v| v.book == 43 && v.chapter == 3 && v.verse == 16));
    let h = b.search("KJV", "the lord is my shepherd", 5).unwrap();
    assert_eq!((h[0].book, h[0].chapter, h[0].verse), (19, 23, 1));
    for odd in ["\"", "a OR", "NEAR(", "*", "'", "-- x"] { b.search("KJV", odd, 5).unwrap(); }
}

#[test]
fn quote_finds_a_misremembered_verse_but_ignores_ordinary_talk() {
    let Some(b) = bible() else { return };
    // Really Acts 1:8 ("...and ye shall be witnesses unto me..."), recalled with an extra
    // word and the wrong number — exactly the kind of thing someone actually says from memory.
    let r = b.quote("KJV", "and ye shall be my witness").unwrap().unwrap();
    assert_eq!((r.book, r.chapter, r.verse), (44, 1, Some(8)));
    for talk in [
        "so this morning we want to thank everyone who came out to support the programme",
        "and that is why i believe we should all come together as one family this season",
        "can everybody please stand and give the Lord a mighty shout of praise this morning",
        "we are grateful for the choir and for everyone who helped to organise this event",
    ] {
        assert_eq!(b.quote("KJV", talk).unwrap(), None, "{talk}");
    }
}

#[test]
fn lookups_are_fast() {
    let Some(b) = bible() else { return };
    b.verse("KJV", 43, 3, 16).unwrap();
    let t = Instant::now();
    for i in 0..1000u16 { let r = parse_typed("john 3:16").unwrap(); b.chapter("KJV", r.book, 1 + i % 21).unwrap(); }
    println!("parse + whole chapter: {:?} each", t.elapsed() / 1000);
    let t = Instant::now();
    for _ in 0..50 { b.search("KJV", "god so loved the wor", 20).unwrap(); }
    println!("word search: {:?} each", t.elapsed() / 50);
}

/// The whole Hausa Bible, read as if it were a sermon: nothing in it should look like a reference.
/// Reads a sample. For all of it: EVERY_CHAPTER=1 cargo test --release -p lectern-core hausa_scripture
#[test]
fn hausa_scripture_sets_nothing_off() {
    let Some(b) = bible() else { return };
    let step = std::env::var("EVERY_CHAPTER").map_or(40, |_| 1);
    let (mut n, mut wrong) = (0, vec![]);
    for bk in &lectern_core::books::BOOKS {
        for c in (1..=bk.chapters as u16).step_by(step) {
            for v in b.chapter("HAU", bk.id, c).unwrap() { n += 1; if let Some(r) = lectern_core::hausa::find(&v.text) { wrong.push(format!("{} from {}", r.label(true), v.text)); } }
        }
    }
    println!("{n} verses read, {} false alarms {wrong:#?}", wrong.len());
    assert!(wrong.len() * 1000 <= n.max(1000), "too many false alarms");
}
