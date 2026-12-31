//! Reads the free formats Bibles and songs are shared in.
//!
//! Bibles: Zefania XML, OSIS XML, OpenSong Bible, USFM (single files or a zip).
//! Songs:  OpenSong, OpenLyrics (OpenLP), ChordPro, plain text.

use crate::bible::{Verse, Version};
use crate::songs::{from_opensong, from_text, section_name, tidy, Song};
use crate::{usfm, Error, Result};
use calamine::Reader;
use roxmltree::{Document, Node, ParsingOptions};
use std::io::Read;
use std::path::{Path, PathBuf};

/// UTF-8, UTF-16 with a mark, or old Windows files.
pub fn decode(b: &[u8]) -> String {
    let wide = |le: bool| String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect::<Vec<_>>());
    if b.starts_with(&[0xff, 0xfe]) { return wide(true); }
    if b.starts_with(&[0xfe, 0xff]) { return wide(false); }
    match std::str::from_utf8(b) {
        Ok(s) => s.trim_start_matches('\u{feff}').to_string(),
        Err(_) => b.iter().map(|c| match c { 0x91 => '‘', 0x92 => '’', 0x93 => '“', 0x94 => '”', 0x96 => '–', 0x97 => '—', c => *c as char }).collect(),
    }
}

fn xml(s: &str) -> Option<Document<'_>> { Document::parse_with_options(s, ParsingOptions { allow_dtd: true, nodes_limit: 5_000_000 }).ok() }

fn tag<'a>(n: &Node<'a, 'a>, name: &str) -> bool { n.is_element() && n.tag_name().name().eq_ignore_ascii_case(name) }

