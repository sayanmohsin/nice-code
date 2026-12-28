#!/usr/bin/env node
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { resolve } from "node:path";

const guidance = {
  security: "Check authorization for the specific resource and tenant. Keep credentials out of logs and responses.",
  api: "Check input bounds, access checks and compatibility at the API boundary.",
  persistence: "Check transaction failure paths, retry only transient failures, preserve idempotency keys and verify durable state.",
  async: "Check ordering, rejection handling and partial completion.",
  logging: "Check sensitive data in logs and error messages.",
  performance: "Check unbounded work and resource consumption.",
  maintainability: "Report maintainability issues only with a concrete behavioral consequence.",
};

export function reviewContext(areas, findings = []) {
  const selected = [...new Set(areas)];
  for (const area of selected) if (!Object.hasOwn(guidance, area)) throw Error("Unknown area: " + area);
  const relevant = findings.filter(f => ["FAIL", "WARN", "REVIEW"].includes(f.status))
    .slice(0, 5).map(({ id, file, line, message, status }) => ({ id, file, line, message, status }));
  return selected.map(area => guidance[area]).join("\n") +
    (relevant.length ? "\nFindings: " + JSON.stringify(relevant) : "");
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  const areas = args[args.indexOf("--areas") + 1];
  if (!args.includes("--areas") || !areas) throw Error("Provide --areas security,api (or other relevant areas).");
  const reportPath = args.includes("--report") ? args[args.indexOf("--report") + 1] : null;
  const report = reportPath ? JSON.parse(await readFile(reportPath, "utf8")) : { findings: [] };
  console.log(reviewContext(areas.split(","), report.findings));
}
