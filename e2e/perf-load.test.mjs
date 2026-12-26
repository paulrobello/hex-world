// The host guard's parsing and decisions, on canned readings: no GPU, no waiting, any OS.
import assert from "node:assert/strict";
import { test } from "node:test";
import { LOAD_LIMIT, guarded, parseBackup, parseGpuUse, parseRemoteUser, waitForGpu } from "./perf-load.mjs";

/** A host that reads each list in turn and then keeps its last value; `slept` counts the waits. */
const fake = ({ load = [1], gpu = [0], remoteUser = [false], backup = [null] } = {}) => {
  const next = (v) => () => (v.length > 1 ? v.shift() : v[0]);
  const host = { load: next([...load]), gpu: next([...gpu]), remoteUser: next([...remoteUser]), backup: next([...backup]),
    slept: 0, sleep: async () => { host.slept++; } };
  return host;
};

test("reads the busiest GPU, screen sharing and the backup phase", () => {
  assert.equal(parseGpuUse('"Device Utilization %"=4,"x"=9 "Device Utilization %"=36'), 36);
  assert.equal(parseGpuUse("no accelerator"), null);
  assert.equal(parseRemoteUser('named: "Remote user is connected"'), true);
  assert.equal(parseRemoteUser("PreventUserIdleSystemSleep 0"), false);
  assert.equal(parseBackup("{\n    BackupPhase = Copying;\n    Running = 1;\n}"), "Copying");
  assert.equal(parseBackup("{\n    Running = 1;\n}"), "Running");
  assert.equal(parseBackup('{\n    Percent = "-1";\n    Running = 0;\n}'), null);
});

test("a GPU busy in one of the five readings is waited for", async () => {
  const host = fake({ gpu: [0, 0, 33, 0, 0, 2] });
  assert.equal(await waitForGpu("t", host), 2);
  assert.equal(host.slept, 4 + 1 + 4);
});

test("an open Screen Sharing session is waited for, even at an idle GPU", async () => {
  const host = fake({ remoteUser: [true, false] });
  assert.equal(await waitForGpu("t", host), 0);
  assert.equal(host.slept, 4 + 1 + 4);
});

test("a host that reports no GPU does not wait", async () => {
  const host = fake({ gpu: [null], remoteUser: [null] });
  assert.equal(await waitForGpu("t", host), null);
  assert.equal(host.slept, 0);
});

test("a run that ends with Screen Sharing open is discarded and run again", async () => {
  let n = 0;
  const g = await guarded(async () => ++n, "t", { host: fake({ remoteUser: [false, true, false] }) });
  assert.equal(g.result, 2);
  assert.equal(g.host.load_discarded, 1);
});

test("a run that ends over the load limit is discarded, and gives up after three more tries", async () => {
  let n = 0;
  const once = await guarded(async () => ++n, "t", { host: fake({ load: [1, 1, LOAD_LIMIT + 1, 1] }) });
  assert.equal(once.result, 2);
  n = 0;
  const host = fake();
  host.load = () => (host.measuring ? LOAD_LIMIT + 1 : 1);
  host.sleep = async () => { host.measuring = false; };
  await assert.rejects(guarded(async () => { n++; host.measuring = true; }, "t", { host }), /discarded 4 samples/);
  assert.equal(n, 4);
});

test("a backup seen at the start or the end marks the sample and does not hold it up", async () => {
  for (const [backup, phase] of [[["Copying", null], "Copying"], [[null, "Starting"], "Starting"], [[null], null]]) {
    const g = await guarded(async () => 1, "t", { host: fake({ backup }) });
    assert.equal(g.host.backup_ran, phase);
    assert.equal(g.host.load_discarded, 0);
  }
});

test("gpu: false skips the wait for a caller whose own page is rendering", async () => {
  const g = await guarded(async () => 1, "t", { gpu: false, host: fake({ gpu: [90] }) });
  assert.equal(g.host.gpu_before, null);
});
