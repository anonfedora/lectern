use crate::live::Slide;
use crate::text::fold;
use crate::{Error, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Song {
    pub id: i64,
    pub title: String,
    pub number: Option<String>,
    pub book: Option<String>,
    pub language: String,
    pub author: Option<String>,
    pub copyright: Option<String>,
    /// Plain text. A blank line starts a new slide; a line such as [Chorus] names a section.
    pub lyrics: String,
}

impl Song {
    /// Someone is named, either as the one who wrote it or the one who holds the rights to it.
    pub fn is_credited(&self) -> bool {
        let filled = |s: &Option<String>| s.as_deref().is_some_and(|x| !x.trim().is_empty());
        filled(&self.author) || filled(&self.copyright)
    }
}

pub struct Songs { db: Connection }

impl Songs {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(d) = path.parent() { std::fs::create_dir_all(d)?; }
        let db = Connection::open(path)?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.execute_batch("
            CREATE TABLE IF NOT EXISTS songs(id INTEGER PRIMARY KEY, title TEXT NOT NULL, number TEXT, book TEXT, language TEXT NOT NULL DEFAULT 'English', author TEXT, copyright TEXT, lyrics TEXT NOT NULL);
            CREATE VIRTUAL TABLE IF NOT EXISTS songs_fts USING fts5(title, lyrics, tokenize='unicode61');")?;
        let s = Self { db };
        if s.db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? == 0 {
            for h in starter() { s.save(&h)?; }
            s.db.pragma_update(None, "user_version", 1)?;
        }
        Ok(s)
    }

    pub fn save(&self, s: &Song) -> Result<i64> {
        if s.title.trim().is_empty() { return Err(Error::User("Give the song a title.".into())); }
        let tx = self.db.unchecked_transaction()?;
        let id = if s.id == 0 {
            tx.execute("INSERT INTO songs(title, number, book, language, author, copyright, lyrics) VALUES (?,?,?,?,?,?,?)",
                params![s.title.trim(), s.number, s.book, s.language, s.author, s.copyright, s.lyrics])?;
            tx.last_insert_rowid()
        } else {
            tx.execute("UPDATE songs SET title=?, number=?, book=?, language=?, author=?, copyright=?, lyrics=? WHERE id=?",
                params![s.title.trim(), s.number, s.book, s.language, s.author, s.copyright, s.lyrics, s.id])?;
            s.id
        };
        tx.execute("DELETE FROM songs_fts WHERE rowid=?", [id])?;
        tx.execute("INSERT INTO songs_fts(rowid, title, lyrics) VALUES (?,?,?)", params![id, fold(&s.title), fold(&s.lyrics)])?;
        tx.commit()?;
        Ok(id)
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.db.execute("DELETE FROM songs WHERE id=?", [id])?;
        self.db.execute("DELETE FROM songs_fts WHERE rowid=?", [id])?;
        Ok(())
    }

    pub fn get(&self, id: i64) -> Result<Option<Song>> {
        Ok(self.db.query_row("SELECT * FROM songs WHERE id=?", [id], row).optional()?)
    }

    /// Title, hymn number or any line. An empty query lists everything. An empty language
    /// means every language; otherwise only that one, applied before `limit` so narrowing to
    /// one language doesn't cut into a library far bigger than `limit`.
    pub fn search(&self, text: &str, language: &str, limit: usize) -> Result<Vec<Song>> {
        let t = text.trim();
        let lang = language.trim();
        if t.is_empty() {
            return collect(self.db.prepare_cached("SELECT * FROM songs WHERE (?1 = '' OR language = ?1) ORDER BY title COLLATE NOCASE LIMIT ?2")?.query_map(params![lang, limit as i64], row)?);
        }
        let mut hits: Vec<Song> = collect(self.db.prepare_cached("SELECT * FROM songs WHERE number=?1 AND (?2 = '' OR language = ?2) ORDER BY book LIMIT 20")?.query_map(params![t, lang], row)?)?;
        let f = fold(t);
        let words: Vec<&str> = f.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        if !words.is_empty() {
            let q = words.iter().map(|w| format!("\"{w}\"*")).collect::<Vec<_>>().join(" ");
            let more = collect(self.db.prepare_cached("SELECT s.* FROM songs_fts f JOIN songs s ON s.id=f.rowid WHERE songs_fts MATCH ?1 AND (?2 = '' OR s.language = ?2) ORDER BY bm25(songs_fts, 10.0, 1.0) LIMIT ?3")?.query_map(params![q, lang, limit as i64], row)?)?;
            for s in more { if !hits.iter().any(|h| h.id == s.id) { hits.push(s); } }
        }
        Ok(hits)
    }

    /// The same song already in the library, if its title and words both match - so importing
    /// a file, or opening a shared .lectern, never makes a second copy of a song already here.
    pub fn duplicate_of(&self, title: &str, lyrics: &str) -> Result<Option<i64>> {
        Ok(self.search(title, "", 50)?.into_iter().find(|x| x.title == title && x.lyrics.trim() == lyrics.trim()).map(|x| x.id))
    }

    /// Which of these already-here songs match the ones a file would import - so a church that
    /// changes its mind about a file it brought in before can see what it added and take just
    /// that back out, rather than finding each one by hand in a library of thousands.
    pub fn matching(&self, songs: &[Song]) -> Result<Vec<Song>> {
        let mut out = vec![];
        for s in songs {
            if let Some(id) = self.duplicate_of(&s.title, &s.lyrics)? { if let Some(found) = self.get(id)? { out.push(found); } }
        }
        Ok(out)
    }

    /// Deletes every one of these ids - the other half of `matching`, once the church has seen
    /// the list and agreed to it.
    pub fn delete_many(&self, ids: &[i64]) -> Result<usize> {
        let mut n = 0;
        for id in ids { self.delete(*id)?; n += 1; }
        Ok(n)
    }

    /// How many songs are in each language, and the total - so a very large mixed-language
    /// library can be understood at a glance, not just searched one guess at a time.
    pub fn counts(&self) -> Result<Vec<(String, i64)>> {
        collect_pairs(self.db.prepare_cached("SELECT language, count(*) FROM songs GROUP BY language ORDER BY count(*) DESC")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?)
    }

    /// Saves each of these already-built songs, skipping any that match one already here -
    /// for the spreadsheet importer, which has fully-formed `Song`s ready to go rather than
    /// files to parse one at a time. Returns how many were added, and how many were duplicates.
    pub fn save_new(&self, songs: &[Song]) -> Result<(usize, usize)> {
        let (mut n, mut dup) = (0, 0);
        for s in songs {
            if self.duplicate_of(&s.title, &s.lyrics)?.is_some() { dup += 1; } else { self.save(s)?; n += 1; }
        }
        Ok((n, dup))
    }

    /// Imports OpenSong, OpenLyrics, ChordPro and plain text files.
    /// Returns how many were added, how many were already here and skipped, and the names of
    /// files that could not be read.
    pub fn import(&self, files: &[std::path::PathBuf], language: &str) -> Result<(usize, usize, Vec<String>)> {
        let (mut n, mut dup, mut bad) = (0, 0, vec![]);
        for p in files {
            match crate::formats::song_file(p, language) {
                Some(s) => if self.duplicate_of(&s.title, &s.lyrics)?.is_some() { dup += 1; } else { self.save(&s)?; n += 1; },
                None => bad.push(p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()),
            }
        }
        Ok((n, dup, bad))
    }

    /// Re-tidies every song already here - for a library imported before this cleanup existed,
    /// so it doesn't all need re-importing (which would just add new, separate copies rather
    /// than fix the old ones already in services and on screen). Returns how many changed.
    pub fn retidy_all(&self) -> Result<usize> {
        let rows: Vec<(i64, String, String)> =
            self.db.prepare_cached("SELECT id, title, lyrics FROM songs")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?;
        let mut n = 0;
        for (id, title, lyrics) in rows {
            let tidied = tidy(&lyrics);
            if tidied == lyrics { continue; }
            self.db.execute("UPDATE songs SET lyrics=? WHERE id=?", params![tidied, id])?;
            self.db.execute("DELETE FROM songs_fts WHERE rowid=?", [id])?;
            self.db.execute("INSERT INTO songs_fts(rowid, title, lyrics) VALUES (?,?,?)", params![id, fold(&title), fold(&tidied)])?;
            n += 1;
        }
        Ok(n)
    }
}

fn collect(rows: impl Iterator<Item = rusqlite::Result<Song>>) -> Result<Vec<Song>> { Ok(rows.collect::<std::result::Result<_, _>>()?) }
fn collect_pairs(rows: impl Iterator<Item = rusqlite::Result<(String, i64)>>) -> Result<Vec<(String, i64)>> { Ok(rows.collect::<std::result::Result<_, _>>()?) }

fn row(r: &rusqlite::Row) -> rusqlite::Result<Song> {
    Ok(Song { id: r.get("id")?, title: r.get("title")?, number: r.get("number")?, book: r.get("book")?, language: r.get("language")?, author: r.get("author")?, copyright: r.get("copyright")?, lyrics: r.get("lyrics")? })
}

pub fn from_text(name: &str, t: &str) -> Song {
    let t = t.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let (first, rest) = t.split_once('\n').unwrap_or((&t, ""));
    // A single line on its own at the top is the title.
    if rest.starts_with('\n') && !first.trim().starts_with('[') { Song { title: first.trim().into(), lyrics: rest.trim().into(), ..Default::default() } }
    else { Song { title: name.into(), lyrics: t.trim().into(), ..Default::default() } }
}

pub fn from_opensong(xml: &str) -> Option<Song> {
    let doc = roxmltree::Document::parse(xml.trim_start_matches('\u{feff}')).ok()?;
    let root = doc.root_element();
    if root.tag_name().name() != "song" { return None; }
    let get = |n: &str| root.children().find(|c| c.has_tag_name(n)).and_then(|c| c.text()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let mut out = String::new();
    for line in get_raw(&root, "lyrics").lines() {
        // Chord lines start with a full stop, comments with a semicolon.
        if line.starts_with('.') || line.starts_with(';') { continue; }
        let l = line.trim();
        if l.starts_with('[') && l.ends_with(']') {
            let tag = l.trim_matches(|c| c == '[' || c == ']');
            if !out.is_empty() { out.push('\n'); }
            out.push_str(&format!("[{}]\n", section_name(tag)));
        } else if l == "||" || l == "---" || l.is_empty() {
            if !out.ends_with("\n\n") && !out.ends_with("]\n") { out.push('\n'); }
        } else {
            let clean: String = l.trim_start_matches(|c: char| c.is_ascii_digit()).replace(['|'], "\n").replace('_', "");
            out.push_str(&clean.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n"));
            out.push('\n');
        }
    }
    Some(Song { title: get("title").unwrap_or_default(), number: get("hymn_number"), author: get("author"), copyright: get("copyright"), lyrics: out.trim().into(), language: "English".into(), ..Default::default() })
}

fn get_raw(root: &roxmltree::Node, n: &str) -> String {
    root.children().find(|c| c.has_tag_name(n)).map(|c| c.descendants().filter(|d| d.is_text()).filter_map(|d| d.text()).collect()).unwrap_or_default()
}

pub fn section_name(tag: &str) -> String {
    let num: String = tag.chars().filter(|c| c.is_ascii_digit()).collect();
    let base = match tag.chars().next().map(|c| c.to_ascii_uppercase()) {
        Some('V') => "Verse", Some('C') => "Chorus", Some('B') => "Bridge", Some('P') => "Pre-chorus", Some('T') => "Tag", Some('I') => "Intro", Some('E') => "Ending",
        _ => return if tag.chars().all(|c| c.is_ascii_digit()) { format!("Verse {tag}") } else { tag.to_string() },
    };
    if tag.len() > 3 && !tag.chars().skip(1).all(|c| c.is_ascii_digit()) { return tag.to_string(); }
    if num.is_empty() { base.into() } else { format!("{base} {num}") }
}

/// Turns lyrics into slides, never more than `max_lines` on one.
pub fn slides(lyrics: &str, max_lines: usize) -> Vec<Slide> {
    let mut out = Vec::new();
    let mut label = String::new();
    let mut verse = 0;
    for block in lyrics.replace("\r\n", "\n").split("\n\n") {
        let mut lines: Vec<&str> = block.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        if lines.is_empty() { continue; }
        let tagged = lines[0].starts_with('[') && lines[0].ends_with(']');
        if tagged { label = lines.remove(0).trim_matches(|c| c == '[' || c == ']').to_string(); }
        else if label.is_empty() || label.starts_with("Verse ") && !lyrics.contains('[') { verse += 1; label = format!("Verse {verse}"); }
        if lines.is_empty() { continue; }
        // Split evenly: 6 lines at 4 per slide reads better as 3 + 3 than 4 + 2.
        let parts = lines.len().div_ceil(max_lines.max(1));
        let size = lines.len().div_ceil(parts);
        for c in lines.chunks(size) { out.push(Slide { body: c.join("\n"), label: label.clone(), ..Default::default() }); }
    }
    out
}

fn part_name(word: &str) -> &'static str {
    match word {
        "verse" => "Verse", "chorus" | "korus" => "Chorus", "pre-chorus" | "prechorus" => "Pre-Chorus",
        "bridge" => "Bridge", "intro" => "Intro", "outro" => "Outro", "refrain" => "Refrain", "tag" => "Tag", "ending" => "Ending",
        _ => "",
    }
}

/// Recognises a line such as "CHORUS", "Verse 2:" or "pre-chorus" as a part name, whatever its case or spacing.
fn as_header(line: &str) -> Option<String> {
    let t = line.trim();
    if t.is_empty() || t.len() > 20 || t.starts_with('[') { return None; }
    let low = t.trim_end_matches(':').trim().to_lowercase();
    let split = low.find(|c: char| c.is_ascii_digit()).unwrap_or(low.len());
    let (word, num) = low.split_at(split);
    let name = part_name(word.trim().replace(' ', "-").as_str());
    if name.is_empty() { return None; }
    let num = num.trim();
    Some(if num.is_empty() { name.into() } else { format!("{name} {num}") })
}

/// Turns loosely formatted pasted lyrics into Lectern's own convention: a blank line between
/// slides, and a recognised part name alone on its own line in [Brackets]. Safe to run twice.
pub fn tidy(lyrics: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let blank = |out: &Vec<String>| out.last().is_some_and(|l| !l.is_empty());
    for raw in lyrics.replace("\r\n", "\n").lines() {
        let mut line = raw.trim();
        // A stray ")" alone at the start of a line is never real lyrics - just a verse number
        // ("2) ...") whose digit an earlier conversion stripped, leaving the bracket behind.
        if let Some(rest) = line.strip_prefix(')') { line = rest.trim_start(); }
        if line.is_empty() { if blank(&out) { out.push(String::new()); } continue; }
        match as_header(line) {
            Some(name) => { if blank(&out) { out.push(String::new()); } out.push(format!("[{name}]")); }
            None => out.push(line.to_string()),
        }
    }
    while out.last().is_some_and(|l| l.is_empty()) { out.pop(); }
    while out.first().is_some_and(|l| l.is_empty()) { out.remove(0); }
    out.join("\n")
}

/// A song as the open-hymnal.catalog.v1 format (amdartdev/opensongbook) describes it: public-domain
/// or openly licensed, with a verified source for each one. Fetching the JSON itself is src-tauri's
/// job; turning it into a `Song` is logic, so it lives here.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineVerse { pub tag: String, pub label: String, pub clean_lyrics: String }
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineSong {
    pub title: String,
    #[serde(default)] pub authors: Vec<String>,
    #[serde(default)] pub license: String,
    #[serde(default)] pub source: String,
    #[serde(default)] pub verse_order: Option<Vec<String>>,
    pub verses: Vec<OnlineVerse>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineCollection { pub title: String, pub songs: Vec<OnlineSong> }

/// However the words repeat, always with a real credit: a licence and, where the catalogue has
/// one, the historical source too.
pub fn from_online(o: &OnlineSong) -> Song {
    let order: Vec<&OnlineVerse> = match &o.verse_order {
        Some(seq) => seq.iter().filter_map(|tag| o.verses.iter().find(|v| &v.tag == tag)).collect(),
        None => o.verses.iter().collect(),
    };
    let lyrics = order.iter().map(|v| format!("[{}]\n{}", v.label, v.clean_lyrics.trim())).collect::<Vec<_>>().join("\n\n");
    let author = (!o.authors.is_empty()).then(|| o.authors.join(", "));
    let license = if o.license.is_empty() { "Public domain".into() } else { o.license.clone() };
    let copyright = Some(if o.source.is_empty() { license } else { format!("{license} — {}", o.source) });
    Song { title: o.title.clone(), author, copyright, lyrics, language: "English".into(), ..Default::default() }
}

/// A few hymns whose words are long out of copyright, so the library isn't empty on day one.
fn starter() -> Vec<Song> {
    let h = |title: &str, author: &str, lyrics: &str| Song { title: title.into(), author: Some(author.into()), copyright: Some("Public domain".into()), language: "English".into(), lyrics: lyrics.into(), ..Default::default() };
    vec![
        h("Amazing Grace", "John Newton, 1779", "Amazing grace! how sweet the sound,\nThat saved a wretch like me!\nI once was lost, but now am found,\nWas blind, but now I see.\n\n’Twas grace that taught my heart to fear,\nAnd grace my fears relieved;\nHow precious did that grace appear\nThe hour I first believed!\n\nThrough many dangers, toils, and snares,\nI have already come;\n’Tis grace hath brought me safe thus far,\nAnd grace will lead me home."),
        h("Blessed Assurance", "Fanny J. Crosby, 1873", "[Verse 1]\nBlessed assurance, Jesus is mine!\nO what a foretaste of glory divine!\nHeir of salvation, purchase of God,\nBorn of His Spirit, washed in His blood.\n\n[Chorus]\nThis is my story, this is my song,\nPraising my Savior all the day long;\nThis is my story, this is my song,\nPraising my Savior all the day long.\n\n[Verse 2]\nPerfect submission, perfect delight,\nVisions of rapture now burst on my sight;\nAngels descending bring from above\nEchoes of mercy, whispers of love.\n\n[Verse 3]\nPerfect submission, all is at rest,\nI in my Savior am happy and blest;\nWatching and waiting, looking above,\nFilled with His goodness, lost in His love."),
        h("Holy, Holy, Holy", "Reginald Heber, 1826", "Holy, holy, holy! Lord God Almighty!\nEarly in the morning our song shall rise to Thee;\nHoly, holy, holy! merciful and mighty!\nGod in three Persons, blessed Trinity!\n\nHoly, holy, holy! all the saints adore Thee,\nCasting down their golden crowns around the glassy sea;\nCherubim and seraphim falling down before Thee,\nWhich wert, and art, and evermore shalt be."),
        h("What a Friend We Have in Jesus", "Joseph M. Scriven, 1855", "What a friend we have in Jesus,\nAll our sins and griefs to bear!\nWhat a privilege to carry\nEverything to God in prayer!\nO what peace we often forfeit,\nO what needless pain we bear,\nAll because we do not carry\nEverything to God in prayer!\n\nHave we trials and temptations?\nIs there trouble anywhere?\nWe should never be discouraged,\nTake it to the Lord in prayer.\nCan we find a friend so faithful\nWho will all our sorrows share?\nJesus knows our every weakness,\nTake it to the Lord in prayer."),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_online_repeats_the_chorus_where_verse_order_says_to_and_always_credits_it() {
        let json = r#"{
            "title": "Test Hymn", "authors": ["Someone, 1800"], "license": "Public Domain", "source": "An Old Hymnal (1800)",
            "verseOrder": ["V1", "C", "V2", "C"],
            "verses": [
                {"tag": "V1", "label": "Verse 1", "cleanLyrics": "First verse line"},
                {"tag": "C", "label": "Chorus", "cleanLyrics": "Sing it out"},
                {"tag": "V2", "label": "Verse 2", "cleanLyrics": "Second verse line"}
            ]
        }"#;
        let o: OnlineSong = serde_json::from_str(json).unwrap();
        let s = from_online(&o);
        assert_eq!(s.author.as_deref(), Some("Someone, 1800"));
        assert_eq!(s.copyright.as_deref(), Some("Public Domain — An Old Hymnal (1800)"));
        let sl = slides(&s.lyrics, 4);
        assert_eq!(sl.iter().map(|x| x.label.as_str()).collect::<Vec<_>>(), ["Verse 1", "Chorus", "Verse 2", "Chorus"]);
        assert_eq!(sl[1].body, "Sing it out");
        assert_eq!(sl[3].body, "Sing it out");
    }

    #[test]
    fn is_credited_needs_an_author_or_a_copyright_not_both_and_not_blank_ones() {
        let base = Song { title: "Rahama".into(), ..Default::default() };
        assert!(!base.is_credited());
        assert!(!Song { author: Some("   ".into()), ..base.clone() }.is_credited());
        assert!(Song { author: Some("KaeStrings".into()), ..base.clone() }.is_credited());
        assert!(Song { copyright: Some("© KaeStrings, used by permission".into()), ..base }.is_credited());
    }

    #[test]
    fn tidy_recognises_headers_however_theyre_written_and_normalises_blank_lines() {
        let messy = "Verse 1:\nFirst line\nSecond line\n\n\n\nCHORUS\nSing it out\n\npre-chorus 2\nGetting ready\n\n\nordinary words, not a header\n";
        let t = tidy(messy);
        assert_eq!(t, "[Verse 1]\nFirst line\nSecond line\n\n[Chorus]\nSing it out\n\n[Pre-Chorus 2]\nGetting ready\n\nordinary words, not a header");
        // What matters in the end: it still slides and labels correctly.
        let sl = slides(&t, 4);
        assert_eq!(sl.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), ["Verse 1", "Chorus", "Pre-Chorus 2", "Pre-Chorus 2"]);
        // Running it twice changes nothing further.
        assert_eq!(tidy(&t), t);
    }

    #[test]
    fn tidy_drops_a_stray_closing_bracket_left_over_from_stripped_verse_numbers() {
        let messy = "[Verse 2]\n) Ga wasu bayi uku, aka yi kiransu,\nUbangijinsu ya damƙa.\n\nKORUS\n) Aike da abincinka.";
        assert_eq!(tidy(messy), "[Verse 2]\nGa wasu bayi uku, aka yi kiransu,\nUbangijinsu ya damƙa.\n\n[Chorus]\nAike da abincinka.");
    }

    #[test]
    fn opensong_import() {
        let x = "<?xml version=\"1.0\"?><song><title>Test Hymn</title><author>Someone</author><hymn_number>12</hymn_number><lyrics>[V1]\n.G   C\n First line here\n Second _ line\n[C]\n Sing it\n; note\n[V2]\n Last</lyrics></song>";
        let s = from_opensong(x).unwrap();
        assert_eq!(s.number.as_deref(), Some("12"));
        let sl = slides(&s.lyrics, 4);
        assert_eq!(sl.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), ["Verse 1", "Chorus", "Verse 2"]);
        assert_eq!(sl[0].body, "First line here\nSecond line");
        assert!(from_opensong("<html></html>").is_none());
    }

    #[test]
    fn long_sections_split_evenly_and_unlabelled_verses_are_numbered() {
        let s = slides("a\nb\nc\nd\ne\nf\n\ng\nh", 4);
        assert_eq!(s.iter().map(|s| (s.label.clone(), s.body.lines().count())).collect::<Vec<_>>(), [("Verse 1".into(), 3), ("Verse 1".into(), 3), ("Verse 2".into(), 2)]);
    }

    #[test]
    fn library_search() {
        let d = tempfile::tempdir().unwrap();
        let s = Songs::open(&d.path().join("songs.db")).unwrap();
        assert_eq!(s.search("", "", 50).unwrap().len(), 4);
        s.save(&Song { title: "Waƙar gwaji".into(), number: Some("301".into()), language: "Hausa".into(), lyrics: "Ƙaunar Ubangiji".into(), ..Default::default() }).unwrap();
        assert_eq!(s.search("kaunar", "", 5).unwrap()[0].title, "Waƙar gwaji");
        assert_eq!(s.search("301", "", 5).unwrap()[0].title, "Waƙar gwaji");
        assert_eq!(s.search("once was lost", "", 5).unwrap()[0].title, "Amazing Grace");
        assert!(s.save(&Song::default()).is_err());
        drop(s);
        assert_eq!(Songs::open(&d.path().join("songs.db")).unwrap().search("", "", 50).unwrap().len(), 5, "starter hymns are added once");
    }

    #[test]
    fn importing_the_same_file_twice_skips_the_second_time() {
        let d = tempfile::tempdir().unwrap();
        let s = Songs::open(&d.path().join("songs.db")).unwrap();
        let file = d.path().join("My Song.txt");
        std::fs::write(&file, "My Song\n\nFirst line\nSecond line").unwrap();
        assert_eq!(s.import(&[file.clone()], "English").unwrap(), (1, 0, vec![]));
        assert_eq!(s.import(&[file], "English").unwrap(), (0, 1, vec![]), "the same song shouldn't be added a second time");
        assert_eq!(s.search("", "", 50).unwrap().iter().filter(|x| x.title == "My Song").count(), 1);
    }

    #[test]
    fn importing_tidies_the_lyrics_so_a_whole_database_doesnt_need_doing_by_hand() {
        let d = tempfile::tempdir().unwrap();
        let s = Songs::open(&d.path().join("songs.db")).unwrap();
        let file = d.path().join("Gwaji.txt");
        std::fs::write(&file, "Gwaji\n\nKORUS\n) Layin farko.").unwrap();
        s.import(&[file], "Hausa").unwrap();
        assert_eq!(s.search("", "", 50).unwrap().iter().find(|x| x.title == "Gwaji").unwrap().lyrics, "[Chorus]\nLayin farko.");
    }

    #[test]
    fn retidy_all_fixes_songs_saved_before_tidying_existed_and_leaves_clean_ones_alone() {
        let d = tempfile::tempdir().unwrap();
        let s = Songs::open(&d.path().join("songs.db")).unwrap();
        let id = s.save(&Song { title: "Gwaji".into(), language: "Hausa".into(), lyrics: "KORUS\n) Layin farko.".into(), ..Default::default() }).unwrap();
        // 1, not 5: the 4 already-tidy starter hymns are correctly left alone.
        assert_eq!(s.retidy_all().unwrap(), 1, "only the untidy song should change");
        assert_eq!(s.get(id).unwrap().unwrap().lyrics, "[Chorus]\nLayin farko.");
        assert_eq!(s.retidy_all().unwrap(), 0, "running it again changes nothing further");
    }

    #[test]
    fn matching_finds_only_the_songs_a_file_actually_added_and_delete_many_takes_just_those_out() {
        let d = tempfile::tempdir().unwrap();
        let s = Songs::open(&d.path().join("songs.db")).unwrap();
        let from_file = Song { title: "From The File".into(), lyrics: "Its own words".into(), ..Default::default() };
        let id = s.save(&from_file).unwrap();
        let typed_by_hand = s.save(&Song { title: "Typed By Hand".into(), lyrics: "Unrelated words".into(), ..Default::default() }).unwrap();
        let never_imported = Song { title: "Never Imported".into(), lyrics: "Not here".into(), ..Default::default() };

        let found = s.matching(&[from_file, never_imported]).unwrap();
        assert_eq!(found.len(), 1, "only the one that's actually here matches");
        assert_eq!(found[0].id, id);

        assert_eq!(s.delete_many(&[id]).unwrap(), 1);
        assert!(s.get(id).unwrap().is_none());
        assert!(s.get(typed_by_hand).unwrap().is_some(), "a song from somewhere else is untouched");
    }
}
