# Lectern

Church presentation that listens. Say "John chapter three, verse sixteen" and the verse is ready, or already on screen.
Runs on macOS, Windows and Linux. Built with Rust, Tauri 2 and React.

![The operator window with a verse ready and live, side by side](design/Lectern%20church%20presentation%20app-png/Service%20verse%20on%20screen.png)

## Download

Installers for macOS, Windows and Linux are on the [Releases page](../../releases/latest) — a `.dmg`, `.msi` and `.deb`/`.AppImage`. These builds aren't signed (see [Signing](#signing) below), so your computer will ask you to confirm the first time.

Open Setup after installing: it'll ask to download the speech model (71 MB for English, 365 MB for Hausa and English) right there, with a progress bar — no separate install step, no command line. Bibles and the listening program are already inside the installer.

## Start

For building from source (not needed if you just downloaded an installer above): you need [Rust](https://rustup.rs), [Node 22+](https://nodejs.org), and the [Tauri system requirements](https://v2.tauri.app/start/prerequisites/) (on a Mac: `xcode-select --install`).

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

<table>
<tr>
<td width="50%"><img src="design/Lectern%20church%20presentation%20app-png/Plan%20a%20service.png" alt="Planning a Sunday service: opening, worship and the Word, with times and who leads each part"></td>
<td width="50%"><img src="design/Lectern%20church%20presentation%20app-png/Look%20themes%20and%20logo.png" alt="Choosing a look for scripture: background, lettering, size, and the church logo in a corner"></td>
</tr>
<tr>
<td align="center"><sub>Plan a service, from a template or a blank page</sub></td>
<td align="center"><sub>Make it match your church: colours, lettering, logo</sub></td>
</tr>
</table>

## Notices

Type a notice under **Words**, then press Show. It never takes over the screen: a thin orange bar slides in across the very top, over whatever is already live, which keeps playing/showing untouched underneath. Update changes the wording in place; Hide restores the screen exactly as it was. An optional "hide after" setting clears it on its own.

Right under it, **Countdown** sets a minutes-and-label timer ("Starting in", say) that ticks down in a corner of the projector and stage screen the same way — over whatever's already there, until you press Hide.

## Songs

"Search free hymns online" (under Songs) searches a small public-domain and openly licensed hymn catalogue and imports straight in, already credited. For anything else — a CCLI-licensed modern song, say — paste the words into **New song**, press **Tidy formatting** to straighten out however the headers were written (`CHORUS`, `Verse 2:`, `pre-chorus`, however), and fill in Author or Copyright. Importing a folder, or a CSV/XLSX spreadsheet by column name (with an optional Genre filter, "Gospel" say), tidies every song the same way and skips any that's already in the library — a large library can be narrowed by **Language**, with a count beside each one. Changed your mind about a file you brought in? **Remove songs from a file** matches it against your library and lets you take out just those.

Setup has a switch, "A song can't go live without an author or a copyright note" — turn it on and Lectern simply won't put an uncredited song on screen. 26 built-in looks are there to match it to your church, under Look.

## Say it or type it

| English | Hausa |
|---|---|
| Open Matthew chapter 1 verse 1 | Buɗe Matta sura 1 aya 1 |
| John three sixteen | Yohanna sura ta uku aya ta goma sha shida |
| First Corinthians thirteen four | Korintiyawa ta farko sura goma sha uku aya huɗu |
| Next verse / previous verse | Aya ta gaba / aya ta baya |
| Read in Hausa / read in King James | Karanta da Hausa / karanta a Turanci |

Hooks are optional: "bude" works like "buɗe". Next, previous and translation are voice only. To listen in Hausa, choose Setup, Language spoken, Hausa and English. Next and previous by voice need "Put heard verses straight on screen" turned on.

Quoting a verse from memory works too, even if a word or two isn't quite right — "and ye shall be my witness" still finds Acts 1:8. A quoted verse always waits under Ready; it never goes straight to the screen by itself.

<img src="design/Lectern%20church%20presentation%20app-png/English%20and%20Hausa.png" alt="A verse shown in English and Hausa together, side by side on the projector" width="560">

## Keys

| Key | Does |
|---|---|
| `/` or `⌘K` | Find a verse |
| `Enter` in the search box | Put it on screen |
| `←` `→` | Previous or next slide |
| `B` `C` `L` | Black, clear words, logo. Press again to undo |
| `F11` | Fullscreen the operator window |
| `⌘+` `⌘-` (`Ctrl` on Windows/Linux) | Make the operator window's own text bigger or smaller |
| Click / double-click | Get ready / show |

The projector always fills its own screen on its own, full size, whatever the operator window is doing — see below.

## How it fits together

```mermaid
flowchart LR
    mic(["🎙 mic / mixer"]) --> listen["crates/listen<br/>own process, offline"]
    listen -. "partial · final · level · error" .-> core

    subgraph app["src-tauri — Rust app"]
        core["lectern-core"]
    end

    operator["operator window<br/>React"] <--> app
    app --> projector["projector window"]
    app --> stage["stage window"]
    app --> stream["crates/stream"]
    stream --> overlay["overlay page<br/>in OBS"]
    stream --> obsws["obs-websocket<br/>scene control"]

    core --- bible[("bible.db built in<br/>+ bibles.db imported")]
    core --- songsdb[("songs.db")]
    core --- services[("services/*.json")]
    core --- settings[("settings.json<br/>stream.json · live.json")]
```

| Part | Job |
|---|---|
| `crates/core` | Bible, songs, reference parsing, live state, importers. No UI. Holds all the tests |
| `crates/listen` | The listening program. A separate process, so a crash never reaches the projector |
| `src-tauri` | Windows, screens, picture search. Thin — logic lives in `core` |
| `crates/stream` | Words and scene changes for OBS. Never blocks, so OBS trouble can't slow the projector |
| `ui` operator · `output.html` projector · `stage.html` | `index.html` is what the operator sees; the other two only draw the `Frame` they're given |
| `scripts` | Downloads and builds |

Full details, including how a verse goes from speech to screen: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

What keeps it steady:

- The projector page holds no logic. It draws the frame it is given.
- The operator's own screen stays untouched: the projector opens on whichever screen the operator isn't using, filling it without ever stealing focus or (on a Mac) opening a new Space.
- If a screen is unplugged and plugged back in, or the projector page stops answering for 30 seconds, it's put back where it belongs and reloaded automatically.
- If the listener dies it restarts, up to five times, while the slide stays up.
- Live state is saved after every change and comes back after a crash or power cut.
- Audio is dropped, never queued, if the computer falls behind, so memory stays flat.
- The computer is kept awake while the projector is open.

## Around the app

<table>
<tr>
<td width="33%"><img src="design/Lectern%20church%20presentation%20app-png/Setup.png" alt="Setup screen: language, Bible texts, speech model and inputs"></td>
<td width="33%"><img src="design/Lectern%20church%20presentation%20app-png/Songs.png" alt="Song library with search, and a song's slides split out"></td>
<td width="33%"><img src="design/Lectern%20church%20presentation%20app-png/Stage%20screen.png" alt="The stage monitor: what leads and musicians see, separate from the projector"></td>
</tr>
<tr>
<td align="center"><sub>Setup: Bibles, speech, inputs</sub></td>
<td align="center"><sub>Songs, imported or typed</sub></td>
<td align="center"><sub>A confidence monitor for the stage</sub></td>
</tr>
<tr>
<td width="33%"><img src="design/Lectern%20church%20presentation%20app-png/Stream%20with%20OBS.png" alt="Streaming setup: an overlay in OBS and scene switching over obs-websocket"></td>
<td width="33%"><img src="design/Lectern%20church%20presentation%20app-png/Pictures%20and%20web%20pages.png" alt="Searching free-to-use pictures, and showing a web page on the projector"></td>
<td width="33%"><img src="design/Lectern%20church%20presentation%20app-png/Words%20notices.png" alt="A typed notice or announcement, shown as its own slide"></td>
</tr>
<tr>
<td align="center"><sub>Stream to OBS, scenes and all</sub></td>
<td align="center"><sub>Free pictures, or a web page</sub></td>
<td align="center"><sub>Notices and announcements</sub></td>
</tr>
<tr>
<td width="33%"><img src="design/Lectern%20church%20presentation%20app-png/Network%20stream%20and%20favorites.png" alt="A channel list opened from a pasted M3U address, two starred favorites above it, and addresses opened before remembered as chips"></td>
</tr>
<tr>
<td align="center"><sub>A network stream or channel list, favorited and remembered</sub></td>
</tr>
</table>

A connected camera or capture device — including OBS's own Virtual Camera — projects full-screen the same way, under Pictures → **Show a camera**.

More screenshots are in [`design/`](design).

## Free files it can import

| | Formats |
|---|---|
| Bibles | Zefania XML, OSIS XML, OpenSong Bible, plain `<book><chapter><verse>` XML, USFM (files or zip) |
| Songs | OpenSong, OpenLyrics (OpenLP), ChordPro, plain text |
| Slides | PowerPoint, PDF, Keynote or anything else, exported first as one picture per slide |

A shared Google Docs or Slides link projects too (Pictures → Show a web page) — use Slides' own "Publish to the web" link for a clean view with no editor chrome.

Being free to download doesn't make a text free to project or share. Check each one. See NOTICES.md for what ships with Lectern.

## More

[Manual](docs/MANUAL.md), [architecture](docs/ARCHITECTURE.md), [design](docs/DESIGN.md), [streaming with OBS](docs/STREAMING.md), [connecting FlowCam](docs/FLOWCAM.md), [roadmap](docs/ROADMAP.md), [prompt for continuing with AI](docs/PROMPT.md)

## Signing

These builds aren't signed with a paid developer certificate — that's an Apple Developer Program membership ($99/year) for macOS and a code-signing certificate for Windows, neither of which this project currently has. Without them:

- **macOS**: Gatekeeper says *"Lectern is damaged and can't be opened"* — this isn't really damage, it's what an unsigned app with no notarization ticket looks like once opened from a browser download, and (since macOS Sequoia) right-click → Open no longer offers a way past it. Open **Terminal** and run:

  ```sh
  xattr -cr /Applications/Lectern.app
  ```

  (drag `Lectern.app` from Finder into the Terminal window after typing `xattr -cr ` with a trailing space, if it's somewhere other than `/Applications`). This only removes the quarantine flag on this one app — it doesn't touch Gatekeeper or System Integrity Protection for anything else. Then open Lectern normally.
- **Windows**: SmartScreen says "Windows protected your PC." Click **More info**, then **Run anyway**.
- **Linux**: no warning either way — install the `.deb` normally, or `chmod +x` the `.AppImage` and run it.

None of this is a sign the build was tampered with; it's what every unsigned app looks like on first run. If that changes later, the variables go in [Tauri's signing guide](https://v2.tauri.app/distribute/sign/macos/).

## License

Lectern's own code is [MIT licensed](LICENSE). The Bible texts, fonts and speech models it ships with each carry their own terms — see NOTICES.md.
