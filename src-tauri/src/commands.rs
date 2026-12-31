use crate::{lock, outputs, App};
use lectern_core::{
    bible::{Bible, Verse, Version},
    books::{Book, BOOKS},
    formats,
    live::{Cue, Deck, Kind, Live, Screen, Slide},
    reference::{parse_typed, Reference},
    service::{printable, read_share, write_share, Service, Summary},
    songs::{slides, tidy, Song},
    store::{self, Settings},
    theme::Theme,
    Error,
};
use serde::{Serialize, Serializer};
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, State};

pub struct Fail(pub String);
impl Serialize for Fail { fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { s.serialize_str(&self.0) } }
impl<E: std::fmt::Display> From<E> for Fail { fn from(e: E) -> Self { Fail(e.to_string()) } }
pub type Out<T> = Result<T, Fail>;
type S<'a> = State<'a, Arc<App>>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Boot { versions: Vec<Version>, books: &'static [Book], settings: Settings, themes: Vec<Theme>, service: Service, live: Live, outputs: outputs::Status, speech_ready: bool, hausa_ready: bool }

#[tauri::command]
pub fn boot(app: AppHandle, s: S) -> Out<Boot> {
    let settings = lock(&s.settings).clone();
    Ok(Boot {
        versions: lock(&s.bible).versions()?, books: &BOOKS, themes: settings.themes(), settings,
        service: lock(&s.service).clone(), live: lock(&s.live).clone(), outputs: outputs::status(&app), speech_ready: crate::listener::model(&app, false).is_some(), hausa_ready: crate::listener::model(&app, true).is_some(),
    })
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Found { Reference { reference: Reference, label: String, verses: Vec<Verse>, missing: bool }, Words { hits: Vec<Hit> } }
#[derive(Serialize)]
pub struct Hit { label: String, #[serde(flatten)] verse: Verse }

/// One box for everything: "jn 3 16" is a place, "god so loved" is a word search.
#[tauri::command]
pub fn find(s: S, version: String, text: String) -> Out<Found> {
    let b = lock(&s.bible);
    let hausa = b.is_hausa(&version);
    if let Some(r) = parse_typed(&text) {
        let verses = b.chapter(&version, r.book, r.chapter)?;
        let missing = r.verse.is_some_and(|v| !verses.iter().any(|x| x.verse == v)) || verses.is_empty();
        return Ok(Found::Reference { label: r.label(hausa), reference: r, verses, missing });
    }
    let hits = b.search(&version, &text, 40)?.into_iter().map(|v| Hit { label: Reference { book: v.book, chapter: v.chapter, verse: Some(v.verse), verse_end: None }.label(hausa), verse: v }).collect();
    Ok(Found::Words { hits })
}

#[tauri::command]
pub fn chapter(s: S, version: String, book: u8, chapter: u16) -> Out<Vec<Verse>> { Ok(lock(&s.bible).chapter(&version, book, chapter)?) }

/// The whole chapter becomes the deck, so "next verse" is always instant.
pub fn scripture_deck(b: &Bible, set: &Settings, version: &str, r: &Reference) -> Result<Deck, Error> {
    let verses = b.chapter(version, r.book, r.chapter)?;
    let want = r.verse.unwrap_or(1);
    let index = verses.iter().position(|v| v.verse == want).ok_or_else(|| Error::User(format!("{} isn’t in the {version} text on this computer.", r.label(false))))?;
    let hausa = b.is_hausa(version);
    let second = set.second_version.as_deref().filter(|v| set.bilingual && *v != version);
    let other = second.map(|v| b.chapter(v, r.book, r.chapter)).transpose()?.unwrap_or_default();
    let second_hausa = second.is_some_and(|v| b.is_hausa(v));
    let at = |v: u16, h: bool, code: &str| format!("{} ({code})", Reference { book: r.book, chapter: r.chapter, verse: Some(v), verse_end: None }.label(h));
    let slides = verses.iter().map(|v| {
        let o = other.iter().find(|x| x.verse == v.verse);
        Slide { body: v.text.clone(), label: at(v.verse, hausa, version), body2: o.map(|x| x.text.clone()), label2: o.and(second).map(|c| at(v.verse, second_hausa, c)), image: None }
    }).collect();
    Ok(Deck { kind: Kind::Scripture, title: Reference { verse: None, ..r.clone() }.label(hausa), slides, index,
        source: json!({"book": r.book, "chapter": r.chapter, "version": version}) })
}

fn put(app: &AppHandle, s: &App, deck: Deck, live: bool) {
    { let mut l = lock(&s.live); if live { l.put_live(deck) } else { l.set_preview(deck) } }
    if live { outputs::hide_web(app); s.publish(app) } else { let _ = tauri::Emitter::emit_to(app, "operator", "state", lock(&s.live).clone()); }
}

pub fn show_reference(app: &AppHandle, s: &App, version: Option<&str>, r: &Reference, live: bool) -> Result<(), Error> {
    let set = lock(&s.settings).clone();
    let version = version.unwrap_or(&set.version);
    let b = lock(&s.bible);
    let deck = scripture_deck(&b, &set, version, r)?;
    let label = r.label(b.is_hausa(version));
    drop(b);
    lock(&s.live).note_recent(Cue { reference: r.clone(), label });
    put(app, s, deck, live);
    Ok(())
}

#[tauri::command]
pub fn show_scripture(app: AppHandle, s: S, version: String, reference: Reference, live: bool) -> Out<()> { Ok(show_reference(&app, &s, Some(&version), &reference, live)?) }

/// A credit-only message, worded so the operator knows exactly where to go to fix it.
fn uncredited(title: &str) -> Fail { Fail(format!("“{title}” needs an author or a copyright note before it can go live. Add one under New song.")) }

#[tauri::command]
pub fn show_song(app: AppHandle, s: S, id: i64, live: bool) -> Out<()> {
    let song = lock(&s.songs).get(id)?.ok_or("That song was deleted.")?;
    let sl = slides(&song.lyrics, 4);
    if sl.is_empty() { return Err(Fail("This song has no words yet. Open it and add them.".into())); }
    if live && lock(&s.settings).require_song_credit && !song.is_credited() { return Err(uncredited(&song.title)); }
    put(&app, &s, Deck { kind: Kind::Song, title: song.title, slides: sl, index: 0, source: json!({"song": id}) }, live);
    Ok(())
}

#[tauri::command]
pub fn show_image(app: AppHandle, s: S, path: String, title: String, credit: Option<String>, live: bool) -> Out<()> {
    let slide = Slide { image: Some(path.clone()), label: credit.unwrap_or_default(), ..Default::default() };
    put(&app, &s, Deck { kind: Kind::Image, title, slides: vec![slide], index: 0, source: json!({"image": path}) }, live);
    Ok(())
}

/// A PowerPoint, PDF or Keynote deck, already exported as one picture per slide. Steps through
/// with the same arrows and keys as any other slide deck.
#[tauri::command]
pub fn show_slides(app: AppHandle, s: S, paths: Vec<String>, title: String, live: bool) -> Out<()> {
    if paths.is_empty() { return Err(Fail("No pictures were chosen.".into())); }
    let slides = paths.iter().map(|p| Slide { image: Some(p.clone()), ..Default::default() }).collect();
    put(&app, &s, Deck { kind: Kind::Image, title, slides, index: 0, source: json!({"slides": paths}) }, live);
    Ok(())
}

/// Notices never take over the screen: shown live, they become a banner over whatever is already there.
#[tauri::command]
pub fn show_text(app: AppHandle, s: S, title: String, body: String, live: bool) -> Out<()> {
    let sl: Vec<Slide> = body.replace("\r\n", "\n").split("\n\n").map(str::trim).filter(|b| !b.is_empty()).map(|b| Slide { body: b.into(), label: title.clone(), ..Default::default() }).collect();
    if sl.is_empty() { return Err(Fail("Write something to show first.".into())); }
    if live {
        let text = sl.iter().map(|s| s.body.as_str()).collect::<Vec<_>>().join("   ·   ");
        lock(&s.live).set_notice(Some(text));
        s.publish(&app);
    } else {
        put(&app, &s, Deck { kind: Kind::Text, title: title.clone(), slides: sl, index: 0, source: json!({"text": title}) }, false);
    }
    Ok(())
}
#[tauri::command]
pub fn notice_hide(app: AppHandle, s: S) { lock(&s.live).set_notice(None); s.publish(&app); }

/// The operator's direct way to show or update the notice bar — never a slide, never touches
/// `live`/`preview`. `seconds`, if given, hides it again on its own unless a newer notice replaces
/// it first (the token guards against that race).
#[tauri::command]
pub fn notice_show(app: AppHandle, s: S, text: String, seconds: Option<u64>) -> Out<()> {
    let text = text.trim();
    if text.is_empty() { return Err(Fail("Write something to show first.".into())); }
    let token = lock(&s.live).set_notice(Some(text.to_string()));
    s.publish(&app);
    if let Some(secs) = seconds.filter(|s| *s > 0) {
        let (a, st) = (app.clone(), s.inner().clone());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(secs));
            if lock(&st.live).clear_notice_if(token) { st.publish(&a); }
        });
    }
    Ok(())
}

