# exe 하나로 묶는 설정: pyinstaller SilverBarista.spec
import sys

sys.path.insert(0, "src")
from app import NAME, VERSION
from PyInstaller.utils.win32.versioninfo import (FixedFileInfo, StringFileInfo, StringStruct, StringTable,
                                                 VarFileInfo, VarStruct, VSVersionInfo)

number = tuple(map(int, VERSION.split("."))) + (0,)
texts = {"FileDescription": NAME, "ProductName": NAME, "FileVersion": VERSION, "ProductVersion": VERSION,
         "OriginalFilename": NAME + ".exe", "LegalCopyright": "Copyright (c) 2026 Mangom72, MIT License"}
version = VSVersionInfo(
    FixedFileInfo(filevers=number, prodvers=number),
    [StringFileInfo([StringTable("041204B0", [StringStruct(k, x) for k, x in texts.items()])]),
     VarFileInfo([VarStruct("Translation", [0x0412, 1200])])])

a = Analysis(
    ["src/main.py"], pathex=["src"],
    datas=[("assets/templates", "assets/templates"), ("assets/fonts", "assets/fonts"),
           ("LICENSE", "."), ("THIRD_PARTY_NOTICES.md", "."), ("licenses", "licenses")],
    excludes=["PIL", "tkinter", "pystray", "unittest", "PySide6.QtNetwork", "PySide6.QtOpenGL"])
# 쓰지 않는 큰 파일: 동영상 코덱, 소프트웨어 OpenGL, Qt 자체 번역
drop = ("opencv_videoio_ffmpeg", "opengl32sw", "translations")
a.binaries = [b for b in a.binaries if not any(d in b[0] for d in drop)]
a.datas = [d for d in a.datas if not d[0].replace("\\", "/").startswith("PySide6/translations")]
exe = EXE(PYZ(a.pure), a.scripts, a.binaries, a.datas, name=NAME, icon="assets/icon.ico", version=version,
          console=False, upx=False)
