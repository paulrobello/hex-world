"""Makes a music track's night mix from its stems: `<cue>.night.wav` beside the take in the music store.

The owner approved the three mixes by ear on 2026-12-28 (MLR1 O1, "The coast sounds good", "Town transition approved").
The stems are a software split of the owner's own take, nothing is generated:

    uv venv .venv && uv pip install --python .venv/bin/python demucs==4.1.0 torchcodec soundfile numpy
    .venv/bin/python -m demucs -n htdemucs_6s --float32 -o out <cue>.wav
    .venv/bin/python scripts/audio/night_mix.py <cue>.wav out/htdemucs_6s/<cue> <cue>.night.wav

`make audio-master` puts the mix on a night cue's back channel pair, in step with the take on the front pair."""
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
import soundfile as sf

# How much of the "other" stem, which carries most of each melody, leaves the take with the drums and vocals stems.
LESS_OTHER = {"meadow-day": 0.72, "coast-breeze": 0.55}


def stem(folder: Path, name: str, rate: int, frames: int) -> np.ndarray:
    """The stem at the take's rate and length (the splitter works at 44.1 kHz)."""
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "s.wav"
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(folder / f"{name}.wav"), "-af",
                        f"aresample={rate}:filter_size=128:cutoff=0.98", "-c:a", "pcm_f32le", str(out)], check=True)
        v = sf.read(out)[0]
    return np.pad(v, ((0, max(0, frames - len(v))), (0, 0)))[:frames]


def low_pass(a: np.ndarray, rate: int, hz: int) -> np.ndarray:
    with tempfile.TemporaryDirectory() as tmp:
        src, out = Path(tmp) / "a.wav", Path(tmp) / "b.wav"
        sf.write(src, a, rate, subtype="FLOAT")
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(src), "-af", f"lowpass=f={hz}:p=1", "-c:a",
                        "pcm_f32le", str(out)], check=True)
        return sf.read(out)[0][:len(a)]


def main() -> None:
    take, stems, out = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
    x, rate = sf.read(take)
    s = {k: stem(stems, k, rate, len(x)) for k in ("bass", "drums", "guitar", "other", "piano", "vocals")}
    if take.stem == "hearth-town":
        night = 0.8 * s["bass"] + 0.62 * low_pass(s["other"], rate, 1400) + s["guitar"] + s["piano"]
    else:
        night = x - s["drums"] - s["vocals"] - LESS_OTHER[take.stem] * s["other"]
    sf.write(out, night, rate, subtype="FLOAT")


if __name__ == "__main__":
    main()