/// `seconds` counts down from now; the output page does the ticking itself from `ends`, same as its own clock.
#[tauri::command]
pub fn timer_start(app: AppHandle, s: S, seconds: i64, label: String) -> Out<()> {
    if seconds <= 0 { return Err(Fail("Pick a time in the future first.".into())); }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    lock(&s.live).set_timer(now + seconds, if label.trim().is_empty() { "Starting in".into() } else { label });
    s.publish(&app);
    Ok(())
}
#[tauri::command]
pub fn timer_hide(app: AppHandle, s: S) { lock(&s.live).clear_timer(); s.publish(&app); }

/// Lined up to read next, in order; doesn't touch `preview` or `live` until it's used.
#[tauri::command]
pub fn queue_add(app: AppHandle, s: S, reference: Reference) {
    let set = lock(&s.settings).clone();
    let label = reference.label(lock(&s.bible).is_hausa(&set.version));
    lock(&s.live).queue_add(Cue { reference, label });
    s.publish(&app);
}
#[tauri::command]
pub fn queue_remove(app: AppHandle, s: S, index: usize) { lock(&s.live).queue_remove(index); s.publish(&app); }
/// Takes the item at `index` out of the queue and puts it under Ready, same as finding it again.
#[tauri::command]
pub fn queue_use(app: AppHandle, s: S, index: usize) -> Out<()> {
    let cue = lock(&s.live).queue_remove(index).ok_or_else(|| Fail("That item isn't in the queue any more.".into()))?;
    show_reference(&app, &s, None, &cue.reference, false)?;
    Ok(())
}

