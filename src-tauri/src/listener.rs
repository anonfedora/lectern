//! Runs the listening program, restarts it if it falls over, and turns words into verses.

use crate::commands::{change_version, move_live, show_reference, Fail, Out};
use crate::{lock, App};
use lectern_core::ear::{Ear, Heard};
use lectern_core::reference::Command as Said;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{atomic::{AtomicU64, Ordering}, Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{path::BaseDirectory, AppHandle, Emitter, Manager, State};

#[derive(Default)]
pub struct Listener { child: Mutex<Option<Child>>, /** Goes up on every start and stop, so an old thread knows it's finished. */ turn: AtomicU64 }

impl Listener {
    pub fn stop(&self) {
        self.turn.fetch_add(1, Ordering::SeqCst);
        if let Some(mut c) = lock(&self.child).take() { let _ = c.kill(); let _ = c.wait(); }
    }
}

fn program() -> PathBuf {
    let n = if cfg!(windows) { "lectern-listen.exe" } else { "lectern-listen" };
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(n))).unwrap_or_else(|| n.into())
}

pub fn model(app: &AppHandle, hausa: bool) -> Option<PathBuf> {
    let name = if hausa { "speech-model-hausa" } else { "speech-model" };
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../.{name}"));
    [app.path().app_data_dir().ok().map(|d| d.join(name)), app.path().resolve(name, BaseDirectory::Resource).ok(), Some(dev)]
        .into_iter().flatten().find(|d| d.join("tokens.txt").exists())
}

fn command() -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program());
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    c
}

#[tauri::command(async)]
pub fn inputs() -> Out<Value> {
    let o = command().arg("--list").output().map_err(|_| Fail("The listening program is missing. Reinstall Lectern.".into()))?;
    Ok(o.stdout.split(|b| *b == b'\n').filter_map(|l| serde_json::from_slice(l).ok()).next().unwrap_or(json!({"names": []})))
}

#[tauri::command]
pub fn listen_stop(app: AppHandle, s: State<Arc<App>>) { s.listener.stop(); let _ = app.emit_to("operator", "listen", json!({"state": "off"})); }

#[tauri::command]
pub fn listen_start(app: AppHandle, s: State<Arc<App>>) -> Out<()> {
    let hausa = lock(&s.settings).hausa_speech;
    let model = model(&app, hausa).ok_or_else(|| Fail(format!("The speech model isn’t installed yet. Run “npm run {}” once, then try again.", if hausa { "hausa-voice" } else { "speech-model" })))?;
    s.listener.stop();
    let turn = s.listener.turn.load(Ordering::SeqCst);
    let state = s.inner().clone();
    let _ = app.emit_to("operator", "listen", json!({"state": "starting"}));
    std::thread::spawn(move || {
        let mine = || state.listener.turn.load(Ordering::SeqCst) == turn;
        let mut falls = 0;
        while mine() {
            let began = Instant::now();
            let message = run(&app, &state, &model, hausa, &mine);
            if !mine() { return; }
            // An hour of good running wipes the slate.
            falls = if began.elapsed() > Duration::from_secs(3600) { 1 } else { falls + 1 };
            if falls > 5 {
                let _ = app.emit_to("operator", "listen", json!({"state": "failed", "message": message}));
                return;
            }
            let _ = app.emit_to("operator", "listen", json!({"state": "restarting", "message": message}));
            std::thread::sleep(Duration::from_millis(400 * falls * falls));
        }
    });
    Ok(())
}

fn run(app: &AppHandle, s: &Arc<App>, model: &PathBuf, hausa: bool, mine: &dyn Fn() -> bool) -> String {
    let mut c = command();
    c.arg("--model").arg(model).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    if hausa { c.arg("--both"); }
    if let Some(m) = lock(&s.settings).microphone.clone() { c.arg("--device").arg(m); }
    // For rehearsing with a recorded sermon.
    if let Ok(w) = std::env::var("LECTERN_WAV") { c.arg("--wav").arg(w).arg("--realtime"); }
    let mut child = match c.spawn() { Ok(c) => c, Err(_) => return "The listening program is missing. Reinstall Lectern.".into() };
    let out = child.stdout.take();
    // Keeping stdin open tells the program we are still here.
    let _stdin = child.stdin.take();
    *lock(&s.listener.child) = Some(child);
    let mut ear = if hausa { Ear::with_hausa() } else { Ear::default() };
    let clock = Instant::now();
    let mut problem = "The listening program stopped.".to_string();
    let Some(out) = out else { return problem };
    for line in BufReader::new(out).lines().map_while(Result::ok) {
        if !mine() { break; }
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        let ms = clock.elapsed().as_millis() as u64;
        let heard = match v["t"].as_str() {
            Some("ready") => { let _ = app.emit_to("operator", "listen", json!({"state": "on", "device": v["device"]})); None }
            Some("level") => { let _ = app.emit_to("operator", "level", &v["v"]); ear.tick(ms) }
            Some(t @ ("partial" | "final")) => {
                let text = v["text"].as_str().unwrap_or("");
                let _ = app.emit_to("operator", "words", json!({"text": text, "final": t == "final"}));
                let found = ear.words(text, t == "final", ms);
                // Not a reference and not a command: maybe it's a verse quoted from memory.
                if found.is_none() && t == "final" {
                    let version = lock(&s.settings).version.clone();
                    lock(&s.bible).quote(&version, text).ok().flatten().map(|reference| Heard::Reference { reference, sure: false })
                } else { found }
            }
            Some("error") => { problem = v["message"].as_str().unwrap_or("").into(); None }
            _ => None,
        };
        if let Some(h) = heard { act(app, s, h); }
    }
    if mine() { if let Some(mut c) = lock(&s.listener.child).take() { let _ = c.kill(); let _ = c.wait(); } }
    problem
}

fn act(app: &AppHandle, s: &Arc<App>, h: Heard) {
    match h {
        Heard::Reference { reference: r, sure } => {
            let auto = lock(&s.settings).auto_live && r.verse.is_some() && sure;
            // A verse that doesn't exist was misheard. Say nothing.
            if show_reference(app, s, None, &r, auto).is_ok() {
                let _ = app.emit_to("operator", "heard", json!({"reference": r, "label": r.label(false), "live": auto, "sure": sure}));
            }
        }
        Heard::Command { command } => match command {
            Said::NextVerse | Said::PreviousVerse => {
                let by = if command == Said::NextVerse { 1 } else { -1 };
                // By voice, only move through scripture. Nobody wants a hymn to jump.
                if lock(&s.live).live.as_ref().is_some_and(|d| d.kind == lectern_core::live::Kind::Scripture) && lock(&s.settings).auto_live { move_live(app, s, by); }
            }
            Said::Version { code } => { let _ = change_version(app, s, &code); }
        },
    }
}
