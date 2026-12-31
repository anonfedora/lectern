# Manual

Everything the operator screen can do, tab by tab. For how it's built, see [ARCHITECTURE.md](ARCHITECTURE.md). For a two-minute overview, see the [README](../README.md).

## Service — running it

This is where you sit during the service. Four tabs on the left find things to show; the board on the far left is the running order; the right-hand rail is what the congregation sees now and what's ready next. Drag the thin line between any two of these — and between the shelf and the sheet in Plan, or the preview and the form in Look — to give one more room; each one is remembered on its own, so it's back exactly where you left it next time.

- **Scripture**: type a reference ("jn 3:16", "1 cor 13") or words you remember, or just talk — Lectern listens for a spoken reference in English or Hausa. A quoted verse without a reference ("and ye shall be my witness") is found too, as long as most of the words are right; it always waits under **Ready**, never jumping straight to the screen. Every reference you've looked at shows up under **Recent**, on the left, newest first, to find again with one click. The **+** beside any verse in the chapter list adds it to **Queue** on the right — a running order to read next — and clicking a queued verse brings it up under Ready (and off the queue), or the × drops it without using it.
- **Songs**: search your own library — the **Language** dropdown beside the search box shows how many of each you have, and narrows the list to just one — or **Search free hymns online** for a small public-domain/openly-licensed catalogue you can import with one click, already credited. **New song** opens a blank one — paste in lyrics from anywhere you have the right to use them (a hymnal, CCLI SongSelect, your own notes), name the author or copyright holder, and press **Tidy formatting** to straighten out however the chorus/verse headers were written. **Import English/Hausa songs** brings in a folder of OpenSong, OpenLyrics, ChordPro or plain text files, tidied the same way automatically and skipping any that match one already here. **Import from a spreadsheet** reads a CSV or XLSX file by column name — Title, Artist, Lyrics, Language, Genre, in any order, alongside whatever other columns a dataset carries — and an optional genre (such as "Gospel") keeps only matching rows. **Tidy all songs** is a one-time cleanup for a library brought in before tidying was automatic. Changed your mind about a file you imported before? **Remove songs from a file** reads it again the same way and shows exactly which songs in your library match it, to remove just those, nothing else.
- **Pictures**: search free-to-use photos (Openverse only — nothing unlicensed), bring in your own, or show any web page on the projector — a shared Google Docs or Slides link works here too (for a clean, chrome-free view of a Slides deck specifically, use Google's "Publish to the web" link, not a plain share link). **Import a slide show** brings in a PowerPoint, PDF or Keynote presentation: export it as one picture per slide first (every presentation tool and PDF reader can do this), then choose them all at once — it steps through with the same arrows and keys as any other slides, and can be added to the plan like any other item. **Open a network stream** plays a pasted video or HLS address directly, full-screen on the projector — paste a channel list (an M3U playlist, such as a public IPTV directory) instead and every channel in it comes back to search and choose from. The star beside a channel keeps it under **Favorites**, to come back to without re-fetching the list; addresses opened before are remembered too, as a row above the field. **Show a camera** lists every connected camera or capture device — including OBS's own Virtual Camera, or a phone-streaming app's PC-side virtual webcam — and plays whichever one you pick the same way, full-screen and muted (the room's own sound system already carries audio).
- **Words**: type a notice and press **Show**. It becomes a thin orange bar across the very top of the screen, over whatever is already there — the verse, song or picture underneath is never touched, reloaded or resized. **Update** changes the wording while it's showing; **Hide** removes it, restoring the screen exactly as it was. "Hide after (seconds)" clears it on its own once that long has passed; leave it blank to stay until you press Hide. A message too wide for the bar scrolls smoothly rather than wrapping or growing the bar.
- **Countdown**, underneath Words: pick minutes and a label ("Starting in", say) and press **Start**. A small clock counts down in the corner of the projector and stage screen, over whatever is already there, until you press **Hide**. In the last 20 seconds a large, translucent number also counts down in the middle of the screen.

Click an item to get it ready; double-click, press Enter, or "Show on screen" to put it up. `←`/`→` or the arrows move through the current set of slides. `B`, `C`, `L` black the screen, hide just the words, or show the logo — press the same one again to undo. None of this touches the projector until you choose to show something; "ready" only ever shows on your own screen.

If a song can't go live, Setup has a switch for that: "A song can't go live without an author or a copyright note" (see Setup, below) — turn it on and an uncredited song simply won't reach the screen until it's filled in. Getting it *ready* still works; only going live is blocked.

## Plan — preparing a service

Press **New service** to start one from a blank page, a template, or an earlier service (which copies its order but not its specific hymns/readings, where the item was left as an open "slot"). Add hymns, readings, prayers and headings; say who leads each one and how long it runs, and Lectern adds up the times and shows when each item starts. It saves as you type — there's no separate save button.

