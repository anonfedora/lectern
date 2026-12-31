use crate::channels::Channel;
use crate::theme::{built_in, Logo, Theme};
use crate::Result;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub version: String,
    pub second_version: Option<String>,
    /// Both languages on the projector
    pub bilingual: bool,
    pub theme: String,
    pub song_theme: String,
    pub custom_themes: Vec<Theme>,
    pub logo: Logo,
    /// Heard verses go straight to the projector
    pub auto_live: bool,
    pub projector: Option<String>,
    pub stage: Option<String>,
    pub microphone: Option<String>,
    /// The church speaks Hausa as well as English
    pub hausa_speech: bool,
    pub setup_done: bool,
    /// How big the operator window's own text is: 1.0 is normal size. Kept from one launch to the next.
    pub ui_zoom: f64,
    /// A song can't go live without an author or a copyright note.
    pub require_song_credit: bool,
    /// Addresses pasted into "Open a network stream", newest first, so a channel used before
    /// doesn't need retyping. Kept in order by `remember` below.
    pub channel_history: Vec<String>,
    /// Channels starred for quick return, kept whole (not just the url) so they can be shown
    /// without re-fetching the list they came from.
    pub favorite_channels: Vec<Channel>,
    /// Column widths the operator has dragged wider or narrower, in CSS pixels, keyed by a
    /// pane id such as "desk.board" or "look.form". A pane missing here (a fresh install, or
    /// one added later) just keeps its own built-in default - see ui/src/bits.tsx.
    pub pane_widths: HashMap<String, f64>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            version: "KJV".into(), second_version: Some("HAU".into()), bilingual: false, theme: "evening".into(), song_theme: "hymnboard".into(),
            custom_themes: vec![], logo: Logo::default(), auto_live: false, projector: None, stage: None, microphone: None, hausa_speech: false, setup_done: false, ui_zoom: 1.0,
            require_song_credit: false, channel_history: vec!["https://iptv-org.github.io/iptv/index.m3u".into()], favorite_channels: vec![],
            pane_widths: HashMap::new(),
        }
    }
}
impl Settings {
    pub fn themes(&self) -> Vec<Theme> { let mut t = built_in(); t.extend(self.custom_themes.iter().cloned()); t }
    pub fn theme(&self, id: &str) -> Theme { self.themes().into_iter().find(|t| t.id == id).unwrap_or_default() }
}

const MOST_CHANNEL_HISTORY: usize = 8;

/// Puts `address` at the front of a remembered list, dropping any earlier copy so using one
/// again just moves it up rather than listing it twice, and caps the list the same way
/// `Live::note_recent` caps the recent verses.
pub fn remember(history: &mut Vec<String>, address: &str) {
    history.retain(|a| a != address);
    history.insert(0, address.to_string());
    history.truncate(MOST_CHANNEL_HISTORY);
}

/// Writes to a temporary file, then swaps it in, so a power cut leaves the old file or the new one, never half of one.
pub fn save<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(d) = path.parent() { fs::create_dir_all(d)?; }
    let tmp = path.with_extension("tmp");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(&serde_json::to_vec(value)?)?;
    f.sync_all()?;
    fs::rename(&tmp, path)?;
    Ok(())
}

/// A missing or damaged file gives the default. A damaged one is kept aside as .bad.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    match fs::read(path) {
        Err(_) => T::default(),
        Ok(b) => serde_json::from_slice(&b).unwrap_or_else(|_| {
            let _ = fs::rename(path, path.with_extension("bad"));
            T::default()
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn survives_a_damaged_file() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("settings.json");
        save(&p, &Settings { version: "BSB".into(), ..Default::default() }).unwrap();
        assert_eq!(load::<Settings>(&p).version, "BSB");
        fs::write(&p, "{\"version\": \"W").unwrap();
        assert_eq!(load::<Settings>(&p), Settings::default());
        assert!(p.with_extension("bad").exists());
    }

    #[test]
    fn remembered_addresses_are_newest_first_capped_and_never_repeated() {
        let mut h = vec![];
        for i in 1..=10 { remember(&mut h, &format!("http://x/{i}")); }
        assert_eq!(h.len(), 8);
        assert_eq!(h[0], "http://x/10");

        remember(&mut h, "http://x/10");
        assert_eq!(h.len(), 8);
        assert_eq!(h[0], "http://x/10");

        remember(&mut h, "http://x/5");
        assert_eq!(h[0], "http://x/5");
        assert_eq!(h.iter().filter(|a| *a == "http://x/5").count(), 1);
    }
}
