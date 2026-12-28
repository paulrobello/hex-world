"""Shared helpers for make audio-master and make audio-check (PRD §8, §10, §11.3).

Stdlib only, plus ffmpeg/ffprobe on PATH. Master and check measure through the same functions here,
so they cannot disagree about what a file measures.
"""

from __future__ import annotations

import array
import hashlib
import json
import math
import os
import re
import subprocess
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
RATE = 48000  # Opus decodes at 48 kHz, so every master and runtime file uses it.
SOURCE_EXTS = (".wav", ".flac", ".aiff", ".aif", ".mp3", ".m4a", ".ogg")
# Music sources are git-ignored and live in a local store (assets-source/audio/README.md, Local source store).
STORE_KINDS = ("music",)
STORE_REF = "local:assets-source/audio/music"
STORE_ENV = "HEX_MUSIC_STORE"


def main_checkout(root: Path) -> Path | None:
    """The main checkout of the git repository whose top level is `root`, or None when `root` is no checkout root."""
    def git(*args: str) -> str | None:
        try:
            out = subprocess.run(["git", "rev-parse", *args], cwd=root, capture_output=True, text=True)
        except OSError:
            return None
        return out.stdout.strip() if out.returncode == 0 else None

    top = git("--show-toplevel")
    if not top or Path(top).resolve() != root.resolve():
        return None
    common = git("--path-format=absolute", "--git-common-dir")
    return Path(common).parent if common else None


class Layout:
    """Where one audio tree lives. The repo is the default root; the self-test uses a temp root."""

    def __init__(self, root: Path) -> None:
        self.root = root
        self.source = root / "assets-source/audio"
        self.runtime = root / "assets/audio"
        self.work = root / "target/audio-master"
        self.registry_path = self.source / "cues.json"

    def registry(self) -> dict:
        return json.loads(self.registry_path.read_text())

    def cue_dir(self, cue: dict) -> Path:
        return self.source / cue["kind"] / cue["id"]

    def runtime_file(self, cue: dict, ext: str) -> Path:
        # Review candidates (`candidateFor`) stay out of assets/, so the web build never ships them.
        if cue.get("candidateFor"):
            return self.source / "candidates" / f"{cue['id']}.{ext}"
        return self.runtime / cue["kind"] / f"{cue['id']}.{ext}"

    def rel(self, path: Path) -> str:
        return path.resolve().relative_to(self.root.resolve()).as_posix()

    def stores(self) -> list[Path]:
        """Music source store roots, searched in order: $HEX_MUSIC_STORE, else this tree's own
        assets-source/audio/music; then, from a linked git worktree, the main checkout's."""
        env = os.environ.get(STORE_ENV)
        roots = [Path(env).expanduser().resolve() if env else self.source / "music"]
        main = main_checkout(self.root)
        if main is not None and main.resolve() != self.root.resolve():
            roots.append(main / "assets-source/audio/music")
        return roots

    def stored(self, key: str) -> Path | None:
        """The first store holding `key` (`<cue-id>/<cue-id>.wav`), or None."""
        return next((s / key for s in self.stores() if (s / key).is_file()), None)

    def find_stored_source(self, sid: str) -> Path | None:
        for ext in SOURCE_EXTS:
            p = self.stored(f"{sid}/{sid}{ext}")
            if p is not None:
                return p
        return None


def store_record(path: Path, sid: str) -> dict:
    """A source kept in the local store: located by store and key, never by a host path."""
    return {"store": STORE_REF, "key": f"{sid}/{path.name}", "sha256": sha256(path), "bytes": path.stat().st_size}


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def file_record(layout: Layout, path: Path) -> dict:
    return {"path": layout.rel(path), "sha256": sha256(path), "bytes": path.stat().st_size}


def run(args: list[str]) -> subprocess.CompletedProcess:
    return subprocess.run(args, capture_output=True)


