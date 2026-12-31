//! VLC-style "Open Network Stream": play a pasted address directly, or - when it's a channel
//! list (M3U) rather than a single stream - hand the parsed list back for the operator to
//! choose from. See crates/core/src/channels.rs for the parsing itself.

use crate::commands::{Fail, Out};
use crate::outputs::{self, pick};
use crate::{lock, App};
use lectern_core::channels::{is_hls_manifest, parse_m3u, Channel};
use serde::Serialize;
use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

/// Either a network address or a local camera device - whichever the channel window is
/// currently showing. Kept here (not just in the window) so a late-opening player page can
/// ask for it, the same way the projector asks for the current Frame instead of waiting to
/// be told.
#[derive(Default)]
pub struct Channels { current: Mutex<Option<Source>> }

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Source { Url { address: String }, Camera { device: String } }

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Opened { Channels { channels: Vec<Channel> }, Playing }

fn agent() -> ureq::Agent { ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).user_agent("Lectern/0.1 (church presentation)").build().into() }
fn offline(_: ureq::Error) -> Fail { Fail("Can't reach that address. Check the internet connection.".into()) }

const MOST_BYTES: u64 = 20_000_000;
const MOST_CHANNELS: usize = 20_000;

fn play(app: &AppHandle, s: &App, source: Source) -> Result<(), Fail> {
    *lock(&s.channels.current) = Some(source.clone());
    if app.get_webview_window("channel").is_some() {
        let _ = app.emit_to("channel", "play", &source);
        return Ok(());
    }
    let wanted = lock(&s.settings).projector.clone();
    let b = WebviewWindowBuilder::new(app, "channel", WebviewUrl::App("channel.html".into())).title("Lectern channel").focused(false);
    match pick(app, wanted.as_deref()) {
        Some(m) => { let w = b.decorations(false).skip_taskbar(true).always_on_top(true).build()?; w.set_position(*m.position())?; w.set_size(*m.size())?; w.set_simple_fullscreen(true)?; }
        None => { b.inner_size(960.0, 540.0).build()?; }
    }
    let _ = app.emit_to("operator", "outputs", outputs::status(app));
    Ok(())
}

pub fn hide(app: &AppHandle, s: &App) {
    *lock(&s.channels.current) = None;
    if let Some(w) = app.get_webview_window("channel") { let _ = w.destroy(); }
}

/// An address that worked - whether it played directly or opened a list - is worth remembering,
/// so pasting it again next time it's needed doesn't mean retyping or re-finding it.
fn remember(app: &AppHandle, s: &App, address: &str) {
    let set = { let mut x = lock(&s.settings); lectern_core::store::remember(&mut x.channel_history, address); x.clone() };
    let _ = lectern_core::store::save(&s.dir.join("settings.json"), &set);
    let _ = app.emit_to("operator", "settings", &set);
}

/// Paste a URL: a channel list (many channels) comes back for the operator to choose from;
/// anything else - including a single direct stream - plays immediately, full-screen.
#[tauri::command(async)]
pub fn channel_open(app: AppHandle, s: State<'_, Arc<App>>, address: String) -> Out<Opened> {
    let a = address.trim();
    let full = if a.contains("://") { a.to_string() } else { format!("https://{a}") };
    let u: url::Url = full.parse().map_err(|_| Fail("That address isn't complete.".into()))?;
    if !matches!(u.scheme(), "http" | "https") { return Err(Fail("Paste an http:// or https:// address.".into())); }
    let mut r = agent().get(u.as_str()).call().map_err(offline)?;
    let mut b = Vec::new();
    r.body_mut().as_reader().take(MOST_BYTES + 1).read_to_end(&mut b)?;
    if b.len() as u64 > MOST_BYTES { return Err(Fail("That's too big to be a channel list. Paste one channel's own address instead.".into())); }
    let text = String::from_utf8_lossy(&b);
    let opened = if text.trim_start().starts_with("#EXTM3U") && !is_hls_manifest(&text) {
        let channels = parse_m3u(&text, MOST_CHANNELS);
        match channels.len() {
            0 => return Err(Fail("No channels found in that list.".into())),
            1 => { play(&app, &s, Source::Url { address: channels[0].url.clone() })?; Opened::Playing }
            _ => Opened::Channels { channels },
        }
    } else {
        play(&app, &s, Source::Url { address: u.as_str().to_string() })?;
        Opened::Playing
    };
    remember(&app, &s, &full);
    Ok(opened)
}

/// Play one channel directly - from the list channel_open just returned, or a saved one.
#[tauri::command(async)]
pub fn channel_play(app: AppHandle, s: State<'_, Arc<App>>, address: String) -> Out<()> { play(&app, &s, Source::Url { address }) }

/// Show a local camera (or any other OS-level video input - a capture card, OBS's own Virtual
/// Camera, a phone-streaming app's virtual webcam) full-screen, the same way a direct stream
/// does. The device itself is picked and captured in the browser, by the channel window's own
/// JavaScript (getUserMedia) - this just opens and positions the window for it.
#[tauri::command(async)]
pub fn channel_play_camera(app: AppHandle, s: State<'_, Arc<App>>, device: String) -> Out<()> { play(&app, &s, Source::Camera { device }) }

#[tauri::command]
pub fn channel_current(s: State<Arc<App>>) -> Option<Source> { lock(&s.channels.current).clone() }

#[tauri::command]
pub fn channel_hide(app: AppHandle, s: State<Arc<App>>) { hide(&app, &s); let _ = app.emit_to("operator", "outputs", outputs::status(&app)); }

/// Star a channel, or un-star it if it's already starred.
#[tauri::command]
pub fn channel_favorite(app: AppHandle, s: State<Arc<App>>, channel: Channel) {
    let set = { let mut x = lock(&s.settings); lectern_core::channels::toggle_favorite(&mut x.favorite_channels, channel); x.clone() };
    let _ = lectern_core::store::save(&s.dir.join("settings.json"), &set);
    let _ = app.emit_to("operator", "settings", &set);
}
