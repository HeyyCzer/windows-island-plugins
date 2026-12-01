// Tags main with today's date (2026.12.01, then 2026.12.01.2, …) and pushes
// main and the tag together, which starts the release workflow. The push is
// atomic: if main can't go up (behind origin, say), neither does the tag.
//
//   bun scripts/release.ts            tag and push
//   bun scripts/release.ts --dry-run  only print the tag it would push
//
// git runs via Bun.spawnSync rather than Bun's shell, which can't always
// resolve git on Windows.

const dryRun = process.argv.includes("--dry-run");

function git(...args: string[]): string {
	const result = Bun.spawnSync(["git", ...args], { stderr: "pipe" });
	if (result.exitCode !== 0) {
		throw new Error(`git ${args.join(" ")}: ${result.stderr.toString().trim()}`);
	}
	return result.stdout.toString().trim();
}

function fail(message: string): never {
	console.error(`✕ ${message}`);
	process.exit(1);
}

const branch = git("branch", "--show-current");
if (branch !== "main") fail(`on '${branch}': release from main`);

if (git("status", "--porcelain")) fail("uncommitted changes: commit or stash them first");

const head = git("rev-parse", "HEAD");

const now = new Date();
const pad = (n: number) => String(n).padStart(2, "0");
const date = `${now.getFullYear()}.${pad(now.getMonth() + 1)}.${pad(now.getDate())}`;
const taken = new Set(git("tag", "--list", `${date}*`).split("\n").filter(Boolean));
let tag = date;
for (let n = 2; taken.has(tag); n++) tag = `${date}.${n}`;

if (dryRun) {
	console.log(`would tag ${head.slice(0, 7)} as ${tag} and push it with main`);
	process.exit(0);
}

git("tag", tag, head);
try {
	git("push", "--atomic", "origin", "main", tag);
} catch (error) {
	git("tag", "--delete", tag);
	fail(`${(error as Error).message}\n  removed the local tag ${tag}`);
}

const repo = git("remote", "get-url", "origin").replace(/\.git$/, "");
console.log(`✓ pushed ${tag}: ${repo}/actions/workflows/release.yml`);
