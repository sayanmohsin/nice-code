import test from "node:test";
import assert from "node:assert/strict";
import { probe, status, validateSources } from "./source-review.mjs";

const source = { url: "https://example.com", owner: "maintainer", reviewedOn: "2026-01-01", reviewAfter: "2027-01-01" };

test("review inventory rejects incomplete and duplicate sources", () => {
  assert.doesNotThrow(() => validateSources([source]));
  assert.throws(() => validateSources([source, source]), /duplicate/);
  assert.throws(() => validateSources([{ ...source, owner: "" }]), /Incomplete/);
});

test("missing and due reviews are overdue", () => {
  assert.equal(status(source, "2026-12-01"), "CURRENT");
  assert.equal(status(source, "2027-01-01"), "OVERDUE");
  assert.equal(status({ ...source, reviewedOn: null }, "2026-01-01"), "OVERDUE");
});

test("online checks distinguish unreachable pages and revision changes", async () => {
  assert.match(await probe(source, async () => ({ ok: false, status: 404 })), /UNREACHABLE HTTP 404/);
  const tracked = { ...source, revisionUrl: "https://api.example.com", revision: "a".repeat(40) };
  const fetcher = async (url) => url === source.url ? { ok: true } : { ok: true, json: async () => ({ sha: "b".repeat(40) }) };
  assert.match(await probe(tracked, fetcher), /REVISION CHANGED/);
  assert.match(await probe({ ...tracked, revision: "b".repeat(40) }, fetcher), /REVISION UNCHANGED/);
  assert.match(await probe({ ...tracked, revision: null }, fetcher), /REVISION UNBASELINED/);
});
