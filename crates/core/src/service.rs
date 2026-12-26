//! Orders of service: one per day, plus templates to start from.

use crate::songs::{Song, Songs};
use crate::store::{load, save};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// What happens at one point in the service.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum What {
    Scripture { query: String },
    Song { song: i64, title: String, number: Option<String> },
    Image { title: String, path: String, credit: Option<String> },
    /// A PowerPoint, PDF or Keynote deck, exported as one picture per slide beforehand.
    Slides { title: String, paths: Vec<String> },
    Text { title: String, body: String },
    /// "Opening", "Offering": groups what follows
    Heading { title: String },
    /// Something with nothing to show, such as a prayer. `slot` is what belongs here
    /// ("song" or "scripture") when a template leaves it open.
    Part { title: String, #[serde(default)] slot: Option<String> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: u64,
    #[serde(flatten)]
    pub what: What,
    /// "Opening hymn", "First reading"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leader: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes: Option<u32>,
    /// For the operator only. Never shown, never printed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Service {
    pub id: String,
    pub title: String,
    /// 2026-12-27
    pub date: Option<String>,
    /// 09:00
    pub start: Option<String>,
    pub template: bool,
    pub items: Vec<Item>,
    pub next_id: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Summary { pub id: String, pub title: String, pub date: Option<String>, pub template: bool, pub items: usize }

impl Service {
    pub fn push(&mut self, what: What) -> &mut Item {
        self.next_id += 1;
        self.items.push(Item { id: self.next_id, what, label: None, leader: None, minutes: None, note: None });
        self.items.last_mut().expect("just added")
    }

    /// Minutes after midnight at which each item starts, when the service has a start time.
    pub fn times(&self) -> Vec<Option<u32>> {
        let Some(mut at) = self.start.as_deref().and_then(minutes_of) else { return vec![None; self.items.len()] };
        self.items.iter().map(|i| { let t = at; at += i.minutes.unwrap_or(0).min(600); Some(t % 1440) }).collect()
    }
}

fn minutes_of(t: &str) -> Option<u32> {
    let (h, m) = t.split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

pub fn clock(m: u32) -> String { format!("{}:{:02} {}", (m / 60 + 11) % 12 + 1, m % 60, if m / 60 < 12 { "am" } else { "pm" }) }

/// Every saved service, one file each, so a damaged one never takes the others with it.
pub struct Library { dir: PathBuf }

impl Library {
    /// `old` is the single service.json that earlier versions kept.
    pub fn open(dir: &Path, old: &Path) -> Result<Self> {
        let fresh = !dir.exists();
        fs::create_dir_all(dir)?;
        let l = Self { dir: dir.to_path_buf() };
        if fresh {
            for t in templates() { l.save(&t)?; }
            let mut s: Service = load(old);
            if !s.items.is_empty() {
                s.id = l.new_id();
                l.save(&s)?;
                l.set_current(&s.id)?;
            }
            // Kept, not deleted, in case someone goes back to the earlier version.
        }
        Ok(l)
    }

    fn file(&self, id: &str) -> Result<PathBuf> {
        // Ids become file names, so nothing but our own kind of id is accepted.
        if id.is_empty() || id.len() > 40 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') { return Err(Error::User("That service can’t be opened.".into())); }
        Ok(self.dir.join(format!("{id}.json")))
    }

    pub fn new_id(&self) -> String {
        let mut n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        while self.dir.join(format!("s{n}.json")).exists() { n += 1; }
        format!("s{n}")
    }

    pub fn save(&self, s: &Service) -> Result<()> { save(&self.file(&s.id)?, s) }

    pub fn get(&self, id: &str) -> Result<Service> {
        let p = self.file(id)?;
        if !p.exists() { return Err(Error::User("That service was deleted.".into())); }
        let mut s: Service = load(&p);
        if s.id.is_empty() { return Err(Error::User("That service file is damaged. It has been set aside.".into())); }
        s.id = id.into();
        Ok(s)
    }

    /// Newest day first, templates last.
    pub fn list(&self) -> Result<Vec<Summary>> {
        let mut v: Vec<Summary> = fs::read_dir(&self.dir)?.flatten().filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            let s = self.get(n.strip_suffix(".json").filter(|n| *n != "current")?).ok()?;
            Some(Summary { id: s.id, title: s.title, date: s.date, template: s.template, items: s.items.iter().filter(|i| !matches!(i.what, What::Heading { .. })).count() })
        }).collect();
        v.sort_by(|a, b| a.template.cmp(&b.template).then(b.date.cmp(&a.date)).then(a.title.cmp(&b.title)).then(a.id.cmp(&b.id)));
        Ok(v)
    }

    /// Deleted services are moved aside, not destroyed.
    pub fn delete(&self, id: &str) -> Result<()> {
        let from = self.file(id)?;
        let bin = self.dir.join("deleted");
        fs::create_dir_all(&bin)?;
        if from.exists() { fs::rename(&from, bin.join(format!("{id}.json")))?; }
        Ok(())
    }
    pub fn restore(&self, id: &str) -> Result<()> {
        let to = self.file(id)?;
        fs::rename(self.dir.join("deleted").join(format!("{id}.json")), to).map_err(|_| Error::User("That service can’t be brought back.".into()))
    }

    /// A new service from another one, or from a template.
    pub fn copy(&self, from: &str, title: &str, date: Option<String>, template: bool) -> Result<Service> {
        let mut s = self.get(from)?;
        s.id = self.new_id();
        s.title = title.trim().into();
        s.date = date.filter(|_| !template);
        s.template = template;
        self.save(&s)?;
        Ok(s)
    }

    pub fn current(&self) -> Option<Service> {
        let id: String = load(&self.dir.join("current.json"));
        self.get(&id).ok()
    }
    pub fn set_current(&self, id: &str) -> Result<()> { save(&self.dir.join("current.json"), &id) }
}

