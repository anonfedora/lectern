# Streaming with OBS

OBS does the video. Lectern supplies the words and can change scenes. Neither can stop the other: if OBS closes, the projector carries on, and if Lectern closes, the words leave the stream within about 12 seconds.

```
FlowCam phones ─► FlowCam plugin ─┐
HDMI camera ─► capture card ──────┼─► OBS ─► YouTube / Facebook, and a recording
Mixer sound ──────────────────────┤    ▲
Lectern words (web page) ─────────┘    └── Lectern changes scenes
```

## Set up once

1. **Lectern:** Stream, turn on "Send words to OBS", press Copy. "Place" defaults to "Bottom of the picture" — a caption box centred near the bottom of the frame, over the camera, for both Bible verses and songs. "Top of the picture" and "Whole picture, same as the projector" are the other choices.
2. **OBS:** in your camera scene, Sources, +, Browser. Paste the address. Width 1920, height 1080. Leave the custom CSS as it is. Drag it above the camera in the list.
3. **OBS:** Tools, WebSocket Server Settings, turn on "Enable WebSocket server". Press Show Connect Info and copy the password.
4. **Lectern:** Stream, turn on "Connect to OBS", paste the password and press Save password.
5. Turn on "Change scenes by themselves" and choose a scene for verses, hymns and nothing.

Scenes that work well:

| Scene | Contains |
|---|---|
| Camera | FlowCam, church logo |
| Camera with words | FlowCam, Lectern words |
| Full screen words | Lectern words, with `?look=full` added to the address (`&look=full` if the address already has a key) |
| Starting soon | A picture and music you may stream |

## OBS on another computer

Turn on "OBS is on another computer". The address changes to this computer's network address with a key in it. For scene control, type the OBS computer's address under "OBS computer". The operating system may ask to allow Lectern through its firewall. The connection is not encrypted, so use the church's own network, not guest Wi-Fi.

## On the day

- Phone on USB and charging. Sound from the mixer.
- Record in OBS as well as streaming.
- Watch the stream on a second phone before the service starts.
- Turn off "Hymns and songs" for songs you may project but not stream.

## How it is built

| Part | Where |
|---|---|
| Overlay server, page and fonts | `crates/stream/src/overlay.rs`, `assets/overlay.html` |
| obs-websocket 5 client, scene rules | `crates/stream/src/obs.rs` |
| Settings and wiring | `src-tauri/src/stream.rs` |

`GET /overlay` is the page. `GET /events` is a server-sent event stream of the current words, with a heartbeat every 4 seconds. The OBS password is kept in `stream.json`, readable only by this user on macOS and Linux.
