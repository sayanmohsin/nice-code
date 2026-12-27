import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { runInNewContext } from "node:vm";

const output = fileURLToPath(
  new URL("../docs/.vitepress/dist/", import.meta.url),
);
const pages = JSON.parse(readFileSync(join(output, "hashmap.json"), "utf8"));
assert.ok(
  Object.keys(pages).length > 0,
  "The documentation build contains no pages.",
);
for (const [page, hash] of Object.entries(pages)) {
  const stem = page.replaceAll("/", "_");
  for (const suffix of ["js", "lean.js"]) {
    const asset = join(output, "assets", `${stem}.${hash}.${suffix}`);
    assert.ok(
      readFileSync(asset, "utf8").length > 0,
      `Missing page module: ${asset}`,
    );
  }
}
console.log(
  `Verified full and lean modules for ${Object.keys(pages).length} documentation pages.`,
);

// VitePress minifies these startup scripts while rendering the page head.
// Exercise the built scripts so compatibility patches cannot silently break them.
const html = readFileSync(join(output, "index.html"), "utf8");
function headScript(id) {
  const match = html.match(
    new RegExp(`<script id="${id}">([\\s\\S]*?)<\\/script>`),
  );
  assert.ok(match, `Missing startup script: ${id}`);
  return match[1];
}
const darkMode = headScript("check-dark-mode");
for (const [preference, systemDark, expected] of [
  [null, true, true],
  [null, false, false],
  ["dark", false, true],
  ["light", true, false],
]) {
  const classes = new Set();
  runInNewContext(darkMode, {
    localStorage: { getItem: () => preference },
    window: { matchMedia: () => ({ matches: systemDark }) },
    document: {
      documentElement: { classList: { add: (name) => classes.add(name) } },
    },
  });
  assert.equal(
    classes.has("dark"),
    expected,
    `Incorrect dark mode for ${preference} / ${systemDark}`,
  );
}
const checkPlatform = headScript("check-mac-os");
for (const [platform, expected] of [
  ["MacIntel", true],
  ["Linux x86_64", false],
]) {
  let mac;
  runInNewContext(checkPlatform, {
    navigator: { platform },
    document: {
      documentElement: {
        classList: {
          toggle: (name, enabled) => {
            mac = name === "mac" && enabled;
          },
        },
      },
    },
  });
  assert.equal(mac, expected, `Incorrect platform class for ${platform}`);
}
console.log("Verified documentation startup scripts.");
