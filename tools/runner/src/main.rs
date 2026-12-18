//! A stand-in for the island's plugin runtime: loads a backend component,
//! links the `island:plugin/backend` world with fake implementations, and
//! plays a scenario (Spotify starting, registering its session, playing).

use std::collections::{HashSet, VecDeque};
use std::time::{Duration, Instant};

use wasmtime::component::{Component, HasSelf, Linker, Resource, ResourceTable};
use wasmtime::{Config, Engine, Store, StoreLimits, StoreLimitsBuilder};
use wasmtime_wasi::{WasiCtx, WasiCtxView, WasiView};

wasmtime::component::bindgen!({
    path: "../../wit",
    world: "backend",
    require_store_data_send: true,
});

use self::island::plugin::types::Error;
use self::island::plugin::{
    alarms, apps, browser, clipboard, events, fs, http, log, media, panels, pipe, providers,
    settings, state, storage, timers, types, view,
};
use self::island::plugin::island as island_api;

struct Plugin {
    wasi: WasiCtx,
    table: ResourceTable,
    limits: StoreLimits,
    // Pretend host state.
    state: Option<String>,
    events: VecDeque<Event>,
    timers: HashSet<u32>,
    next_timer: u32,
    subscriptions: HashSet<String>,
    // Pretend world.
    tick: u32,
    spotify_running: bool,
    session_registered: bool,
    playing: bool,
}

impl Plugin {
    /// What keeps an on-demand instance awake.
    fn pending(&self) -> bool {
        !self.events.is_empty() || !self.timers.is_empty() || !self.subscriptions.is_empty()
    }

    fn music(&self) -> String {
        serde_json::json!({
            "available": self.session_registered,
            "playing": self.playing,
            "title": if self.playing { "Song" } else { "" },
            "artist": "", "album": "",
            "appId": if self.session_registered { "Spotify.exe" } else { "" },
            "appName": if self.session_registered { "Spotify" } else { "" },
        })
        .to_string()
    }
}

impl WasiView for Plugin {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView { ctx: &mut self.wasi, table: &mut self.table }
    }
}

fn call(what: &str) {
    println!("  host <- {what}");
}

impl types::Host for Plugin {}
impl events::Host for Plugin {}

impl log::Host for Plugin {
    fn write(&mut self, level: log::Level, message: String) {
        println!("  [plugin {level:?}] {message}");
    }
}

impl storage::Host for Plugin {
    fn get(&mut self, _key: String) -> Option<String> { None }
    fn set(&mut self, _key: String, _value: String) -> Result<(), Error> { Ok(()) }
    fn remove(&mut self, _key: String) {}
    fn keys(&mut self) -> Vec<String> { vec![] }
    fn clear(&mut self) {}
}

impl state::Host for Plugin {
    fn get(&mut self) -> Option<String> { self.state.clone() }
    fn set(&mut self, value: String) -> Result<(), Error> {
        call(&format!("state.set({value})"));
        self.state = Some(value);
        Ok(())
    }
}

impl settings::Host for Plugin {
    fn get(&mut self, key: String) -> Option<String> {
        matches!(key.as_str(), "launch" | "quiet" | "only-if-silent").then(|| "true".into())
    }
    fn all(&mut self) -> String { "{}".into() }
    fn set(&mut self, _key: String, _value: String) -> Result<(), Error> { Ok(()) }
}

impl alarms::Host for Plugin {
    fn create(&mut self, _n: String, _d: Option<u32>, _e: Option<u32>) -> Result<(), Error> { Ok(()) }
    fn all(&mut self) -> Vec<alarms::Alarm> { vec![] }
    fn clear(&mut self, _name: String) {}
    fn clear_all(&mut self) {}
}

impl timers::Host for Plugin {
    fn set_timeout(&mut self, ms: u32) -> Result<u32, Error> { self.set_interval(ms) }
    fn set_interval(&mut self, ms: u32) -> Result<u32, Error> {
        self.next_timer += 1;
        self.timers.insert(self.next_timer);
        call(&format!("timers.set_interval({ms}) = {}", self.next_timer));
        Ok(self.next_timer)
    }
    fn clear(&mut self, id: u32) {
        call(&format!("timers.clear({id})"));
        self.timers.remove(&id);
    }
}

impl view::Host for Plugin {
    fn set(&mut self, module: String, _view: Option<view::ModuleView>) -> Result<(), Error> {
        call(&format!("view.set({module})"));
        Ok(())
    }
}

impl island_api::Host for Plugin {
    fn expand(&mut self, _module: Option<String>) -> Result<(), Error> { Ok(()) }
    fn collapse(&mut self) {}
    fn locale(&mut self) -> String { "pt-BR".into() }
    fn t(&mut self, key: String, _args: Option<String>) -> String { key }
}

impl panels::Host for Plugin {
    fn send(&mut self, _module: Option<String>, _message: String) -> Result<(), Error> { Ok(()) }
    fn open(&mut self) -> Vec<String> { vec![] }
}

impl http::Host for Plugin {
    fn fetch(&mut self, _req: http::Request) -> Result<u32, Error> {
        Err(Error::Denied("network:<host>".into()))
    }
}

impl clipboard::Host for Plugin {
    fn read_text(&mut self) -> Result<Option<String>, Error> { Err(Error::Denied("clipboard:read".into())) }
    fn write_text(&mut self, _text: String) -> Result<(), Error> { Err(Error::Denied("clipboard:write".into())) }
}

