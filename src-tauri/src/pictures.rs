//! Picture search through Openverse, which only lists openly licensed work.

use crate::commands::{Fail, Out};
use crate::App;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::sync::{atomic::{AtomicU32, Ordering}, Arc};
use std::time::Duration;
use tauri::State;

#[derive(Serialize, Deserialize)]
pub struct Picture { pub url: String, #[serde(default)] pub thumbnail: Option<String>, #[serde(default)] pub title: Option<String>, #[serde(default)] pub creator: Option<String>, #[serde(default)] pub license: Option<String>, #[serde(default)] pub license_version: Option<String> }
#[derive(Deserialize)]
struct Page { results: Vec<Picture> }

/// A name no other picture has.
pub fn stamp() -> String {
    static N: AtomicU32 = AtomicU32::new(0);
    format!("{}-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0), N.fetch_add(1, Ordering::Relaxed))
}

fn agent() -> ureq::Agent { ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).user_agent("Lectern/0.1 (church presentation)").build().into() }
fn offline(e: ureq::Error) -> Fail {
    match e { ureq::Error::StatusCode(429) => Fail("Too many searches just now. Wait a minute and try again.".into()), ureq::Error::StatusCode(c) => Fail(format!("The picture library answered with an error ({c}). Try again.")), _ => Fail("Can’t reach the picture library. Check the internet connection.".into()) }
}

#[tauri::command(async)]
pub fn pictures_search(text: String) -> Out<Vec<Picture>> {
    let mut r = agent().get("https://api.openverse.org/v1/images/").query("q", text.trim()).query("page_size", "20").query("mature", "false").query("license_type", "commercial").call().map_err(offline)?;
    let p: Page = r.body_mut().read_json().map_err(offline)?;
    Ok(p.results.into_iter().filter(|p| p.url.starts_with("https://")).collect())
}

/// Saves the picture before showing it, so a slow connection never shows half a picture to the church.
#[tauri::command(async)]
pub fn picture_get(s: State<Arc<App>>, url: String) -> Out<String> {
    if !url.starts_with("https://") { return Err(Fail("Only secure (https) pictures can be downloaded.".into())); }
    let mut r = agent().get(&url).call().map_err(offline)?;
    let ext = match r.headers().get("content-type").and_then(|t| t.to_str().ok()).unwrap_or("").split(';').next().unwrap_or("") {
        "image/jpeg" | "image/jpg" => "jpg", "image/png" => "png", "image/webp" => "webp", "image/gif" => "gif",
        _ => return Err(Fail("That link isn’t a picture. Choose another.".into())),
    };
    let mut b = Vec::new();
    r.body_mut().as_reader().take(40_000_001).read_to_end(&mut b)?;
    if b.len() > 40_000_000 { return Err(Fail("That picture is over 40 MB. Choose a smaller one.".into())); }
    let to = s.dir.join("media").join(format!("{}.{ext}", stamp()));
    std::fs::write(&to, b)?;
    Ok(to.to_string_lossy().into_owned())
}
