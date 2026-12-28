//! Listens to a microphone or mixer input and prints what it hears, one JSON object per line:
//!   {"t":"ready"} {"t":"partial","text":…} {"t":"final","text":…} {"t":"level","v":0.0-1.0} {"t":"error","message":…}
//!
//! It is a separate program on purpose. If the recogniser ever crashes, the
//! projector doesn't notice and the app simply starts this again.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use serde_json::json;
use sherpa_onnx::{LinearResampler, OfflineRecognizer, OfflineRecognizerConfig, OnlineRecognizer, OnlineRecognizerConfig, VadModelConfig, VoiceActivityDetector, Wave};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, RecvTimeoutError, SyncSender};
use std::time::{Duration, Instant};

const HOTWORDS: &str = include_str!("../hotwords.txt");

fn say(v: serde_json::Value) {
    let mut o = std::io::stdout().lock();
    // The app has gone: so should we.
    if writeln!(o, "{v}").and_then(|_| o.flush()).is_err() { std::process::exit(0); }
}
fn fail(message: impl std::fmt::Display) -> ! {
    say(json!({"t": "error", "message": message.to_string()}));
    std::process::exit(1)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    if args.iter().any(|a| a == "--list") { return list(); }
    let model = opt("--model").map(PathBuf::from).unwrap_or_else(|| fail("No speech model given."));
    // Hausa and English together, or English alone, which answers sooner.
    let both = args.iter().any(|a| a == "--both");
    let mut s = if both { Session::both(&model) } else { Session::english(recogniser(&model)) };
    if let Some(wav) = opt("--wav") { return from_wav(&mut s, &wav, args.iter().any(|a| a == "--realtime")); }

    // Closed stdin means the app has quit or crashed.
    std::thread::spawn(|| {
        let mut b = [0u8; 64];
        while !matches!(std::io::stdin().read(&mut b), Ok(0) | Err(_)) {}
        std::process::exit(0);
    });

    let host = cpal::default_host();
    let wanted = opt("--device");
    let device = match &wanted {
        Some(n) => host.input_devices().ok().and_then(|mut d| d.find(|d| label(d) == *n)).unwrap_or_else(|| fail(format!("“{n}” isn’t connected. Choose another input."))),
        None => host.default_input_device().unwrap_or_else(|| fail("No microphone or audio input found.")),
    };
    let supported = device.default_input_config().unwrap_or_else(|e| fail(format!("Can’t use this input: {e}")));
    let (rate, channels) = (supported.sample_rate() as i32, supported.channels() as usize);
    // Bounded: if the computer falls behind, old audio is dropped and memory stays flat.
    let (tx, rx) = sync_channel::<Vec<f32>>(200);
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let stream = match format {
        SampleFormat::F32 => open::<f32>(&device, config, channels, tx),
        SampleFormat::I16 => open::<i16>(&device, config, channels, tx),
        SampleFormat::I32 => open::<i32>(&device, config, channels, tx),
        SampleFormat::U16 => open::<u16>(&device, config, channels, tx),
        SampleFormat::U8 => open::<u8>(&device, config, channels, tx),
        f => fail(format!("This input uses an unsupported format ({f:?}).")),
    }
    .unwrap_or_else(|e| fail(format!("Can’t open this input: {e}")));
    stream.play().unwrap_or_else(|e| fail(format!("Can’t start this input: {e}")));
    say(json!({"t": "ready", "device": label(&device)}));

    loop {
        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(a) => s.feed(rate, &a),
            Err(RecvTimeoutError::Timeout) => fail("The audio input stopped sending sound."),
            Err(RecvTimeoutError::Disconnected) => fail("The audio input was disconnected."),
        }
    }
}

fn label(d: &cpal::Device) -> String { d.description().map(|x| x.name().to_string()).unwrap_or_default() }

fn list() {
    let host = cpal::default_host();
    let mut names: Vec<String> = host.input_devices().map(|d| d.map(|d| label(&d)).filter(|n| !n.is_empty()).collect()).unwrap_or_default();
    names.dedup();
    say(json!({"t": "devices", "names": names, "default": host.default_input_device().map(|d| label(&d))}));
}