pub fn templates() -> Vec<Service> {
    let make = |id: &str, title: &str, start: &str, rows: &[(&str, &str, u32)]| {
        let mut s = Service { id: id.into(), title: title.into(), start: Some(start.into()), template: true, ..Default::default() };
        for (kind, t, m) in rows {
            let title = t.to_string();
            let i = s.push(match *kind { "h" => What::Heading { title }, "song" | "scripture" => What::Part { title, slot: Some(kind.to_string()) }, _ => What::Part { title, slot: None } });
            i.minutes = (*m > 0).then_some(*m);
        }
        s
    };
    vec![
        make("template-sunday", "Sunday service", "09:00", &[("h", "Opening", 0), ("", "Call to worship", 3), ("song", "Opening hymn", 5), ("", "Opening prayer", 5), ("h", "Worship", 0), ("", "Praise and worship", 20), ("scripture", "Bible reading", 5), ("song", "Choir", 7), ("", "Notices", 10),
            ("", "Offering", 10), ("h", "The Word", 0), ("song", "Hymn before the sermon", 5), ("scripture", "Sermon text", 3), ("", "Sermon", 40), ("song", "Hymn of response", 5), ("h", "Closing", 0), ("", "Closing prayer", 3), ("", "Benediction", 2)]),
        make("template-youth", "Youth service", "16:00", &[("", "Opening prayer", 5), ("", "Praise and worship", 20), ("scripture", "Bible reading", 5), ("", "Drama or special number", 10), ("", "Message", 30), ("", "Notices", 5), ("", "Closing prayer", 5)]),
        make("template-bible-study", "Bible study", "18:00", &[("song", "Opening hymn", 5), ("", "Opening prayer", 5), ("scripture", "Passage", 5), ("", "Discussion", 40), ("", "Prayer", 10)]),
    ]
}

// ---- One file to carry to another computer ----

const SHARE_FORMAT: u32 = 1;
const MAX_PART: u64 = 60_000_000;

#[derive(Serialize, Deserialize)]
struct Shared { format: u32, service: Service, songs: Vec<Song>, pictures: HashMap<String, String> }

pub fn write_share(to: &Path, s: &Service, songs: &Songs) -> Result<()> {
    let z = |_: zip::result::ZipError| Error::User("The file couldn’t be written. Check there is space, and try again.".into());
    let mut shared = Shared { format: SHARE_FORMAT, service: s.clone(), songs: vec![], pictures: HashMap::new() };
    let mut files = vec![];
    for i in &s.items {
        match &i.what {
            What::Song { song, .. } => if !shared.songs.iter().any(|x| x.id == *song) { if let Some(x) = songs.get(*song)? { shared.songs.push(x); } },
            What::Image { path, .. } => if !shared.pictures.contains_key(path) {
                let p = Path::new(path);
                let n = format!("pictures/{}.{}", files.len(), p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default());
                // A missing picture shouldn't stop the rest from being shared.
                if let Ok(b) = fs::read(p) { shared.pictures.insert(path.clone(), n.clone()); files.push((n, b)); }
            },
            What::Slides { paths, .. } => for path in paths {
                if shared.pictures.contains_key(path) { continue; }
                let p = Path::new(path);
                let n = format!("pictures/{}.{}", files.len(), p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default());
                if let Ok(b) = fs::read(p) { shared.pictures.insert(path.clone(), n.clone()); files.push((n, b)); }
            },
            _ => {}
        }
    }
    let tmp = to.with_extension("part");
    let mut w = zip::ZipWriter::new(fs::File::create(&tmp)?);
    let o = zip::write::SimpleFileOptions::default();
    w.start_file("service.json", o).map_err(z)?;
    w.write_all(&serde_json::to_vec_pretty(&shared)?)?;
    for (n, b) in files { w.start_file(n, o).map_err(z)?; w.write_all(&b)?; }
    w.finish().map_err(z)?.sync_all()?;
    fs::rename(&tmp, to)?;
    Ok(())
}

