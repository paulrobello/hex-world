# Owner queue, 2026-12-20: frame budget decision

Two items for Paul. Each names a recommended option.

- **PQ1. Frame budget at High 1440p (card 01a27662d957, blocked-on human, tag `approval`).** The authorized reference run (Apple M4 Max, hardware Chromium 2560×1440 DPR1, High, 2,066 tiles, grass + moving clouds, host load 10.05–10.12, `target/m4-now.gMDyWDf4/result.json`) reads **16.9 / 17.1 / 12.7 ms p95 sky/close/overview** — 0.3/0.5 ms over the PRD §10 budget of 16.6 ms p95. MiniMac M6 sits further over (about 20–23 ms even clear; MiniMac is a perf host, not the desktop target). About ten reduction experiments on the card were each rejected as insufficient or quality-changing. Options:
  - **O1 (recommended):** accept the reference result as shipped, close the card, reword PRD §10 to the measured numbers. The miss is 2–3% on the reference desktop hardware and the moving-cloud increment itself is +0.5–0.85 ms, inside the card's few-percent estimate.
  - **O2:** authorize a named quality cut to close the 0.3–0.5 ms on the reference (measured candidates: SSAO off −2.0/−1.7 ms close/overview, normal prepass off −0.85 ms, post-stack reduction per `docs/perf/low-camera/`). The owner visual standard gate applies; you pick the cut.
  - **O3:** keep the card open for further engineering rounds.
- **PQ2. Cloud card owner review (01a262fd3f48, criteria 1–2 checked today).** The integrated build is verified on 8094 (version 251786808e, shader bytes match). Review at `?scenario=play&tier=high&tod=12&clouds=0.65` (clear is the default). Criterion 3 rides on PQ1; criterion 4 is this review. If PQ1 O1 is accepted, both cards close together.

Filed by the hex-world /dbl session (claude-4086@macdaddy).