fn open<T: SizedSample>(d: &cpal::Device, c: cpal::StreamConfig, channels: usize, tx: SyncSender<Vec<f32>>) -> Result<cpal::Stream, cpal::Error>
where f32: FromSample<T> {
    d.build_input_stream(
        c,
        move |data: &[T], _: &_| {
            let mono = data.chunks(channels.max(1)).map(|f| f.iter().map(|s| f32::from_sample_(*s)).sum::<f32>() / f.len() as f32).collect();
            let _ = tx.try_send(mono);
        },
        |e| eprintln!("audio: {e}"),
        None,
    )
}

fn recogniser(dir: &Path) -> OnlineRecognizer {
    let find = |part: &str| -> Option<String> {
        let mut f: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path())
            .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(part)) && p.extension().is_some_and(|e| e == "onnx")).collect();
        // Smaller int8 files first. Same words, less work for the computer.
        f.sort_by_key(|p| !p.to_string_lossy().contains("int8"));
        f.first().map(|p| p.to_string_lossy().into_owned())
    };
    let missing = || fail("The speech model isn’t installed. Run: npm run speech-model");
    let mut c = OnlineRecognizerConfig::default();
    c.model_config.transducer.encoder = Some(find("encoder").unwrap_or_else(missing));
    c.model_config.transducer.decoder = Some(find("decoder").unwrap_or_else(missing));
    c.model_config.transducer.joiner = Some(find("joiner").unwrap_or_else(missing));
    c.model_config.tokens = Some(dir.join("tokens.txt").to_string_lossy().into_owned());
    c.model_config.num_threads = 2;
    c.decoding_method = Some("modified_beam_search".into());
    c.max_active_paths = 4;
    // Lean towards Bible book names when a word could be heard two ways.
    let vocab = dir.join("bpe.vocab");
    if vocab.exists() {
        c.model_config.modeling_unit = Some("bpe".into());
        c.model_config.bpe_vocab = Some(vocab.to_string_lossy().into_owned());
        c.hotwords_buf = Some(HOTWORDS.as_bytes().to_vec());
        c.hotwords_score = std::env::var("LECTERN_HOTWORDS").ok().and_then(|v| v.parse().ok()).unwrap_or(1.5);
    }
    c.enable_endpoint = true;
    c.rule1_min_trailing_silence = 2.4;
    c.rule2_min_trailing_silence = 1.0;
    c.rule3_min_utterance_length = 20.0;
    OnlineRecognizer::create(&c).unwrap_or_else(|| fail("The speech model is damaged. Run: npm run speech-model"))
}

/// Boosts quiet input (a laptop's own microphone, say) toward a level the recogniser hears
/// clearly, without blasting a sudden loud sound. Quick to turn down, slow to turn up, so one
/// loud word doesn't leave the next quiet one over-boosted, and one quiet gap doesn't spike the
/// gain. `envelope` carries the running level from one call to the next.
fn agc(a: &[f32], envelope: &mut f32) -> Vec<f32> {
    const TARGET: f32 = 0.2;
    const MAX_GAIN: f32 = 6.0;
    const ATTACK: f32 = 0.3;
    const RELEASE: f32 = 0.02;
    let peak = a.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    *envelope += (peak - *envelope) * if peak > *envelope { ATTACK } else { RELEASE };
    let gain = (TARGET / envelope.max(0.01)).clamp(1.0, MAX_GAIN);
    a.iter().map(|s| (s * gain).clamp(-1.0, 1.0)).collect()
}

/// Basic Latin through IPA Extensions: plain English letters, and Hausa's ɓ ɗ ƙ ƴ. Digits,
/// spaces and punctuation are script-neutral and always allowed through.
fn in_expected_script(s: &str) -> bool { s.chars().filter(|c| c.is_alphabetic()).all(|c| (c as u32) <= 0x2AF) }

struct Session { ear: Ear, last: String, level_at: Instant, peak: f32, agc: f32 }

enum Ear {
    English { rec: OnlineRecognizer, stream: sherpa_onnx::OnlineStream },
    Both(Box<Both>),
}

/// The multilingual model hears whole phrases, not a stream. So we wait for a pause,
/// and while someone keeps talking we look at the last few seconds now and then.
struct Both { rec: OfflineRecognizer, vad: VoiceActivityDetector, resample: Option<(i32, LinearResampler)>, wait: Vec<f32>, recent: Vec<f32>, new: usize, gap: usize }

