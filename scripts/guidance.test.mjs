import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

const script = join(process.cwd(), "scripts/guidance.mjs");
function fixture(fn) {
  const root = mkdtempSync(join(tmpdir(), "guidance-"));
  const run = (...args) => spawnSync(process.execPath, [script, ...args, "--project", root], { encoding: "utf8" });
  try { fn(root, run); } finally { rmSync(root, { recursive: true, force: true }); }
}
test("discovery preserves existing documents and init previews before creating", () => fixture((root, run) => {
  writeFileSync(join(root, "ARCHITECTURE.md"), "existing");
  const report = JSON.parse(run("advise").stdout);
  assert.equal(report.recommendations.find((r) => r.id === "architecture").action, "keep");
  assert.equal(run("init", "--select", "architecture,context").status, 0);
  assert.equal(run("init", "--select", "architecture,context", "--apply").status, 0);
  assert.equal(readFileSync(join(root, "ARCHITECTURE.md"), "utf8"), "existing");
  assert.equal(run("init", "--select", "../escape", "--apply").status, 2);
}));
test("checks distinguish advisory findings, errors and fenced examples", () => fixture((root, run) => {
  mkdirSync(join(root, ".nice-code"));
  writeFileSync(join(root, "guide.md"), "[missing](missing.md)\n");
  const config = { schemaVersion: 1, checks: [{ id: "links", type: "markdown-links" }] };
  const save = () => writeFileSync(join(root, ".nice-code/guidance.json"), JSON.stringify(config));
  save();
  let result = run("check");
  assert.equal(result.status, 0);
  assert.equal(JSON.parse(result.stdout).summary.review, 1);
  config.checks[0].level = "error";
  save();
  assert.equal(run("check").status, 1);
  config.checks[0].path = "../outside";
  save();
  assert.equal(run("check").status, 2);
}));

test("import checks respect prefixes and package boundaries", () => fixture((root, run) => {
  mkdirSync(join(root, ".nice-code"));
  mkdirSync(join(root, "apps"));
  writeFileSync(join(root, "apps/page.ts"), 'import { Button } from "local-ui/button";\n');
  writeFileSync(join(root, ".nice-code/guidance.json"), JSON.stringify({
    schemaVersion: 1,
    checks: [{ id: "ui", type: "forbidden-import", prefix: "apps", specifier: "local-ui", subpaths: true }],
  }));
  const result = run("check");
  assert.equal(result.status, 0);
  assert.equal(JSON.parse(result.stdout).findings[0].file, "apps/page.ts");
}));
test("link checks ignore fenced examples and find missing local files", () => fixture((root, run) => {
  mkdirSync(join(root, ".nice-code"));
  writeFileSync(join(root, "guide.md"), "```md\n[example](fake.md)\n```\n[missing](missing.md)\n");
  writeFileSync(join(root, ".nice-code/guidance.json"), JSON.stringify({
    schemaVersion: 1, checks: [{ id: "links", type: "markdown-links" }],
  }));
  const result = run("check");
  assert.equal(JSON.parse(result.stdout).findings.length, 1);
}));
