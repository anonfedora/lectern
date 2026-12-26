//! Searches the Open Hymnal Database (amdartdev/opensongbook): public-domain and openly
//! licensed hymns only, each with a real credit. Fetched once a session, then searched here.

use crate::commands::{Fail, Out};
use lectern_core::songs::{from_online, OnlineCollection, Song};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

const BASE: &str = "https://amdartdev.github.io/opensongbook/";
const COLLECTIONS: [&str; 3] = [
    "dist/collections/en/en_classic_hymns.json",
    "dist/collections/en/en_christmas_carols.json",
    "dist/collections/en/en_metrical_psalms.json",
];

fn agent() -> ureq::Agent { ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).user_agent("Lectern/0.1 (church presentation)").build().into() }
fn offline(_: ureq::Error) -> Fail { Fail("Can’t reach the free hymn catalogue. Check the internet connection.".into()) }

fn cache() -> &'static Mutex<Option<Vec<Song>>> {
    static C: OnceLock<Mutex<Option<Vec<Song>>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(None))
}

fn fetch_all() -> Result<Vec<Song>, Fail> {
    let mut out = Vec::new();
    for path in COLLECTIONS {
        let mut r = agent().get(format!("{BASE}{path}")).call().map_err(offline)?;
        let c: OnlineCollection = r.body_mut().read_json().map_err(offline)?;
        out.extend(c.songs.iter().map(from_online));
    }
    Ok(out)
}

/// Every call rechecks the cache, so a church with no internet on setup day still gets a clear
/// answer rather than a silent empty list.
#[tauri::command(async)]
pub fn hymns_search_online(text: String) -> Out<Vec<Song>> {
    let mut guard = cache().lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() { *guard = Some(fetch_all()?); }
    let all = guard.as_ref().expect("just filled");
    let q = text.trim().to_lowercase();
    if q.is_empty() { return Ok(all.clone()); }
    Ok(all.iter().filter(|s| {
        s.title.to_lowercase().contains(&q) || s.author.as_deref().is_some_and(|a| a.to_lowercase().contains(&q)) || s.lyrics.to_lowercase().contains(&q)
    }).cloned().collect())
}