const RATE: usize = 16_000;
const WINDOW: usize = 7 * RATE;

impl Session {
    fn with(ear: Ear) -> Self { Self { ear, last: String::new(), level_at: Instant::now(), peak: 0.0, agc: 0.0 } }
    fn english(rec: OnlineRecognizer) -> Self { let stream = rec.create_stream(); Self::with(Ear::English { rec, stream }) }

    fn both(dir: &Path) -> Self {
        let file = |n: &str| { let p = dir.join(n); if !p.exists() { fail("The Hausa speech model isn’t installed. Run: npm run hausa-voice") } Some(p.to_string_lossy().into_owned()) };
        let mut c = OfflineRecognizerConfig::default();
        c.model_config.omnilingual.model = file("model.int8.onnx");
        c.model_config.tokens = file("tokens.txt");
        c.model_config.num_threads = 2;
        let rec = OfflineRecognizer::create(&c).unwrap_or_else(|| fail("The Hausa speech model is damaged. Run: npm run hausa-voice"));
        let mut v = VadModelConfig::default();
        v.silero_vad.model = file("silero_vad.onnx");
        v.silero_vad.threshold = 0.4;
        v.silero_vad.min_silence_duration = 0.45;
        v.silero_vad.min_speech_duration = 0.25;
        v.silero_vad.window_size = 512;
        v.silero_vad.max_speech_duration = 12.0;
        v.sample_rate = RATE as i32;
        v.num_threads = 1;
        let vad = VoiceActivityDetector::create(&v, 30.0).unwrap_or_else(|| fail("The Hausa speech model is damaged. Run: npm run hausa-voice"));
        Self::with(Ear::Both(Box::new(Both { rec, vad, resample: None, wait: vec![], recent: vec![], new: 0, gap: RATE })))
    }

    fn feed(&mut self, rate: i32, a: &[f32]) {
        // The meter shows the true signal; only the copy fed to the recogniser is boosted.
        self.peak = a.iter().fold(self.peak, |m, s| m.max(s.abs()));
        if self.level_at.elapsed() > Duration::from_millis(120) {
            say(json!({"t": "level", "v": (self.peak.min(1.0) * 100.0).round() / 100.0}));
            self.peak = 0.0;
            self.level_at = Instant::now();
        }
        let boosted = agc(a, &mut self.agc);
        match &mut self.ear {
            Ear::English { stream, .. } => stream.accept_waveform(rate, &boosted),
            Ear::Both(b) => b.take_in(rate, &boosted),
        }
        self.drain();
    }

    fn drain(&mut self) {
        let (text, end) = match &mut self.ear {
            Ear::English { rec, stream } => {
                while rec.is_ready(stream) { rec.decode(stream); }
                let text = rec.get_result(stream).map(|r| r.text.trim().to_lowercase()).unwrap_or_default();
                let end = rec.is_endpoint(stream);
                if end { rec.reset(stream); }
                (text, end)
            }
            Ear::Both(b) => match b.hear() { Some(x) => x, None => return },
        };
        if !text.is_empty() && text != self.last && !end { say(json!({"t": "partial", "text": text})); self.last = text.clone(); }
        if end {
            if !text.is_empty() { say(json!({"t": "final", "text": text})); }
            self.last.clear();
        }
    }

    fn finish(&mut self) {
        match &mut self.ear {
            Ear::English { stream, .. } => stream.input_finished(),
            Ear::Both(b) => b.vad.flush(),
        }
        self.drain();
        if !self.last.is_empty() { say(json!({"t": "final", "text": self.last})); }
    }
}

impl Both {
    fn take_in(&mut self, rate: i32, a: &[f32]) {
        if rate as usize == RATE { self.wait.extend_from_slice(a); } else {
            if self.resample.as_ref().map(|r| r.0) != Some(rate) { self.resample = LinearResampler::create(rate, RATE as i32).map(|r| (rate, r)); }
            if let Some((_, r)) = &self.resample { self.wait.extend(r.resample(a, false)); }
        }
        let whole = self.wait.len() / 512 * 512;
        for w in self.wait[..whole].chunks(512) { self.vad.accept_waveform(w); }
        self.recent.extend_from_slice(&self.wait[..whole]);
        self.new += whole;
        self.wait.drain(..whole);
        if self.recent.len() > WINDOW { let cut = self.recent.len() - WINDOW; self.recent.drain(..cut); }
    }

