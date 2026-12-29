//! Projector and stage windows: opening them on the right screen, and noticing when a cable comes out.

use crate::commands::{Fail, Out};
use crate::{lock, App};
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{utils::config::BackgroundThrottlingPolicy, AppHandle, Emitter, Manager, Monitor, State, WebviewUrl, WebviewWindowBuilder};

#[derive(Default)]
pub struct Outputs { pulse: AtomicU64, awake: Mutex<Option<keepawake::KeepAwake>> }

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Display { name: String, width: u32, height: u32, main: bool }
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Status { displays: Vec<Display>, projector: bool, stage: bool, web: bool, channel: bool }

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

fn name(m: &Monitor, i: usize) -> String { m.name().cloned().filter(|n| !n.is_empty()).unwrap_or_else(|| format!("Screen {}", i + 1)) }

fn main_monitor(app: &AppHandle) -> Option<Monitor> { app.get_webview_window("operator").and_then(|w| w.current_monitor().ok().flatten()).or_else(|| app.primary_monitor().ok().flatten()) }

pub fn status(app: &AppHandle) -> Status {
    let main = main_monitor(app).map(|m| *m.position());
    let displays = app.available_monitors().unwrap_or_default().iter().enumerate()
        .map(|(i, m)| Display { name: name(m, i), width: m.size().width, height: m.size().height, main: Some(*m.position()) == main }).collect();
    let up = |l: &str| app.get_webview_window(l).is_some();
    Status { displays, projector: up("projector"), stage: up("stage"), web: up("web"), channel: up("channel") }
}

/// The named screen, or failing that any screen the operator isn't using.
pub(crate) fn pick(app: &AppHandle, wanted: Option<&str>) -> Option<Monitor> {
    let all = app.available_monitors().ok()?;
    if let Some(m) = all.iter().enumerate().find(|(i, m)| Some(name(m, *i).as_str()) == wanted) { return Some(m.1.clone()); }
    let here = main_monitor(app).map(|m| *m.position());
    all.into_iter().find(|m| Some(*m.position()) != here)
}

fn open(app: &AppHandle, s: &App, label: &str, wanted: Option<&str>) -> Result<(), Fail> {
    if let Some(w) = app.get_webview_window(label) { let _ = w.destroy(); }
    let page = if label == "stage" { "stage.html" } else { "output.html" };
    let title = if label == "stage" { "Lectern stage" } else { "Lectern projector" };
    let b = WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into())).title(title).background_throttling(BackgroundThrottlingPolicy::Disabled).focused(false);
    match pick(app, wanted) {
        Some(m) => {
            let (p, z) = (m.position().to_logical::<f64>(m.scale_factor()), m.size().to_logical::<f64>(m.scale_factor()));
            let w = b.position(p.x, p.y).inner_size(z.width, z.height).decorations(false).skip_taskbar(true).build()?;
            w.set_position(*m.position())?;
            // On a Mac this fills the screen without making a new Space, so the operator's screen stays put.
            w.set_simple_fullscreen(true)?;
        }
        // Only one screen: a window to practise with.
        None => { b.inner_size(960.0, 540.0).build()?; }
    }
    if label == "projector" {
        s.outputs.pulse.store(now(), Ordering::Relaxed);
        *lock(&s.outputs.awake) = keepawake::Builder::default().display(true).idle(true).reason("Church service on screen").app_name("Lectern").create().ok();
    }
    let _ = app.emit_to("operator", "outputs", status(app));
    Ok(())
}

pub fn restore(app: &AppHandle, s: &App) {
    let set = lock(&s.settings).clone();
    // Only reopen by itself when a second screen is really there.
    if set.projector.is_some() && app.available_monitors().map(|m| m.len() > 1).unwrap_or(false) {
        let _ = open(app, s, "projector", set.projector.as_deref());
        if set.stage.is_some() { let _ = open(app, s, "stage", set.stage.as_deref()); }
    }
}

