//! Words and scene changes for OBS. Nothing here can hold up the projector:
//! every call returns at once, and a failure only shows on the Stream screen.

use crate::commands::{Fail, Out};
use crate::{lock, App};
use lectern_core::live::{Frame, Kind, Screen};
use lectern_core::store;
use lectern_core::theme::Background;
use lectern_stream::obs::{Address, Director, Obs, Rules, Status};
use lectern_stream::overlay::{lan_address, Overlay};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{atomic::{AtomicU64, Ordering}, Arc, Mutex};
use tauri::{AppHandle, Emitter, State};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub words: bool,
    pub port: u16,
    /// OBS is on another computer
    pub network: bool,
    pub key: String,
    /// bottom | top | full
    pub position: String,
    /// Percentage of picture height
    pub size: f32,
    /// How dark the panel behind the words is, 0 to 100
    pub panel: u8,
    pub second: bool,
    pub scripture: bool,
    pub songs: bool,
    pub control: bool,
    pub obs: Address,
    pub rules: Rules,
}
impl Default for Settings {
    fn default() -> Self {
        Self { words: false, port: 4316, network: false, key: String::new(), position: "bottom".into(), size: 5.0, panel: 72, second: false, scripture: true, songs: true, control: false, obs: Address::default(), rules: Rules::default() }
    }
}

pub struct Stream { file: PathBuf, settings: Mutex<Settings>, overlay: Mutex<Option<Overlay>>, problem: Mutex<Option<String>>, obs: Mutex<Option<Obs>>, status: Mutex<Status>, director: Mutex<Director>, turn: AtomicU64 }

impl Stream {
    pub fn load(dir: &Path) -> Self {
        let file = dir.join("stream.json");
        Self { settings: Mutex::new(store::load(&file)), file, overlay: Mutex::default(), problem: Mutex::default(), obs: Mutex::default(), status: Mutex::default(), director: Mutex::default(), turn: AtomicU64::new(0) }
    }

    pub fn publish(&self, f: &Frame) {
        let set = lock(&self.settings).clone();
        let showing = (f.screen == Screen::Show && f.slide.is_some()).then_some(match f.kind { Kind::Scripture => "scripture", Kind::Song => "song", Kind::Image => "image", Kind::Text => "text" });
        if let Some(o) = &*lock(&self.overlay) { o.show(&words(f, &set, showing)); }
        if let Some(scene) = lock(&self.director).cue(&set.rules, showing) { if let Some(o) = &*lock(&self.obs) { o.scene(scene); } }
    }
}

fn picture(path: &str) -> Option<String> { Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()) }

fn words(f: &Frame, set: &Settings, showing: Option<&str>) -> Value {
    let allowed = match showing { Some("scripture") => set.scripture, Some("song") => set.songs, Some(_) => true, None => false };
    let key = if set.network { format!("?key={}", set.key) } else { String::new() };
    let css = match &f.theme.background {
        Background::Color { color } => color.clone(),
        Background::Gradient { from, to, angle } => format!("linear-gradient({angle}deg, {from}, {to})"),
        Background::Image { path, dim } => { let d = *dim as f32 / 100.0; format!("linear-gradient(rgba(0,0,0,{d}), rgba(0,0,0,{d})), url(\"media/{}{key}\") center / cover", picture(path).unwrap_or_default()) }
    };
    let s = f.slide.clone().unwrap_or_default();
    json!({
        "visible": allowed, "kind": showing, "body": s.body, "label": s.label, "body2": s.body2, "label2": s.label2, "image": s.image.as_deref().and_then(picture),
        "theme": {"css": css, "text": f.theme.text, "accent": f.theme.accent, "font": f.theme.font, "align": f.theme.align},
        "look": {"position": set.position, "size": set.size, "panel": set.panel, "second": set.second},
    })
}

