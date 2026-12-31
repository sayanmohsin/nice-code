#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import { existsSync, lstatSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const packageRoot = fileURLToPath(new URL("..", import.meta.url));
const catalog = JSON.parse(readFileSync(path.join(packageRoot, "templates/catalog.json"), "utf8")).templates;
const args = process.argv.slice(2);
const command = args[0] ?? "advise";
const option = (key, fallback) => {
  const index = args.indexOf(key);
  if (index < 0) return fallback;
  if (!args[index + 1] || args[index + 1].startsWith("--")) throw new Error("Missing value for " + key);
  return args[index + 1];
};
const root = path.resolve(option("--project", "."));
const configPath = ".nice-code/guidance.json";
const json = (file) => JSON.parse(readFileSync(file, "utf8"));
const relative = (file) => path.relative(root, file).split(path.sep).join("/");
function safe(name) {
  if (typeof name !== "string" || !name || path.isAbsolute(name) || name.split(/[\\/]/).includes("..")) throw new Error("Unsafe project path: " + name);
  const resolved = path.resolve(root, name);
  if (!resolved.startsWith(root + path.sep)) throw new Error("Unsafe project path: " + name);
  let current = root;
  for (const part of path.relative(root, resolved).split(path.sep)) {
    current = path.join(current, part);
    if (existsSync(current) && lstatSync(current).isSymbolicLink()) throw new Error("Symlink paths are not supported: " + name);
  }
  return resolved;
}
function files() {
  try {
    const output = execFileSync("git", ["ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", "."], {
      cwd: root, encoding: "utf8", maxBuffer: 64 * 1024 * 1024, stdio: ["ignore", "pipe", "pipe"],
    });
    return [...new Set(output.split("\0").filter(Boolean))].filter((file) => {
      try { return lstatSync(safe(file)).isFile(); } catch { return false; }
    });
  } catch (error) {
    if (error.code !== "ENOENT" && !String(error.stderr ?? "").includes("not a git repository")) throw error;
  }
  const result = [];
  const pending = [root];
  const ignored = new Set([".git", "node_modules", "target", "dist", "build", ".vitepress", ".next", "coverage", ".nx", ".turbo", ".cache", ".output", ".venv", "vendor", ".gradle"]);
  while (pending.length) {
    const dir = pending.pop();
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      if (ignored.has(entry.name) || entry.isSymbolicLink()) continue;
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) pending.push(full);
      else if (entry.isFile()) result.push(relative(full));
    }
  }
  return result;
}
const all = files();
const has = (file) => existsSync(safe(file));
const aliases = {
  architecture: ["ARCHITECTURE.md", "docs/architecture.md"],
  coding: ["docs/coding-standards.md", "CODING_STANDARDS.md"],
  testing: ["docs/testing.md", "TESTING.md"],
  release: ["docs/release.md", "docs/releasing.md", "RELEASING.md"],
  security: ["SECURITY.md", ".github/SECURITY.md"],
  contributing: ["CONTRIBUTING.md", ".github/CONTRIBUTING.md"],
};
function discover() {
  const web = all.some((f) => /(^|\/)(vite\.config\.|next\.config\.|svelte\.config\.|astro\.config\.)/.test(f)) ||
    all.some((f) => f.endsWith(".tsx") || f.endsWith(".jsx"));
  const recommendations = catalog.map(({ id, path: target, description, appliesTo, source }) => {
    const existing = id === "decision"
      ? all.filter((file) => /(?:^|\/)(?:adr|decisions)\/[^/]+\.md$/i.test(file))
      : (aliases[id] ?? [target]).filter(has);
    return { id, path: target, description, source, existing, action: existing.length ? "keep" : (appliesTo === "optional" || (appliesTo === "web" && !web)) ? "optional" : "suggest" };
  });
  return { schemaVersion: 1, project: root, recommendations };
}
function validate(config) {
  if (config.schemaVersion !== 1 || !Array.isArray(config.checks)) throw new Error("Guidance configuration requires schemaVersion 1 and checks");
  const ids = new Set();
  for (const check of config.checks) {
    if (!check || typeof check.id !== "string" || ids.has(check.id) ||
      !["required-file", "markdown-links", "forbidden-import", "required-script"].includes(check.type) ||
      !["review", "error", "off"].includes(check.level ?? "review")) throw new Error("Invalid or duplicate guidance check");
    ids.add(check.id);
    if (check.type === "required-file" || check.type === "required-script") safe(check.path);
    if (check.type === "required-script" && (typeof check.script !== "string" || !check.script)) throw new Error("Script check requires script name");
    if (check.type === "forbidden-import" && (typeof check.specifier !== "string" || !check.specifier)) throw new Error("Import check requires specifier");
    if (check.path) safe(check.path);
    if (check.prefix) safe(check.prefix);
  }
}
function links(source) {
  const clean = source.replace(/^\s*```[^\n]*\n[\s\S]*?^\s*```\s*$/gm, "").replace(/`[^`\n]*`/g, "");
  return [...clean.matchAll(/!?\[[^\]\n]*\]\(([^\s)]+)(?:\s+"[^"]*")?\)/g)].map((m) => m[1]);
}
function checkProject(config) {
  validate(config);
  const findings = [];
  for (const check of config.checks) {
    const level = check.level ?? "review";
    if (level === "off") continue;
    const report = (file, message) => findings.push({ id: check.id, level, file, message });
    if (check.type === "required-file" && !has(check.path)) report(check.path, "Required file is missing");
    if (check.type === "required-script") {
      if (!has(check.path) || !json(safe(check.path)).scripts?.[check.script]) report(check.path, "Missing script " + check.script);
    }
    if (check.type === "markdown-links") {
      for (const file of all.filter((f) => f.endsWith(".md") && (!check.prefix || f.startsWith(check.prefix.replace(/\/$/, "") + "/")))) {
        for (const link of links(readFileSync(safe(file), "utf8"))) {
          if (/^(?:[a-z][a-z\d+.-]*:|\/|#)/i.test(link)) continue;
          let target;
          try { target = decodeURIComponent(link.split(/[?#]/)[0]); } catch { report(file, "Invalid link: " + link); continue; }
          if (!target) continue;
          const resolved = path.resolve(root, path.dirname(file), target);
          if (!resolved.startsWith(root + path.sep)) { report(file, "Link leaves project: " + link); continue; }
          const local = relative(resolved);
          let found = false;
          try { found = has(local) || has(local + ".md") || has(local + "/index.md"); } catch { /* unsupported symlink */ }
          if (!found) report(file, "Missing link target: " + link);
        }
      }
    }
    if (check.type === "forbidden-import") {
      for (const file of all.filter((f) => /\.[cm]?[jt]sx?$/.test(f) && (!check.prefix || f.startsWith(check.prefix.replace(/\/$/, "") + "/")))) {
        const source = readFileSync(safe(file), "utf8");
        const imports = [...source.matchAll(/\b(?:from\s*|import\s*\(?\s*|require\s*\(\s*)["']([^"']+)["']/g)];
        if (imports.some((m) => m[1] === check.specifier || (check.subpaths && m[1].startsWith(check.specifier + "/")))) report(file, "Disallowed import: " + check.specifier);
      }
    }
  }
  return findings;
}
function recommendedChecks() {
  const recommendations = discover().recommendations;
  const checks = [];
  for (const item of recommendations) {
    const existing = item.existing[0];
    if (existing) checks.push({ id: item.id, type: "required-file", path: existing, level: "review" });
  }
  if (has("package.json")) {
    const scripts = json(safe("package.json")).scripts ?? {};
    for (const script of ["test", "lint", "typecheck", "build", "release"]) {
      if (scripts[script]) checks.push({ id: "script-" + script, type: "required-script", path: "package.json", script, level: "review" });
    }
  }
  if (all.some((file) => file.startsWith("docs/") && file.endsWith(".md"))) {
    checks.push({ id: "docs-links", type: "markdown-links", prefix: "docs", level: "review" });
  }
  return checks;
}
function createMissing(file, content) {
  const full = safe(file);
  mkdirSync(path.dirname(full), { recursive: true });
  writeFileSync(full, content, { flag: "wx" });
}
function main() {
try {
  if (command === "advise" || command === "catalog") {
    console.log(JSON.stringify(command === "catalog" ? catalog.map(({ content, ...item }) => item) : { ...discover(), suggestedChecks: recommendedChecks() }, null, 2));
  } else if (command === "init") {
    if (args.includes("--checks")) {
      const config = { schemaVersion: 1, checks: recommendedChecks() };
      console.log(JSON.stringify({ apply: args.includes("--apply"), path: configPath, config }, null, 2));
      if (args.includes("--apply")) createMissing(configPath, JSON.stringify(config, null, 2) + "\n");
      return;
    }
    const selection = [...new Set(option("--select", "").split(",").filter(Boolean))];
    const selected = selection.map((id) => {
      const item = catalog.find((entry) => entry.id === id);
      if (!item) throw new Error("Unknown template: " + id);
      return item;
    });
    if (!selected.length) throw new Error("Select template IDs with --select id,id");
    const recommendations = discover().recommendations;
    const additions = selected.filter((item) => !recommendations.find((r) => r.id === item.id).existing.length);
    console.log(JSON.stringify({ apply: args.includes("--apply"), additions: additions.map((i) => i.path) }, null, 2));
    if (args.includes("--apply")) for (const item of additions) createMissing(item.path, item.content);
  } else if (command === "check") {
    const config = json(safe(configPath));
    const findings = checkProject(config);
    const errors = findings.filter((finding) => finding.level === "error").length;
    console.log(JSON.stringify({ schemaVersion: 1, findings, summary: { review: findings.length - errors, errors } }, null, 2));
    if (errors) process.exitCode = 1;
  } else if (command === "context") {
    const context = has("NICE-CODE.md") ? readFileSync(safe("NICE-CODE.md"), "utf8") : "";
    const config = has(configPath) ? json(safe(configPath)) : { schemaVersion: 1, checks: [] };
    console.log(JSON.stringify({ context, guidance: discover().recommendations.filter((r) => r.existing.length), findings: checkProject(config), instructions: "Review the relevant diff against the linked project guidance. Cite the rule and code location. Treat findings as advisory." }, null, 2));
  } else throw new Error("Unknown guidance command: " + command);
} catch (error) {
  console.error("Nice Code guidance: " + error.message);
  process.exitCode = 2;
}

}
main();
