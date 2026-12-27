import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [artifacts, output, version] = process.argv.slice(2);
assert.match(version ?? "", /^\d+\.\d+\.\d+$/);
const targets = [
  "x86_64-unknown-linux-gnu",
  "aarch64-unknown-linux-gnu",
  "x86_64-apple-darwin",
  "aarch64-apple-darwin",
  "x86_64-pc-windows-msvc",
];
mkdirSync(output, { recursive: true });
const checksums = [];
for (const target of targets) {
  const name = `nice-code-engine-${target}${target.includes("windows") ? ".exe" : ""}`;
  const directory = join(artifacts, `engine-${target}`);
  assert.deepEqual(readdirSync(directory).sort(), [name, `checksum-${target}.txt`].sort());
  const bytes = readFileSync(join(directory, name));
  assert.ok(bytes.length > 0, `Empty binary: ${name}`);
  const hash = createHash("sha256").update(bytes).digest("hex");
  const declared = readFileSync(join(directory, `checksum-${target}.txt`), "utf8").trim();
  assert.equal(declared, `${hash}  ${name}`, `Checksum mismatch: ${name}`);
  writeFileSync(join(output, name), bytes);
  checksums.push(declared);
}
writeFileSync(join(output, "checksums.txt"), `${checksums.sort((a, b) => a.slice(66).localeCompare(b.slice(66), "en")).join("\n")}\n`);
console.log(`Verified ${targets.length} platform binaries for ${version}.`);