def probe(path: Path) -> dict:
    out = run(["ffprobe", "-v", "error", "-show_streams", "-show_format", "-of", "json", str(path)])
    if out.returncode != 0:
        raise RuntimeError(f"{path}: ffprobe failed: {out.stderr.decode().strip()}")
    data = json.loads(out.stdout)
    stream = next(s for s in data["streams"] if s["codec_type"] == "audio")
    return {
        "codec": stream["codec_name"],
        "sampleRate": int(stream["sample_rate"]),
        "channels": int(stream["channels"]),
        "durationSeconds": round(float(data["format"]["duration"]), 4),
        "bitRate": int(data["format"].get("bit_rate", 0)),
    }


def decode(path: Path, channels: int | None = None) -> tuple[array.array, int]:
    """Full decode to interleaved float32 at 48 kHz. Raises on any decoder error."""
    have = probe(path)["channels"]
    want = channels if channels is not None else have
    args = ["ffmpeg", "-nostdin", "-v", "error", "-i", str(path)]
    if want != have:
        args += ["-af", downmix(have, want)]
    args += ["-ar", str(RATE), "-f", "f32le", "-acodec", "pcm_f32le", "-"]
    out = run(args)
    if out.returncode != 0 or out.stderr.strip():
        raise RuntimeError(f"{path}: decode errors: {out.stderr.decode().strip()}")
    samples = array.array("f")
    samples.frombytes(out.stdout)
    return samples, want


OPUS_PRESKIP = 312  # libopus's encoder delay at 48 kHz, written by ffmpeg as the OpusHead pre-skip.
# A WebM stores the pre-skip as a negative first timestamp in whole milliseconds (6.5 ms -> -7 ms).
# Chrome 156+ trims to that timestamp, 24 samples more than the pre-skip, where ffmpeg and earlier
# Chrome trim the pre-skip, so a loop must carry a pre-skip that is a whole number of milliseconds.
OPUS_PRESKIP_WHOLE_MS = 336


def preskip(path: Path) -> int:
    """The OpusHead pre-skip of an Opus/WebM file, in 48 kHz samples."""
    b = path.read_bytes()
    i = b.index(b"OpusHead")
    return int.from_bytes(b[i + 10:i + 12], "little")


