// Waits until nothing else uses the GPU: under 10% in five samples 2 s apart, and nobody screen sharing. The load
// guard does not see that: a Screen Sharing session held the MiniMac's GPU at 29 to 36% at a load of 4.
import { execSync } from "node:child_process";

const sh = (c) => execSync(c).toString();
export async function gpuIdle(tag, minutes = 3) {
  for (const end = Date.now() + minutes * 60_000; ; ) {
    let max = 0;
    for (let i = 0; i < 5; i++) {
      const m = sh("ioreg -r -d 1 -c IOAccelerator").match(/"Device Utilization %"=(\d+)/);
      max = Math.max(max, m ? Number(m[1]) : 100);
      await new Promise((r) => setTimeout(r, 2_000));
    }
    const remote = sh("pmset -g assertions").includes("Remote user is connected");
    if (max < 10 && !remote) return max;
    if (Date.now() > end) throw new Error(`${tag}: GPU ${max}% busy, remote user ${remote}`);
    console.log(`${tag}: waiting, GPU ${max}%, remote user ${remote}`);
    await new Promise((r) => setTimeout(r, 3_000));
  }
}
/** True while somebody is screen sharing: read after a sample, which is then void. */
export const remoteUser = () => sh("pmset -g assertions").includes("Remote user is connected");
/** Time Machine's phase (`Copying` and so on), or null while no backup runs: recorded with each sample. */
export const backup = () => sh("tmutil status").match(/BackupPhase = (\w+)/)?.[1] ?? null;
