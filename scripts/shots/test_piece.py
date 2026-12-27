"""Tests for the shot runner's black-frame check and retry (`make shots-test`)."""

from __future__ import annotations

import json
import pathlib
import sys
import tempfile
import unittest

from PIL import Image

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import piece  # noqa: E402
import targets  # noqa: E402

# A stand-in for hex-world: writes the frames named on its command line, black on the first run
# when BLACK_ONCE marks it, then normal. Exit code from EXIT.
FAKE_APP = """
import os, pathlib, sys
from PIL import Image
shots, marker = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
first = not marker.exists()
marker.write_text("ran")
colour = (0, 0, 0) if first and os.environ.get("BLACK_ONCE") else (90, 140, 60)
for n in sys.argv[3:]:
    Image.new("RGB", (64, 40), colour).save(shots / f"{n}.png")
if os.environ.get("BAD_SHADER"):
    print("ERROR failed to process shader error:")
sys.exit(int(os.environ.get("EXIT", "0")))
"""


class FrameCheck(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.d = pathlib.Path(self.tmp.name)

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def png(self, name: str, colour: tuple[int, int, int], size: tuple[int, int] = (1600, 1000)) -> pathlib.Path:
        p = self.d / name
        Image.new("RGB", size, colour).save(p)
        return p

    def test_black_frame_is_rejected(self) -> None:
        problem, mean = piece.frame_problem(self.png("black.png", (0, 0, 0)))
        self.assertEqual(mean, 0)
        self.assertIn("black", problem)

    def test_near_black_frame_is_rejected(self) -> None:
        problem, mean = piece.frame_problem(self.png("dim.png", (4, 4, 4)))
        self.assertLess(mean, piece.BLACK_MEAN)
        self.assertIn("black", problem)

    def test_scene_frame_passes(self) -> None:
        problem, mean = piece.frame_problem(self.png("scene.png", (90, 140, 60)))
        self.assertIsNone(problem)
        self.assertAlmostEqual(mean, (90 + 140 + 60) / 3 / 255, places=4)

    def test_luma_weights_green_over_blue(self) -> None:
        self.assertAlmostEqual(piece.frame_luma(self.png("white.png", (255, 255, 255))), 1.0, places=3)
        green = piece.frame_luma(self.png("green.png", (0, 200, 0)))
        blue = piece.frame_luma(self.png("blue.png", (0, 0, 200)))
        self.assertGreater(green, 3 * blue)

    def test_dark_scene_with_a_bright_patch_passes(self) -> None:
        im = Image.new("RGBA", (200, 100), (0, 0, 0, 255))
        im.paste((200, 200, 200, 255), (0, 0, 40, 100))
        p = self.d / "night.png"
        im.save(p)
        self.assertIsNone(piece.frame_problem(p)[0])

    def scene(self, name: str, gain: float = 1.0, haze: float = 0.0, fog: tuple[int, int, int] = (120, 70, 40)) -> pathlib.Path:
        """A textured island (checker of two greens and a roof red) on the void: each pixel scaled
        by `gain` (exposure), then mixed `haze` of the way to `fog`, as distance fog does."""
        im = Image.new("RGB", (256, 160), piece.VOID_RGB)
        px = im.load()
        cols = [(60, 110, 40), (30, 70, 25), (150, 60, 40)]
        for y in range(32, 160):
            for x in range(256):
                c = cols[((x // 4) + (y // 4)) % 3]
                c = tuple(min(255, round(v * gain)) for v in c)
                px[x, y] = tuple(round(v + (f - v) * haze) for v, f in zip(c, fog))
        p = self.d / name
        im.save(p)
        return p

    def test_contrast_ignores_exposure(self) -> None:
        noon = piece.frame_contrast(self.scene("noon.png"))
        dim = piece.frame_contrast(self.scene("dim.png", gain=0.45))
        self.assertGreater(noon, 0.2)
        self.assertAlmostEqual(dim / noon, 1.0, delta=0.08)

    def test_fogged_night_falls_below_the_floor_and_a_clear_night_passes(self) -> None:
        # The check's floor (check.mjs CONTRAST_FLOOR): night contrast at least 0.6 of noon's.
        noon = piece.frame_contrast(self.scene("noon.png"))
        clear = piece.frame_contrast(self.scene("clear.png", gain=0.4))
        fogged = piece.frame_contrast(self.scene("fogged.png", gain=0.4, haze=0.45))
        self.assertGreaterEqual(clear / noon, 0.6)
        self.assertLess(fogged / noon, 0.6)

    def test_the_void_is_not_counted(self) -> None:
        a = piece.frame_contrast(self.scene("a.png"))
        im = Image.new("RGB", (256, 320), piece.VOID_RGB)
        with Image.open(self.d / "a.png") as s:
            im.paste(s, (0, 0))
        im.save(self.d / "b.png")
        self.assertAlmostEqual(piece.frame_contrast(self.d / "b.png"), a, places=4)
        self.assertEqual(piece.frame_contrast(self.png("void.png", piece.VOID_RGB, (64, 64))), 0.0)

    def test_measure_reports_existing_frames(self) -> None:
        doc = piece.measure([str(self.scene("tod-night.png"))])
        f = doc["attempts"][-1]["frames"]["tod-night"]
        self.assertIsNone(f["problem"])
        self.assertGreater(f["contrast"], 0.0)
        self.assertEqual(set(f), {"mean", "luma", "contrast", "problem"})

    def test_missing_empty_and_corrupt_frames_are_rejected(self) -> None:
        self.assertEqual(piece.frame_problem(self.d / "none.png")[0], "missing")
        (self.d / "empty.png").write_bytes(b"")
        self.assertEqual(piece.frame_problem(self.d / "empty.png")[0], "empty")
        (self.d / "bad.png").write_bytes(b"not a png")
        self.assertTrue(piece.frame_problem(self.d / "bad.png")[0].startswith("unreadable"))

    def test_script_outputs_lists_frames_and_dumps(self) -> None:
        s = self.d / "s.json"
        s.write_text(
            json.dumps(
                [
                    {"cmd": "screenshot", "name": "a"},
                    {"cmd": "dump_state", "name": "d"},
                    {"cmd": "photo_export", "scale": 2, "name": "b"},
                    {"cmd": "wait", "frames": 2},
                ]
            )
        )
        self.assertEqual(piece.script_outputs(s), (["a", "b"], ["d"]))

    def test_a_script_must_end_with_exit(self) -> None:
        s = self.d / "s.json"
        s.write_text(json.dumps([{"cmd": "screenshot", "name": "a"}]))
        self.assertFalse(piece.ends_with_exit(s))
        self.assertEqual(piece.main(["--script", str(s), "--out", str(self.d)]), 2)
        s.write_text(json.dumps([{"cmd": "screenshot", "name": "a"}, {"cmd": "exit"}]))
        self.assertTrue(piece.ends_with_exit(s))


class Shoot(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.d = pathlib.Path(self.tmp.name)
        self.shots = self.d / "shots"
        self.app = self.d / "app.py"
        self.app.write_text(FAKE_APP)
        self.log = self.d / "log"

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def run_app(self, names: list[str], frames: list[str], env: dict[str, str]) -> list[dict]:
        cmd = ["env", *(f"{k}={v}" for k, v in env.items()), sys.executable, str(self.app)]
        cmd += [str(self.shots), str(self.d / "marker"), *names]
        return piece.shoot(cmd, frames, [], self.shots, 60, self.log)

    def test_clean_run_takes_one_attempt(self) -> None:
        tries = self.run_app(["a", "b"], ["a", "b"], {})
        self.assertEqual(len(tries), 1)
        self.assertEqual(tries[0]["problems"], [])
        self.assertEqual(len(tries[0]["load_before"]), 3)

    def test_black_frame_reruns_once(self) -> None:
        tries = self.run_app(["a"], ["a"], {"BLACK_ONCE": "1"})
        self.assertEqual(len(tries), 2)
        self.assertIn("black", tries[0]["problems"][0])
        self.assertEqual(tries[1]["problems"], [])

    def test_a_missing_frame_fails_both_attempts(self) -> None:
        tries = self.run_app(["a"], ["a", "b"], {})
        self.assertEqual(len(tries), 2)
        self.assertEqual(tries[1]["problems"], ["b: missing"])

    def test_a_stale_frame_does_not_pass(self) -> None:
        self.shots.mkdir()
        Image.new("RGB", (8, 8), (90, 140, 60)).save(self.shots / "b.png")
        tries = self.run_app(["a"], ["a", "b"], {})
        self.assertEqual(tries[-1]["problems"], ["b: missing"])

    def test_a_failing_exit_is_a_failed_attempt(self) -> None:
        tries = self.run_app(["a"], ["a"], {"EXIT": "3"})
        self.assertEqual(tries[-1]["problems"], ["exit 3"])

    def test_a_shader_that_does_not_compile_fails_the_run(self) -> None:
        tries = self.run_app(["a"], ["a"], {"BAD_SHADER": "1"})
        self.assertIn("a shader did not compile", tries[-1]["problems"][0])

    def test_a_hang_times_out_and_retries_once(self) -> None:
        tries = piece.shoot(["sleep", "5"], ["a"], [], self.shots, 0.3, self.log)
        self.assertEqual(len(tries), 2)
        self.assertTrue(all(t["timed_out"] for t in tries))
        self.assertIn("timed out after 0.3 s", tries[-1]["problems"])


class Targets(unittest.TestCase):
    """The shots manifest (scripts/shots/targets.json) and its generated doc block."""

    # CI's sparse checkout excludes all of docs/ (the checkpoint media), so the two
    # file-backed cases skip there and run in the local gates. The manifest itself
    # travels in scripts/ and its two pure cases always run.

    def test_manifest_rows_are_well_formed(self) -> None:
        # load() itself raises on a bad row shape or a duplicate name.
        rows = targets.load()
        self.assertGreaterEqual(len(rows), 14)
        for row in rows:
            self.assertRegex(row["name"], r"^[a-z0-9-]+$")
            self.assertTrue(row["about"].strip())
            self.assertTrue(row["doc"].strip())

    def test_every_script_exists_and_ends_with_exit(self) -> None:
        if not targets.DOC.exists():
            self.skipTest("docs/ is absent (CI sparse checkout excludes it)")
        for row in targets.load():
            for run in row["runs"]:
                path = targets.REPO / run["script"]
                self.assertTrue(path.exists(), run["script"])
                self.assertTrue(piece.ends_with_exit(path), f'{run["script"]}: last command must be "exit"')

    def test_every_out_is_under_docs_checkpoints(self) -> None:
        for row in targets.load():
            for run in row["runs"]:
                out = pathlib.PurePosixPath(run["out"])
                self.assertEqual(out.parts[:2], ("docs", "checkpoints"), run["out"])

    def test_every_check_exists(self) -> None:
        if not targets.DOC.exists():
            self.skipTest("docs/ is absent (CI sparse checkout excludes it)")
        for row in targets.load():
            if "check" in row:
                self.assertTrue((targets.REPO / row["check"]).exists(), row["check"])

    def test_a_check_runs_after_the_captures_on_the_last_out(self) -> None:
        for row in targets.load():
            line = targets.commands(row["name"], [])
            if "check" in row:
                self.assertTrue(line.endswith(f'&& node {row["check"]} {row["runs"][-1]["out"]}'), line)
            else:
                self.assertNotIn("&& node ", line)

    def test_doc_block_matches_the_manifest(self) -> None:
        if not targets.DOC.exists():
            self.skipTest("docs/ is absent (CI sparse checkout excludes it)")
        doc = targets.DOC.read_text()
        begin = doc.index(targets.DOC_BEGIN)
        end = doc.index(targets.DOC_END)
        block = doc[begin + len(targets.DOC_BEGIN) + 1 : end - 1]
        self.assertEqual(block, targets.markdown())


if __name__ == "__main__":
    unittest.main()