    fn read(&self, a: &[f32]) -> String {
        let s = self.rec.create_stream();
        s.accept_waveform(RATE as i32, a);
        self.rec.decode(&s);
        let text = s.get_result().map(|r| r.text.trim().to_lowercase()).unwrap_or_default();
        // This model answers in whichever of its 1600 languages it guesses, with no way to tell
        // it we only ever mean English or Hausa. Unclear or heavily-accented audio can make it
        // guess a completely different script — so anything outside Latin script (which covers
        // English and Hausa's ɓɗƙƴ) is a wrong guess, not an answer, and is treated as silence.
        if in_expected_script(&text) { text } else { String::new() }
    }

    /// (words, whether the speaker has paused), when there is something new to say.
    fn hear(&mut self) -> Option<(String, bool)> {
        if let Some(seg) = self.vad.front() {
            let text = self.read(seg.samples());
            self.vad.pop();
            self.recent.clear();
            self.new = 0;
            return Some((text, true));
        }
        if !self.vad.detected() { if self.recent.len() > RATE / 2 { let cut = self.recent.len() - RATE / 2; self.recent.drain(..cut); } self.new = 0; return None; }
        if self.new < self.gap || self.recent.len() < RATE { return None; }
        let began = Instant::now();
        let text = self.read(&self.recent);
        // On a slow computer, look less often, so we never fall behind the preacher.
        self.gap = ((began.elapsed().as_secs_f32() * 3.0).clamp(0.9, 6.0) * RATE as f32) as usize;
        self.new = 0;
        Some((text, false))
    }
}

/// Plays a recording through the recogniser. For testing with a real sermon.
fn from_wav(s: &mut Session, path: &str, realtime: bool) {
    let w = Wave::read(path).unwrap_or_else(|| fail(format!("Can’t read {path}")));
    let step = (w.sample_rate() / 20).max(1) as usize;
    let start = Instant::now();
    say(json!({"t": "ready", "device": path}));
    for (i, c) in w.samples().chunks(step).enumerate() {
        s.feed(w.sample_rate(), c);
        if realtime {
            let due = Duration::from_millis(50 * (i as u64 + 1));
            if let Some(d) = due.checked_sub(start.elapsed()) { std::thread::sleep(d); }
        }
    }
    s.feed(w.sample_rate(), &vec![0.0; w.sample_rate() as usize]);
    s.finish();
    eprintln!("{:.2}s of audio in {:.2}s", w.samples().len() as f32 / w.sample_rate() as f32, start.elapsed().as_secs_f32());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_a_script_other_than_english_or_hausa() {
        assert!(in_expected_script("romans three twenty three"));
        assert!(in_expected_script("ɓuɗe littafin romawa sura uku aya ashirin da uku")); // Hausa
        assert!(in_expected_script("psalm 23:1 — the lord is my shepherd."));
        // The omnilingual model guessing a different language entirely must not pass through.
        assert!(!in_expected_script("افتح رومية الاصحاح الثالث")); // Arabic
        assert!(!in_expected_script("romans three ثلاثة وعشرون")); // mixed: one wrong-script word is enough
    }

    #[test]
    fn agc_lifts_a_quiet_voice_without_blasting_a_loud_one() {
        let mut env = 0.0;
        // A quiet laptop mic: real speech, but barely above a whisper in amplitude.
        let quiet = vec![0.02; 320];
        let mut last = agc(&quiet, &mut env);
        for _ in 0..50 { last = agc(&quiet, &mut env); }
        let level = last.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!((0.1..=0.3).contains(&level), "boosted level was {level}, expected near the 0.2 target");

        // A sudden loud sound right after: gain should fall fast, never clipping past 1.0.
        let loud = vec![0.9; 320];
        let boosted_loud = agc(&loud, &mut env);
        assert!(boosted_loud.iter().all(|s| s.abs() <= 1.0));

        // True silence stays silent, whatever the gain.
        let silence = vec![0.0; 320];
        assert!(agc(&silence, &mut env).iter().all(|s| *s == 0.0));
    }
}
