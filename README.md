# Lectern

Church presentation that listens. Say "John chapter three, verse sixteen" and the verse is ready, or already on screen.
Runs on macOS, Windows and Linux. Built with Rust, Tauri 2 and React.

## Start

You need [Rust](https://rustup.rs), [Node 22+](https://nodejs.org), and the [Tauri system requirements](https://v2.tauri.app/start/prerequisites/) (on a Mac: `xcode-select --install`).

```sh
npm install
npm run setup    # Bibles, speech model, listening program. Downloads about 350 MB once.
npm run hausa-voice  # optional: listen in Hausa too. 290 MB, once
npm run dev      # run it
npm run build    # make the .dmg, .msi or .deb
npm test
```

`npm run setup` takes the complete Hausa Bible from eBible.org. If that site can't be reached it uses a fallback copy that lacks about 85 verses. Run `rm -rf .sources && npm run bibles` later to get the full text.

To rehearse with a recorded sermon: `LECTERN_WAV=/path/to/sermon.wav npm run dev`, then press Listen. The file must be a 16-bit mono WAV.

## Plan a service

Press **Plan**, then **New service**. Start from a template, an earlier service or a blank page. Add hymns, readings, prayers and headings, who leads and how long. It saves by itself. "Save as a file to share" makes a `.lectern` file for another computer, and "Print or PDF" makes a page for the pastor and choir.

## Say it or type it

| English | Hausa |
|---|---|
| Open Matthew chapter 1 verse 1 | Buɗe Matta sura 1 aya 1 |
| John three sixteen | Yohanna sura ta uku aya ta goma sha shida |
| First Corinthians thirteen four | Korintiyawa ta farko sura goma sha uku aya huɗu |
| Next verse / previous verse | Aya ta gaba / aya ta baya |
| Read in Hausa / read in King James | Karanta da Hausa / karanta a Turanci |

Hooks are optional: "bude" works like "buɗe". Next, previous and translation are voice only. To listen in Hausa, choose Setup, Language spoken, Hausa and English. Next and previous by voice need "Put heard verses straight on screen" turned on.

## Keys

| Key | Does |
|---|---|
| `/` or `⌘K` | Find a verse |
| `Enter` in the search box | Put it on screen |
| `←` `→` | Previous or next slide |
| `B` `C` `L` | Black, clear words, logo. Press again to undo |
| Click / double-click | Get ready / show |

## How it fits together

```
crates/core     Bible, songs, reference parsing, live state, importers. No UI. All the tests.
crates/listen   The listening program. A separate process, so a crash never reaches the projector.
src-tauri       Windows, screens, commands, picture search.
crates/stream   Words and scene changes for OBS.
ui              index.html operator · output.html projector (no React) · stage.html
scripts         Downloads and builds
```

What keeps it steady:

- The projector page holds no logic. It draws the frame it is given.
- If the listener dies it restarts, up to five times, while the slide stays up.
- If the projector page stops answering for 30 seconds it is reloaded with the same slide.
- Live state is saved after every change and comes back after a crash or power cut.
- Audio is dropped, never queued, if the computer falls behind, so memory stays flat.
- The computer is kept awake while the projector is open.

## Free files it can import

| | Formats |
|---|---|
| Bibles | Zefania XML, OSIS XML, OpenSong Bible, plain `<book><chapter><verse>` XML, USFM (files or zip) |
| Songs | OpenSong, OpenLyrics (OpenLP), ChordPro, plain text |

Being free to download doesn't make a text free to project or share. Check each one. See NOTICES.md for what ships with Lectern.

## More

[Architecture](docs/ARCHITECTURE.md), [design](docs/DESIGN.md), [streaming with OBS](docs/STREAMING.md), [connecting FlowCam](docs/FLOWCAM.md), [roadmap](docs/ROADMAP.md), [prompt for continuing with AI](docs/PROMPT.md)

## Signing

macOS and Windows warn about unsigned apps. For the Mac you need an Apple Developer account; set the variables in [Tauri's signing guide](https://v2.tauri.app/distribute/sign/macos/).
