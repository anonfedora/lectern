# Lectern

Church presentation app. Rust workspace, Tauri 2, React operator UI, plain TypeScript output pages. Details: docs/ARCHITECTURE.md. Design rules: docs/DESIGN.md. What's next: docs/ROADMAP.md.

- `npm run setup` once, `npm run dev` to run, `npm test` before and after changes.
- Logic goes in `crates/core` with a test. `src-tauri` stays thin.
- Nothing may block or crash the projector. Output pages only draw a `Frame`.
- `crates/stream` must never block: OBS trouble may not slow the projector.
- Red means live and yellow means ready. Don't use either for anything else.
- New speech phrases: add to the table in `reference.rs` tests, and add an ordinary sentence that must NOT match.
- Never bundle NIV, NKJV, NLT, ESV or modern hymn texts. See NOTICES.md.
- Interface words are plain: no jargon, and errors say what to do.
