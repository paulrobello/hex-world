"""Turns the captured frames beside this script into cross-walk.mp4 (30 frames a second) and deletes them:
python3 docs/checkpoints/town-crossing-play/clip.py"""
import pathlib
import subprocess

HERE = pathlib.Path(__file__).parent
subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-framerate", "30", "-i", str(HERE / "cross-walk-%03d.jpg"),
                "-vf", "crop=1100:688:500:150,scale=1280:-2", "-c:v", "libx264", "-crf", "20", "-pix_fmt", "yuv420p",
                "-movflags", "+faststart", str(HERE / "cross-walk.mp4")], check=True)
for f in HERE.glob("cross-walk-[0-9][0-9][0-9].jpg"):
    f.unlink()