"Save as a file to share" makes a `.lectern` file (the outline, its songs' words, and its pictures bundled together) for another computer running Lectern. "Make a template from this" turns a service into a reusable starting point. "Print or PDF" opens a clean page in your browser for the pastor or choir.

## Look — how scripture and songs appear

26 built-in looks, or make your own: press **Choose a theme** to open the picker, or edit the current one directly — background (one colour, two, or a picture), lettering (two typefaces, both carrying the Hausa letters ɓ ɗ ƙ ƴ), text and reference colour, biggest size, left or centred, where on the screen, and how it changes: a plain **Fade**, a **Slide** from the side, or an instant **Cut**, each with its own speed. Scripture and songs each remember their own look. Changing a built-in look makes your church's own copy; the original stays as it was.

Add a church logo here too — shown in a corner of every slide, or only when you press **Logo** (`L`). A short, silently looping video works for the corner watermark as well as a still picture; the full-screen Logo button still only shows a picture. **Remove logo** takes it off again entirely.

## Stream — sending words to OBS

Turns on a transparent overlay page (an address you paste into an OBS Browser source) carrying whatever's live, styled separately from the projector — position, size, a dark panel or a shadow behind the words, and whether the second language shows too. Switch verses or hymns off here if you don't have the right to stream them.

"Connect to OBS" (OBS's own WebSocket server, with its password) lets Lectern switch OBS scenes by itself when the kind of thing on screen changes — a scene for scripture, one for hymns, one for pictures/notices, one for nothing on screen — or you can jump to any scene by hand. See [STREAMING.md](STREAMING.md) for the full OBS setup.

## Setup

- **Screens**: choose which connected display is the projector, and which (if any) is the stage monitor (large words, the next slide, and a clock — for the preacher and musicians, never the congregation).
- **Listening**: see "Installing the speech model" just below.
- **Bibles**: the versions on this computer, and importing more (Zefania, OSIS, OpenSong, USFM) — check you're allowed to project a translation before adding it. A free file's own metadata sometimes only gives a generic code ("EN") where the real translation name belongs; **Rename** fixes an imported version's code and name without re-importing it.
- **Interface**: text size for the operator window itself (takes effect immediately, remembered next launch), and the song-credit switch described above.

Nothing heard is ever sent anywhere — sound is understood entirely on this computer.

### Installing the speech model

Voice needs a speech model, and it isn't bundled into the installer — it's too big, and English and Hausa are different downloads. The first time, **Setup → Listening** walks you through it.

1. Choose **Language spoken**: English alone answers soonest; "Hausa and English" uses a different, bigger model that understands both, slower to answer but needed for Hausa. If that language's model isn't on this computer yet, a prompt appears right there, naming the download size:

   ![Setup showing "The Hausa speech model isn't installed yet" with a Download it (365 MB) button](img/speech-model-prompt.png)

2. Press **Download it**. A progress bar fills in place — no separate window, nothing to watch in a terminal:

   ![The same spot now reading "Downloading the Hausa and English model (365 MB)…" with a progress bar partway across](img/speech-model-downloading.png)

3. When it finishes, the prompt is simply gone and **Test it** is ready to use immediately — no restart. If the download drops partway (a lost connection, say), the prompt reappears and pressing it again starts over.

Choose which input hears you under **Listen to** — a cable from the mixer always beats a room microphone, built-in laptop mics worst of all. "Put heard verses straight on screen" sends confident matches live by themselves; unsure ones (Hausa heard by sound, or a quoted verse) always wait for you under Ready.

## Keys

| Key | Does |
|---|---|
| `/` or `⌘K`/`Ctrl K` | Find a verse |
| `Enter` in the search box | Put it on screen |
| `←` `→` | Previous or next slide |
| `B` `C` `L` | Black, clear words, logo. Press again to undo |
| `F11` | Fullscreen the operator window |
| `⌘+` `⌘-` (`Ctrl` on Windows/Linux) | Make the operator window's own text bigger or smaller |
| Click / double-click | Get ready / show |

## If something isn't heard right

Lectern's speech recognition hasn't been tuned on real Nigerian-accented recordings yet — it's an honest, known limit, not a hidden one. Two different things can go wrong, and telling them apart matters:

1. **It mishears the words themselves** — a book name or number comes out as something else entirely ("Romans" heard as "rumours"). Tell whoever maintains your copy of Lectern the exact phrase and what it should have been; this is usually a small, safe fix.
2. **It hears you right, but doesn't act** — the phrasing just isn't one Lectern recognises yet (an ordinal like "chapter fourth" instead of "chapter four", say). Same fix, different kind.

Either way, the scrolling text at the top of the operator bar is the actual live transcript — watch it while you talk to see exactly what's being heard, which tells you which of the two you're looking at.

If recognition seems poor across the board rather than on specific words, check **Setup → Listening → Listen to** first — input quality (a mixer feed vs. a built-in laptop mic) affects accuracy more than anything else.

With **Language spoken: Hausa and English**, the model understands 1,600 languages at once with no way to tell it which one you mean — unclear audio can make it guess an entirely different one and answer in its script instead of yours. Lectern now only ever accepts Latin-script answers (English or Hausa's ɓ ɗ ƙ ƴ); anything else — Arabic script has been seen — is treated as nothing heard, rather than shown on screen.
