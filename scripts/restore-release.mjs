import assert from "node:assert/strict";
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [published, artifacts] = process.argv.slice(2);
const lines = readFileSync(join(published, "checksums.txt"), "utf8").trim().split("\n");
assert.equal(lines.length, 5, "Expected five published checksums");
const seen = new Set();
for (const line of lines) {
  const match = /^([a-f0-9]{64})  nice-code-engine-(x86_64-unknown-linux-gnu|aarch64-unknown-linux-gnu|x86_64-apple-darwin|aarch64-apple-darwin|x86_64-pc-windows-msvc\.exe)$/.exec(line);
  assert.ok(match, "Invalid published checksum entry");
  const target = match[2].replace(/\.exe$/, "");
  assert.ok(!seen.has(target), `Duplicate target: ${target}`);
  seen.add(target);
  const directory = join(artifacts, `engine-${target}`);
  mkdirSync(directory, { recursive: true });
  copyFileSync(join(published, `nice-code-engine-${match[2]}`), join(directory, `nice-code-engine-${match[2]}`));
  writeFileSync(join(directory, `checksum-${target}.txt`), `${line}\n`);
}
