// Per engine animation frame of a V8 CPU profile (e2e/load-probe.mjs PROBE_PROFILE): every frame
// segment over minMs with the Bevy systems and asset tasks that spent the time. A system is named by
// the marker type at the end of its `FunctionSystem<fn(..), (), (), Marker>` frame.
// usage: node e2e/profile-frames.mjs <profile.json> [minMs=25] [from=0] [to=1e12]
import { readFile } from "node:fs/promises";

const [file, minMs = "25", from = "0", to = "1e12"] = process.argv.slice(2);
const p = JSON.parse(await readFile(file, "utf8"));
const byId = new Map(p.nodes.map((n) => [n.id, n]));
const parent = new Map();
for (const n of p.nodes) for (const c of n.children ?? []) parent.set(c, n.id);
const nm = (n) => (n.callFrame.functionName || "(anon)").replace(/\[[0-9a-f]+\]/g, "");
const sysName = (k) => {
  const m = /\), \(\), \(\), (.*?)>? as bevy_ecs/.exec(k) ?? /\), \(\), \(\), (.*)$/.exec(k);
  return m ? `system ${m[1].slice(0, 90)}` : null;
};
let t = 0;
let cur = null;
const segs = [];
p.samples.forEach((id, i) => {
  const dt = p.timeDeltas[i];
  t += dt;
  let kind = "o";
  const self = nm(byId.get(id));
  const labels = new Set();
  if (self === "(idle)") kind = "i";
  else {
    for (let c = id; c !== undefined; c = parent.get(c)) {
      const k = nm(byId.get(c));
      if (k.includes("AnimationFrameHandler")) kind = "f";
      else if (k.includes("web_task::queue") && kind === "o") kind = "t";
      const s = sysName(k);
      if (s) labels.add(s);
      if (k.includes("ImageLoader")) labels.add("asset ImageLoader (KTX2 decode)");
      if (k.includes("PipelineCache>::process_queue")) labels.add("pipeline compile");
      if (k.includes("prepare_cell")) labels.add("scatter prepare_cell");
    }
  }
  if (cur && cur.kind === kind && kind !== "i") { cur.d += dt; }
  else { if (cur) segs.push(cur); cur = { kind, s: t - dt, d: dt, lab: new Map() }; }
  for (const l of labels) cur.lab.set(l, (cur.lab.get(l) ?? 0) + dt);
});
if (cur) segs.push(cur);
for (const s of segs) {
  if (s.kind === "i" || s.d < Number(minMs) * 1000) continue;
  const ms = s.s / 1000;
  if (ms < Number(from) || ms > Number(to)) continue;
  const lead = [...s.lab].sort((a, b) => b[1] - a[1]).slice(0, 5).map(([k, v]) => `${Math.round(v / 1000)} ${k}`);
  console.log(`${Math.round(ms)} ms +${Math.round(s.d / 1000)} ms (${s.kind}): ${lead.join(" | ")}`);
}
