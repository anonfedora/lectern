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
