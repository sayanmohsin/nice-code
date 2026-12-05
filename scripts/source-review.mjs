#!/usr/bin/env node
import { readFile, readdir } from "node:fs/promises";
import { resolve, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(fileURLToPath(new URL("..", import.meta.url)));

export function validateSources(sources) {
  const urls = new Set();
  for (const source of sources) {
    if (!source.url?.startsWith("https://") || urls.has(source.url) || !source.owner || !source.reviewAfter)
      throw new Error(`Incomplete or duplicate source: ${source.url}`);
    for (const date of [source.reviewedOn, source.reviewAfter].filter(Boolean)) {
      if (!/^\d{4}-\d{2}-\d{2}$/.test(date) || Number.isNaN(Date.parse(date))) throw new Error(`Invalid date for ${source.url}: ${date}`);
    }
    if (source.reviewedOn && source.reviewedOn > source.reviewAfter) throw new Error(`Review date follows deadline: ${source.url}`);
    urls.add(source.url);
  }
}

export function status(source, today) {
  return !source.reviewedOn || source.reviewAfter <= today ? "OVERDUE" : "CURRENT";
}

export async function probe(source, fetcher = fetch) {
  try {
    const response = await fetcher(source.url, { signal: AbortSignal.timeout(15000), headers: { "User-Agent": "nice-code-source-review" } });
    if (!response.ok) return `UNREACHABLE HTTP ${response.status}`;
    if (!source.revisionUrl) return "REACHABLE (revision not tracked)";
    const revisionResponse = await fetcher(source.revisionUrl, { signal: AbortSignal.timeout(15000), headers: { "User-Agent": "nice-code-source-review", Accept: "application/vnd.github+json" } });
    if (!revisionResponse.ok) return `REVISION UNAVAILABLE HTTP ${revisionResponse.status}`;
    const revision = (await revisionResponse.json()).sha;
    if (!/^[a-f0-9]{40}$/.test(revision ?? "")) return "REVISION UNAVAILABLE invalid response";
    if (!source.revision) return `REVISION UNBASELINED ${revision}`;
    return revision === source.revision ? "REVISION UNCHANGED" : `REVISION CHANGED ${source.revision} -> ${revision}`;
  } catch (error) { return `UNREACHABLE ${error.message}`; }
}

async function markdownFiles(directory) {
  const entries = await readdir(join(root, directory), { withFileTypes: true });
  const result = [];
  for (const entry of entries) {
    const path = `${directory}/${entry.name}`;
    if (entry.isDirectory()) result.push(...await markdownFiles(path));
    else if (entry.name.endsWith(".md")) result.push(path);
  }
  return result;
}

async function main() {
  const data = JSON.parse(await readFile(join(root, "sources", "review-inventory.json"), "utf8"));
  if (data.schemaVersion !== 1 || !Array.isArray(data.sources)) throw new Error("Invalid source inventory schema");
  validateSources(data.sources);
  const tracked = new Set(data.sources.map((source) => source.url));
  const paths = ["sources/index.md", "knowledge/sources.json", "skills/registry.json", ...await markdownFiles("skills"), ...await markdownFiles("patterns"), ...await markdownFiles("knowledge")];
  const discovered = new Set();
  for (const path of paths) {
    const content = await readFile(join(root, path), "utf8");
    for (const match of content.matchAll(/https:\/\/[^\s)\]"'`,]+/g)) discovered.add(match[0]);
  }
  const missing = [...discovered].filter((url) => !tracked.has(url));
  if (missing.length) throw new Error(`Sources missing review metadata:\n${missing.join("\n")}`);
  if (process.argv.includes("--check")) { console.log(`Source review inventory: ${data.sources.length} sources valid`); return; }
  const today = new Date().toISOString().slice(0, 10);
  const online = process.argv.includes("--online");
  let failed = false;
  const results = new Array(data.sources.length);
  let next = 0;
  async function worker() {
    while (next < data.sources.length) {
      const index = next++;
      results[index] = online ? await probe(data.sources[index]) : "";
    }
  }
  await Promise.all(Array.from({ length: Math.min(6, data.sources.length) }, worker));
  for (const [index, source] of data.sources.entries()) {
    const review = status(source, today);
    const result = results[index];
    console.log(`${review} ${source.url} (review by ${source.reviewAfter})${result ? ` | ${result}` : ""}`);
    if (review === "OVERDUE" || /^(UNREACHABLE|REVISION UNAVAILABLE|REVISION CHANGED|REVISION UNBASELINED)/.test(result)) failed = true;
  }
  if (failed) process.exitCode = 1;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main().catch((error) => { console.error(`Source review: ${error.message}`); process.exitCode = 2; });
