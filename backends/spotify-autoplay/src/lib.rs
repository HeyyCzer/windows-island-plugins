//! Opens Spotify when the island starts (with Windows, usually) and presses
//! play once its media session shows up.
//!
//! The port of `background.js` to a WebAssembly backend. No run limit to
//! work around: the instance stays awake while its timer and its `music`
//! subscription are on, and the host drops it once `finish` turns both off.

// The `island-plugin` crate would hide this line.
wit_bindgen::generate!({ path: "../../wit", world: "backend" });

use std::cell::Cell;

use island::plugin::{apps, log, media, providers, settings, state, timers};
use serde::Deserialize;

/// The desktop install; the Store copy has no fixed path, so it's opened by URI.
const EXE: &str = "$APPDATA/Spotify/Spotify.exe";
/// Matches the media session of either install.
const MEDIA_APP: &str = "spotify";
const TRY_EVERY_MS: u32 = 2_000;
/// About three minutes, for a slow login.
const MAX_TRIES: u32 = 90;

thread_local! {
    static TRIES: Cell<u32> = const { Cell::new(0) };
    static TIMER: Cell<Option<u32>> = const { Cell::new(None) };
}

/// The part of the `music` provider's state this plugin reads.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Music {
    playing: bool,
    app_id: String,
    app_name: String,
}

struct SpotifyAutoplay;

impl Guest for SpotifyAutoplay {
    fn init() {
        // `state` lasts until the island restarts: settings changes wake the
        // backend again, but it only presses play once per start.
        if done() {
            return;
        }

        if setting("launch") {
            let quiet = setting("quiet");
            if apps::launch(EXE, &[], quiet).is_err() {
                // Not there: the Store install.
                let _ = apps::launch("spotify:", &[], quiet);
            }
        }

        if let Err(e) = providers::subscribe("music") {
            return finish(&format!("can't watch the music: {e:?}"));
        }
        if check(providers::get("music").ok().flatten()) {
            return;
        }
        TIMER.set(timers::set_interval(TRY_EVERY_MS).ok());
    }

    fn on_event(event: Event) {
        match event {
            Event::ProviderChanged((id, music)) if id == "music" => {
                check(music);
            }
            Event::Timer(_) => {
                let tries = TRIES.get() + 1;
                TRIES.set(tries);
                if tries > MAX_TRIES {
                    return finish("gave up: Spotify never started playing");
                }
                // `false` while Spotify hasn't registered its media session yet.
                if matches!(apps::is_running(EXE), Ok(true)) {
                    let _ = media::control(media::Action::Play, Some(MEDIA_APP));
                }
            }
            _ => {}
        }
    }
}

/// Finishes when something plays. `true` when it did.
fn check(music: Option<String>) -> bool {
    let Some(music) = music.and_then(|m| serde_json::from_str::<Music>(&m).ok()) else {
        return false;
    };
    if !music.playing {
        return false;
    }
    if music.app_id.to_lowercase().contains(MEDIA_APP) {
        finish("Spotify is playing");
        return true;
    }
    if setting("only-if-silent") {
        let app = if music.app_name.is_empty() { "something else" } else { &music.app_name };
        finish(&format!("{app} is already playing"));
        return true;
    }
    false
}

/// Nothing left pending afterwards, so the host drops the instance.
fn finish(why: &str) {
    log::write(log::Level::Info, why);
    let _ = state::set(r#"{"done":true}"#);
    if let Some(timer) = TIMER.take() {
        timers::clear(timer);
    }
    providers::unsubscribe("music");
}

fn done() -> bool {
    state::get().is_some_and(|s| s.contains(r#""done":true"#))
}

fn setting(key: &str) -> bool {
    settings::get(key).is_some_and(|v| v == "true")
}

export!(SpotifyAutoplay);