/// Starts, restarts or stops the two links to match the settings.
pub fn apply(app: &AppHandle, s: &Arc<App>) {
    let t = &s.stream;
    let set = lock(&t.settings).clone();
    let turn = t.turn.fetch_add(1, Ordering::SeqCst) + 1;
    *lock(&t.overlay) = None;
    *lock(&t.problem) = None;
    if set.words {
        // The port can take a moment to come free after a restart.
        let mut got = Err(std::io::Error::other("closed"));
        for _ in 0..10 {
            got = Overlay::start(set.port, set.network.then(|| set.key.clone()), s.dir.join("media"));
            if got.is_ok() { break; }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        match got { Ok(o) => *lock(&t.overlay) = Some(o), Err(_) => *lock(&t.problem) = Some(format!("Another program is using port {}. Choose a different number.", set.port)) }
    }
    *lock(&t.obs) = None;
    *lock(&t.status) = Status { state: "off".into(), ..Default::default() };
    if set.control {
        let (a, st) = (app.clone(), s.clone());
        *lock(&t.obs) = Some(Obs::start(set.obs.clone(), move |x| {
            // An old connection that is still closing has nothing more to say.
            if st.stream.turn.load(Ordering::SeqCst) != turn { return; }
            *lock(&st.stream.status) = x.clone();
            let _ = a.emit_to("operator", "obs", x);
        }));
    }
    let _ = app.emit_to("operator", "obs", lock(&t.status).clone());
    t.publish(&s.frame());
}

fn view(s: &App) -> Value {
    let t = &s.stream;
    let mut set = lock(&t.settings).clone();
    let address = |host: String| format!("http://{host}:{}/overlay{}", set.port, if set.network { format!("?key={}", set.key) } else { String::new() });
    let (here, there) = (address("127.0.0.1".into()), set.network.then(lan_address).flatten().map(|i| address(i.to_string())));
    let has = !set.obs.password.is_empty();
    // The page never needs the password back.
    set.obs.password.clear();
    json!({"settings": set, "hasPassword": has, "address": there.clone().unwrap_or(here), "noNetwork": set.network && there.is_none(), "viewers": lock(&t.overlay).as_ref().map(Overlay::viewers), "problem": *lock(&t.problem), "obs": *lock(&t.status)})
}

#[tauri::command]
pub fn stream_get(s: State<Arc<App>>) -> Value { view(&s) }

/// `password` is only sent when it was typed again.
#[tauri::command(async)]
pub fn stream_save(app: AppHandle, s: State<Arc<App>>, mut settings: Settings, password: Option<String>) -> Out<Value> {
    if settings.port < 1024 || settings.obs.port == 0 { return Err(Fail("Use a port number from 1024 to 65535.".into())); }
    let old = lock(&s.stream.settings).clone();
    settings.obs.host = settings.obs.host.trim().to_string();
    settings.obs.password = password.unwrap_or_else(|| old.obs.password.clone());
    settings.key = old.key.clone();
    if settings.network && settings.key.is_empty() {
        let mut b = [0u8; 12];
        getrandom::fill(&mut b).map_err(|_| Fail("A key couldn’t be made. Try again.".into()))?;
        settings.key = b.iter().map(|x| format!("{x:02x}")).collect();
    }
    store::save(&s.stream.file, &settings)?;
    // It holds the OBS password, so only this user may read it.
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&s.stream.file, std::fs::Permissions::from_mode(0o600)); }
    *lock(&s.stream.settings) = settings.clone();
    let links = |x: &Settings| (x.words, x.port, x.network, x.control, x.obs.clone());
    // Changing how words look shouldn't drop the connection in the middle of a stream.
    if links(&old) != links(&settings) { apply(&app, s.inner()); } else { s.stream.publish(&s.frame()); }
    Ok(view(&s))
}

#[tauri::command]
pub fn stream_scene(s: State<Arc<App>>, name: String) { if let Some(o) = &*lock(&s.stream.obs) { o.scene(&name); } }
