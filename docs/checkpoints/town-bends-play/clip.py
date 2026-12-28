"""Turns the captured frames beside this script into wide-walk.mp4 and sharp-walk.mp4 (30 frames a second) and deletes them:
python3 docs/checkpoints/town-bends-play/clip.py"""
import pathlib
import subprocess

HERE = pathlib.Path(__file__).parent
for name in ("wide-walk", "sharp-walk"):
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-framerate", "30", "-i", str(HERE / f"{name}-%03d.jpg"),
                    "-vf", "scale=1280:-2", "-c:v", "libx264", "-crf", "20", "-pix_fmt", "yuv420p", "-movflags", "+faststart",
                    str(HERE / f"{name}.mp4")], check=True)
    for f in HERE.glob(f"{name}-[0-9][0-9][0-9].jpg"):
        f.unlink()