/// Brings a shared service in. Songs already here are reused; new ones are added.
/// `picture` stores one picture and answers where it went.
pub fn read_share(from: &Path, id: String, songs: &Songs, mut picture: impl FnMut(&str, &[u8]) -> Result<String>) -> Result<Service> {
    let bad = || Error::User("This isn’t a Lectern service file, or it is damaged.".into());
    let mut z = zip::ZipArchive::new(fs::File::open(from)?).map_err(|_| bad())?;
    let mut part = |name: &str| -> Result<Vec<u8>> {
        let mut b = Vec::new();
        z.by_name(name).map_err(|_| bad())?.take(MAX_PART + 1).read_to_end(&mut b)?;
        if b.len() as u64 > MAX_PART { return Err(bad()); }
        Ok(b)
    };
    let shared: Shared = serde_json::from_slice(&part("service.json")?).map_err(|_| bad())?;
    if shared.format > SHARE_FORMAT { return Err(Error::User("This file was made by a newer Lectern. Update Lectern, then open it again.".into())); }
    let mut song_ids = HashMap::new();
    for mut s in shared.songs {
        let old = s.id;
        let here = songs.search(&s.title, 50)?.into_iter().find(|x| x.title == s.title && x.lyrics.trim() == s.lyrics.trim());
        song_ids.insert(old, match here { Some(x) => x.id, None => { s.id = 0; songs.save(&s)? } });
    }
    let mut paths = HashMap::new();
    for (old, name) in shared.pictures {
        let ext = Path::new(&name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !["png", "jpg", "jpeg", "webp", "gif", "svg"].contains(&ext.as_str()) { continue; }
        if let Ok(b) = part(&name) { paths.insert(old, picture(&ext, &b)?); }
    }
    let mut s = shared.service;
    s.id = id;
    s.items.retain_mut(|i| match &mut i.what {
        What::Song { song, title, .. } => match song_ids.get(song) {
            Some(n) => { *song = *n; true }
            // The words were never in the file. Keep the place so nobody loses the hymn from the plan.
            None => { i.what = What::Part { title: std::mem::take(title), slot: Some("song".into()) }; true }
        },
        What::Image { path, .. } => match paths.get(path) { Some(p) => { *path = p.clone(); true } None => false },
        // Slides that didn't come through still leave the rest of the deck usable.
        What::Slides { paths: ps, .. } => { ps.retain_mut(|p| match paths.get(p) { Some(n) => { *p = n.clone(); true } None => false }); !ps.is_empty() }
        _ => true,
    });
    Ok(s)
}

// ---- On paper ----

fn esc(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }

/// A page to print or save as PDF. Operator notes are left out.
pub fn printable(s: &Service, day: &str) -> String {
    let times = s.times();
    let mut rows = String::new();
    for (i, t) in s.items.iter().zip(times) {
        let (main, small) = match &i.what {
            What::Heading { title } => { rows.push_str(&format!("<tr class=h><td colspan=3>{}</td></tr>", esc(title))); continue; }
            What::Song { title, number, .. } => (number.as_ref().map_or(title.clone(), |n| format!("{n}. {title}")), "Hymn"),
            What::Scripture { query } => (query.clone(), "Reading"),
            What::Part { title, .. } | What::Text { title, .. } | What::Image { title, .. } | What::Slides { title, .. } => (title.clone(), ""),
        };
        let label = i.label.as_deref().unwrap_or(small);
        rows.push_str(&format!("<tr><td class=t>{}</td><td>{}{}</td><td class=w>{}</td></tr>", t.map(clock).unwrap_or_default(),
            if label.is_empty() || label == main { String::new() } else { format!("<small>{}</small>", esc(label)) }, esc(&main), esc(i.leader.as_deref().unwrap_or(""))));
    }
    format!("<!doctype html><html lang=en><meta charset=utf-8><title>{0}</title><style>@page{{margin:13mm 18mm}}body{{font:12pt/1.45 'Gentium Book Plus',Georgia,serif;color:#000;max-width:170mm;margin:0 auto}}h1{{font-size:22pt;margin:0}}p{{margin:1mm 0 3mm}}table{{width:100%;border-collapse:collapse}}td{{padding:1.5mm 0;vertical-align:bottom;border-bottom:.3mm solid #ccc}}tr{{break-inside:avoid}}.h td{{font-weight:bold;font-size:14pt;padding-top:5mm;border-bottom:.5mm solid #000;break-after:avoid}}.t{{width:24mm;white-space:nowrap}}.w{{text-align:right;padding-left:6mm}}small{{display:block;font-size:10pt;color:#444}}@media print{{button{{display:none}}}}</style><button onclick=print()>Print or save as PDF</button><h1>{0}</h1><p>{1}</p><table>{2}</table></html>",
        esc(&s.title), esc(day), rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> (tempfile::TempDir, Library, Songs) {
        let d = tempfile::tempdir().unwrap();
        let l = Library::open(&d.path().join("services"), &d.path().join("service.json")).unwrap();
        let s = Songs::open(&d.path().join("songs.db")).unwrap();
        (d, l, s)
    }

    #[test]
    fn plan_a_sunday_from_a_template_and_come_back_to_it() {
        let (_d, l, _s) = world();
        assert_eq!(l.list().unwrap().iter().filter(|s| s.template).count(), 3);
        let mut a = l.copy("template-sunday", "Harvest", Some("2027-01-03".into()), false).unwrap();
        a.items[2].what = What::Song { song: 1, title: "Amazing Grace".into(), number: None };
        a.items[2].label = Some("Opening hymn".into());
        l.save(&a).unwrap();
        l.set_current(&a.id).unwrap();
        l.copy("template-youth", "Youth", Some("2027-01-10".into()), false).unwrap();
        assert_eq!(l.current().unwrap(), a);
        let list = l.list().unwrap();
        assert_eq!(list.iter().map(|s| s.title.as_str()).take(2).collect::<Vec<_>>(), ["Youth", "Harvest"]);
        // The template itself is untouched.
        assert!(matches!(l.get("template-sunday").unwrap().items[2].what, What::Part { .. }));
        l.delete(&a.id).unwrap();
        assert!(l.get(&a.id).is_err());
        l.restore(&a.id).unwrap();
        assert_eq!(l.get(&a.id).unwrap(), a);
    }

    #[test]
    fn the_earlier_versions_service_is_kept() {
        let d = tempfile::tempdir().unwrap();
        let old = d.path().join("service.json");
        fs::write(&old, r#"{"title":"Old","next_id":2,"items":[{"kind":"song","id":1,"song":3,"title":"Holy","number":null},{"kind":"scripture","id":2,"query":"John 3:16"}]}"#).unwrap();
        let l = Library::open(&d.path().join("services"), &old).unwrap();
        let c = l.current().unwrap();
        assert_eq!((c.title.as_str(), c.items.len(), c.next_id), ("Old", 2, 2));
        assert!(old.exists());
    }

    #[test]
    fn odd_ids_never_leave_the_folder() {
        let (_d, l, _s) = world();
        for id in ["../songs", "", "a/b", "..", "current.json", "C:\\x"] { assert!(l.get(id).is_err() && l.delete(id).is_err(), "{id}"); }
    }

    #[test]
    fn a_damaged_service_leaves_the_rest_alone() {
        let (d, l, _s) = world();
        fs::write(d.path().join("services/s1.json"), "{oops").unwrap();
        assert_eq!(l.list().unwrap().len(), 3);
    }

    #[test]
    fn times_add_up() {
        let s = &templates()[0];
        let t = s.times();
        assert_eq!((t[1].map(clock), t[2].map(clock)), (Some("9:00 am".into()), Some("9:03 am".into())));
        assert_eq!((clock(0), clock(720), clock(815)), ("12:00 am".into(), "12:00 pm".into(), "1:35 pm".into()));
        assert_eq!(Service { start: Some("25:00".into()), ..s.clone() }.times()[1], None);
    }

    #[test]
    fn carried_to_another_computer() {
        let (d, l, songs) = world();
        let pic = d.path().join("choir.png");
        fs::write(&pic, b"picture").unwrap();
        let mine = songs.save(&Song { title: "Waƙar mu".into(), language: "Hausa".into(), lyrics: "Ƙauna".into(), ..Default::default() }).unwrap();
        let grace = songs.search("Amazing Grace", 1).unwrap()[0].id;
        let mut s = Service { id: l.new_id(), title: "Sunday".into(), date: Some("2026-12-27".into()), ..Default::default() };
        s.push(What::Song { song: grace, title: "Amazing Grace".into(), number: None }).leader = Some("Choir".into());
        s.push(What::Song { song: mine, title: "Waƙar mu".into(), number: None });
        s.push(What::Image { title: "Choir".into(), path: pic.to_string_lossy().into(), credit: None });
        s.push(What::Song { song: 9999, title: "Lost words".into(), number: None });
        s.push(What::Scripture { query: "Psalms 23:1-6".into() });
        let f = d.path().join("Sunday.lectern");
        write_share(&f, &s, &songs).unwrap();

        let (d2, l2, songs2) = world();
        songs2.save(&Song { title: "Only here".into(), lyrics: "x".into(), ..Default::default() }).unwrap();
        let store = |ext: &str, b: &[u8]| { let p = d2.path().join(format!("got.{ext}")); fs::write(&p, b)?; Ok(p.to_string_lossy().into_owned()) };
        let got = read_share(&f, l2.new_id(), &songs2, store).unwrap();
        l2.save(&got).unwrap();
        assert_eq!(songs2.search("", 50).unwrap().len(), 6, "one new song added, the one both had is reused");
        let What::Song { song, .. } = got.items[1].what else { panic!() };
        assert_eq!(songs2.get(song).unwrap().unwrap().lyrics, "Ƙauna");
        assert_eq!(got.items[0].leader.as_deref(), Some("Choir"));
        let What::Image { path, .. } = &got.items[2].what else { panic!() };
        assert_eq!(fs::read(path).unwrap(), b"picture");
        assert!(matches!(&got.items[3].what, What::Part { title, slot: Some(_) } if title == "Lost words"));
        // Opening the same file twice doesn't pile up songs.
        read_share(&f, l2.new_id(), &songs2, |_, _| Ok("x".into())).unwrap();
        assert_eq!(songs2.search("", 50).unwrap().len(), 6);
        fs::write(&f, "not a zip").unwrap();
        assert!(read_share(&f, l2.new_id(), &songs2, |_, _| Ok(String::new())).is_err());
    }

    #[test]
    fn slides_survive_a_share_and_a_missing_one_leaves_the_rest() {
        let (d, l, songs) = world();
        let one = d.path().join("one.png"); fs::write(&one, b"one").unwrap();
        let two = d.path().join("two.png"); fs::write(&two, b"two").unwrap();
        let mut s = Service { id: l.new_id(), title: "Sermon slides".into(), ..Default::default() };
        s.push(What::Slides { title: "Sermon".into(), paths: vec![one.to_string_lossy().into(), two.to_string_lossy().into()] });
        let f = d.path().join("Slides.lectern");
        write_share(&f, &s, &songs).unwrap();

        let (d2, l2, songs2) = world();
        let mut n = 0;
        let store = |ext: &str, b: &[u8]| { n += 1; let p = d2.path().join(format!("got{n}.{ext}")); fs::write(&p, b)?; Ok(p.to_string_lossy().into_owned()) };
        let got = read_share(&f, l2.new_id(), &songs2, store).unwrap();
        let What::Slides { paths, .. } = &got.items[0].what else { panic!() };
        assert_eq!(paths.len(), 2);
        assert_eq!(fs::read(&paths[0]).unwrap(), b"one");
        assert_eq!(fs::read(&paths[1]).unwrap(), b"two");

        // If every picture in a slide show goes missing, the item itself is dropped.
        fs::remove_file(&one).unwrap();
        fs::remove_file(&two).unwrap();
        let f2 = d.path().join("Gone.lectern");
        write_share(&f2, &s, &songs).unwrap();
        let got2 = read_share(&f2, l2.new_id(), &songs2, |_, _| Ok(String::new())).unwrap();
        assert!(got2.items.is_empty());
    }

    #[test]
    fn paper_copy_is_safe_and_leaves_notes_out() {
        let mut s = Service { title: "A <b> & c".into(), start: Some("09:00".into()), ..Default::default() };
        let i = s.push(What::Song { song: 1, title: "Hymn <x>".into(), number: Some("48".into()) });
        i.note = Some("secret note".into());
        i.leader = Some("Mary".into());
        let h = printable(&s, "Sunday");
        assert!(h.contains("48. Hymn &lt;x&gt;") && h.contains("Mary") && h.contains("9:00 am") && !h.contains("secret") && !h.contains("<b>"));
    }
}
