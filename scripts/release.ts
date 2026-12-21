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

// -m keeps git from opening an editor for the message when tag.gpgSign (or
// tag.forceSignAnnotated) turns this into an annotated tag.
git("tag", "-m", tag, tag, head);
console.log(`pushing main and ${tag}…`);
// The push talks to the terminal directly, so its progress, errors and any
// credential prompt show up instead of the run looking hung.
const push = Bun.spawnSync(["git", "push", "--progress", "--atomic", "origin", "main", tag], {
	stdio: ["inherit", "inherit", "inherit"],
});
if (push.exitCode !== 0) {
	git("tag", "--delete", tag);
	fail(`git push failed (exit ${push.exitCode})\n  removed the local tag ${tag}`);
}

const repo = git("remote", "get-url", "origin").replace(/\.git$/, "");
console.log(`✓ pushed ${tag}: ${repo}/actions/workflows/release.yml`);