#[tauri::command]
pub fn preview_go(app: AppHandle, s: S, index: usize) { lock(&s.live).preview_go(index); s.publish(&app); }
#[tauri::command]
pub fn take(app: AppHandle, s: S) -> Out<()> {
    let preview = lock(&s.live).preview.clone();
    if let Some(d) = preview.filter(|d| d.kind == Kind::Song) {
        if lock(&s.settings).require_song_credit {
            if let Some(id) = d.source.get("song").and_then(|v| v.as_i64()) {
                let song = lock(&s.songs).get(id)?.ok_or("That song was deleted.")?;
                if !song.is_credited() { return Err(uncredited(&song.title)); }
            }
        }
    }
    lock(&s.live).take();
    outputs::hide_web(&app);
    s.publish(&app);
    Ok(())
}
#[tauri::command]
pub fn step(app: AppHandle, s: S, by: i32) { move_live(&app, &s, by); }
#[tauri::command]
pub fn go(app: AppHandle, s: S, index: usize) { lock(&s.live).go(index); s.publish(&app); }
#[tauri::command]
pub fn screen(app: AppHandle, s: S, mode: Screen) { lock(&s.live).toggle_screen(mode); s.publish(&app); }

/// Next or previous slide. Past the last verse it carries on into the next chapter.
pub fn move_live(app: &AppHandle, s: &App, by: i32) {
    let moved = lock(&s.live).step(by);
    if !moved {
        let src = lock(&s.live).live.as_ref().filter(|d| d.kind == Kind::Scripture).map(|d| d.source.clone());
        if let Some(src) = src {
            let (book, chapter) = (src["book"].as_u64().unwrap_or(0) as u8, src["chapter"].as_i64().unwrap_or(0) + by.signum() as i64);
            let version = src["version"].as_str().unwrap_or("KJV").to_string();
            let max = lectern_core::books::book(book).map(|b| b.chapters as i64).unwrap_or(0);
            if (1..=max).contains(&chapter) {
                let last = lock(&s.bible).chapter(&version, book, chapter as u16).ok().and_then(|v| v.last().map(|v| v.verse));
                let verse = if by < 0 { last } else { Some(1) };
                let _ = show_reference(app, s, Some(&version), &Reference { book, chapter: chapter as u16, verse, verse_end: None }, true);
            }
        }
        return;
    }
    s.publish(app);
}

