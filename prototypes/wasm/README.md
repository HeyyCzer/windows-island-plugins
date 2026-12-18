# WebAssembly backends (prototype)

A prototype of plugin backends in WebAssembly, the SDK 1.2 proposal in the app's
[`docs/plugins/backend.md`](https://github.com/HeyyCzer/windows-island/blob/main/docs/plugins/backend.md).
**The app doesn't load these yet.** This folder sits outside `plugins/` so the checks and releases skip it.

| Folder | What it is |
|---|---|
| `wit/plugin.wit` | Copy of the draft `island:plugin` world. The app's `src-tauri/wit/plugin.wit` is the source of truth |
| `spotify-autoplay/` | `plugins/spotify-autoplay` ported to a Rust backend |
| `runner/` | A stand-in for the app's plugin runtime: links the world with fake implementations and plays a scenario (Spotify starting, registering its media session, playing) |

## Try it

Needs the `wasm32-wasip2` target: `rustup target add wasm32-wasip2`.

```sh
cargo build --release -p spotify-autoplay --target wasm32-wasip2
cp target/wasm32-wasip2/release/spotify_autoplay.wasm spotify-autoplay/backend.wasm
cargo run --release -p runner -- spotify-autoplay/backend.wasm
```
