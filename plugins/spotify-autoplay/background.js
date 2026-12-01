// Opens Spotify when the island starts (with Windows, usually) and presses
// play once its media session shows up.
//
// The background is on demand: the island runs it when the plugin turns on,
// stops it a few seconds after it goes quiet, and at most after 60 s. So each
// run tries for a while, then leaves an alarm to come back, up to a few times.
// Whether it's done lives in `island.state`, which lasts until the island
// restarts: settings changes and alarms re-run this script, but it only
// presses play once per start.
await island.ready;

/** The desktop install; the Store copy has no fixed path, so it's opened by URI. */
const EXE = "$APPDATA/Spotify/Spotify.exe";
/** Matches the media session of either install. */
const MEDIA_APP = "spotify";
/** How long one run keeps trying (the island stops a run after 60 s). */
const RUN_MS = 45_000;
/** Between two tries within a run (under the island's 5 s idle stop). */
const TRY_EVERY_MS = 2_000;
/** Runs before giving up: about three minutes, for a slow login. */
const MAX_RUNS = 4;

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const isSpotify = (music) => /spotify/i.test(music?.appId ?? "");

/** `{ runs, done }` for this start of the island. */
const state = island.state.get() ?? { runs: 0, done: false };

island.onAlarm(() => {}); // the retry alarm only has to wake this script up

async function finish(why) {
	console.info(`[spotify-autoplay] ${why}`);
	await island.alarms.clearAll();
	await island.state.set({ ...state, done: true });
}

async function run() {
	state.runs += 1;
	await island.state.set(state);

	if (island.settings.get("launch")) {
		const quiet = island.settings.get("quiet");
		try {
			await island.apps.launch(EXE, { quiet }); // no-op when it already runs
		} catch {
			await island.apps.launch("spotify:", { quiet }); // not there: the Store install
		}
	}

	const deadline = Date.now() + RUN_MS;
	while (Date.now() < deadline) {
		const music = await island.providers.get("music");
		if (music?.playing && isSpotify(music)) return finish("Spotify is playing");
		if (music?.playing && island.settings.get("only-if-silent")) {
			return finish(`${music.appName || "something else"} is already playing`);
		}
		if (await island.apps.isRunning(EXE)) {
			// `false` while Spotify hasn't registered its media session yet.
			await island.media.control("play", { app: MEDIA_APP });
		}
		await sleep(TRY_EVERY_MS);
	}

	if (state.runs >= MAX_RUNS) return finish("gave up: Spotify never started playing");
	await island.alarms.create("retry", { delay: 30 });
}

if (!state.done) await run();
