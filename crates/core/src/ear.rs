//! Decides when something heard is settled enough to act on.
//!
//! The recogniser revises itself as it goes: "john three" → "john three six" →
//! "john three sixteen". Acting at once would flash John 3:6. So a reference must
//! hold still for a moment before it counts, and a later revision replaces it.

use crate::reference::{find_command, find_spoken, Command, Reference};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Heard {
    /// `sure` is false when Hausa was matched by sound. The operator must look before it is shown.
    Reference { reference: Reference, sure: bool },
    Command { command: Command } }

#[derive(Default)]
pub struct Ear {
    waiting: Option<(Heard, u64)>,
    done: Option<Heard>,
    /// Commands already obeyed in this utterance
    words_at_command: usize,
    hausa: bool,
}

const SETTLE_MS: u64 = 280;

impl Ear {
    /// Also match Hausa by sound, for the multilingual recogniser.
    pub fn with_hausa() -> Self { Self { hausa: true, ..Self::default() } }

    /// New words from the recogniser. `now` is any clock in milliseconds.
    pub fn words(&mut self, text: &str, last: bool, now: u64) -> Option<Heard> {
        let count = text.split_whitespace().count();
        let command = (count > self.words_at_command).then(|| find_command(text)).flatten().map(|command| Heard::Command { command });
        let reference = find_spoken(text).pop().filter(|f| f.certain).map(|f| Heard::Reference { reference: f.reference, sure: true })
            .or_else(|| self.hausa.then(|| crate::hausa::find(text)).flatten().map(|reference| Heard::Reference { reference, sure: false }));
        let latest = command.or(reference);
        match latest {
            Some(h) if self.done.as_ref() == Some(&h) && !matches!(h, Heard::Command { .. }) => self.waiting = None,
            Some(h) => if self.waiting.as_ref().map(|w| &w.0) != Some(&h) { self.waiting = Some((h, now)); },
            None => self.waiting = None,
        }
        let out = if last { self.waiting.take().map(|w| w.0) } else { self.tick(now) };
        if let Some(Heard::Command { .. }) = out { self.words_at_command = count; }
        if last { *self = Ear { hausa: self.hausa, ..Ear::default() }; } else if out.is_some() { self.done = out.clone(); }
        out
    }

    /// Call often, so a reference followed by silence still settles.
    pub fn tick(&mut self, now: u64) -> Option<Heard> {
        if self.waiting.as_ref().is_some_and(|w| now.saturating_sub(w.1) >= SETTLE_MS) {
            let h = self.waiting.take().map(|w| w.0);
            self.done = h.clone();
            if matches!(h, Some(Heard::Command { .. })) { self.words_at_command = usize::MAX; }
            return h;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn say(h: Option<Heard>) -> String {
        match h { Some(Heard::Reference { reference, sure }) => format!("{}{}", reference.label(false), if sure { "" } else { "?" }), Some(Heard::Command { command }) => format!("{command:?}"), None => "-".into() }
    }

    #[test]
    fn waits_out_revisions() {
        let mut e = Ear::default();
        assert_eq!(say(e.words("john three six", false, 0)), "-");
        assert_eq!(say(e.words("john three sixteen", false, 120)), "-");
        assert_eq!(say(e.tick(300)), "-");
        assert_eq!(say(e.tick(410)), "John 3:16");
        // More talk doesn't fire it again.
        assert_eq!(say(e.words("john three sixteen for god", false, 900)), "-");
        assert_eq!(say(e.tick(2000)), "-");
        // A new one in the same breath does.
        e.words("john three sixteen for god and romans five eight", false, 2100);
        assert_eq!(say(e.tick(2400)), "Romans 5:8");
        assert_eq!(say(e.words("john three sixteen for god and romans five eight", true, 2500)), "-");
        // The same verse again later, after a pause, counts.
        assert_eq!(say(e.words("john three sixteen", true, 9000)), "John 3:16");
    }

    #[test]
    fn commands_fire_once() {
        let mut e = Ear::default();
        e.words("next verse", false, 0);
        assert_eq!(say(e.tick(300)), "NextVerse");
        assert_eq!(say(e.words("next verse", false, 500)), "-");
        assert_eq!(say(e.tick(900)), "-");
        assert_eq!(say(e.words("next verse", true, 1000)), "-");
        assert_eq!(say(e.words("next verse", true, 5000)), "NextVerse");
    }

    #[test]
    fn hausa_by_sound_is_marked_unsure() {
        let mut e = Ear::with_hausa();
        assert_eq!(say(e.words("bude matta sura daya aya daya", true, 0)), "Matthew 1:1");
        assert_eq!(say(e.words("budi matasura daya aya yaya", true, 10)), "Matthew 1:1?");
        assert_eq!(say(e.words("john three sixteen", true, 20)), "John 3:16");
        assert_eq!(say(Ear::default().words("budi matasura daya aya yaya", true, 10)), "-");
    }

    #[test]
    fn a_bare_chapter_number_is_not_enough() {
        let mut e = Ear::default();
        assert_eq!(say(e.words("john three", true, 0)), "-");
        assert_eq!(say(e.words("john chapter three", true, 10)), "John 3");
    }
}
