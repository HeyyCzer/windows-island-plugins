// Builds every plugin's WebAssembly backend and puts it in the plugin's folder,
// where the SDK's `validate` and `index` expect it. A plugin whose plugin.json
// names a `backend` has its Rust crate in backends/<id> (crate name = id); the
// crate stays outside plugins/ so its sources never end up in the package.
//
//   node scripts/build-backends.mjs
//
// Run before validating or packaging. Needs cargo; rust-toolchain.toml makes
// rustup install the pinned toolchain and the wasm32-wasip2 target.

import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const TARGET = "wasm32-wasip2";
const root = join(import.meta.dirname, "..");

function fail(message) {
	console.error(`✕ ${message}`);
	process.exit(1);
}

const backends = [];
for (const id of readdirSync(join(root, "plugins"))) {
	const manifest = join(root, "plugins", id, "plugin.json");
	if (!existsSync(manifest)) continue;
	const { backend } = JSON.parse(readFileSync(manifest, "utf8"));
	const crate = join(root, "backends", id);
	if (!backend) {
		if (existsSync(crate)) fail(`backends/${id} exists but plugins/${id}/plugin.json has no 'backend'`);
		continue;
	}
	if (!existsSync(join(crate, "Cargo.toml"))) fail(`plugins/${id} names a backend but backends/${id}/Cargo.toml is missing`);
	backends.push({ id, backend });
}

if (!backends.length) {
	console.log("no backends to build");
	process.exit(0);
}

const args = ["build", "--release", "--locked", "--target", TARGET, ...backends.flatMap(({ id }) => ["-p", id])];
const build = spawnSync("cargo", args, { cwd: root, stdio: "inherit" });
if (build.error) fail(`cargo: ${build.error.message}`);
if (build.status !== 0) process.exit(build.status ?? 1);

for (const { id, backend } of backends) {
	const wasm = join(root, "target", TARGET, "release", `${id.replaceAll("-", "_")}.wasm`);
	if (!existsSync(wasm)) fail(`cargo built ${id} but ${wasm} is missing: is the crate a cdylib named '${id}'?`);
	copyFileSync(wasm, join(root, "plugins", id, backend));
	console.log(`✓ plugins/${id}/${backend}`);
}
