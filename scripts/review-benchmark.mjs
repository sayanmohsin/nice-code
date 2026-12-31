#!/usr/bin/env node
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { mkdtemp, mkdir, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { cases } from "./review-benchmark-cases.fixture.mjs";
import { reviewContext } from "./review-context.mjs";

const exec = promisify(execFile);
const repo = fileURLToPath(new URL("..", import.meta.url));
const args = process.argv.slice(2);
const value = (key, fallback) => args.includes(key) ? args[args.indexOf(key) + 1] : fallback;
const split = value("--split", "dev");
const model = value("--model", "gpt-6-luna");
const repeats = Number(value("--repeats", "1"));
const output = value("--out", null);
const rateFile = value("--rates", null);
if (!["dev", "heldout", "validation", "final"].includes(split) || !Number.isInteger(repeats) || repeats < 1 || !output)
  throw Error("Provide --out DIR, --split dev|heldout|validation|final and a positive --repeats count.");
const out = resolve(output);
await mkdir(out, { recursive: true });
const rates = rateFile ? JSON.parse(await readFile(rateFile, "utf8")) : null;
if (rates && (rates.model !== model || !rates.source || !rates.date || !["input", "cachedInput", "output"].every(
  key => Number.isFinite(rates[key]) && rates[key] >= 0)))
  throw Error("Rates require source, date and nonnegative USD per million input, cachedInput and output tokens.");

const patterns = {
  security: "security-and-secrets", api: "api-boundaries", persistence: "persistence-and-data-integrity",
  async: "async-and-concurrency", logging: "logging-and-observability",
  performance: "performance-measurement", maintainability: "code-review-and-ai",
};
const results = [];
const temp = await mkdtemp(join(tmpdir(), "nice-review-bench-"));
for (const [index, item] of cases.filter(c => c.split === split).entries()) {
  const cwd = join(temp, item.id);
  await mkdir(cwd);
  if (item.context) await writeFile(join(cwd, "context.mjs"), item.context);
  // No answer key is written to the review workspace.
  await writeFile(join(cwd, "change.mjs"), item.before);
  await exec("git", ["init", "-q"], { cwd });
  const git = (...args) => exec("git", args, { cwd });
  await git("add", "change.mjs");
  if (item.context) await git("add", "context.mjs");
  await git("-c", "user.name=Benchmark", "-c", "user.email=bench@localhost", "commit", "-qm", "base");
  await writeFile(join(cwd, "change.mjs"), item.after);
  await git("add", "change.mjs");
  await git("-c", "user.name=Benchmark", "-c", "user.email=bench@localhost", "commit", "-qm", "change");
  const engine = value("--engine", join(repo, "engine", "target", "debug",
    process.platform === "win32" ? "nice-code-engine.exe" : "nice-code-engine"));
  let scan;
  let scanFindings;
  try {
    scan = (await exec(engine, ["--project", cwd, "--base", "HEAD^", "--format", "agent",
      "--include-review"], { env: { ...process.env, NICE_CODE_KNOWLEDGE_ROOT: join(repo, "knowledge") } })).stdout;
  } catch (e) {
    // Exit 1 can indicate a finding, while exit 2 indicates a setup failure.
    if (e.code !== 1) throw Error("Nice Code engine failed. Build it with cargo build --manifest-path engine/Cargo.toml.");
    scan = e.stdout;
  }
  try {
    const report = JSON.parse((await exec(engine, ["--project", cwd, "--base", "HEAD^",
      "--format", "json"], { env: { ...process.env, NICE_CODE_KNOWLEDGE_ROOT: join(repo, "knowledge") } })).stdout);
    scanFindings = report.findings.filter(f => ["FAIL", "WARN", "REVIEW"].includes(f.status))
      .slice(0, 5).map(({ id, file, line, message, status }) => ({ id, file, line, message, status }));
  } catch {
    throw Error("Could not read the engine's JSON findings.");
  }
  const diff = `--- a/change.mjs\n+++ b/change.mjs\n@@ before @@\n${item.before}\n@@ after @@\n${item.after}`;
  const full = (await readFile(join(repo, "benchmarks", "review-current-skill.md"), "utf8")) + "\n" +
    (await Promise.all([...new Set(item.tags.map(t => patterns[t]))].map(
      p => readFile(join(repo, "patterns", p + ".md"), "utf8")))).join("\n");
  for (let repeat = 0; repeat < repeats; repeat++) {
    const arms = ["normal", "current", "compact", ...(args.includes("--economy") ? ["economy"] : [])];
    // Rotate order to reduce systematic cache and timing effects.
    const shift = (index + repeat) % arms.length;
    const order = [...arms.slice(shift), ...arms.slice(0, shift)];
    for (const arm of order) {
      const guidance = arm === "current" ? full + "\n" + scan :
        ["compact", "economy"].includes(arm) ? reviewContext(item.tags, scanFindings) : "";
      const prompt = `Review only the supplied change against its task. Do not use tools or read other files.
Return a JSON object with a findings array. Each finding must contain line (line in the after file), summary, consequence and evidence. Report only actionable defects. Return {"findings":[]} if none.
Task: ${item.task}
Context: ${item.context ?? "No additional context."}
${diff}
${guidance ? "\nReview guidance:\n" + guidance : ""}`;
      const start = performance.now();
      let events = [], error = null, findings = null, usage = null;
      try {
        const invocation = exec(value("--codex", "codex"), [
          "exec", "--ignore-user-config", "--ephemeral", "--no-subagents", "--no-read-memories",
          "--web-search", "disabled", "--sandbox", "read-only", "--skip-git-repo-check",
          "--model", model, "--effort", arm === "economy" ? "low" : "high", "--json", "-C", cwd, "-",
        ], { timeout: 180000, maxBuffer: 16 * 1024 * 1024 });
        invocation.child.stdin.end(prompt);
        const { stdout } = await invocation;
        events = stdout.split("\n").filter(l => l.startsWith("{")).map(l => JSON.parse(l));
        usage = events.findLast(e => e.type === "turn.completed")?.usage;
        const message = events.findLast(e => e.type === "item.completed" && e.item?.type === "agent_message")?.item?.text;
        findings = JSON.parse(message.replace(/^\x60\x60\x60(?:json)?\s*|\s*\x60\x60\x60$/g, "")).findings;
        if (!Array.isArray(findings) || !usage) throw Error("Missing findings or usage");
      } catch (e) { error = String(e.message).slice(0, 500); }
      const cost = usage && rates ? (
        (usage.input_tokens - usage.cached_input_tokens) * rates.input +
        usage.cached_input_tokens * rates.cachedInput + usage.output_tokens * rates.output
      ) / 1e6 : null;
      results.push({ case: item.id, split, repeat, arm, seconds: (performance.now() - start) / 1000,
        usage, estimatedUsd: cost, findings, error });
      await writeFile(join(out, "runs.json"), JSON.stringify({ model, split, repeats, rates, results }, null, 2));
      console.log(item.id, repeat, arm, error ? "failed" : "completed");
    }
  }
}