/// Every two seconds: has a screen come or gone, and is the projector page still alive?
pub fn watch(app: AppHandle, s: Arc<App>) {
    std::thread::spawn(move || {
        let mut last: Option<Vec<Display>> = None;
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let (a, s, prev) = (app.clone(), s.clone(), last.clone());
            let (tx, rx) = std::sync::mpsc::channel();
            // Window calls belong on the main thread.
            if app.run_on_main_thread(move || {
                let st = status(&a);
                if prev.as_ref().is_some_and(|p| *p != st.displays) {
                    let wanted = lock(&s.settings).projector.clone();
                    // The projector came back, or moved: put the window where it belongs again.
                    if st.projector && wanted.is_some() && st.displays.len() > 1 { let _ = open(&a, &s, "projector", wanted.as_deref()); }
                    let _ = a.emit_to("operator", "outputs", &st);
                }
                if let Some(w) = a.get_webview_window("projector") {
                    if now().saturating_sub(s.outputs.pulse.load(Ordering::Relaxed)) > 30 {
                        s.outputs.pulse.store(now(), Ordering::Relaxed);
                        let _ = w.reload();
                    }
                }
                let _ = tx.send(st.displays);
            }).is_err() { return; }
            last = rx.recv_timeout(Duration::from_secs(20)).ok().or(last);
        }
    });
}

#[tauri::command]
pub fn frame(s: State<Arc<App>>) -> lectern_core::live::Frame { s.frame() }
#[tauri::command]
pub fn pulse(s: State<Arc<App>>) { s.outputs.pulse.store(now(), Ordering::Relaxed); }
#[tauri::command]
pub fn outputs(app: AppHandle) -> Status { status(&app) }

// Async, because building a window inside a normal command can lock up on Windows.
#[tauri::command]
pub async fn output_open(app: AppHandle, s: State<'_, Arc<App>>, kind: String, display: Option<String>) -> Out<()> {
    if !["projector", "stage"].contains(&kind.as_str()) { return Err(Fail("Unknown output.".into())); }
    let set = { let mut x = lock(&s.settings); if kind == "stage" { x.stage = display.clone() } else { x.projector = display.clone() }; x.clone() };
    lectern_core::store::save(&s.dir.join("settings.json"), &set)?;
    let (tx, rx) = std::sync::mpsc::channel();
    let (a, st) = (app.clone(), s.inner().clone());
    app.run_on_main_thread(move || { let _ = tx.send(open(&a, &st, &kind, display.as_deref())); })?;
    rx.recv()??;
    Ok(())
}
#[tauri::command]
pub async fn output_close(app: AppHandle, s: State<'_, Arc<App>>, kind: String) -> Out<()> {
    if kind == "projector" { *lock(&s.outputs.awake) = None; hide_web(&app); crate::channels::hide(&app, &s); }
    if let Some(w) = app.get_webview_window(&kind) { w.destroy()?; }
    let _ = app.emit_to("operator", "outputs", status(&app));
    Ok(())
}

/// Shows a web page over the projector. The page gets no access to Lectern.
#[tauri::command]
pub async fn web_show(app: AppHandle, s: State<'_, Arc<App>>, address: String) -> Out<()> {
    let a = address.trim();
    let full = if a.contains("://") { a.to_string() } else { format!("https://{a}") };
    let u: url::Url = full.parse().map_err(|_| Fail("That web address isn’t complete.".into()))?;
    if !matches!(u.scheme(), "http" | "https") || !u.host_str().is_some_and(|h| h.contains('.')) { return Err(Fail("Enter a web address such as biblica.com.".into())); }
    let wanted = lock(&s.settings).projector.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let a = app.clone();
    app.run_on_main_thread(move || {
        let r = (|| -> Result<(), Fail> {
            if let Some(w) = a.get_webview_window("web") { w.navigate(u)?; return Ok(()); }
            let b = WebviewWindowBuilder::new(&a, "web", WebviewUrl::External(u)).title("Lectern web page").focused(false);
            match pick(&a, wanted.as_deref()) {
                Some(m) => { let w = b.decorations(false).skip_taskbar(true).always_on_top(true).build()?; w.set_position(*m.position())?; w.set_size(*m.size())?; w.set_simple_fullscreen(true)?; }
                None => { b.inner_size(960.0, 540.0).build()?; }
            }
            Ok(())
        })();
        let _ = tx.send(r);
    })?;
    rx.recv()??;
    let _ = app.emit_to("operator", "outputs", status(&app));
    Ok(())
}
pub fn hide_web(app: &AppHandle) { if let Some(w) = app.get_webview_window("web") { let _ = w.destroy(); } }
#[tauri::command]
pub async fn web_hide(app: AppHandle) { hide_web(&app); let _ = app.emit_to("operator", "outputs", status(&app)); }
