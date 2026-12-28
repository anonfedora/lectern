//! What the projector shows. One small state machine, saved after every change
//! so a restart puts the same slide back on screen.

use crate::reference::Reference;
use crate::theme::{Logo, Theme};
use serde::{Deserialize, Serialize};

/// A reference with its label already worked out, so neither the recent list nor the queue
/// needs to know which Bible version or language it came from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cue {
    pub reference: Reference,
    pub label: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Slide {
    pub body: String,
    /// Second language, shown under or beside the first.
    pub body2: Option<String>,
    /// "John 3:16", or a song section such as "Chorus"
    pub label: String,
    pub label2: Option<String>,
    pub image: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind { #[default] Scripture, Song, Image, Text }

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Deck {
    pub kind: Kind,
    pub title: String,
    pub slides: Vec<Slide>,
    pub index: usize,
    /// Where it came from, so another translation can be swapped in place.
    pub source: serde_json::Value,
}

impl Deck {
    pub fn slide(&self) -> Option<&Slide> { self.slides.get(self.index) }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Screen {
    /// Slide on its background
    #[default] Show,
    /// Background only, words off
    Clear,
    Black,
    Logo,
}

/// A countdown to a fixed moment, e.g. "Starting in" ticking down to the service's start time.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Timer {
    /// Unix seconds it counts down to. The ticking itself happens on the output page, from the clock it's already drawing.
    pub ends: i64,
    pub label: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Live {
    pub preview: Option<Deck>,
    pub live: Option<Deck>,
    pub screen: Screen,
    pub revision: u64,
    /// A notice banner, shown over whatever else is on screen until cleared. Never replaces `live`.
    pub notice: Option<String>,
    /// A countdown clock, shown over whatever else is on screen until cleared. Never replaces `live`.
    pub timer: Option<Timer>,
    /// References shown, newest first, capped — for quick recall. Never shown to the congregation.
    pub recent: Vec<Cue>,
    /// References lined up to read next, in order. Never shown to the congregation.
    pub queue: Vec<Cue>,
}

/// Exactly what an output window needs, and nothing more.
#[derive(Debug, Clone, Serialize)]
pub struct Frame {
    pub revision: u64,
    pub screen: Screen,
    pub kind: Kind,
    pub slide: Option<Slide>,
    pub next: Option<Slide>,
    pub title: String,
    pub position: usize,
    pub total: usize,
    pub theme: Theme,
    pub logo: Logo,
    pub notice: Option<String>,
    pub timer: Option<Timer>,
}

impl Live {
    fn touch(&mut self) { self.revision += 1; }

    pub fn set_preview(&mut self, deck: Deck) { self.preview = Some(clamp(deck)); self.touch(); }

    /// Preview goes to the projector. Preview keeps its place.
    pub fn take(&mut self) -> bool {
        let Some(p) = self.preview.clone() else { return false };
        self.live = Some(p);
        self.screen = Screen::Show;
        self.touch();
        true
    }

    pub fn put_live(&mut self, deck: Deck) {
        let d = clamp(deck);
        self.preview = Some(d.clone());
        self.live = Some(d);
        self.screen = Screen::Show;
        self.touch();
    }

    /// Moves the live slide. Stays put at either end instead of wrapping.
    pub fn step(&mut self, by: i32) -> bool {
        let Some(d) = self.live.as_mut() else { return false };
        let to = d.index as i64 + by as i64;
        if to < 0 || to >= d.slides.len() as i64 { return false; }
        self.go(to as usize)
    }

    pub fn go(&mut self, index: usize) -> bool {
        let Some(d) = self.live.as_mut() else { return false };
        if index >= d.slides.len() { return false; }
        d.index = index;
        // Preview follows when it holds the same thing.
        if let Some(p) = self.preview.as_mut() { if p.title == d.title && p.source == d.source { p.index = index; } }
        self.screen = Screen::Show;
        self.touch();
        true
    }

    pub fn preview_go(&mut self, index: usize) -> bool {
        let Some(d) = self.preview.as_mut() else { return false };
        if index >= d.slides.len() { return false; }
        d.index = index;
        self.touch();
        true
    }

    /// Pressing the same button again brings the slide back.
    pub fn toggle_screen(&mut self, s: Screen) {
        self.screen = if self.screen == s { Screen::Show } else { s };
        self.touch();
    }

    /// A notice sits over whatever is already live; it never touches `live` or `screen`.
    pub fn set_notice(&mut self, text: Option<String>) {
        self.notice = text;
        self.touch();
    }

    /// A timer sits over whatever is already live; it never touches `live` or `screen`.
    pub fn set_timer(&mut self, ends: i64, label: String) {
        self.timer = Some(Timer { ends, label });
        self.touch();
    }

    pub fn clear_timer(&mut self) {
        self.timer = None;
        self.touch();
    }

    /// Newest first, capped, and a reference already at the front doesn't make a second entry.
    pub fn note_recent(&mut self, cue: Cue) {
        if self.recent.first().is_some_and(|c| c.reference == cue.reference) { return; }
        self.recent.retain(|c| c.reference != cue.reference);
        self.recent.insert(0, cue);
        self.recent.truncate(12);
        self.touch();
    }

    pub fn queue_add(&mut self, cue: Cue) { self.queue.push(cue); self.touch(); }

    pub fn queue_remove(&mut self, index: usize) -> Option<Cue> {
        if index >= self.queue.len() { return None; }
        self.touch();
        Some(self.queue.remove(index))
    }

    pub fn frame(&self, theme: &Theme, logo: &Logo) -> Frame {
        let d = self.live.as_ref();
        Frame {
            revision: self.revision,
            screen: self.screen,
            kind: d.map(|d| d.kind).unwrap_or_default(),
            slide: d.and_then(|d| d.slide().cloned()),
            next: d.and_then(|d| d.slides.get(d.index + 1).cloned()),
            title: d.map(|d| d.title.clone()).unwrap_or_default(),
            position: d.map(|d| d.index + 1).unwrap_or(0),
            total: d.map(|d| d.slides.len()).unwrap_or(0),
            theme: theme.clone(),
            logo: logo.clone(),
            notice: self.notice.clone(),
            timer: self.timer.clone(),
        }
    }
}

fn clamp(mut d: Deck) -> Deck { d.index = d.index.min(d.slides.len().saturating_sub(1)); d }

#[cfg(test)]
mod tests {
    use super::*;
    fn deck(n: usize) -> Deck {
        Deck { title: "t".into(), slides: (0..n).map(|i| Slide { body: i.to_string(), ..Default::default() }).collect(), ..Default::default() }
    }

    #[test]
    fn preview_never_reaches_the_projector_by_itself() {
        let mut l = Live::default();
        l.put_live(deck(3));
        let mut other = deck(2);
        other.title = "other".into();
        l.set_preview(other);
        assert_eq!(l.live.as_ref().unwrap().title, "t");
        assert!(l.take());
        assert_eq!(l.live.as_ref().unwrap().title, "other");
    }

    #[test]
    fn stops_at_both_ends() {
        let mut l = Live::default();
        l.put_live(deck(2));
        assert!(!l.step(-1));
        assert!(l.step(1));
        assert!(!l.step(1));
        assert_eq!(l.live.unwrap().index, 1);
    }

    #[test]
    fn black_toggles_and_any_move_brings_words_back() {
        let mut l = Live::default();
        l.put_live(deck(3));
        l.toggle_screen(Screen::Black);
        l.toggle_screen(Screen::Black);
        assert_eq!(l.screen, Screen::Show);
        l.toggle_screen(Screen::Logo);
        l.step(1);
        assert_eq!(l.screen, Screen::Show);
    }

    #[test]
    fn a_notice_sits_over_the_live_slide_without_replacing_it() {
        let mut l = Live::default();
        l.put_live(deck(3));
        l.toggle_screen(Screen::Black);
        l.set_notice(Some("Choir practice moves to Thursday".into()));
        let f = l.frame(&Theme::default(), &Logo::default());
        assert_eq!(f.notice.as_deref(), Some("Choir practice moves to Thursday"));
        // Setting or clearing a notice is not a "move": it leaves the slide and the black screen alone.
        assert_eq!(f.screen, Screen::Black);
        assert!(f.slide.is_some());
        l.set_notice(None);
        assert!(l.frame(&Theme::default(), &Logo::default()).notice.is_none());
    }

    #[test]
    fn a_timer_sits_over_the_live_slide_without_replacing_it() {
        let mut l = Live::default();
        l.put_live(deck(3));
        l.toggle_screen(Screen::Black);
        l.set_timer(1_800_000_000, "Starting in".into());
        let f = l.frame(&Theme::default(), &Logo::default());
        assert_eq!(f.timer.as_ref().unwrap().ends, 1_800_000_000);
        assert_eq!(f.timer.as_ref().unwrap().label, "Starting in");
        // Setting or clearing a timer is not a "move": it leaves the slide and the black screen alone.
        assert_eq!(f.screen, Screen::Black);
        assert!(f.slide.is_some());
        l.clear_timer();
        assert!(l.frame(&Theme::default(), &Logo::default()).timer.is_none());
    }

    fn cue(book: u8, chapter: u16, verse: u16) -> Cue {
        Cue { reference: Reference { book, chapter, verse: Some(verse), verse_end: None }, label: format!("Book {book} {chapter}:{verse}") }
    }

    #[test]
    fn recent_is_newest_first_capped_and_never_repeats_itself() {
        let mut l = Live::default();
        for i in 1..=14 { l.note_recent(cue(43, 3, i)); }
        assert_eq!(l.recent.len(), 12);
        assert_eq!(l.recent[0].reference.verse, Some(14));
        // Noting the same reference again (it's already at the front) doesn't duplicate it.
        let before = l.recent.len();
        l.note_recent(cue(43, 3, 14));
        assert_eq!(l.recent.len(), before);
        // Noting an older one again moves it back to the front instead of living twice.
        l.note_recent(cue(43, 3, 10));
        assert_eq!(l.recent[0].reference.verse, Some(10));
        assert_eq!(l.recent.iter().filter(|c| c.reference.verse == Some(10)).count(), 1);
    }

    #[test]
    fn queue_is_first_in_first_out_and_removing_twice_is_safe() {
        let mut l = Live::default();
        l.queue_add(cue(43, 3, 16));
        l.queue_add(cue(45, 8, 28));
        assert_eq!(l.queue.len(), 2);
        let first = l.queue_remove(0).unwrap();
        assert_eq!(first.reference.chapter, 3);
        assert_eq!(l.queue.len(), 1);
        assert_eq!(l.queue[0].reference.chapter, 8);
        // An index that's no longer there neither panics nor returns something.
        assert!(l.queue_remove(5).is_none());
    }

    #[test]
    fn empty_state_is_safe() {
        let mut l = Live::default();
        assert!(!l.take() && !l.step(1) && !l.go(4));
        let f = l.frame(&Theme::default(), &Logo::default());
        assert!(f.slide.is_none() && f.total == 0);
        l.put_live(Deck { index: 9, ..deck(0) });
        assert!(l.frame(&Theme::default(), &Logo::default()).slide.is_none());
    }
}