/// Same verse, another translation, without losing the place.
pub fn change_version(app: &AppHandle, s: &App, code: &str) -> Result<(), Error> {
    let set = { let mut x = lock(&s.settings); x.version = code.into(); x.clone() };
    store::save(&s.dir.join("settings.json"), &set)?;
    let remake = |d: &Option<Deck>| -> Option<Deck> {
        let d = d.as_ref().filter(|d| d.kind == Kind::Scripture)?;
        let b = lock(&s.bible);
        let old = b.chapter(d.source["version"].as_str()?, d.source["book"].as_u64()? as u8, d.source["chapter"].as_u64()? as u16).ok()?;
        let r = Reference { book: d.source["book"].as_u64()? as u8, chapter: d.source["chapter"].as_u64()? as u16, verse: Some(old.get(d.index)?.verse), verse_end: None };
        scripture_deck(&b, &set, code, &r).ok()
    };
    let (p, l) = { let x = lock(&s.live); (x.preview.clone(), x.live.clone()) };
    let (p, l) = (remake(&p), remake(&l));
    { let mut x = lock(&s.live); if p.is_some() { x.preview = p; } if l.is_some() { x.live = l; } x.revision += 1; }
    let _ = tauri::Emitter::emit_to(app, "operator", "settings", &set);
    s.publish(app);
    Ok(())
}
#[tauri::command]
pub fn use_version(app: AppHandle, s: S, code: String) -> Out<()> { Ok(change_version(&app, &s, &code)?) }

#[tauri::command]
pub fn songs_search(s: S, text: String, language: String) -> Out<Vec<Song>> { Ok(lock(&s.songs).search(&text, &language, 300)?) }
#[tauri::command]
pub fn songs_counts(s: S) -> Out<Vec<(String, i64)>> { Ok(lock(&s.songs).counts()?) }
#[tauri::command]
pub fn song_get(s: S, id: i64) -> Out<Option<Song>> { Ok(lock(&s.songs).get(id)?) }
#[tauri::command]
pub fn song_save(s: S, song: Song) -> Out<i64> { Ok(lock(&s.songs).save(&song)?) }
/// Tidies pasted lyrics into Lectern's own convention, whatever headers they arrived with.
#[tauri::command]
pub fn song_tidy(lyrics: String) -> String { tidy(&lyrics) }
#[tauri::command]
pub fn song_delete(s: S, id: i64) -> Out<()> { Ok(lock(&s.songs).delete(id)?) }
#[tauri::command(async)]
pub fn songs_import(s: S, files: Vec<PathBuf>, language: String) -> Out<(usize, usize, Vec<String>)> { Ok(lock(&s.songs).import(&files, &language)?) }
/// A one-time cleanup for a library imported before tidying was automatic.
#[tauri::command(async)]
pub fn songs_retidy(s: S) -> Out<usize> { Ok(lock(&s.songs).retidy_all()?) }
/// A CSV or XLSX dataset of songs, by column name - Title, Artist, Lyrics, Language, Genre.
/// Returns how many were added, how many were already here, and how many rows were skipped
/// (genre didn't match, or no title or lyrics).
#[tauri::command(async)]
pub fn songs_import_sheet(s: S, files: Vec<PathBuf>, genre: String) -> Out<(usize, usize, usize)> {
    let (mut added, mut dup, mut skipped) = (0, 0, 0);
    for f in &files {
        let (songs, sk) = formats::sheet(f, &genre)?;
        skipped += sk;
        let (n, d) = lock(&s.songs).save_new(&songs)?;
        added += n;
        dup += d;
    }
    Ok((added, dup, skipped))
}

