"""exe에 들어가는 Rust 구성 요소의 라이선스 전문을 ../licenses/rust-crates.txt 로 모은다.

의존성을 바꾼 뒤 Git Bash에서 실행: python licenses.py
"""
import json
import pathlib
import subprocess

HERE = pathlib.Path(__file__).resolve().parent
TARGET = "x86_64-pc-windows-gnu"
# 패키지에 전문이 빠져 있는 것. 저장소의 LICENSE-MIT 에 적힌 저작권 표시.
EGUI = "Copyright (c) 2018-2021 Emil Ernerfeldt <emil.ernerfeldt@gmail.com>"
MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""


def cargo(*args):
    return subprocess.run(["cargo", *args], cwd=HERE, check=True, capture_output=True, encoding="utf8").stdout


def texts(folder, expression):
    """고른 라이선스의 전문들. MIT 로 쓸 수 있으면 MIT 만."""
    files = [f for f in sorted(folder.iterdir()) if f.is_file()
             and f.name.lower().startswith(("license", "licence", "copying", "notice", "unlicense"))]
    mit = [f for f in files if "mit" in f.name.lower()]
    if "MIT" in expression and mit and " AND " not in expression:
        files = mit
    files = [f for f in files if "gpl" not in f.name.lower()]
    return [f.read_text(encoding="utf8", errors="replace").replace("\r\n", "\n").strip() for f in files]


used = set(cargo("tree", "--target", TARGET, "-e", "normal", "--prefix", "none", "-f", "{p}").replace(" (*)", "").splitlines())
used = {tuple(line.split()[:2]) for line in used if line.strip()}
groups, missing = {}, []
for p in json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", TARGET))["packages"]:
    if (p["name"], "v" + p["version"]) not in used or not p["source"]:
        continue
    found = texts(pathlib.Path(p["manifest_path"]).parent, p["license"] or "")
    if not found:
        if "emilk/egui" in (p["repository"] or ""):
            found = [EGUI + "\n\n" + MIT]
        elif "MIT" in p["license"] and p["authors"]:
            found = ["Copyright (c) " + ", ".join(p["authors"]) + "\n\n" + MIT]
        else:
            missing.append((p["name"], p["version"], p["license"], p["authors"], p["repository"]))
            continue
    for text in found:
        groups.setdefault(text, []).append(f"{p['name']} {p['version']} ({p['license']})")
out = ["SilverBarista.exe에 들어 있는 Rust 구성 요소의 라이선스 전문 / License texts of the Rust crates in SilverBarista.exe"]
for text, names in sorted(groups.items(), key=lambda g: g[1]):
    out.append("=" * 78 + "\n" + "\n".join(sorted(names)) + "\n" + "-" * 78 + "\n" + text)
(HERE / "../licenses/rust-crates.txt").write_text("\n\n".join(out) + "\n", encoding="utf8", newline="\n")
print(len(used), "개,", len(groups), "가지 전문, 빠진 것:", *missing, sep="\n")
