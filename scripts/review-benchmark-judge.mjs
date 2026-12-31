import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { readFile, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { cases } from "./review-benchmark-cases.fixture.mjs";

const dir = resolve(process.argv[2] ?? ".");
const packet = JSON.parse(await readFile(join(dir, "blind-packet.json"), "utf8"));
const data = packet.map(row => {
  const c = cases.find(item => item.id === row.case);
  return { ...row, task: c.task, context: c.context, before: c.before, after: c.after, expected: c.issues };
});
const prompt = `Independently adjudicate these review findings using only the supplied code and task.
Do not use tools. For each key return an array in finding order. Each value must be an
expected issue ID if the finding correctly identifies that issue, "false" if contradicted,
or "unverified" if it cannot be established. Do not infer missing findings.
Return only a JSON object mapping keys to arrays.\n` + JSON.stringify(data);
const invocation = promisify(execFile)(process.env.CODEX_BIN ?? "codex", [
  "exec", "--ignore-user-config", "--ephemeral", "--no-subagents", "--no-read-memories",
  "--web-search", "disabled", "--sandbox", "read-only", "--skip-git-repo-check",
  "--model", process.env.JUDGE_MODEL ?? "gpt-6-luna", "--effort", "medium", "--json", "-",
], { cwd: dir, timeout: 180000, maxBuffer: 16 * 1024 * 1024 });
invocation.child.stdin.end(prompt);
const { stdout } = await invocation;
const events = stdout.split("\n").filter(l => l.startsWith("{")).map(l => JSON.parse(l));
const message = events.findLast(e => e.type === "item.completed" && e.item?.type === "agent_message")?.item?.text;
const judgments = JSON.parse(message.replace(/^\x60\x60\x60(?:json)?\s*|\s*\x60\x60\x60$/g, ""));
for (const row of packet) {
  if (!Array.isArray(judgments[row.key]) || judgments[row.key].length !== row.findings.length)
    throw Error("Incomplete judgment for " + row.key);
}
await writeFile(join(dir, "judge.json"), JSON.stringify({
  judgments, usage: events.findLast(e => e.type === "turn.completed")?.usage,
}, null, 2));
