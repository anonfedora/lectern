#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod channels;
mod commands;
mod listener;
mod outputs;
mod pictures;
mod songs_online;
mod speech_model;
mod stream;

use lectern_core::{bible::Bible, live::Live, service::{Library, Service}, songs::Songs, store, store::Settings};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{path::BaseDirectory, AppHandle, Emitter, Manager};

pub struct App {
    pub dir: PathBuf,
    pub bible: Mutex<Bible>,
    pub songs: Mutex<Songs>,
    pub live: Mutex<Live>,
    pub settings: Mutex<Settings>,
    pub library: Library,
    /// The service that is open
    pub service: Mutex<Service>,
    pub stream: stream::Stream,
    pub listener: listener::Listener,
    pub outputs: outputs::Outputs,
    pub channels: channels::Channels,
    saver: std::sync::mpsc::Sender<()>,
}

/// A panic in one command must not lock everyone else out mid-service.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

impl App {
    /// Tells every window about the new state, then saves it on another thread.
    pub fn publish(&self, app: &AppHandle) {
        let live = lock(&self.live).clone();
        let _ = app.emit_to("operator", "state", &live);
        self.publish_frame(app);
    }
    pub fn publish_frame(&self, app: &AppHandle) {
        let f = self.frame();
        for w in ["projector", "stage"] { if app.get_webview_window(w).is_some() { let _ = app.emit_to(w, "frame", &f); } }
        self.stream.publish(&f);
        self.save_soon();
    }
    pub fn save_soon(&self) { let _ = self.saver.send(()); }
    pub fn save_now(&self) {
        let (live, service) = (lock(&self.live).clone(), lock(&self.service).clone());
        if let Err(e) = store::save(&self.dir.join("live.json"), &live).and_then(|_| self.library.save(&service)) { eprintln!("could not save: {e}"); }
    }
    pub fn frame(&self) -> lectern_core::live::Frame {
        let (l, s) = (lock(&self.live), lock(&self.settings));
        let song = l.live.as_ref().is_some_and(|d| d.kind == lectern_core::live::Kind::Song);
        l.frame(&s.theme(if song { &s.song_theme } else { &s.theme }), &s.logo)
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| { if let Some(w) = app.get_webview_window("operator") { let _ = w.set_focus(); } }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(dir.join("media"))?;
            let bible = Bible::open(&app.path().resolve("resources/bible.db", BaseDirectory::Resource)?)?.with_imports(&dir.join("bibles.db"))?;
            let library = Library::open(&dir.join("services"), &dir.join("service.json"))?;
            let service = match library.current() {
                Some(s) => s,
                None => { let s = Service { id: library.new_id(), title: "New service".into(), ..Default::default() }; library.save(&s)?; library.set_current(&s.id)?; s }
            };
            let (tx, rx) = std::sync::mpsc::channel::<()>();
            let state = Arc::new(App {
                bible: Mutex::new(bible),
                songs: Mutex::new(Songs::open(&dir.join("songs.db"))?),
                live: Mutex::new(store::load::<Live>(&dir.join("live.json"))),
                settings: Mutex::new(store::load(&dir.join("settings.json"))),
                library,
                service: Mutex::new(service),
                stream: stream::Stream::load(&dir),
                listener: Default::default(),
                outputs: Default::default(),
                channels: Default::default(),
                saver: tx,
                dir,
            });
            app.manage(state.clone());
            if let Some(w) = app.get_webview_window("operator") { let _ = w.set_zoom(lock(&state.settings).ui_zoom); }
            // Saving waits for a quiet moment, so holding an arrow key doesn't hammer the disk.
            let s = state.clone();
            std::thread::spawn(move || while rx.recv().is_ok() {
                std::thread::sleep(std::time::Duration::from_millis(250));
                while rx.try_recv().is_ok() {}
                s.save_now();
            });
            stream::apply(app.handle(), &state);
            outputs::watch(app.handle().clone(), state.clone());
            if lock(&state.settings).setup_done { outputs::restore(app.handle(), &state); }
            Ok(())
        })
        .on_window_event(|w, e| {
            if let tauri::WindowEvent::Destroyed = e {
                if w.label() == "operator" { w.app_handle().state::<Arc<App>>().save_now(); w.app_handle().state::<Arc<App>>().listener.stop(); w.app_handle().exit(0); }
                else { let _ = w.app_handle().emit_to("operator", "outputs", outputs::status(w.app_handle())); }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::boot, commands::find, commands::chapter, commands::show_scripture, commands::show_song, commands::show_image, commands::show_slides, commands::show_text,
            commands::preview_go, commands::take, commands::step, commands::go, commands::screen, commands::use_version,
            commands::songs_search, commands::songs_counts, commands::song_get, commands::song_save, commands::song_delete, commands::songs_import, commands::songs_retidy, commands::songs_import_sheet, commands::songs_match_files, commands::songs_delete_many, commands::bible_import, commands::bible_remove, commands::bible_rename,
            commands::song_tidy, commands::settings_save, commands::service_save, commands::services_list, commands::service_open, commands::service_new, commands::service_delete, commands::service_restore,
            commands::service_export, commands::service_import, commands::service_print, stream::stream_get, stream::stream_save, stream::stream_scene, commands::media_add, commands::logo_add, commands::toggle_fullscreen, commands::notice_hide, commands::notice_show,
            commands::timer_start, commands::timer_hide, commands::queue_add, commands::queue_remove, commands::queue_use,
            pictures::pictures_search, pictures::picture_get, songs_online::hymns_search_online,
            outputs::frame, outputs::pulse, outputs::outputs, outputs::output_open, outputs::output_close, outputs::web_show, outputs::web_hide,
            channels::channel_open, channels::channel_play, channels::channel_play_camera, channels::channel_current, channels::channel_hide, channels::channel_favorite,
            listener::listen_start, listener::listen_stop, listener::inputs, speech_model::model_download, speech_model::model_status,
        ])
        .run(tauri::generate_context!())
        .expect("Lectern could not start");
}