impl fs::Host for Plugin {
    fn read_text(&mut self, _path: String) -> Result<String, Error> { Err(Error::Denied("fs:read".into())) }
}

impl browser::Host for Plugin {
    fn open_url(&mut self, _url: String) -> Result<(), Error> { Err(Error::Denied("open-url".into())) }
}

impl apps::Host for Plugin {
    fn launch(&mut self, target: String, _args: Vec<String>, quiet: bool) -> Result<bool, Error> {
        call(&format!("apps.launch({target}, quiet: {quiet})"));
        let started = !self.spotify_running;
        self.spotify_running = true;
        Ok(started)
    }
    fn is_running(&mut self, _target: String) -> Result<bool, Error> { Ok(self.spotify_running) }
}

impl media::Host for Plugin {
    fn control(&mut self, action: media::Action, app: Option<String>) -> Result<bool, Error> {
        call(&format!("media.control({action:?}, {app:?}) = {}", self.session_registered));
        if !self.session_registered {
            return Ok(false);
        }
        self.playing = true;
        if self.subscriptions.contains("music") {
            self.events.push_back(Event::ProviderChanged(("music".into(), Some(self.music()))));
        }
        Ok(true)
    }
}

impl providers::Host for Plugin {
    fn get(&mut self, id: String) -> Result<Option<String>, Error> {
        if id != "music" {
            return Err(Error::Denied(format!("provider:{id}")));
        }
        Ok(Some(self.music()))
    }
    fn subscribe(&mut self, id: String) -> Result<(), Error> {
        call(&format!("providers.subscribe({id})"));
        self.subscriptions.insert(id);
        Ok(())
    }
    fn unsubscribe(&mut self, id: String) {
        call(&format!("providers.unsubscribe({id})"));
        self.subscriptions.remove(&id);
    }
}

impl pipe::Host for Plugin {
    fn connect(&mut self, name: String) -> Result<Resource<pipe::Connection>, Error> {
        Err(Error::Denied(format!("pipe:{name}")))
    }
}

impl pipe::HostConnection for Plugin {
    fn id(&mut self, conn: Resource<pipe::Connection>) -> u32 { conn.rep() }
    fn write(&mut self, _c: Resource<pipe::Connection>, _data: Vec<u8>) -> Result<(), Error> { Ok(()) }
    fn close(&mut self, _c: Resource<pipe::Connection>) {}
    fn drop(&mut self, _c: Resource<pipe::Connection>) -> wasmtime::Result<()> { Ok(()) }
}

fn main() -> wasmtime::Result<()> {
    let path = std::env::args().nth(1).expect("usage: host <backend.wasm>");

    let mut config = Config::new();
    config.epoch_interruption(true);
    let engine = Engine::new(&config)?;

    // Interrupts a guest that runs past its deadline (10 ms ticks).
    let ticker = engine.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(10));
        ticker.increment_epoch();
    });

    let t = Instant::now();
    let component = Component::from_file(&engine, &path)?;
    println!("compile: {:?}", t.elapsed());
    let cwasm = component.serialize()?;
    println!("precompiled (.cwasm): {} KB", cwasm.len() / 1024);

    println!("imports:");
    for (name, _) in component.component_type().imports(&engine) {
        println!("  {name}");
    }

    let mut linker = Linker::<Plugin>::new(&engine);
    // Only what a Rust std guest needs. No preopened folders and no network
    // are granted below, so wasi:filesystem and wasi:sockets reach nothing.
    wasmtime_wasi::p2::add_to_linker_sync(&mut linker)?;
    Backend::add_to_linker::<_, HasSelf<_>>(&mut linker, |p| p)?;

    let plugin = Plugin {
        wasi: WasiCtx::builder().inherit_stdout().inherit_stderr().allow_tcp(false).allow_udp(false).build(),
        table: ResourceTable::new(),
        limits: StoreLimitsBuilder::new().memory_size(64 << 20).build(),
        state: None,
        events: VecDeque::new(),
        timers: HashSet::new(),
        next_timer: 0,
        subscriptions: HashSet::new(),
        tick: 0,
        spotify_running: false,
        session_registered: false,
        playing: false,
    };
    let mut store = Store::new(&engine, plugin);
    store.limiter(|p| &mut p.limits);
    store.set_epoch_deadline(100); // 1 s per call into the guest

    let t = Instant::now();
    let backend = Backend::instantiate(&mut store, &component, &linker)?;
    println!("instantiate: {:?}\n", t.elapsed());

    println!("init()");
    store.set_epoch_deadline(100); // 1 s
    backend.call_init(&mut store)?;

    // The scenario: each timer tick is 2 s in real life.
    while store.data().pending() {
        let event = match store.data_mut().events.pop_front() {
            Some(event) => event,
            None => {
                let p = store.data_mut();
                p.tick += 1;
                if p.tick == 3 {
                    println!("  (Spotify registers its media session)");
                    p.session_registered = true;
                }
                let Some(&id) = p.timers.iter().next() else { break };
                Event::Timer(id)
            }
        };
        println!("on_event({event:?})");
        store.set_epoch_deadline(100);
        backend.call_on_event(&mut store, &event)?;
    }
    println!("\nnothing pending: the host drops the instance");
    Ok(())
}
