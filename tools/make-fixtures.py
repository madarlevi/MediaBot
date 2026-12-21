"""Create synthetic media fixtures (generated test pattern, no real content)."""
import subprocess, sys, pathlib, shutil
root = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "testdata/media")
names = """movies/Inception.2010.1080p.BluRay.x264-GRP.mkv
movies/The.Matrix.1999.720p.BRRip.x264.mkv
movies/Macskafogó (1986).mkv
movies/A.tanu.1969.DVDRip.avi
movies/Blade.Runner.2049.2017.2160p.UHD.mkv
movies/2001.A.Space.Odyssey.1968.mkv
movies/Dune.mkv
tv/Breaking.Bad.S01E01.720p.HDTV.x264.mkv
tv/Breaking.Bad.S01E02.720p.HDTV.x264.mkv
tv/Breaking.Bad.1x03.mkv
tv/Game.of.Thrones.S01E01E02.1080p.mkv
tv/The Office US - 2x04 - The Fire.mkv
tv/Firefly/Season 1/Firefly - 01.mkv""".splitlines()
root.mkdir(parents=True, exist_ok=True); seed = root.parent/"seed.mkv"
subprocess.run(["ffmpeg","-v","error","-y","-f","lavfi","-i","testsrc2=s=1280x720:r=24:d=4","-f","lavfi","-i","sine=440:d=4","-c:v","libx264","-preset","ultrafast","-c:a","aac","-metadata:s:a:0","language=eng",str(seed)],check=True)
for n in names:
    p = root/n; p.parent.mkdir(parents=True, exist_ok=True); shutil.copy(seed, p)
(root/"movies/The.Matrix.1999.720p.BRRip.x264.srt").write_text("1\n00:00:01,000 --> 00:00:03,000\nÁrvíztűrő tükörfúrógép\n", encoding="utf-8")
print(len(names), "fixtures in", root)
