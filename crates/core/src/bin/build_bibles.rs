//! Builds resources/bible.db from the open texts fetched by scripts/fetch-bibles.mjs.
//! Usage: build-bibles <source-dir> <output.db>

use lectern_core::bible::{Bible, Verse};
use lectern_core::books::USFM;
use lectern_core::usfm;
use std::{fs, path::Path};

const PD: &str = "Public domain.";
const HAUSA: &str = "Biblica® Buɗaɗɗen Littafi Mai Tsarki, Sabon Rai Don Kowa™. Neman Rubutaccen Izini © 2009, 2020 ta hannun Biblica, Inc. Biblica® Open Hausa Contemporary Bible™. Copyright © 2009, 2020 by Biblica, Inc. Licensed CC BY-SA 4.0: http://creativecommons.org/licenses/by-sa/4.0";

type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> Res<()> {
    let mut a = std::env::args().skip(1);
    let (src, out) = (a.next().ok_or("source folder missing")?, a.next().ok_or("output path missing")?);
    let src = Path::new(&src);
    let db = Bible::create(Path::new(&out))?;
    db.execute_batch("BEGIN")?;
    let sets = [
        ("KJV", "King James Version", "English", PD),
        ("BSB", "Berean Standard Bible", "English", PD),
        ("ASV", "American Standard Version", "English", PD),
        ("HAU", "Sabon Rai Don Kowa", "Hausa", HAUSA),
    ];
    for (i, (code, name, lang, notice)) in sets.iter().enumerate() {
        db.execute("INSERT INTO versions VALUES (?,?,?,?,?)", rusqlite::params![code, name, lang, notice, i as i64])?;
        let verses = if *code != "HAU" { json(&src.join(format!("{code}.json")))? }
            else if src.join("hausa_usfm").is_dir() { usfm_dir(&src.join("hausa_usfm"))? }
            else { lines(src)? };
        let mut n = 0;
        for v in verses { n += add(&db, code, v)?; }
        println!("{code}: {n} verses");
        if n < 30_900 { return Err(format!("{code} is incomplete").into()); }
    }
    db.execute_batch("COMMIT; INSERT INTO verses_fts(verses_fts) VALUES('optimize'); VACUUM; ANALYZE;")?;
    Ok(())
}

fn json(p: &Path) -> Res<Vec<Verse>> {
    let j: serde_json::Value = serde_json::from_str(&fs::read_to_string(p)?)?;
    let mut out = vec![];
    for (b, bk) in j["books"].as_array().ok_or("no books")?.iter().enumerate() {
        for ch in bk["chapters"].as_array().ok_or("no chapters")? {
            for v in ch["verses"].as_array().ok_or("no verses")? {
                out.push(Verse { book: b as u8 + 1, chapter: ch["chapter"].as_u64().ok_or("chapter")? as u16, verse: v["verse"].as_u64().ok_or("verse")? as u16, text: v["text"].as_str().unwrap_or("").into() });
            }
        }
    }
    Ok(out)
}

fn usfm_dir(p: &Path) -> Res<Vec<Verse>> {
    let mut out = vec![];
    for f in fs::read_dir(p)? {
        let f = f?.path();
        if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("usfm") || e.eq_ignore_ascii_case("sfm")) { out.extend(usfm::parse(&fs::read_to_string(f)?)); }
    }
    out.sort_by_key(|v| (v.book, v.chapter, v.verse));
    Ok(out)
}

fn lines(src: &Path) -> Res<Vec<Verse>> {
    let (vref, body) = (fs::read_to_string(src.join("vref.txt"))?, fs::read_to_string(src.join("hau-hausa.txt"))?);
    let mut out = vec![];
    for (r, text) in vref.lines().zip(body.lines()) {
        let (bk, cv) = r.split_once(' ').ok_or("bad vref")?;
        let Some(b) = USFM.iter().position(|u| *u == bk) else { continue };
        let (c, v) = cv.split_once(':').ok_or("bad vref")?;
        out.push(Verse { book: b as u8 + 1, chapter: c.parse()?, verse: v.parse()?, text: text.into() });
    }
    let gaps: serde_json::Value = serde_json::from_str(&fs::read_to_string(src.join("hau-gaps.json"))?)?;
    for g in gaps.as_array().ok_or("gaps")? {
        out.push(Verse { book: g["book"].as_u64().unwrap_or(0) as u8, chapter: g["chapter"].as_u64().unwrap_or(0) as u16, verse: g["verse"].as_u64().unwrap_or(0) as u16, text: g["text"].as_str().unwrap_or("").into() });
    }
    Ok(out)
}

fn add(db: &rusqlite::Connection, code: &str, mut v: Verse) -> Res<usize> {
    v.text = v.text.replace('¶', "").split_whitespace().collect::<Vec<_>>().join(" ");
    if v.text.is_empty() || v.text == "<range>" { return Ok(0); }
    Bible::insert(db, code, &v)?;
    Ok(1)
}
