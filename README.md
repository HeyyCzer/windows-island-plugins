# Island for Windows: official plugins

Plugins for [Island for Windows](https://github.com/HeyyCzer/windows-island), installed from the app's marketplace.

## Installing

Settings → Plugins → Sources → add `HeyyCzer/windows-island-plugins`. Every plugin below shows up in the marketplace.

| Plugin | What it does | Permissions |
|---|---|---|
| [`spotify-autoplay`](plugins/spotify-autoplay) | Opens Spotify when the island starts with Windows and plays where you left off | Open Spotify, control media, read the music module |

## Developing

Plugins are written against the SDK in the app's repository: read [`docs/plugins/`](https://github.com/HeyyCzer/windows-island/tree/main/docs/plugins) first. With both repositories side by side:

```sh
# check one plugin
node ../windows-dynamic-island/packages/plugin-sdk/cli.mjs validate plugins/spotify-autoplay

# load them in the app's browser preview, next to the examples
cd ../windows-dynamic-island && ISLAND_PLUGIN_SOURCES=../windows-island-plugins bun run dev
```

In the app: Settings → Plugins → Developer mode → pick a `plugin.json`.

## Releasing

1. Bump `version` in the plugin's `plugin.json` (never reuse a version for different files).
2. Commit it to `main`, then release:
   ```sh
   bun release            # tags main with today's date (2026.12.01, 2026.12.01.2, …) and pushes main and the tag
   bun release --dry-run  # only shows the tag
   ```
3. The [release workflow](.github/workflows/release.yml) builds every plugin, uploads the zips to a GitHub release for that tag, and commits `island-plugins.json` (pointing at that release) to `main`. The marketplace reads the index from `main`.

Packages are never committed: `packages/` is build output.