/// Which songs already here were added by this file (or files) - a preview, nothing deleted
/// yet. `genre` narrows a spreadsheet the same way importing it would; it's ignored for plain
/// song files.
#[tauri::command(async)]
pub fn songs_match_files(s: S, files: Vec<PathBuf>, genre: String) -> Out<Vec<Song>> {
    let mut candidates = vec![];
    for f in &files {
        if f.extension().is_some_and(|e| ["csv", "xlsx", "xls"].contains(&e.to_string_lossy().to_lowercase().as_str())) {
            candidates.extend(formats::sheet(f, &genre)?.0);
        } else if let Some(song) = formats::song_file(f, "") {
            candidates.push(song);
        }
    }
    Ok(lock(&s.songs).matching(&candidates)?)
}
/// Deletes exactly these songs - the confirmed half of `songs_match_files`.
#[tauri::command]
pub fn songs_delete_many(s: S, ids: Vec<i64>) -> Out<usize> { Ok(lock(&s.songs).delete_many(&ids)?) }

#[tauri::command(async)]
pub fn bible_import(s: S, files: Vec<PathBuf>) -> Out<(Version, usize, Vec<Version>)> {
    let mut b = formats::bible(&files)?;
    let mut lib = lock(&s.bible);
    b.version.code = lib.free_code(&b.version.code)?;
    let n = lib.import(&b.version, &b.verses)?;
    Ok((b.version, n, lib.versions()?))
}
#[tauri::command(async)]
pub fn bible_remove(s: S, code: String) -> Out<Vec<Version>> {
    let mut b = lock(&s.bible);
    b.remove(&code)?;
    let mut set = lock(&s.settings);
    if set.version == code { set.version = "KJV".into(); }
    if set.second_version.as_deref() == Some(&code) { set.second_version = None; }
    store::save(&s.dir.join("settings.json"), &*set)?;
    Ok(b.versions()?)
}
/// A free file's own metadata often only has the language ("EN") where the real translation
/// name belongs - lets the church fix an imported version's code and name after the fact.
#[tauri::command(async)]
pub fn bible_rename(s: S, code: String, new_code: String, new_name: String) -> Out<Vec<Version>> {
    let mut b = lock(&s.bible);
    let new_code = b.rename(&code, &new_code, &new_name)?;
    let mut set = lock(&s.settings);
    if set.version == code { set.version = new_code.clone(); }
    if set.second_version.as_deref() == Some(&code) { set.second_version = Some(new_code); }
    store::save(&s.dir.join("settings.json"), &*set)?;
    Ok(b.versions()?)
}

#[tauri::command]
pub fn settings_save(app: AppHandle, s: S, settings: Settings) -> Out<Vec<Theme>> {
    store::save(&s.dir.join("settings.json"), &settings)?;
    let changed = { let mut x = lock(&s.settings); let c = x.bilingual != settings.bilingual || x.second_version != settings.second_version; *x = settings.clone(); c };
    if let Some(w) = app.get_webview_window("operator") { let _ = w.set_zoom(settings.ui_zoom); }
    if changed { change_version(&app, &s, &settings.version)?; } else { s.publish_frame(&app); }
    Ok(settings.themes())
}
#[tauri::command]
pub fn service_save(s: S, service: Service) -> Out<()> {
    let mut now = lock(&s.service);
    // A late save from a service that is no longer open must not overwrite the open one.
    if now.id != service.id { return Ok(s.library.save(&service)?); }
    *now = service;
    drop(now);
    s.save_soon();
    Ok(())
}
#[tauri::command]
pub fn services_list(s: S) -> Out<Vec<Summary>> { s.save_now(); Ok(s.library.list()?) }

fn open_service(s: &App, x: Service) -> Out<Service> {
    s.library.set_current(&x.id)?;
    *lock(&s.service) = x.clone();
    Ok(x)
}
#[tauri::command]
pub fn service_open(s: S, id: String) -> Out<Service> { s.save_now(); let x = s.library.get(&id)?; open_service(&s, x) }