fn text_of(n: &Node) -> String {
    let mut s = String::new();
    fn walk(n: &Node, s: &mut String) {
        for c in n.children() {
            if c.is_text() { s.push_str(c.text().unwrap_or("")); }
            else if c.is_element() && !["note", "title", "remark", "caption", "chord", "comment"].iter().any(|t| c.tag_name().name().eq_ignore_ascii_case(t)) { walk(&c, s); }
        }
    }
    walk(n, &mut s);
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub struct Imported { pub version: Version, pub verses: Vec<Verse> }

/// `files` is one XML file, one zip, or a set of USFM files.
pub fn bible(files: &[PathBuf]) -> Result<Imported> {
    let unknown = || Error::User("This isn’t a Bible file Lectern can read. Use Zefania XML, OSIS XML, OpenSong Bible or USFM.".into());
    let first = files.first().ok_or_else(unknown)?;
    let stem = first.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut texts = Vec::new();
    for f in files {
        if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
            let mut z = zip::ZipArchive::new(std::fs::File::open(f)?).map_err(|_| Error::User("This zip file is damaged. Download it again.".into()))?;
            for i in 0..z.len() {
                let Ok(e) = z.by_index(i) else { continue };
                let n = e.name().to_lowercase();
                if ![".usfm", ".sfm", ".xml"].iter().any(|x| n.ends_with(x)) || n.contains("metadata") { continue; }
                let mut b = Vec::new();
                e.take(60_000_000).read_to_end(&mut b)?;
                texts.push(decode(&b));
            }
        } else { texts.push(decode(&std::fs::read(f)?)); }
    }
    let mut info = Version { code: String::new(), name: stem.clone(), language: "English".into(), notice: "Imported by this church.".into() };
    let mut verses = Vec::new();
    for t in &texts {
        if t.trim_start().starts_with("\\id") { verses.extend(usfm::parse(t)); continue; }
        let Some(d) = xml(t) else { continue };
        let root = d.root_element();
        let get = |name: &str| root.descendants().find(|n| tag(n, name)).and_then(|n| n.text()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        match root.tag_name().name().to_lowercase().as_str() {
            "xmlbible" => {
                if let Some(n) = root.attribute("biblename").map(str::to_string).or_else(|| get("title")) { info.name = n; }
                if let Some(i) = get("identifier").filter(|i| i.len() <= 8) { info.code = i; }
                if let Some(r) = get("rights") { info.notice = r; }
                if let Some(l) = get("language") { info.language = language(&l); }
                nested(&root, &mut verses, ("BIBLEBOOK", "bnumber"), ("CHAPTER", "cnumber"), ("VERS", "vnumber"));
            }
            "bible" => {
                if let Some(n) = root.attribute("name").or(root.attribute("translation")) { info.name = n.into(); }
                if root.descendants().any(|n| tag(&n, "b")) { nested(&root, &mut verses, ("b", "n"), ("c", "n"), ("v", "n")); }
                // Another common layout spells everything out: <book number><chapter number><verse number>
                else { nested(&root, &mut verses, ("book", "number"), ("chapter", "number"), ("verse", "number")); }
            }
            "osis" => {
                if let Some(n) = get("title") { info.name = n; }
                if let Some(c) = root.descendants().find_map(|n| n.attribute("osisIDWork")) { if c.len() <= 8 { info.code = c.into(); } }
                if let Some(r) = get("rights") { info.notice = r; }
                if let Some(l) = get("language") { info.language = language(&l); }
                osis(&root, &mut verses);
            }
            _ => {}
        }
    }
    verses.retain(|v| (1..=66).contains(&v.book) && v.chapter > 0 && v.verse > 0 && !v.text.is_empty());
    if verses.len() < 20 { return Err(unknown()); }
    if info.code.is_empty() {
        let caps: String = info.name.split_whitespace().filter_map(|w| w.chars().next()).filter(|c| c.is_alphanumeric()).collect();
        info.code = if caps.chars().count() >= 2 { caps } else { stem };
    }
    info.code = info.code.to_uppercase().chars().filter(|c| c.is_alphanumeric()).take(8).collect();
    if info.code.is_empty() { info.code = "IMPORTED".into(); }
    Ok(Imported { version: info, verses })
}

fn language(l: &str) -> String {
    match l.to_lowercase().as_str() { "eng" | "en" | "english" => "English", "hau" | "ha" | "hausa" => "Hausa", "yor" | "yo" => "Yoruba", "ibo" | "ig" => "Igbo", _ => return l.to_string() }.into()
}

fn nested(root: &Node, out: &mut Vec<Verse>, b: (&str, &str), c: (&str, &str), v: (&str, &str)) {
    for (bi, bk) in root.descendants().filter(|n| tag(n, b.0)).enumerate() {
        // OpenSong names its books; others number them.
        let book = bk.attribute(b.1).and_then(|n| n.trim().parse().ok().or_else(|| crate::reference::parse_typed(&format!("{n} 1")).map(|r| r.book))).unwrap_or(bi as u8 + 1);
        for ch in bk.children().filter(|n| tag(n, c.0)) {
            let chapter = ch.attribute(c.1).and_then(|n| n.trim().parse().ok()).unwrap_or(0);
            for vs in ch.descendants().filter(|n| tag(n, v.0)) {
                let verse = vs.attribute(v.1).map(|n| n.chars().take_while(char::is_ascii_digit).collect::<String>()).and_then(|n| n.parse().ok()).unwrap_or(0);
                out.push(Verse { book, chapter, verse, text: text_of(&vs) });
            }
        }
    }
}

fn osis_id(id: &str) -> Option<(u8, u16, u16)> {
    let mut p = id.split_whitespace().next()?.split('.');
    let b = p.next()?.to_lowercase();
    const ID: [&str; 66] = ["gen","exod","lev","num","deut","josh","judg","ruth","1sam","2sam","1kgs","2kgs","1chr","2chr","ezra","neh","esth","job","ps","prov","eccl","song","isa","jer","lam","ezek","dan","hos","joel","amos","obad","jonah","mic","nah","hab","zeph","hag","zech","mal","matt","mark","luke","john","acts","rom","1cor","2cor","gal","eph","phil","col","1thess","2thess","1tim","2tim","titus","phlm","heb","jas","1pet","2pet","1john","2john","3john","jude","rev"];
    Some((ID.iter().position(|x| *x == b)? as u8 + 1, p.next()?.parse().ok()?, p.next()?.split(['!', '-']).next()?.parse().ok()?))
}

fn osis(root: &Node, out: &mut Vec<Verse>) {
    // Verses either wrap their text, or sit between a start and an end marker.
    let mut open: Option<(u8, u16, u16)> = None;
    let mut buf = String::new();
    let skip = |n: &Node| n.ancestors().any(|a| ["note", "title", "header"].iter().any(|t| tag(&a, t)));
    for n in root.descendants() {
        if tag(&n, "verse") {
            if n.has_attribute("eID") {
                if let Some((b, c, v)) = open.take() { out.push(Verse { book: b, chapter: c, verse: v, text: buf.split_whitespace().collect::<Vec<_>>().join(" ") }); }
                buf.clear();
            } else if let Some(id) = n.attribute("osisID").and_then(osis_id) {
                if n.has_children() { out.push(Verse { book: id.0, chapter: id.1, verse: id.2, text: text_of(&n) }); }
                else { open = Some(id); buf.clear(); }
            }
        } else if n.is_text() && open.is_some() && !skip(&n) { buf.push_str(n.text().unwrap_or("")); buf.push(' '); }
    }
    for v in out.iter_mut() { for p in [" ,", " .", " ;", " :", " ?", " !"] { v.text = v.text.replace(p, &p[1..]); } }
}

pub fn song(path: &Path, name: &str, text: &str) -> Option<Song> {
    if text.trim_start().starts_with('<') { return openlyrics(text).or_else(|| from_opensong(text)); }
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ["cho", "chopro", "chordpro", "crd", "pro"].contains(&ext.as_str()) || text.contains("{title:") || text.contains("{t:") { return Some(chordpro(name, text)); }
    if text.contains('\0') { return None; }
    Some(from_text(name, text))
}

/// Reads one song file from disk into a tidied `Song` tagged with `language` - the one thing
/// `song()` itself can't know, since the file alone doesn't say what language it's in. `None`
/// if the file can't be read as a song at all (used both for importing it, and for finding it
/// again later to take back out).
pub fn song_file(path: &Path, language: &str) -> Option<Song> {
    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut s = std::fs::read(path).ok().and_then(|b| song(path, &name, &decode(&b)))?;
    if s.lyrics.trim().is_empty() { return None; }
    s.language = language.into();
    if s.title.is_empty() { s.title = name; }
    s.lyrics = tidy(&s.lyrics);
    Some(s)
}

fn openlyrics(s: &str) -> Option<Song> {
    let d = xml(s)?;
    let root = d.root_element();
    // OpenSong files also start with <song>, but keep lyrics as one block of text.
    if !tag(&root, "song") || !root.descendants().any(|n| tag(&n, "verse")) { return None; }
    let get = |n: &str| root.descendants().find(|x| tag(x, n)).and_then(|x| x.text()).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let mut lyrics = String::new();
    for v in root.descendants().filter(|n| tag(n, "verse")) {
        let label = section_name(v.attribute("name").unwrap_or("v"));
        for l in v.children().filter(|n| tag(n, "lines")) {
            let mut t = String::new();
            for n in l.descendants() {
                if tag(&n, "br") { t.push('\n'); }
                else if n.is_text() && !n.ancestors().any(|a| tag(&a, "comment")) { t.push_str(&n.text().unwrap_or("").replace(['\n', '\r'], " ")); }
            }
            let t = t.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
            if !t.is_empty() { lyrics.push_str(&format!("[{label}]\n{t}\n\n")); }
        }
    }
    let number = root.descendants().find(|n| tag(n, "songbook")).and_then(|n| n.attribute("entry")).map(str::to_string);
    let book = root.descendants().find(|n| tag(n, "songbook")).and_then(|n| n.attribute("name")).map(str::to_string);
    Some(Song { title: get("title")?, number, book, author: get("author"), copyright: get("copyright"), language: "English".into(), lyrics: lyrics.trim().into(), ..Default::default() })
}

fn chordpro(name: &str, s: &str) -> Song {
    let mut out = Song { title: name.into(), language: "English".into(), ..Default::default() };
    let mut skip = false;
    for line in s.replace("\r\n", "\n").lines() {
        let l = line.trim();
        if l.starts_with('#') { continue; }
        if let Some(d) = l.strip_prefix('{').and_then(|l| l.strip_suffix('}')) {
            let (k, v) = d.split_once(':').map(|(a, b)| (a.trim().to_lowercase(), b.trim().to_string())).unwrap_or((d.trim().to_lowercase(), String::new()));
            let mut section = |n: &str| { out.lyrics.push_str(&format!("\n\n[{}]\n", if v.is_empty() { n } else { &v })) };
            match k.as_str() {
                "start_of_chorus" | "soc" | "chorus" => section("Chorus"),
                "start_of_verse" | "sov" => section("Verse"),
                "start_of_bridge" | "sob" => section("Bridge"),
                "end_of_chorus" | "eoc" | "end_of_verse" | "eov" | "end_of_bridge" | "eob" => out.lyrics.push('\n'),
                "start_of_tab" | "sot" => skip = true,
                "end_of_tab" | "eot" => skip = false,
                "title" | "t" => out.title = v,
                "artist" | "composer" | "subtitle" | "st" if out.author.is_none() => out.author = Some(v),
                "copyright" => out.copyright = Some(v),
                "comment" | "c" if v.len() < 24 && ["verse", "chorus", "bridge", "refrain"].iter().any(|w| v.to_lowercase().starts_with(w)) => section(""),
                _ => {}
            }
            continue;
        }
        if skip { continue; }
        let (mut clean, mut depth) = (String::new(), 0);
        for c in l.chars() { match c { '[' => depth += 1, ']' => depth -= 1, c if depth <= 0 => clean.push(c), _ => {} } }
        let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
        // A line that held only chords is dropped; a truly blank one separates verses.
        if clean.is_empty() && !l.is_empty() { continue; }
        out.lyrics.push_str(&clean);
        out.lyrics.push('\n');
    }
    while out.lyrics.contains("\n\n\n") { out.lyrics = out.lyrics.replace("\n\n\n", "\n\n"); }
    out.lyrics = out.lyrics.replace("]\n\n", "]\n").trim().into();
    out
}

/// Reads a CSV or XLSX spreadsheet of songs - a dataset, not Lectern's own format - by column
/// name rather than position, so the columns can be in any order and the file can carry others
/// Lectern doesn't use (Album, Year, Source, tokens, whatever else). Recognises Title, Artist,
/// Lyrics, Language and Genre, however they're capitalised. `genre` keeps only rows whose Genre
/// matches it exactly (case-insensitively), or every row if it's blank. Returns the songs found,
/// already tidied, and how many rows were skipped (genre didn't match, or no title or lyrics).
pub fn sheet(path: &Path, genre: &str) -> Result<(Vec<Song>, usize)> {
    let bad = || Error::User("Couldn't read that as a spreadsheet. Use CSV or XLSX, with a header row naming the columns.".into());
    let mut rows: Vec<Vec<String>> = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")) {
        let mut r = csv::ReaderBuilder::new().has_headers(false).flexible(true).from_path(path).map_err(|_| bad())?;
        r.records().filter_map(|r| r.ok()).map(|r| r.iter().map(str::to_string).collect()).collect()
    } else {
        let mut wb = calamine::open_workbook_auto(path).map_err(|_| bad())?;
        let (_, range) = wb.worksheets().into_iter().next().ok_or_else(bad)?;
        range.rows().map(|r| r.iter().map(|c| c.to_string()).collect()).collect()
    };
    if rows.is_empty() { return Err(bad()); }
    let header = rows.remove(0);
    let col = |name: &str| header.iter().position(|h| h.trim().eq_ignore_ascii_case(name));
    let (title_i, artist_i, lyrics_i, lang_i, genre_i) = (col("title"), col("artist"), col("lyrics"), col("language"), col("genre"));
    let get = |row: &[String], i: Option<usize>| i.and_then(|i| row.get(i)).map(|s| s.trim().to_string()).unwrap_or_default();
    let genre = genre.trim();
    let (mut songs, mut skipped) = (vec![], 0);
    for row in &rows {
        let (title, lyrics) = (get(row, title_i), get(row, lyrics_i));
        if title.is_empty() || lyrics.is_empty() { skipped += 1; continue; }
        if !genre.is_empty() && !get(row, genre_i).eq_ignore_ascii_case(genre) { skipped += 1; continue; }
        let language = get(row, lang_i);
        let artist = get(row, artist_i);
        songs.push(Song {
            title, language: if language.is_empty() { "English".into() } else { language },
            author: (!artist.is_empty()).then_some(artist), lyrics: crate::songs::tidy(&lyrics), ..Default::default()
        });
    }
    Ok((songs, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bible::Bible;

    fn file(d: &Path, n: &str, s: &str) -> PathBuf { let p = d.join(n); std::fs::write(&p, s).unwrap(); p }
    fn many(f: impl Fn(u16) -> String) -> String { (1..=25).map(f).collect() }

    #[test]
    fn reads_every_bible_format() {
        let d = tempfile::tempdir().unwrap();
        let z = format!("<?xml version=\"1.0\"?><XMLBIBLE biblename=\"Test Zefania Bible\"><INFORMATION><identifier>TZB</identifier><language>HAU</language></INFORMATION><BIBLEBOOK bnumber=\"43\"><CHAPTER cnumber=\"3\">{}</CHAPTER></BIBLEBOOK></XMLBIBLE>", many(|i| format!("<VERS vnumber=\"{i}\">Verse <STYLE>number</STYLE> {i}<NOTE>no</NOTE></VERS>")));
        let os = format!("<bible name=\"Open One\"><b n=\"John\"><c n=\"3\">{}</c></b></bible>", many(|i| format!("<v n=\"{i}\">Verse number {i}</v>")));
        let o1 = format!("<osis xmlns=\"http://www.bibletechnologies.net/2003/OSIS/namespace\"><osisText osisIDWork=\"TOB\"><div type=\"book\" osisID=\"John\"><chapter osisID=\"John.3\">{}</chapter></div></osisText></osis>", many(|i| format!("<verse osisID=\"John.3.{i}\">Verse number {i}</verse>")));
        let o2 = format!("<osis><osisText osisIDWork=\"TOC\"><div type=\"book\"><title>John</title>{}</div></osisText></osis>", many(|i| format!("<verse sID=\"John.3.{i}\" osisID=\"John.3.{i}\"/>Verse <w>number</w> {i}<note>no</note><verse eID=\"John.3.{i}\"/>")));
        let full = os.replace("<b n=\"John\"", "<testament><book number=\"43\"").replace("</b>", "</book></testament>").replace("<c n", "<chapter number").replace("</c>", "</chapter>").replace("<v n", "<verse number").replace("</v>", "</verse>");
        let u = format!("\\id JHN\n\\c 3\n\\p\n{}", many(|i| format!("\\v {i} Verse number {i}\n")));
        for (n, s) in [("z.xml", &z), ("os.xml", &os), ("full.xml", &full), ("o1.xml", &o1), ("o2.xml", &o2), ("u.usfm", &u)] {
            let b = bible(&[file(d.path(), n, s)]).unwrap_or_else(|e| panic!("{n}: {e}"));
            assert_eq!(b.verses.len(), 25, "{n}");
            let v = &b.verses[15];
            assert_eq!((v.book, v.chapter, v.verse, v.text.as_str()), (43, 3, 16, "Verse number 16"), "{n}");
        }
        assert!(bible(&[file(d.path(), "bad.xml", "<html/>")]).is_err());
        assert!(bible(&[file(d.path(), "bad.zip", "nope")]).is_err());

        // Imported text sits beside the built-in one, is searchable, and can be replaced and removed.
        let base = d.path().join("base.db");
        drop(Bible::create(&base).unwrap());
        let mut lib = Bible::open(&base).unwrap().with_imports(&d.path().join("own.db")).unwrap();
        let b = bible(&[file(d.path(), "z.xml", &z)]).unwrap();
        assert_eq!((b.version.code.as_str(), b.version.language.as_str()), ("TZB", "Hausa"));
        for _ in 0..2 { assert_eq!(lib.import(&b.version, &b.verses).unwrap(), 25); }
        assert_eq!(lib.search("TZB", "number 16", 5).unwrap().len(), 1);
        lib.remove("TZB").unwrap();
        assert!(lib.versions().unwrap().is_empty() && lib.search("TZB", "number", 5).unwrap().is_empty());
    }

    #[test]
    fn reads_every_song_format() {
        let ol = "<?xml version='1.0'?><song xmlns=\"http://openlyrics.info/namespace/2009/song\"><properties><titles><title>Gwaji</title></titles><songbooks><songbook name=\"Test book\" entry=\"48\"/></songbooks></properties><lyrics><verse name=\"v1\"><lines>First line<br/>second <chord name=\"D\"/>line</lines></verse><verse name=\"c\"><lines>Sing</lines></verse></lyrics></song>";
        let s = song(Path::new("a.xml"), "a", ol).unwrap();
        assert_eq!((s.title.as_str(), s.number.as_deref(), s.lyrics.as_str()), ("Gwaji", Some("48"), "[Verse 1]\nFirst line\nsecond line\n\n[Chorus]\nSing"));
        let cp = "{title: Test}\n{artist: Me}\n[G]First [C]line\n[G] [D]\nsecond line\n\n{soc}\nSi[G]ng it\n{eoc}\n\nLast";
        let s = song(Path::new("a.cho"), "a", cp).unwrap();
        assert_eq!((s.title.as_str(), s.author.as_deref()), ("Test", Some("Me")));
        assert_eq!(s.lyrics, "First line\nsecond line\n\n[Chorus]\nSing it\n\nLast");
        let s = song(Path::new("a.txt"), "a", "My Title\n\nline one\nline two").unwrap();
        assert_eq!((s.title.as_str(), s.lyrics.as_str()), ("My Title", "line one\nline two"));
    }

    #[test]
    fn reads_a_spreadsheet_by_column_name_filtering_by_genre_and_skipping_blank_rows() {
        let d = tempfile::tempdir().unwrap();
        // Columns in a different order than Lectern uses them, with extras it ignores (Album,
        // Year, subgenre...), the same shape as a real exported dataset.
        let csv = "S/N,Title,Genre,Artist,Album,Year,Lyrics,Language,subgenre,Source,Time,Region,Group,tokens,clean_text\n\
            1,Amazing Day,gospel,Jane Doe,Album A,2020,\"KORUS\n) Yesu mai ceto, ya zo duniya\",Hausa,Praise,Src,180,West,A,50,x\n\
            2,Dance Hit,Afrobeat,John Smith,Album B,2021,Dance all night long,English,Party,Src,200,East,B,40,x\n\
            3,No Words,Gospel,Someone,Album C,2019,,English,,,,,,0,x\n";
        let p = file(d.path(), "songs.csv", csv);
        let (songs, skipped) = sheet(&p, "Gospel").unwrap();
        assert_eq!(songs.len(), 1, "only the Gospel row with real lyrics");
        assert_eq!(skipped, 2, "Afrobeat, and the Gospel row with no lyrics");
        let s = &songs[0];
        assert_eq!((s.title.as_str(), s.author.as_deref(), s.language.as_str()), ("Amazing Day", Some("Jane Doe"), "Hausa"));
        // Tidied the same way a plain-text import is: KORUS becomes [Chorus], the stray ")" is gone.
        assert_eq!(s.lyrics, "[Chorus]\nYesu mai ceto, ya zo duniya");

        let (all, skipped) = sheet(&p, "").unwrap();
        assert_eq!((all.len(), skipped), (2, 1), "blank genre keeps every row with a title and lyrics");
    }
}
