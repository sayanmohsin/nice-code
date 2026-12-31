import { readFile, writeFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import { join, resolve } from "node:path";
import { cases } from "./review-benchmark-cases.fixture.mjs";

const dir = resolve(process.argv[2] ?? ".");
const data = JSON.parse(await readFile(join(dir, "runs.json"), "utf8"));
const rows = data.results.map(r => ({
  ...r, key: createHash("sha256").update(`${r.case}:${r.repeat}:${r.arm}`).digest("hex").slice(0, 12),
})).sort((a, b) => a.key.localeCompare(b.key));
if (process.argv.includes("--packet")) {
  await writeFile(join(dir, "blind-packet.json"), JSON.stringify(rows.map(r => ({
    key: r.key, case: r.case, findings: r.findings,
  })), null, 2));
  console.log("Wrote blind-packet.json. Label findings by key and index in judgments.json.");
  process.exit(0);
}
const judgments = JSON.parse(await readFile(join(dir, "judgments.json"), "utf8"));
const totals = {};
const initial = () => ({ failed: 0, reviews: 0, expected: 0, confirmed: 0,
  falsePositives: 0, unverified: 0, duplicates: 0, input: 0, cachedInput: 0, output: 0,
  usd: 0, issueResults: {}, seconds: [] });
for (const r of rows) {
  if (r.error || !Array.isArray(r.findings)) {
    (totals[r.arm] ??= initial()).failed++;
    continue;
  }
  const expected = cases.find(c => c.id === r.case).issues.map(i => i.id);
  const labels = judgments[r.key];
  if (!Array.isArray(labels) || labels.length !== r.findings.length)
    throw Error("Missing judgment for " + r.key);
  const found = new Set();
  const t = totals[r.arm] ??= initial();
  t.reviews++;
  t.expected += expected.length;
  t.seconds.push(r.seconds);
  for (const label of labels) {
    if (label === "false") t.falsePositives++;
    else if (label === "unverified") t.unverified++;
    else if (expected.includes(label)) {
      if (found.has(label)) t.duplicates++;
      else { found.add(label); t.confirmed++; }
    } else throw Error("Invalid label " + label + " for " + r.key);
  }
  for (const id of expected) {
    const issue = t.issueResults[id] ??= { found: 0, missed: 0 };
    if (found.has(id)) issue.found++;
    else issue.missed++;
  }
  t.input += r.usage.input_tokens;
  t.cachedInput += r.usage.cached_input_tokens;
  t.output += r.usage.output_tokens;
  if (r.estimatedUsd === null) t.usd = null;
  else if (t.usd !== null) t.usd += r.estimatedUsd;
}
for (const t of Object.values(totals)) {
  if (t.reviews) {
    t.recall = t.expected ? t.confirmed / t.expected : null;
    t.precision = t.confirmed + t.falsePositives ? t.confirmed / (t.confirmed + t.falsePositives) : null;
    t.uncachedInput = t.input - t.cachedInput;
    t.missed = t.expected - t.confirmed;
    t.usdPerConfirmed = t.usd !== null && t.confirmed ? t.usd / t.confirmed : null;
    t.seconds.sort((a, b) => a - b);
    const n = t.seconds.length;
    t.medianSeconds = (t.seconds[Math.floor((n - 1) / 2)] + t.seconds[Math.floor(n / 2)]) / 2;
    delete t.seconds;
  }
}
console.log(JSON.stringify(totals, null, 2));
