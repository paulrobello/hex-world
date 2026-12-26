// Host-load guard for every timing run (owner rule): the 1-minute load average must be at or
// below PERF_LOAD_LIMIT (default 15) immediately before AND after a run. Before a run we wait
// (polling every 10 s, up to 10 min); a run whose post-run load is over the limit is discarded
// and re-run (up to 3 retries). Never records a contaminated sample silently: it throws instead.
// On macOS it also waits, inside the same bound, until nothing else uses the GPU and nobody is screen
// sharing, which the load does not show (2026-12-26: a Screen Sharing session held a Mac's GPU at a third
// at a load of 4). A Time Machine backup never holds a run up: the sample is marked `backup_ran`.
// GPU use that starts after a run does is not seen, except screen sharing still open at its end.
// `node e2e/perf-load.mjs` waits for a quiet host and prints its state, for shell scripts.
import { execFileSync } from "node:child_process";
import { homedir, loadavg } from "node:os";
import { pathToFileURL } from "node:url";

export const LOAD_LIMIT = Number(process.env.PERF_LOAD_LIMIT ?? 15);
const POLL_MS = 10_000;
// PERF_LOAD_WAIT_MIN lengthens the bounded wait on a busy shared host (default 10 min).
const WAIT_MIN = Number(process.env.PERF_LOAD_WAIT_MIN ?? 10);
if (!(WAIT_MIN > 0)) throw new Error(`PERF_LOAD_WAIT_MIN must be a positive number, got ${process.env.PERF_LOAD_WAIT_MIN}`);
const WAIT_MS = WAIT_MIN * 60_000;
const MAX_RETRIES = 3;

// Highest GPU use, in percent, that counts as idle; the highest of GPU_SAMPLES readings is compared.
export const GPU_LIMIT = Number(process.env.PERF_GPU_LIMIT ?? 10);
if (!(GPU_LIMIT > 0)) throw new Error(`PERF_GPU_LIMIT must be a positive number, got ${process.env.PERF_GPU_LIMIT}`);
const GPU_SAMPLES = 5;
const GPU_SAMPLE_MS = 2_000;

const load = () => loadavg()[0];

/** The busiest GPU's use in percent from `ioreg -r -d 1 -c IOAccelerator`, or null when it reports none. */
export function parseGpuUse(text) {
  const all = [...text.matchAll(/"Device Utilization %"=(\d+)/g)].map((m) => Number(m[1]));
  return all.length ? Math.max(...all) : null;
}
/** Whether `pmset -g assertions` shows somebody screen sharing. */
export const parseRemoteUser = (text) => text.includes("Remote user is connected");
/** The running backup's phase from `tmutil status` ("Running" when it names none), or null. */
export const parseBackup = (text) =>
  /\bRunning = 1\b/.test(text) ? (/BackupPhase = "?(\w+)/.exec(text)?.[1] ?? "Running") : null;

const mac = process.platform === "darwin";
const run = (cmd, ...args) => execFileSync(cmd, args, { encoding: "utf8" });
/** What the guard reads from the host. Off macOS only the load is known, and the rest reads null. */
export const HOST = {
  load,
  gpu: () => (mac ? parseGpuUse(run("ioreg", "-r", "-d", "1", "-c", "IOAccelerator")) : null),
  remoteUser: () => (mac ? parseRemoteUser(run("pmset", "-g", "assertions")) : null),
  backup: () => (mac ? parseBackup(run("tmutil", "status")) : null),
  sleep: (ms) => new Promise((r) => setTimeout(r, ms)),
};

/** Waits until the GPU is idle and nobody is screen sharing. Returns the GPU use read, in percent. */
export async function waitForGpu(label = "run", host = HOST) {
  const deadline = Date.now() + WAIT_MS;
  for (;;) {
    let use = host.gpu();
    for (let i = 1; i < GPU_SAMPLES && use !== null; i++) {
      await host.sleep(GPU_SAMPLE_MS);
      use = Math.max(use, host.gpu() ?? 0);
    }
    const remote = host.remoteUser();
    if ((use ?? 0) < GPU_LIMIT && !remote) return use;
    const why = `GPU ${use}% busy (idle is under ${GPU_LIMIT}%), screen sharing ${remote ? "open" : "closed"}`;
    if (Date.now() >= deadline) throw new Error(`host GPU guard: ${label} waited ${WAIT_MIN} min, ${why}`);
    console.log(`${why}, waiting before ${label}`);
    await host.sleep(POLL_MS);
  }
}

export async function waitForLoad(label = "run", host = HOST) {
  const deadline = Date.now() + WAIT_MS;
  let l = host.load();
  while (l > LOAD_LIMIT) {
    if (Date.now() >= deadline)
      throw new Error(`host load guard: ${label} waited ${WAIT_MS / 60_000} min, load ${l.toFixed(2)} > ${LOAD_LIMIT}`);
    console.log(`load ${l.toFixed(2)} > ${LOAD_LIMIT}, waiting before ${label}`);
    await host.sleep(POLL_MS);
    l = host.load();
  }
  return l;
}

/**
 * Runs `measure` under the guard; returns { result, load_before, load_after, load_discarded, host }. `host` holds
 * the load fields and `gpu_before`, `backup_ran` (a backup ran at the start or the end of the sample): spread it
 * into the sample's row. A caller that keeps a page rendering between samples passes `gpu: false`, since its own
 * page is GPU use, and calls `waitForGpu` before it opens the page.
 */
export async function guarded(measure, label = "run", { gpu = true, host = HOST } = {}) {
  for (let discarded = 0; ; discarded++) {
    await waitForLoad(label, host);
    const gpu_before = gpu ? await waitForGpu(label, host) : null;
    // The GPU wait can be long, so the load is read again.
    const load_before = await waitForLoad(label, host);
    const backup_before = host.backup();
    const result = await measure();
    const load_after = host.load();
    const backup_ran = backup_before ?? host.backup();
    const remote = host.remoteUser();
    if (backup_ran) console.log(`${label}: a Time Machine backup ran during this sample (${backup_ran}), marked backup_ran`);
    if (load_after <= LOAD_LIMIT && !remote) {
      const loads = { load_before, load_after, load_discarded: discarded };
      return { result, ...loads, host: { ...loads, gpu_before, backup_ran } };
    }
    const why = remote ? "screen sharing is open" : `load ${load_after.toFixed(2)} > ${LOAD_LIMIT}`;
    console.log(`after ${label}: ${why}, sample discarded`);
    if (discarded + 1 > MAX_RETRIES) throw new Error(`host load guard: ${label} discarded ${discarded + 1} samples, ${why}`);
  }
}

/**
 * `text` with each root directory (and the working directory) stripped to a repo-relative path and the home
 * directory shortened to `~`, so tracked results carry no machine paths. Longest roots first.
 */
export function scrubPaths(text, roots = []) {
  const bare = [...new Set([...roots, process.cwd()].map((r) => r.replace(/\/+$/, "")))].sort((a, b) => b.length - a.length);
  let out = text;
  for (const r of bare) out = out.split(`"${r}"`).join('"."').split(`${r}/`).join("");
  return out.split(`${homedir()}/`).join("~/");
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  await waitForLoad("the run");
  const gpu_before = await waitForGpu("the run");
  console.log(JSON.stringify({ load: HOST.load(), gpu_before, backup: HOST.backup() }));
}
