"""설정. 바꾸는 즉시 settings.json 에 저장한다."""
import json
import os
from pathlib import Path

from app import DATA
from lang import NAMES, system_lang, tr

PATH = DATA / "settings.json"
KEYS = [f"F{n}" for n in range(1, 13)]
POSITIONS = {"right": "점수 왼쪽", "left": "화면 왼쪽 위"}
GFN = "geforcenow.exe"
DEFAULTS = {"lang": system_lang(), "window": GFN, "target_on": True, "tickets": 100, "auto_exit": True,
            "widget": True, "widget_pos": "right",
            "key_toggle": "F8", "key_quit": "F9", "dry": False}

# 보상: 500점당 상자 1개, 한 판에 최대 50개. 상자당 일정표 2장, 보상 2,000.
BOX_POINTS, BOX_MAX, BOX_TICKETS, BOX_REWARD = 500, 50, 2, 2000
TICKETS_LIMIT = 1000              # 설정할 수 있는 목표 일정표 수


def boxes_of(score):
    """한 판의 점수로 받을 상자 수."""
    return min((score or 0) // BOX_POINTS, BOX_MAX)


def _valid(key, value):
    if key == "tickets":
        return type(value) is int and BOX_TICKETS <= value <= TICKETS_LIMIT
    if key == "window":                # 게임 창의 실행 파일 이름 (제목은 바뀔 수 있다)
        return type(value) is str and value == value.lower() and 4 < len(value) < 260 and value.endswith(".exe")
    if key == "lang":
        return value in NAMES
    if key == "widget_pos":
        return value in POSITIONS
    if key == "key_toggle":
        return value in KEYS
    if key == "key_quit":
        return value == "" or value in KEYS
    return type(value) is bool


class Settings:
    def __init__(self, path=PATH):
        self.path, self.data = Path(path), dict(DEFAULTS)
        try:
            saved = json.loads(self.path.read_text("utf-8"))
        except (OSError, ValueError):
            saved = {}
        # 창을 고른 적이 없으면 앱이 SilverPalace를 찾아 고른다 (ui.App.find_game)
        self.chosen = isinstance(saved, dict) and _valid("window", saved.get("window"))
        if isinstance(saved, dict):
            self.data.update({k: x for k, x in saved.items() if k in DEFAULTS and _valid(k, x)})
        if self.data["key_toggle"] == self.data["key_quit"]:
            self.data.update(key_toggle=DEFAULTS["key_toggle"], key_quit=DEFAULTS["key_quit"])

    @property
    def boxes(self):
        """목표 일정표로 받을 수 있는 상자 수. 한 장이 남으면 버린다."""
        return self.data["tickets"] // BOX_TICKETS

    def __getitem__(self, key):
        return self.data[key]

    def set(self, key, value):
        """저장에 성공하면 "", 아니면 사용자에게 보여 줄 이유."""
        if not _valid(key, value):
            return tr("쓸 수 없는 값입니다.")
        other = {"key_toggle": "key_quit", "key_quit": "key_toggle"}.get(key)
        if other and value == self.data[other]:
            return tr("{key}는 이미 다른 동작에 쓰고 있습니다.", key=value)
        data = {**self.data, key: value}
        chosen = self.chosen or key == "window"
        saved = {k: x for k, x in data.items() if chosen or k != "window"}
        temp = self.path.with_suffix(".tmp")
        try:
            self.path.parent.mkdir(parents=True, exist_ok=True)
            temp.write_text(json.dumps(saved, ensure_ascii=False, indent=2), "utf-8")
            os.replace(temp, self.path)
        except OSError:
            return tr("설정을 저장하지 못했습니다.")
        self.data, self.chosen = data, chosen
        return ""
