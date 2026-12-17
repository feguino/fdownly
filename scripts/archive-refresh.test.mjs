import { test } from "node:test";
import assert from "node:assert/strict";
import { archiveRefresh } from "../apps/desktop/src/lib/archive-refresh.ts";

test("a burst while reading schedules one trailing scan and hides stale missing parts", async () => {
  const reads = [], published = [], busy = [];
  const refresh = archiveRefresh(() => {
    const read = Promise.withResolvers();
    reads.push(read);
    return read.promise;
  }, value => published.push(value), state => busy.push(state));
  const first = refresh();
  await Promise.resolve();
  for (let i = 0; i < 100; i++) assert.equal(refresh(), first);
  assert.equal(reads.length, 1);
  reads[0].resolve("missing");
  await Promise.resolve();
  assert.equal(reads.length, 2);
  assert.deepEqual(published, []);
  reads[1].resolve("ready");
  await first;
  assert.deepEqual(published, ["ready"]);
  assert.deepEqual(busy, [true, false]);
});

test("failed scans release the queue for manual retry", async () => {
  let count = 0;
  const results = [];
  const refresh = archiveRefresh(async () => {
    if (!count++) throw Error("offline");
    return "ready";
  }, value => results.push(value), () => {});
  await assert.rejects(refresh(), /offline/);
  await refresh();
  assert.deepEqual(results, ["ready"]);
});
