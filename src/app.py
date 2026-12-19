"""앱 이름과 파일 위치, 시작 메뉴 바로가기."""
import os
import subprocess
import sys
from pathlib import Path

import cv2
import numpy as np

NAME, VERSION = "SilverBarista", "1.0.0"
FROZEN = getattr(sys, "frozen", False)                # exe로 묶여 실행 중인지
_root = Path(__file__).resolve().parent.parent
ASSETS = (Path(sys._MEIPASS) if FROZEN else _root) / "assets"
# 설정, 기록, 확인용 화면을 두는 곳
DATA = Path(os.environ["LOCALAPPDATA"]) / NAME if FROZEN else _root / "local"
LOG, DEBUG = DATA / "macro.log", DATA / "debug"
SHORTCUT = Path(os.environ.get("APPDATA", "")) / "Microsoft/Windows/Start Menu/Programs" / f"{NAME}.lnk"


def read_image(path):
    """cv2.imread 는 한글이 든 경로를 못 열 수 있어 바이트로 읽는다."""
    return cv2.imdecode(np.fromfile(path, np.uint8), cv2.IMREAD_COLOR)


def save_debug(name, img):
    DEBUG.mkdir(parents=True, exist_ok=True)
    cv2.imencode(".png", img)[1].tofile(DEBUG / name)


def set_shortcut(on):
    """시작 메뉴 바로가기를 만들거나 지운다. 성공하면 True."""
    try:
        if not on:
            SHORTCUT.unlink(missing_ok=True)
            return True
        subprocess.run(
            ["powershell", "-NoProfile", "-Command",
             "$l = (New-Object -ComObject WScript.Shell).CreateShortcut($env:SB_LINK);"
             "$l.TargetPath = $env:SB_EXE; $l.WorkingDirectory = Split-Path $env:SB_EXE; $l.Save()"],
            env={**os.environ, "SB_LINK": str(SHORTCUT), "SB_EXE": sys.executable},
            creationflags=subprocess.CREATE_NO_WINDOW, timeout=20, check=True)
        return SHORTCUT.exists()
    except (OSError, subprocess.SubprocessError):
        return False
