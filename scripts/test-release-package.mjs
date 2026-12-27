import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { createServer } from "node:http";
import { mkdtempSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { promisify } from "node:util";

const run = promisify(execFile);
const [directory, version] = process.argv.slice(2);
const release = resolve(directory);
const tarballs = readdirSync(release).filter((name) => name.endsWith(".tgz"));
assert.equal(tarballs.length, 1, "Expected one package tarball");
const workspace = mkdtempSync(join(tmpdir(), "nice-code-release-"));
const allowed = new Set(readdirSync(release).filter((name) => name === "checksums.txt" || name.startsWith("nice-code-engine-")));
const server = createServer((request, response) => {
  const name = request.url?.slice(1);
  if (!allowed.has(name)) { response.writeHead(404).end(); return; }
  response.end(readFileSync(join(release, name)));
});
try {
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const consumer = join(workspace, "consumer");
  await run("npm", ["install", "--prefix", consumer, "--offline", "--ignore-scripts", "--no-audit", "--no-fund", "--no-package-lock", join(release, tarballs[0])]);
  const installed = join(consumer, "node_modules", "@sayanmohsin", "nice-code");
  const pkg = JSON.parse(readFileSync(join(installed, "package.json"), "utf8"));
  assert.equal(pkg.name, "@sayanmohsin/nice-code");
  assert.equal(pkg.version, version);
  const project = join(workspace, "project");
  mkdirSync(project);
  writeFileSync(join(project, "example.ts"), "const value = 1;\n");
  const env = { ...process.env, XDG_CACHE_HOME: join(workspace, "cache"), NICE_CODE_RELEASE_BASE_URL: `http://127.0.0.1:${server.address().port}` };
  delete env.NICE_CODE_ENGINE;
  const versionResult = await run(process.execPath, [join(installed, "scripts", "nice-code.mjs"), "--version"], { env });
  assert.match(versionResult.stdout, new RegExp(`\\b${version.replaceAll(".", "\\.")}\\b`));
  const result = await run(process.execPath, [join(installed, "scripts", "nice-code.mjs"), "--all", "--project", project, "--format", "json"], { env });
  assert.equal(JSON.parse(result.stdout).summary.files, 1);
  console.log(`Installed and scanned with the published-format package ${version}.`);
} finally {
  server.close();
  rmSync(workspace, { recursive: true, force: true });
}
