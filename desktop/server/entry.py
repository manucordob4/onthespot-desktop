"""Entrada del servidor de OnTheSpot dentro de la app de escritorio (macOS).

La app Tauri lo arranca con `python3 -I -B entry.py` y estas variables:
ONTHESPOTDIR, ONTHESPOT_PORT, FFMPEG_PATH, ONTHESPOT_WEBUI_DIST y PATH.

`entry.py --update-ytdlp` instala la última nightly de yt-dlp (y su yt-dlp-ejs)
en ONTHESPOTDIR/pylib, que va la primera en sys.path.
"""

import importlib.metadata as md
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import sysconfig
import threading
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
DATA = Path(os.environ["ONTHESPOTDIR"])
PYLIB = DATA / "pylib"


def version_tuple(v):
    return tuple(int(n) for n in re.findall(r"\d+", v))


def pylib_ytdlp_version(path):
    for dist in md.distributions(path=[str(path)]):
        if dist.metadata["Name"].lower() == "yt-dlp":
            return dist.version
    return None


def bundled_ytdlp_version():
    return pylib_ytdlp_version(sysconfig.get_path("purelib"))


def setup_paths():
    # Un pylib viejo (de antes de reconstruir la app) taparía el yt-dlp nuevo del paquete.
    if PYLIB.is_dir():
        own = pylib_ytdlp_version(PYLIB)
        if not own or version_tuple(own) <= version_tuple(bundled_ytdlp_version()):
            shutil.rmtree(PYLIB, ignore_errors=True)
    if PYLIB.is_dir():
        sys.path.insert(0, str(PYLIB))
    sys.path.insert(1, str(HERE / "src"))


def first_run_config():
    cfg = DATA / "otsconfig.json"
    if cfg.exists():
        return
    home = Path.home()
    data = json.loads((HERE / "src/onthespot/otsconfig_default.json").read_text())
    data.update(json.loads((HERE / "ajustes-hifi.json").read_text()))
    data["audio_download_path"] = str(home / "Music/OnTheSpot")
    data["video_download_path"] = str(home / "Movies/OnTheSpot")
    DATA.mkdir(parents=True, exist_ok=True)
    cfg.write_text(json.dumps(data, indent=4, ensure_ascii=False))


def watch_parent():
    # Si la app muere de golpe, el padre pasa a ser launchd: matamos todo el grupo (python, ffmpeg, deno).
    parent = os.getppid()
    while True:
        time.sleep(1)
        if os.getppid() != parent:
            os.killpg(0, signal.SIGKILL)


def serve():
    first_run_config()
    setup_paths()
    os.environ.setdefault("PROTOCOL_BUFFERS_PYTHON_IMPLEMENTATION", "python")
    threading.Thread(target=watch_parent, daemon=True).start()
    import uvicorn
    import yt_dlp

    print(f"yt-dlp {yt_dlp.version.__version__} desde {Path(yt_dlp.__file__).parent}", flush=True)
    uvicorn.run(
        "onthespot.main:app",
        host="127.0.0.1",
        port=int(os.environ["ONTHESPOT_PORT"]),
        timeout_graceful_shutdown=3,
    )


def pip(*args):
    subprocess.run(
        [sys.executable, "-I", "-m", "pip", "--disable-pip-version-check", "--no-cache-dir", *args],
        check=True,
    )


def update_ytdlp():
    before = pylib_ytdlp_version(PYLIB) if PYLIB.is_dir() else None
    print(f"Antes: yt-dlp {before or bundled_ytdlp_version()}", flush=True)
    new = DATA / "pylib.nuevo"
    shutil.rmtree(new, ignore_errors=True)
    # shortcut: solo yt-dlp y yt-dlp-ejs (sin sus otras dependencias), si una versión nueva exige otra, reconstruir la app.
    pip("install", "--target", str(new), "--no-deps", "--upgrade", "--pre", "yt-dlp")
    # yt-dlp fija la versión exacta de yt-dlp-ejs que necesita: la leemos de sus metadatos.
    dist = next(d for d in md.distributions(path=[str(new)]) if d.metadata["Name"].lower() == "yt-dlp")
    ejs = [r.split(";")[0].strip() for r in dist.requires or [] if r.lower().startswith("yt-dlp-ejs")]
    pip("install", "--target", str(new), "--no-deps", "--upgrade", ejs[0] if ejs else "yt-dlp-ejs")
    old = DATA / "pylib.viejo"
    shutil.rmtree(old, ignore_errors=True)
    if PYLIB.exists():
        PYLIB.rename(old)
    new.rename(PYLIB)
    shutil.rmtree(old, ignore_errors=True)
    after = pylib_ytdlp_version(PYLIB)
    if version_tuple(after) <= version_tuple(bundled_ytdlp_version()):
        print("La app ya lleva la última versión; se usa la del paquete.", flush=True)
    print(f"Después: yt-dlp {after}", flush=True)


if __name__ == "__main__":
    update_ytdlp() if "--update-ytdlp" in sys.argv else serve()
