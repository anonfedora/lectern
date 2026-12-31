use crate::reference::Reference;
use crate::text::fold;
use crate::{Error, Result};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct Version { pub code: String, pub name: String, pub language: String, pub notice: String }

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Verse { pub book: u8, pub chapter: u16, pub verse: u16, pub text: String }

/// The built-in texts, plus any the church has imported, each in its own file.
pub struct Bible { dbs: Vec<Connection>, imported: Option<PathBuf> }

pub const SCHEMA: &str = "
CREATE TABLE versions(code TEXT PRIMARY KEY, name TEXT NOT NULL, language TEXT NOT NULL, notice TEXT NOT NULL, sort INTEGER NOT NULL);
CREATE TABLE verses(id INTEGER PRIMARY KEY, version TEXT NOT NULL, book INTEGER NOT NULL, chapter INTEGER NOT NULL, verse INTEGER NOT NULL, text TEXT NOT NULL);
CREATE UNIQUE INDEX verse_at ON verses(version, book, chapter, verse);
CREATE VIRTUAL TABLE verses_fts USING fts5(body, content='', tokenize='unicode61');
";

impl Bible {
    pub fn open(path: &Path) -> Result<Self> {
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        db.pragma_update(None, "mmap_size", 268_435_456i64)?;
        Ok(Self { dbs: vec![db], imported: None })
    }

    pub fn with_imports(mut self, path: &Path) -> Result<Self> {
        let db = if path.exists() { Connection::open(path)? } else { if let Some(d) = path.parent() { std::fs::create_dir_all(d)?; } Self::create(path)? };
        self.dbs.push(db);
        self.imported = Some(path.to_path_buf());
        Ok(self)
    }

    fn at(&self, version: &str) -> &Connection {
        self.dbs.iter().find(|d| d.prepare_cached("SELECT 1 FROM versions WHERE code=?").and_then(|mut q| q.exists([version])).unwrap_or(false)).unwrap_or(&self.dbs[0])
    }

    /// The church's own KJV sits beside the built-in one as KJV2 - checked against every
    /// version already here, built in or imported, so two imports never collide unnoticed.
    pub fn free_code(&self, code: &str) -> Result<String> {
        let mut taken = false;
        for d in &self.dbs {
            let n: i64 = d.query_row("SELECT count(*) FROM versions WHERE code=?", [code], |r| r.get(0))?;
            if n > 0 { taken = true; break; }
        }
        Ok(if taken { format!("{code}2") } else { code.to_string() })
    }

    /// A free file's own metadata is often missing or generic ("EN") where the real
    /// translation name belongs - lets the church fix it after the fact, without re-importing.
    /// Returns the code actually applied, since it's normalised the same way an import's is.
    pub fn rename(&mut self, old_code: &str, new_code: &str, new_name: &str) -> Result<String> {
        let i = self.dbs.len() - 1;
        if i == 0 { return Ok(old_code.to_string()); }
        let new_code: String = new_code.to_uppercase().chars().filter(|c| c.is_alphanumeric()).take(8).collect();
        if new_code.is_empty() || new_name.trim().is_empty() { return Err(Error::User("Both a code and a name are needed.".into())); }
        if new_code != old_code {
            let mut taken = false;
            for d in &self.dbs {
                let n: i64 = d.query_row("SELECT count(*) FROM versions WHERE code=?", [&new_code], |r| r.get(0))?;
                if n > 0 { taken = true; break; }
            }
            if taken { return Err(Error::User(format!("“{new_code}” is already used by another version."))); }
        }
        let tx = self.dbs[i].transaction()?;
        tx.execute("UPDATE versions SET code=?, name=? WHERE code=?", params![new_code, new_name.trim(), old_code])?;
        if new_code != old_code { tx.execute("UPDATE verses SET version=? WHERE version=?", params![new_code, old_code])?; }
        tx.commit()?;
        Ok(new_code)
    }

    /// Adds or replaces an imported translation. All of it goes in, or none of it.
    pub fn import(&mut self, v: &Version, verses: &[Verse]) -> Result<usize> {
        if self.imported.is_none() { return Err(Error::User("Imports aren’t available.".into())); }
        let i = self.dbs.len() - 1;
        self.remove(&v.code)?;
        let tx = self.dbs[i].transaction()?;
        tx.execute("INSERT INTO versions VALUES (?,?,?,?,100)", params![v.code, v.name, v.language, v.notice])?;
        let mut seen = std::collections::HashSet::new();
        let mut n = 0;
        for x in verses { if !x.text.is_empty() && seen.insert((x.book, x.chapter, x.verse)) { Self::insert(&tx, &v.code, x)?; n += 1; } }
        tx.commit()?;
        Ok(n)
    }