/// `from` is a template or an earlier service. Without it, a blank one.
#[tauri::command]
pub fn service_new(s: S, from: Option<String>, title: String, date: Option<String>, template: bool) -> Out<Service> {
    if title.trim().is_empty() { return Err(Fail("Give the service a name.".into())); }
    s.save_now();
    let x = match from {
        Some(f) => s.library.copy(&f, &title, date, template)?,
        None => { let x = Service { id: s.library.new_id(), title: title.trim().into(), date, start: Some("09:00".into()), template, ..Default::default() }; s.library.save(&x)?; x }
    };
    open_service(&s, x)
}

/// Answers with the service that is open afterwards.
#[tauri::command]
pub fn service_delete(s: S, id: String) -> Out<Service> {
    s.save_now();
    let open = lock(&s.service).clone();
    s.library.delete(&id)?;
    if open.id != id { return Ok(open); }
    let next = s.library.list()?.into_iter().find(|x| !x.template);
    let x = match next { Some(n) => s.library.get(&n.id)?, None => { let x = Service { id: s.library.new_id(), title: "New service".into(), ..Default::default() }; s.library.save(&x)?; x } };
    open_service(&s, x)
}
#[tauri::command]
pub fn service_restore(s: S, id: String) -> Out<Service> { s.library.restore(&id)?; let x = s.library.get(&id)?; s.save_now(); open_service(&s, x) }

#[tauri::command(async)]
pub fn service_export(s: S, to: PathBuf) -> Out<()> { let x = lock(&s.service).clone(); Ok(write_share(&to, &x, &lock(&s.songs))?) }

#[tauri::command(async)]
pub fn service_import(s: S, from: PathBuf) -> Out<Service> {
    s.save_now();
    let media = s.dir.join("media");
    let mut x = read_share(&from, s.library.new_id(), &lock(&s.songs), |ext, b| {
        let to = media.join(format!("{}.{ext}", crate::pictures::stamp()));
        std::fs::write(&to, b)?;
        Ok(to.to_string_lossy().into_owned())
    })?;
    if x.title.is_empty() { x.title = "Shared service".into(); }
    s.library.save(&x)?;
    open_service(&s, x)
}

/// Opens a clean page in the web browser, which every computer can print from or save as PDF.
#[tauri::command(async)]
pub fn service_print(s: S, day: String) -> Out<()> {
    let to = s.dir.join("order-of-service.html");
    std::fs::write(&to, printable(&lock(&s.service), &day))?;
    tauri_plugin_opener::open_path(&to, None::<&str>).map_err(|_| Fail("No web browser could be opened to print from.".into()))
}

/// The operator window only; the projector and stage windows always fill their screen on their own.
#[tauri::command]
pub fn toggle_fullscreen(app: AppHandle) -> Out<()> {
    if let Some(w) = app.get_webview_window("operator") {
        let full = w.is_fullscreen()?;
        w.set_fullscreen(!full)?;
    }
    Ok(())
}

/// Copies a picture into Lectern's own folder, so it still works when the USB stick is gone.
#[tauri::command(async)]
pub fn media_add(s: S, path: PathBuf) -> Out<String> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !["png", "jpg", "jpeg", "webp", "gif", "svg"].contains(&ext.as_str()) { return Err(Fail("Use a PNG, JPG, WebP, GIF or SVG picture.".into())); }
    let to = s.dir.join("media").join(format!("{}.{ext}", crate::pictures::stamp()));
    std::fs::copy(&path, &to)?;
    Ok(to.to_string_lossy().into_owned())
}

/// Same, but for the church logo specifically - a short looping video is welcome too, not just
/// a still picture. Kept separate from media_add so a plain picture (background, slideshow) can
/// never end up holding a video by accident.
#[tauri::command(async)]
pub fn logo_add(s: S, path: PathBuf) -> Out<String> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !["png", "jpg", "jpeg", "webp", "gif", "svg", "mp4", "webm", "mov", "m4v"].contains(&ext.as_str()) {
        return Err(Fail("Use a PNG, JPG, WebP, GIF or SVG picture, or an MP4, WebM or MOV video.".into()));
    }
    let to = s.dir.join("media").join(format!("{}.{ext}", crate::pictures::stamp()));
    std::fs::copy(&path, &to)?;
    Ok(to.to_string_lossy().into_owned())
}
