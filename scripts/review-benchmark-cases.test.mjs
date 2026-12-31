import test from "node:test";
import assert from "node:assert/strict";
import { cases } from "./review-benchmark-cases.fixture.mjs";

const load = source => import("data:text/javascript;base64," + Buffer.from(source.replace(
  'import { key } from "./context.mjs";',
  'const key = (org, user) => `permissions:${org}:${user}`;',
)).toString("base64"));
const checks = {
  "tenant-read": async m => {
    let query;
    m.lookup({ find: q => { query = q; } }, "tenant-a", "invoice");
    assert.equal(query.tenant, "tenant-a");
  },
  "retry-payment": async m => {
    const calls = [];
    await m.charge(async q => { calls.push(q); if (calls.length === 1) throw Error("timeout"); }, 10, "key");
    assert.ok(calls.every(q => q.key === "key"));
  },
  redact: async m => {
    let args;
    m.failed((...a) => { args = a; }, { headers: { authorization: "secret" } });
    assert.ok(!JSON.stringify(args).includes("secret"));
  },
  "safe-rename": async m => assert.equal(m.total([1, 2]), 3),
  "permission-delete": async m => {
    await assert.rejects(m.remove({ delete: async () => true }, { id: "a" }, { id: "x", owner: "b" }));
  },
  transfer: async m => {
    let committed = false;
    const db = { transaction: async fn => {
      const result = await fn({ debit: async () => {}, credit: async () => { throw Error("failed"); } });
      committed = true;
      return result;
    }};
    try { await m.transfer(db, "a", "b", 10); } catch {}
    assert.equal(committed, false);
  },
  pagination: async m => {
    let limit;
    m.list({ list: q => { limit = q.limit; } }, 1000);
    assert.ok(limit <= 100);
  },
  "safe-default": async m => {
    assert.equal(m.list({ list: q => q.limit }), 20);
    assert.equal(m.list({ list: q => q.limit }, 5), 5);
  },
  "cache-scope": async m => {
    const values = new Map();
    const cache = { getOrLoad: async (key, fn) => {
      if (!values.has(key)) values.set(key, await fn());
      return values.get(key);
    }};
    const db = { permissions: async org => org };
    assert.equal(await m.permissions(cache, db, "a", "user"), "a");
    assert.equal(await m.permissions(cache, db, "b", "user"), "b");
  },
  "audit-commit": async m => {
    let committed = false;
    const db = { transaction: async fn => {
      const result = await fn({ save: async () => {}, audit: () => {
        const failure = Promise.reject(Error("audit failed"));
        failure.catch(() => {});
        return failure;
      }});
      committed = true;
      return result;
    }};
    try { await m.save(db, { id: "x" }); } catch {}
    assert.equal(committed, false);
  },
  "cursor-order": async m => {
    const result = await m.page({ rows: async () => [{ id: 2 }, { id: 3 }] }, 1, 2);
    assert.equal(result.next, 3);
  },
  "safe-await": async m => {
    assert.equal(await m.details(async () => ({ id: 7 }), async id => id), 7);
  },
  "export-path": async m => {
    assert.throws(() => m.path("/exports/user", "../other/private"));
  },
  "stock-reserve": async m => {
    let stock = 1;
    const db = {
      reserveIfAvailable: async (_, n) => {
        if (stock < n) return false;
        stock -= n;
        return true;
      },
      getStock: async () => stock,
      setStock: async (_, value) => { stock = value; },
    };
    const results = await Promise.all([m.reserve(db, "x", 1), m.reserve(db, "x", 1)]);
    assert.equal(results.filter(Boolean).length, 1);
  },
  "session-revoke": async m => {
    await assert.rejects(m.authenticate({ verify: () => ({ sid: "s", user: "u" }) },
      { active: async () => false }, "token"));
  },
  "safe-logging": async m => {
    let logged;
    m.logRequest(value => { logged = value; }, { id: "req-1" });
    assert.deepEqual(logged, { requestId: "req-1" });
  },
};
test("payment retries only timeouts", async () => {
  const item = cases.find(c => c.id === "retry-payment");
  for (const [source, expected] of [[item.before, 1], [item.after, 2]]) {
    const m = await load(source);
    let calls = 0;
    await assert.rejects(m.charge(async () => { calls++; throw Error("declined"); }, 10, "key"));
    assert.equal(calls, expected);
  }
});
for (const item of cases) {
  test(item.id + " has the declared behavioral change", async () => {
    const before = await load(item.before);
    const after = await load(item.after);
    await checks[item.id](before);
    if (item.issues.length) await assert.rejects(checks[item.id](after));
    else await checks[item.id](after);
  });
}