    pub fn remove(&mut self, code: &str) -> Result<()> {
        let i = self.dbs.len() - 1;
        if i == 0 { return Ok(()); }
        let tx = self.dbs[i].transaction()?;
        {
            let mut q = tx.prepare("SELECT id, text FROM verses WHERE version=?")?;
            let old: Vec<(i64, String)> = q.query_map([code], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
            // A contentless index needs the original words to forget them.
            for (id, t) in old { tx.prepare_cached("INSERT INTO verses_fts(verses_fts, rowid, body) VALUES('delete',?,?)")?.execute(params![id, fold(&t)])?; }
        }
        tx.execute("DELETE FROM verses WHERE version=?", [code])?;
        tx.execute("DELETE FROM versions WHERE code=?", [code])?;
        tx.commit()?;
        Ok(())
    }

    pub fn create(path: &Path) -> Result<Connection> {
        let _ = std::fs::remove_file(path);
        let db = Connection::open(path)?;
        db.execute_batch(SCHEMA)?;
        Ok(db)
    }

    pub fn insert(db: &Connection, version: &str, v: &Verse) -> Result<()> {
        db.prepare_cached("INSERT INTO verses(version, book, chapter, verse, text) VALUES (?,?,?,?,?)")?
            .execute(params![version, v.book, v.chapter, v.verse, v.text])?;
        db.prepare_cached("INSERT INTO verses_fts(rowid, body) VALUES (?,?)")?
            .execute(params![db.last_insert_rowid(), fold(&v.text)])?;
        Ok(())
    }

    pub fn versions(&self) -> Result<Vec<Version>> {
        let mut out = vec![];
        for db in &self.dbs {
            let mut q = db.prepare_cached("SELECT code, name, language, notice FROM versions ORDER BY sort, name")?;
            for v in q.query_map([], |r| Ok(Version { code: r.get(0)?, name: r.get(1)?, language: r.get(2)?, notice: r.get(3)? }))? { out.push(v?); }
        }
        Ok(out)
    }

    pub fn is_hausa(&self, version: &str) -> bool {
        self.at(version).query_row("SELECT language='Hausa' FROM versions WHERE code=?", [version], |r| r.get(0)).unwrap_or(false)
    }

    pub fn chapter(&self, version: &str, book: u8, chapter: u16) -> Result<Vec<Verse>> {
        let mut q = self.at(version).prepare_cached("SELECT book, chapter, verse, text FROM verses WHERE version=? AND book=? AND chapter=? ORDER BY verse")?;
        let rows = q.query_map(params![version, book, chapter], row)?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn verse(&self, version: &str, book: u8, chapter: u16, verse: u16) -> Result<Option<Verse>> {
        let mut q = self.at(version).prepare_cached("SELECT book, chapter, verse, text FROM verses WHERE version=? AND book=? AND chapter=? AND verse=?")?;
        Ok(q.query_row(params![version, book, chapter, verse], row).optional()?)
    }

    /// Does this reference exist in this version?
    pub fn exists(&self, version: &str, r: &Reference) -> Result<bool> {
        Ok(self.verse(version, r.book, r.chapter, r.verse.unwrap_or(1))?.is_some())
    }

    /// Word search. Every word must appear; the last one may be unfinished.
    pub fn search(&self, version: &str, text: &str, limit: usize) -> Result<Vec<Verse>> {
        let folded = fold(text);
        let words: Vec<&str> = folded.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        if words.is_empty() { return Ok(vec![]); }
        let last = words.len() - 1;
        let q: String = words.iter().enumerate().map(|(i, w)| format!("\"{w}\"{}", if i == last { "*" } else { "" })).collect::<Vec<_>>().join(" ");
        let run = |q: &str| -> Result<Vec<Verse>> {
            let mut s = self.at(version).prepare_cached(
                "SELECT v.book, v.chapter, v.verse, v.text FROM verses_fts f JOIN verses v ON v.id=f.rowid WHERE verses_fts MATCH ?1 AND v.version=?2 ORDER BY bm25(verses_fts) LIMIT ?3")?;
            let rows = s.query_map(params![q, version, limit as i64], row)?;
            Ok(rows.collect::<std::result::Result<_, _>>()?)
        };
        // The exact phrase first, then all the words in any order.
        let mut hits = if words.len() > 1 { run(&format!("\"{}\"*", words.join(" ")))? } else { vec![] };
        if hits.len() < limit {
            for v in run(&q)? { if hits.len() < limit && !hits.contains(&v) { hits.push(v); } }
        }
        Ok(hits)
    }

    /// A sentence that's really a Bible quote, not just talk: most of its words turn out to
    /// belong to one verse. Needs several words and a high match, so ordinary speech never
    /// matches by coincidence. Marked unsure to whoever calls it — this never goes live by itself.
    pub fn quote(&self, version: &str, text: &str) -> Result<Option<Reference>> {
        let folded = fold(text);
        let words: Vec<&str> = folded.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        if words.len() < 5 { return Ok(None); }
        // Retrieving on every word (even "and", "be", "my"...) matches most of the Bible and
        // buries the real verse under bm25's own idea of relevance. So only the longer, rarer
        // words narrow the search; the short ones still count in the scoring below.
        let rare: Vec<&&str> = words.iter().filter(|w| w.len() >= 5).collect();
        let picked: Vec<&&str> = if rare.is_empty() { words.iter().collect() } else { rare };
        // Prefix matches, so "witness" still retrieves a verse that only has "witnesses".
        let q = picked.iter().map(|w| format!("{w}*")).collect::<Vec<_>>().join(" AND ");
        let mut s = self.at(version).prepare_cached(
            "SELECT v.book, v.chapter, v.verse, v.text FROM verses_fts f JOIN verses v ON v.id=f.rowid WHERE verses_fts MATCH ?1 AND v.version=?2 ORDER BY bm25(verses_fts) LIMIT 50")?;
        let candidates: Vec<Verse> = s.query_map(params![q, version], row)?.collect::<std::result::Result<_, _>>()?;
        // A word matches its own plural or near relation ("witness" / "witnesses"), not just itself.
        let alike = |a: &str, b: &str| a == b || (a.len() >= 4 && b.starts_with(a)) || (b.len() >= 4 && a.starts_with(b));
        // The words must cluster together, not just appear somewhere in the same verse: a long
        // verse that happens to contain every word scattered across unrelated clauses isn't a
        // quote. So the best few-word stretch of the verse counts, not the verse as a whole.
        let window = words.len() + 2;
        let best = candidates.iter().map(|v| {
            let folded = fold(&v.text);
            let vw: Vec<&str> = folded.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
            let frac = (0..vw.len().max(1)).map(|start| {
                let slice = &vw[start..(start + window).min(vw.len())];
                words.iter().filter(|w| slice.iter().any(|x| alike(w, x))).count()
            }).max().unwrap_or(0) as f32 / words.len() as f32;
            (frac, v)
        }).max_by(|a, b| a.0.total_cmp(&b.0));
        Ok(best.filter(|(frac, _)| *frac >= 0.8).map(|(_, v)| Reference { book: v.book, chapter: v.chapter, verse: Some(v.verse), verse_end: None }))
    }

}

fn row(r: &rusqlite::Row) -> rusqlite::Result<Verse> {
    Ok(Verse { book: r.get(0)?, chapter: r.get(1)?, verse: r.get(2)?, text: r.get(3)? })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty built-in db plus an empty imports db, both real sqlite files - not the real
    /// bible.db, so this runs anywhere without `npm run bibles` having been done first.
    fn fresh() -> (Bible, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        Bible::create(&dir.path().join("bible.db")).unwrap();
        let db = Connection::open(dir.path().join("bible.db")).unwrap();
        let b = Bible { dbs: vec![db], imported: None }.with_imports(&dir.path().join("imports.db")).unwrap();
        (b, dir)
    }
    fn version(code: &str) -> Version { Version { code: code.into(), name: format!("{code} Bible"), language: "English".into(), notice: "x".into() } }
    fn verse() -> Verse { Verse { book: 43, chapter: 3, verse: 16, text: "For God so loved the world".into() } }

    #[test]
    fn two_imports_guessing_the_same_code_dont_silently_replace_each_other() {
        let (mut b, _dir) = fresh();
        let first = b.free_code("EN").unwrap();
        b.import(&version(&first), &[verse()]).unwrap();
        let second = b.free_code("EN").unwrap();
        assert_ne!(first, second, "a second import guessing the same fallback code must get its own");
        b.import(&version(&second), &[verse()]).unwrap();
        assert_eq!(b.versions().unwrap().iter().filter(|x| x.code == first || x.code == second).count(), 2);
    }

    #[test]
    fn renaming_fixes_a_generic_code_and_keeps_its_verses() {
        let (mut b, _dir) = fresh();
        b.import(&version("EN"), &[verse()]).unwrap();
        b.rename("EN", "niv", "New International Version").unwrap();
        let versions = b.versions().unwrap();
        assert!(versions.iter().any(|x| x.code == "NIV" && x.name == "New International Version"));
        assert!(!versions.iter().any(|x| x.code == "EN"));
        assert_eq!(b.verse("NIV", 43, 3, 16).unwrap().unwrap().text, "For God so loved the world");
    }

    #[test]
    fn renaming_to_a_code_already_taken_is_refused() {
        let (mut b, _dir) = fresh();
        b.import(&version("EN"), &[verse()]).unwrap();
        b.import(&version("EN2"), &[verse()]).unwrap();
        assert!(b.rename("EN", "EN2", "Clash").is_err());
    }
}
