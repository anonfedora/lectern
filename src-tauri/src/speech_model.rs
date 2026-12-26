//! Downloads the offline speech model into app data, so a plain download of Lectern — no
//! source checkout, no npm — can still turn voice on. Same files, same source, as
//! scripts/get-speech-model.mjs; this is the version a shipped app can actually run.

use crate::commands::{Fail, Out};
use crate::listener;
use bzip2::read::BzDecoder;
use serde_json::json;
use std::io::Read;
use std::path::Path;
use std::time::Duration;
use tauri::{path::BaseDirectory, AppHandle, Emitter, Manager};

const RELEASES: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models";

fn archive_name(hausa: bool) -> &'static str {
    if hausa { "sherpa-onnx-omnilingual-asr-1600-languages-300M-ctc-int8-2025-11-12" } else { "sherpa-onnx-streaming-zipformer-en-2023-06-26" }
}

// 300+ MB, so a short timeout (fine for a quick API call elsewhere in the app) would fail a
// perfectly good download on an ordinary connection. Half an hour covers even a slow one.
fn agent() -> ureq::Agent { ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(1800))).user_agent("Lectern/0.1 (church presentation)").build().into() }
fn offline(e: impl std::fmt::Display) -> Fail { Fail(format!("Can’t finish the download: {e}. Check the internet connection and try again.")) }

/// Reads through to `inner` while telling the operator window how far along it is. `base`/`span`
/// place this download's own 0..1 progress within the whole job (the archive is most of it; the
/// Hausa voice detector downloaded after it is a small last step).
struct Counting<R> { inner: R, done: u64, total: u64, app: AppHandle, hausa: bool, last_sent: u64, base: f64, span: f64 }
impl<R: Read> Read for Counting<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.done += n as u64;
        if n == 0 || self.done.saturating_sub(self.last_sent) > (self.total / 200).max(16_384) {
            self.last_sent = self.done;
            let within = if self.total > 0 { (self.done as f64 / self.total as f64).min(1.0) } else { 0.0 };
            let _ = self.app.emit_to("operator", "model-download", json!({"hausa": self.hausa, "fraction": self.base + within * self.span}));
        }
        Ok(n)
    }
}

/// Downloads the model archive, keeping only what's actually needed: the int8 weights, the
/// token list, and its licence.
fn install_archive(app: &AppHandle, hausa: bool, out: &Path, base: f64, span: f64) -> Result<(), Fail> {
    let url = format!("{RELEASES}/{}.tar.bz2", archive_name(hausa));
    let mut resp = agent().get(&url).call().map_err(offline)?;
    let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|s| s.parse().ok()).unwrap_or(0);
    let counting = Counting { inner: resp.body_mut().as_reader(), done: 0, total, app: app.clone(), hausa, last_sent: 0, base, span };
    let mut archive = tar::Archive::new(BzDecoder::new(counting));
    std::fs::create_dir_all(out)?;
    for entry in archive.entries().map_err(offline)? {
        let mut entry = entry.map_err(offline)?;
        let path = entry.path().map_err(offline)?.into_owned();
        let Some(fname) = path.file_name().and_then(|f| f.to_str()).map(str::to_string) else { continue };
        if fname.ends_with(".int8.onnx") || fname == "tokens.txt" || fname == "LICENSE" {
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;
            std::fs::write(out.join(&fname), buf)?;
        }
    }
    if !out.join("tokens.txt").exists() { return Err(Fail("The download finished, but the model wasn’t inside it. Try again.".into())); }
    Ok(())
}

/// The pause-finder for the Hausa model. Not part of the archive above; its own small file.
fn install_vad(app: &AppHandle, out: &Path, base: f64, span: f64) -> Result<(), Fail> {
    let mut resp = agent().get(&format!("{RELEASES}/silero_vad.onnx")).call().map_err(offline)?;
    let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut counting = Counting { inner: resp.body_mut().as_reader(), done: 0, total, app: app.clone(), hausa: true, last_sent: 0, base, span };
    let mut buf = Vec::new();
    counting.read_to_end(&mut buf)?;
    std::fs::write(out.join("silero_vad.onnx"), buf)?;
    Ok(())
}

fn install(app: &AppHandle, hausa: bool) -> Result<(), Fail> {
    let name = if hausa { "speech-model-hausa" } else { "speech-model" };
    let out = app.path().app_data_dir().map_err(offline)?.join(name);
    if hausa {
        install_archive(app, true, &out, 0.0, 0.85)?;
        install_vad(app, &out, 0.85, 0.15)?;
    } else {
        install_archive(app, false, &out, 0.0, 0.97)?;
        // Leans the recogniser towards Bible book names; bundled with the app, not downloaded.
        let vocab = app.path().resolve("resources/bpe.vocab", BaseDirectory::Resource).map_err(offline)?;
        std::fs::copy(&vocab, out.join("bpe.vocab"))?;
    }
    let _ = app.emit_to("operator", "model-download", json!({"hausa": hausa, "fraction": 1.0}));
    Ok(())
}

#[tauri::command(async)]
pub fn model_download(app: AppHandle, hausa: bool) -> Out<()> {
    install(&app, hausa)?;
    Ok(())
}

#[tauri::command]
pub fn model_status(app: AppHandle) -> (bool, bool) { (listener::model(&app, false).is_some(), listener::model(&app, true).is_some()) }
