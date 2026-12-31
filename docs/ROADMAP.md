# Roadmap

Done: Bible (KJV, BSB, ASV, Hausa), word search, songs, imports, service order, looks, logo, pictures, web pages, notices, projector, stage, English voice, next/previous verse and translation by voice, Hausa typed commands and Hausa listening (first version), restore after a crash, service planner with templates and share files, words overlay for OBS, OBS scene control.

Next, in order:
1. Run on a real Mac with a real projector. Fix what turns up.
2. Record 20 minutes of real sermons in English and in Hausa, with permission. Measure, then tune.
3. FlowCam "You're live" light. See FLOWCAM.md.
4. More hymns, more languages, by asking first: asked Worship Leader App (songs.worshipleaderapp.com — has Littafin Wakoki and Hausa Yara, 650+ Hausa songs) whether Lectern can integrate with their public-domain/Hausa catalogue specifically, since the rest of their catalogue is licensed for their own app, not for redistribution. Waiting to hear back. Surveyed more broadly than just Hausa and English for any other site with a genuinely open hymn catalogue:
   - **opensongbook** (our current online search) and **open-hymnal-json** (MIT, github.com/h1rdr3v2/open-hymnal-json) — real open licenses, but English-only.
   - **Christ In Song API** (api.christinsong.app, Apache-2.0 code, github.com/Faith-UnFeigned/cis-content-api) — a real multilingual hymn API: English, Tswana, Sotho, Chichewa, Shona, Venda, Swahili, Xhosa, Kikuyu, Kinyarwanda, Twi, Afrikaans and a dozen more — but no Hausa, and its own README says "the copyrights for each hymnal belong to the respective publishing houses," so the Apache license covers the API code, not the lyrics. Worth the same ask-first email if we ever want one of its languages.
   - **iHymns** (~20 languages) is explicitly proprietary-licensed.
   - Faith Comes By Hearing / Global Recordings Network have Hausa content, but it's dramatized audio for evangelism, not song text for projection.
   - smallchurchmusic.com's Hausa page and the various hymn-lyric blogs have real Littafin Wakoki text but no stated reuse license.

   If Worship Leader App says no: no open-licensed Hausa hymn source exists yet. Next step would be typing up Littafin Wakoki by hand with real permission from a copy's publisher, same as any other copyrighted text.
5. Quoted verses without a reference ("for God so loved…"), and lyrics that follow the singing.
6. Tune Hausa listening on real recordings. Consider a model trained on Nigerian speech.
7. Phone remote. Signed installers and updates.
8. A live camera or external device feed (a capture card, OBS, a phone streaming app) - full-screen, or as an overlay on top of the live service projection. Scoped, not yet built:

   **Capture.** `getUserMedia()` in the webview, same browser-native approach the channel player already uses for HLS - no new native code, no new Rust command for the video itself. Covers any OS-level camera device, which includes OBS's own Virtual Camera output and most phone-streaming apps' PC client (DroidCam, Iriun, EpocCam and the like all install a virtual webcam). An app that only offers a raw network stream still works if it's MJPEG or HLS over HTTP by reusing "Open a network stream" as-is; **RTSP is out of scope** - no webview decodes it without a native dependency (ffmpeg/gstreamer), which this project deliberately stays without. Needs `NSCameraUsageDescription` + the camera entitlement on macOS (same shape as the existing microphone permission for listening), and a friendly in-app message for the first-run OS permission prompt.

   **Phase 1 - full screen.** Reuse the channel window and its window-management (`src-tauri/src/channels.rs`'s `play`/`hide`, already tested): add a device source alongside the URL source it already plays, so the same "Stop channel" control and projector-positioning logic covers both. A small device picker (`enumerateDevices()`) next to "Open a network stream" in Pictures.

   **Phase 2 - overlay on top of the service projection.** The bigger piece: a new layer in `slide.ts`, the same idea as the logo watermark (corner, size%, opacity) but a live `<video>` instead of a static file - a `CameraOverlay` setting shaped like `Logo`. Each window that shows it (projector, stage, the operator's own preview monitors) calls `getUserMedia()` independently, since a captured stream can't cross webviews without re-encoding. Always muted (the room's own sound system already carries audio; echo otherwise). Open decisions before building this phase: does it hide during Black/Clear the way the logo watermark already does (recommended, for consistency), and is a fixed corner+size enough for v1, or is drag-to-place/resize wanted from the start (more work; recommend starting with corner+size and only adding free placement if that proves too limiting in practice).
