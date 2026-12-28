import test from "node:test";
import assert from "node:assert/strict";
import { reviewContext } from "./review-context.mjs";

test("context includes only requested areas and actionable findings", () => {
  const findings = [
    { id: "PASS", status: "PASS" },
    ...Array.from({ length: 8 }, (_, i) => ({ id: "R" + i, status: "REVIEW", message: "inspect" })),
  ];
  const text = reviewContext(["security", "security"], findings);
  assert.match(text, /authorization/);
  assert.doesNotMatch(text, /transaction failure/);
  assert.doesNotMatch(text, /"PASS"|"R5"/);
  assert.match(text, /"R4"/);
  assert.throws(() => reviewContext(["unknown"]));
});
