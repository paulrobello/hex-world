"""Turns the captured frames beside this script into front.mp4 (20 frames a second) and deletes them:
python3 docs/checkpoints/town-people/clip.py"""
import pathlib
import subprocess

HERE = pathlib.Path(__file__).parent
for name in ("front",):
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-framerate", "20", "-i", str(HERE / f"{name}-%03d.jpg"), "-frames:v", "225",
                    "-vf", "scale=1280:-2", "-c:v", "libx264", "-crf", "20", "-pix_fmt", "yuv420p", "-movflags", "+faststart",
                    str(HERE / f"{name}.mp4")], check=True)
    for f in HERE.glob(f"{name}-[0-9][0-9][0-9].jpg"):
        f.unlink()
