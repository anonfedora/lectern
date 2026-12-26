# Architecture

```
 mic / mixer ──► lectern-listen (own process, offline)
                      │ JSON lines: partial, final, level, error
                      ▼
 operator window ◄─► Rust app (src-tauri) ──► projector window
   React               │  lectern-core         stage window
                       ├─ bible.db (built in, read only) + bibles.db (imported)
                       ├─ songs.db
                       ├─ services/*.json (one per service)
                       └─ settings.json, stream.json, live.json

 Rust app ──► crates/stream ──► overlay page in OBS
                            └─► obs-websocket: scenes
```

## Parts

| Part | Job | Rule |
|---|---|---|
| `crates/core` | Everything that can be tested without a window | No UI, no network |
| `crates/listen` | Sound to words | Never decides anything about verses |
| `crates/stream` | Words and scenes for OBS | Every call returns at once. Nothing here can delay the projector |
| `src-tauri` | Windows, screens, files, picture search | Thin. Logic belongs in core |
| `ui` operator | What the operator sees and presses | Holds no live state of its own |
| `ui` output, stage | Draw a `Frame` | No React, no decisions |

## From speech to screen

1. `lectern-listen` streams partial text as words arrive.
2. `ear.rs` looks for a reference with `reference.rs`. The reference must hold still for 280 ms, because "John three six" is often on its way to "sixteen".
3. The verse is looked up. If it doesn't exist it was misheard, and nothing happens.
4. The whole chapter becomes a `Deck`, so the next verse needs no lookup.
5. It goes to `preview`, or to `live` when "Put heard verses straight on screen" is on.
6. `App::publish` sends state to the operator and a `Frame` to each output, then saves.

Measured on a 2-core cloud machine: about 0.25 s from the last word to final text, then 0.28 s settling.

## Hausa and English listening

`lectern-listen --both` uses Meta's Omnilingual model (300M) instead of the English streaming one. It hears phrases, not a stream: a pause detector cuts the speech, and while someone keeps talking the last 7 seconds are read now and then. A verse is ready about 1.3 s after the last word, against 0.5 s in English-only mode.

The model writes Hausa by ear and often loses word breaks ("budi matasura daya aya yaya"). So there are two readers:

1. `reference.rs` for well-written text, English or Hausa.
2. `hausa.rs`, only when the first finds nothing. It compares sounds against the shape BOOK, sura, NUMBER, aya, NUMBER and picks the best fit. Without "sura" it must be nearly perfect.

Anything from the second reader is marked `sure: false` and never goes live by itself.

Measured with a Swahili voice reading Hausa, because no Hausa voice was available: of 60 unseen random references, 42 right, 14 missed, 4 with the wrong verse. The whole Hausa Bible (31,002 verses) read as ordinary speech set it off 7 times.

## State

`Live { preview, live, screen, revision }` in `live.rs` is the single truth. Preview can never reach the projector except through `take`, `put_live`, or a click on the live deck. `screen` is `show`, `clear`, `black` or `logo`; any move brings the words back.

## Data

- `verses(version, book, chapter, verse, text)` with a contentless FTS5 index over folded text. Folding maps ɓ ɗ ƙ ƴ to b d k y and drops apostrophes, so "kaunaci" finds "ƙaunaci".
- Books are numbered 1 to 66 everywhere. Names, Hausa names and short forms are in `books.rs`.
- Songs are plain text. An empty line splits slides, `[Chorus]` names a part, and long parts split evenly at four lines.
- JSON files are written to a temporary file and swapped in. A damaged one is set aside as `.bad`.

## Services

- `service.rs` keeps each service in its own file, so a damaged one never takes the others with it. Deleted ones move to `services/deleted`.
- An item is a hymn, reading, picture, notice, heading or part. A part can have a `slot` ("song" or "scripture"): a place a template leaves open.
- `.lectern` files are zips holding the outline, the words of its songs and its pictures. Opening one reuses songs that match exactly.
- The version before this kept a single `service.json`. It is brought in on first start and left in place.

## Security

- The overlay server answers this computer only. In network mode every request needs the key, except the fonts. It checks the Host name, so a web page can't reach it by pointing its own name here.

- The operator window may open files. Output windows may only receive events. A web page on the projector gets no access at all.
- Pictures are downloaded in Rust, checked for type and size, and stored before showing.

## Known limits

- The overlay was tested in Chrome, not inside OBS's Browser source. Scene control was tested with OBS 30.
- macOS and Windows builds have not been run yet. Development so far was on Linux. The included GitHub workflow builds all three.
- Hausa listening has not been tried with a Hausa speaker.
- The recogniser was tested with synthetic British and American voices. Nigerian voices need testing, and probably a tuned model.
- Two 1080p screens were tested. Unplugging a projector during a service was written but not tested.
