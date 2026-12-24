"""Redirige les appels à yt-dlp et ixd vers les exe du dossier lib."""
import os
import shutil
import subprocess
import sys

_LIB = os.path.join(os.path.dirname(sys.executable), "lib")
_TARGETS = {
    "yt-dlp": "runtime-yt-dlp.exe",
    "yt_dlp": "runtime-yt-dlp.exe",
    "ixd": "runtime-ixd.exe",
}


def _target(value):
    name = os.path.basename(str(value)).lower()
    stem, ext = os.path.splitext(name)
    if ext in ("", ".exe", ".cmd", ".bat") and stem in _TARGETS:
        return os.path.join(_LIB, _TARGETS[stem])
    return None


def _fix(args):
    if isinstance(args, (list, tuple)):
        # couvre [exe, ...], ["cmd", "/c", exe, ...] et [python, "-m", "yt_dlp", ...]
        for i, value in enumerate(args[:3]):
            exe = _target(value)
            if exe:
                return [exe, *args[i + 1:]]
    return None


_Popen = subprocess.Popen


class _RedirectPopen(_Popen):
    def __init__(self, args, *a, **kw):
        new = _fix(args)
        if new:
            args = new
            kw["shell"] = False
            kw.pop("executable", None)
        super().__init__(args, *a, **kw)


_which = shutil.which
subprocess.Popen = _RedirectPopen
shutil.which = lambda cmd, *a, **kw: _target(cmd) or _which(cmd, *a, **kw)
