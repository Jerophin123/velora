# 2. TypeScript types are generated from Rust

**Status:** accepted

Hand-written copies of Rust types drift apart without warning. `ts-rs` generates them during
`cargo test`, and CI fails when the committed files differ. `ts-rs` is enabled only in tests, so it
is not part of the application.

Command names and arguments are still listed by hand in `bridge.ts`. `tauri-specta` would generate
those too, but it has no stable release; reconsider it when it does.