def set_opus_preskip(path: Path, samples: int) -> None:
    """Rewrite an ffmpeg Opus/WebM's pre-skip (OpusHead and the Matroska CodecDelay) in place.

    Raises unless the file has exactly one OpusHead with ffmpeg's OPUS_PRESKIP and exactly one
    CodecDelay element (ID 0x56AA, 3-byte value) holding the same delay in nanoseconds.
    """
    b = bytearray(path.read_bytes())
    if b.count(b"OpusHead") != 1:
        raise RuntimeError(f"{path}: expected one OpusHead")
    i = b.index(b"OpusHead")
    if int.from_bytes(b[i + 10:i + 12], "little") != OPUS_PRESKIP:
        raise RuntimeError(f"{path}: pre-skip is not {OPUS_PRESKIP}")
    old = bytes([0x56, 0xAA, 0x83]) + (OPUS_PRESKIP * 1_000_000_000 // RATE).to_bytes(3, "big")
    if b.count(old) != 1:
        raise RuntimeError(f"{path}: expected one CodecDelay of {OPUS_PRESKIP} samples")
    j = b.index(old)
    b[i + 10:i + 12] = samples.to_bytes(2, "little")
    b[j + 3:j + 6] = (samples * 1_000_000_000 // RATE).to_bytes(3, "big")
    path.write_bytes(bytes(b))


def downmix(have: int, want: int) -> str:
    """Amplitude (not power-preserving) fold of stereo to mono, or mono duplicated to stereo.

    aformat=channel_layouts=mono is power-preserving and lifts peaks about 3 dB, and a stereo fold
    expression applied to a mono input silently costs 6 dB, so the input layout is probed first.
    """
    if (have, want) == (2, 1):
        return "pan=mono|c0=0.5*c0+0.5*c1"
    if (have, want) == (1, 2):
        return "pan=stereo|c0=c0|c1=c0"
    raise ValueError(f"no fold from {have} to {want} channels")


def write_wav(path: Path, samples: array.array, channels: int, fmt: str = "f32") -> None:
    """Write interleaved float32 samples as a WAV through ffmpeg (f32 work files, s16 masters)."""
    codec = {"f32": "pcm_f32le", "s16": "pcm_s16le"}[fmt]
    path.parent.mkdir(parents=True, exist_ok=True)
    out = subprocess.run(
        ["ffmpeg", "-nostdin", "-y", "-v", "error", "-f", "f32le", "-ar", str(RATE), "-ac", str(channels),
         "-i", "-", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-map_metadata", "-1",
         "-c:a", codec, str(path)],
        input=samples.tobytes(), capture_output=True)
    if out.returncode != 0:
        raise RuntimeError(f"{path}: write failed: {out.stderr.decode().strip()}")


def loudness(path: Path) -> dict:
    """EBU R128 integrated loudness (LUFS), loudness range (LU) and true peak (dBTP, 4x oversampled).

    Integrated loudness gates on 400 ms blocks, so a file shorter than 0.4 s reads -70 LUFS; the master
    never trims a cue below MIN_ONESHOT_SECONDS for that reason.
    """
    out = run(["ffmpeg", "-nostdin", "-v", "info", "-i", str(path), "-af", "ebur128=peak=true",
               "-f", "null", "-"]).stderr.decode()
    summary = out[out.rfind("Summary:"):]
    found = {
        "integrated": re.search(r"I:\s*(-?[\d.]+|-inf) LUFS", summary),
        "lra": re.search(r"LRA:\s*(-?[\d.]+) LU", summary),
        "truePeak": re.search(r"True peak:\s*\n\s*Peak:\s*(-?[\d.]+|-inf)", summary),
    }
    if any(v is None for v in found.values()):
        raise RuntimeError(f"{path}: ebur128 summary not found")
    return {k: float(v.group(1)) for k, v in found.items()}


def pair(samples: array.array, first: int) -> array.array:
    """One stereo pair of a four-channel night cue: 0 the day mix, 2 the night mix."""
    out = array.array("f", bytes(4 * (len(samples) // 2)))
    out[0::2] = samples[first::4]
    out[1::2] = samples[first + 1::4]
    return out


def join_pairs(day: array.array, night: array.array) -> array.array:
    """The day mix on channels 0 and 1, the night mix on 2 and 3."""
    if len(day) != len(night):
        raise ValueError(f"day and night mixes differ in length: {len(day)} and {len(night)} samples")
    out = array.array("f", bytes(8 * len(day)))
    for i, (src, c) in enumerate(((day, 0), (day, 1), (night, 0), (night, 1))):
        out[i::4] = src[c::2]
    return out


def residual_db(want: array.array, got: array.array) -> float:
    """How far `got` is from `want`, in dB relative to `want`, over 10 s from the middle: an encode stays well under
    -10, a mix of two different signals does not."""
    n = min(len(want), len(got))
    a = max(0, n // 4 * 2 - 5 * RATE * 2)
    power = err = 1e-12
    for w, g in zip(want[a:a + 10 * RATE * 2], got[a:a + 10 * RATE * 2]):
        power += w * w
        err += (w - g) * (w - g)
    return 10 * math.log10(err / power)


def mono_fold(samples: array.array, channels: int) -> array.array:
    if channels == 1:
        return samples
    return array.array("f", ((samples[i] + samples[i + 1]) * 0.5 for i in range(0, len(samples) - 1, 2)))


def window_db(samples: array.array, window: int) -> list[float]:
    """RMS level in dBFS of consecutive windows of a mono signal."""
    levels = []
    for start in range(0, len(samples) - window + 1, window):
        chunk = samples[start:start + window]
        rms = math.sqrt(sum(s * s for s in chunk) / window)
        levels.append(20 * math.log10(rms) if rms > 1e-9 else -180.0)
    return levels


LOOP_WINDOW_S = 0.1
LOOP_EDGE_WINDOWS = 5
LOOP_STEP_CONTEXT_S = 0.5
DROPOUT_DB = -24.0
WRAP_LEVEL_DB = 6.0


def loop_report(mono: array.array, start: int, end: int) -> dict:
    """The three ways a loop fails audibly (create-game-audio-assets skill), measured on [start, end).

    wrapStep: the jump from the last looped sample back to the first, against the p99.9 of the
    sample-to-sample steps within LOOP_STEP_CONTEXT_S on either side of the seam.
    wrapLevel: head versus tail RMS (an audible restart even with a tiny step).
    dropouts: interior windows more than DROPOUT_DB under the loudest window.
    """
    body = mono[start:end]
    ctx = int(LOOP_STEP_CONTEXT_S * RATE)
    around = list(body[-ctx:]) + list(body[:ctx])
    steps = sorted(abs(around[i] - around[i - 1]) for i in range(1, len(around)) if i != ctx)
    p999 = steps[int(len(steps) * 0.999)]
    seam = abs(body[0] - body[-1])
    levels = window_db(body, int(LOOP_WINDOW_S * RATE))
    peak = max(levels)
    head = max(levels[:LOOP_EDGE_WINDOWS])
    tail = max(levels[-LOOP_EDGE_WINDOWS:])
    dropouts = [(round(i * LOOP_WINDOW_S, 1), round(db, 1))
                for i, db in enumerate(levels[LOOP_EDGE_WINDOWS:-LOOP_EDGE_WINDOWS], LOOP_EDGE_WINDOWS)
                if db - peak < DROPOUT_DB]
    problems = []
    if seam > p999:
        problems.append(f"wrap step {seam:.5f} exceeds the p99.9 step {p999:.5f} around the seam")
    if abs(head - tail) > WRAP_LEVEL_DB:
        problems.append(f"head {head:.1f} dB vs tail {tail:.1f} dB differ by more than {WRAP_LEVEL_DB} dB")
    if dropouts:
        problems.append(f"interior dropout more than {-DROPOUT_DB:.0f} dB under peak at {dropouts[:4]}")
    return {"wrapStep": round(seam, 6), "stepP999": round(p999, 6), "headDb": round(head, 1),
            "tailDb": round(tail, 1), "minWindowDb": round(min(levels), 1), "problems": problems}


FLOOR_WINDOW_S = 0.05
FLOOR_PERCENTILE = 10
FLOOR_MIN_DB_BELOW_PEAK = 40.0
FLOOR_HISS_PCT = 50.0
FLOOR_INAUDIBLE_DB = 60.0
FLOOR_BANDS = {"below1500": "lowpass=f=1500:poles=2,lowpass=f=1500:poles=2",
               "above9k": "highpass=f=9000:poles=2,highpass=f=9000:poles=2"}


def decode_mono_filtered(path: Path, chain: str) -> array.array:
    """Mono (amplitude fold) 48 kHz decode through an ffmpeg -af chain."""
    have = probe(path)["channels"]
    af = (downmix(have, 1) + "," if have != 1 else "") + chain
    out = run(["ffmpeg", "-nostdin", "-v", "error", "-i", str(path), "-af", af, "-ar", str(RATE), "-f", "f32le",
               "-acodec", "pcm_f32le", "-"])
    if out.returncode != 0 or out.stderr.strip():
        raise RuntimeError(f"{path}: filtered decode errors: {out.stderr.decode().strip()}")
    samples = array.array("f")
    samples.frombytes(out.stdout)
    return samples


def floor_report(path: Path, head_s: float = 0.0, tail_s: float = 0.0) -> dict:
    """The noise floor of a one-shot against its loudest moment (the floor criterion, owner 2026-10-14).

    Levels are RMS of consecutive FLOOR_WINDOW_S windows of the mono fold. The peak is the loudest window.
    The floor is the FLOOR_PERCENTILE-th percentile window of the interior, which leaves out `head_s` and
    `tail_s` (a cut's fades ramp to digital silence and would pass any floor). The floor windows (those at
    or under that percentile) are split by band: under 1.5 kHz, 1.5-9 kHz and over 9 kHz (4-pole filters).
    It fails when the floor sits less than FLOOR_MIN_DB_BELOW_PEAK under the peak, or when it is a hiss:
    FLOOR_HISS_PCT or more of its power over 9 kHz while it is still within FLOOR_INAUDIBLE_DB of the peak.
    """
    full, _ = decode(path, 1)
    win = int(FLOOR_WINDOW_S * RATE)
    levels = window_db(full, win)
    n = len(levels)
    head, tail = math.ceil(head_s / FLOOR_WINDOW_S - 1e-9), math.ceil(tail_s / FLOOR_WINDOW_S - 1e-9)
    interior = list(range(head, n - tail)) or list(range(n))
    ranked = sorted(levels[i] for i in interior)
    floor_db = ranked[min(len(ranked) - 1, int(len(ranked) * FLOOR_PERCENTILE / 100))]
    quiet = [i for i in interior if levels[i] <= floor_db]

    def energy(samples: array.array) -> float:
        return sum(samples[j] * samples[j] for i in quiet for j in range(i * win, min((i + 1) * win, len(samples))))

    total = energy(full)
    pct = {k: (100 * energy(decode_mono_filtered(path, chain)) / total if total > 0 else 0.0)
           for k, chain in FLOOR_BANDS.items()}
    mid = max(0.0, 100 - pct["below1500"] - pct["above9k"])
    peak = max(levels)
    below = peak - floor_db
    problems = []
    if below < FLOOR_MIN_DB_BELOW_PEAK:
        problems.append(f"floor {floor_db:.1f} dB is only {below:.1f} dB under the {peak:.1f} dB peak window "
                        f"(needs {FLOOR_MIN_DB_BELOW_PEAK:.0f})")
    if pct["above9k"] >= FLOOR_HISS_PCT and below < FLOOR_INAUDIBLE_DB:
        problems.append(f"floor is a hiss: {pct['above9k']:.0f}% of its power is over 9 kHz")
    return {"peakWindowDb": round(peak, 1), "floorDb": round(floor_db, 1), "floorBelowPeakDb": round(below, 1),
            "floorBandPct": {"below1500": round(pct["below1500"], 1), "1500to9k": round(mid, 1),
                             "above9k": round(pct["above9k"], 1)},
            "interiorWindows": len(interior), "problems": problems}


def side_ratio_db(samples: array.array) -> float:
    """Side-to-mid energy of interleaved stereo in dB. Above 0 dB a mono fold loses over half its power."""
    mid = side = 0.0
    for i in range(0, len(samples) - 1, 2):
        m = samples[i] + samples[i + 1]
        s = samples[i] - samples[i + 1]
        mid += m * m
        side += s * s
    if side <= 1e-12:
        return -120.0
    if mid <= 1e-12:
        return 120.0
    return 10 * math.log10(side / mid)


PLACEHOLDER = re.compile(r"<[^<>]+>")


def placeholders(value: object, path: str = "") -> list[str]:
    """Dotted paths of strings still holding a template placeholder such as `<Suno song id>`."""
    if isinstance(value, dict):
        return [p for k, v in value.items() for p in placeholders(v, f"{path}.{k}" if path else k)]
    if isinstance(value, list):
        return [p for i, v in enumerate(value) for p in placeholders(v, f"{path}[{i}]")]
    return [path] if isinstance(value, str) and PLACEHOLDER.search(value) else []


def tool_versions() -> dict:
    ff = run(["ffmpeg", "-hide_banner", "-version"]).stdout.decode().splitlines()
    libs = {m.group(1): m.group(2).replace(" ", "")
            for line in ff for m in [re.match(r"\s*(libavcodec|libavformat|libavfilter)\s+([\d. ]+)/", line)] if m}
    opus = run(["pkg-config", "--modversion", "opus"])
    return {
        "ffmpeg": ff[0].split()[2] if ff else None,
        **libs,
        "libopus": opus.stdout.decode().strip() if opus.returncode == 0 else None,
        "aacEncoder": "ffmpeg native aac",
        "python": ".".join(map(str, __import__("sys").version_info[:3])),
    }
