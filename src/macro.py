"""게임 조작: 입력, 진행 순서, 영업 종료와 수령. 고른 게임 창이 앞에 있을 때만 입력한다."""
import ctypes
import logging
import os
import threading
import time
from ctypes import wintypes

import cv2
import mss
import numpy as np

import app
import lang
import vision as v
from logic import BarAim, Chooser, Peek, ScoreGate
from settings import BOX_MAX, BOX_POINTS, BOX_TICKETS, Settings, boxes_of

# ---- 조절값 (초) ----
MOVE_DELAY = 0.035    # 커서 이동 후 누르기 전
HOLD = 0.035          # 버튼/키를 누르고 있는 시간
CLICK_GAP = 0.05      # 클릭 사이
MAX_SLOW = 3.0        # 실패할 때마다 느려지는 배율의 상한
SNAP_AFTER, SNAP_MAX = 0.8, 10       # 이 시간 넘게 못 읽으면 카드 영역을 debug/ 에 저장
SCORE_EVERY = 0.1     # 점수를 읽는 간격
BAR_LAG = 0.07        # 타이밍 바: 화면 지연 + 입력 지연. 늦게 눌리면 늘리고 빠르면 줄인다
BAR_COOLDOWN = 0.35   # 한 번 누른 뒤 다음 판정까지
STEP_TIMEOUTS = (0.45, 0.6, 1.0)   # 다음을 누른 뒤 화면 전환 대기 (시도별)

BUTTON = {
    "orange": (1568, 290), "blue": (1718, 290), "green": (1869, 290),
    "small": (1568, 525), "medium": (1718, 525), "large": (1869, 525),
    "milk": (1568, 290), "ice": (1718, 290), "water": (1869, 290),
    "vanilla": (1568, 525), "hazelnut": (1718, 525), "caramel": (1869, 525),
    "snowtop": (1568, 760),
}
RESET = (361, 1006)
NEXT_BUTTON = (1717, 1030)
REMAKE_BUTTON = (1178, 667)     # 확인창의 "다시 제조"
EXIT_BUTTON = (200, 1026)       # 일시 정지 메뉴의 "영업 종료"
BLANK = (1000, 880)             # 결과 화면의 빈 곳
CLAIM_BUTTON = (1352, 1029)     # 보상 화면의 "보상 수령"
MINUS_BUTTON = (828, 547)       # 보상 화면에서 받을 상자 줄이기
RETRY_BUTTON = (1264, 1029)     # 수령한 뒤의 "다시 도전"
EXIT_TIMEOUT = 60.0             # 영업 종료부터 다음 판 시작까지
VK_F1 = 0x70
SPACE, ESC = (0x20, 0x39), (0x1B, 0x01)      # (가상 키, 스캔 코드)

user32 = ctypes.WinDLL("user32", use_last_error=True)
kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
user32.GetForegroundWindow.restype = wintypes.HWND
user32.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
user32.GetClientRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
user32.ClientToScreen.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.POINT)]
user32.GetAsyncKeyState.restype = ctypes.c_short
ENUM = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
user32.EnumWindows.argtypes = [ENUM, wintypes.LPARAM]
user32.IsWindowVisible.argtypes = [wintypes.HWND]
user32.GetWindowLongW.argtypes = [wintypes.HWND, ctypes.c_int]
user32.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
dwmapi = ctypes.WinDLL("dwmapi")
dwmapi.DwmGetWindowAttribute.argtypes = [wintypes.HWND, wintypes.DWORD, ctypes.c_void_p, wintypes.DWORD]
kernel32.OpenProcess.restype = wintypes.HANDLE
kernel32.CloseHandle.argtypes = [wintypes.HANDLE]
kernel32.QueryFullProcessImageNameW.argtypes = [
    wintypes.HANDLE, wintypes.DWORD, wintypes.LPWSTR, ctypes.POINTER(wintypes.DWORD)]


class MOUSEINPUT(ctypes.Structure):
    _fields_ = [("dx", wintypes.LONG), ("dy", wintypes.LONG), ("mouseData", wintypes.DWORD),
                ("dwFlags", wintypes.DWORD), ("time", wintypes.DWORD),
                ("dwExtraInfo", ctypes.c_size_t)]


class KEYBDINPUT(ctypes.Structure):
    _fields_ = [("wVk", wintypes.WORD), ("wScan", wintypes.WORD), ("dwFlags", wintypes.DWORD),
                ("time", wintypes.DWORD), ("dwExtraInfo", ctypes.c_size_t)]


class _U(ctypes.Union):
    _fields_ = [("mi", MOUSEINPUT), ("ki", KEYBDINPUT)]


class INPUT(ctypes.Structure):
    _anonymous_ = ("u",)
    _fields_ = [("type", wintypes.DWORD), ("u", _U)]


user32.SendInput.argtypes = [wintypes.UINT, ctypes.POINTER(INPUT), ctypes.c_int]


def _send(inp):
    if user32.SendInput(1, ctypes.byref(inp), ctypes.sizeof(INPUT)) != 1:
        raise OSError(f"SendInput 실패 ({ctypes.get_last_error()})")


def mouse(flags, x=0, y=0):
    _send(INPUT(type=0, mi=MOUSEINPUT(x, y, 0, flags, 0, 0)))


def key(code, up):
    _send(INPUT(type=1, ki=KEYBDINPUT(*code, 2 if up else 0, 0, 0)))


def exe_of(hwnd):
    """창을 띄운 프로그램의 실행 파일 이름 (소문자), 알 수 없으면 ""."""
    pid = wintypes.DWORD()
    user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
    proc = kernel32.OpenProcess(0x1000, False, pid.value)
    if not proc:
        return ""
    buf, size = ctypes.create_unicode_buffer(1024), wintypes.DWORD(1024)
    ok = kernel32.QueryFullProcessImageNameW(proc, 0, buf, ctypes.byref(size))
    kernel32.CloseHandle(proc)
    return os.path.basename(buf.value).lower() if ok else ""


def game_rect(exe):
    """exe의 창이 앞에 있으면 화면상의 (x, y, w, h), 아니면 None."""
    hwnd = user32.GetForegroundWindow()
    if not hwnd or exe_of(hwnd) != exe:
        return None
    rect, origin = wintypes.RECT(), wintypes.POINT(0, 0)
    user32.GetClientRect(hwnd, ctypes.byref(rect))
    user32.ClientToScreen(hwnd, ctypes.byref(origin))
    if rect.right < 640 or rect.bottom < 360:
        return None
    return origin.x, origin.y, rect.right, rect.bottom


def list_windows():
    """고를 수 있는 창: {실행 파일 이름: 창 제목}. 앞에 있는 창부터."""
    found, me = {}, os.getpid()

    def visit(hwnd, _):
        pid, cloaked = wintypes.DWORD(), wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        if pid.value == me or not user32.IsWindowVisible(hwnd) or user32.GetWindowLongW(hwnd, -20) & 0x80:
            return True
        dwmapi.DwmGetWindowAttribute(hwnd, 14, ctypes.byref(cloaked), 4)     # 숨겨진 스토어 앱
        title = ctypes.create_unicode_buffer(200)
        user32.GetWindowTextW(hwnd, title, 200)
        exe = exe_of(hwnd) if title.value and not cloaked.value else ""
        if exe and exe != "explorer.exe":
            found.setdefault(exe, title.value)
        return True

    user32.EnumWindows(ENUM(visit), 0)
    return found


def find_silver_palace(found):
    """열린 창 목록에서 SilverPalace의 실행 파일 이름, 없으면 None."""
    def plain(text):
        return "".join(c for c in text.lower() if c.isalnum())

    names = ("silverpalace", "실버팰리스")
    by_exe = [exe for exe in found if any(n in plain(exe) for n in names)]
    # 제목은 정확히 같을 때만 (게임 이름이 들어간 웹페이지를 고르지 않게)
    by_title = [exe for exe, title in found.items() if plain(title) in names]
    return next(iter(by_exe + by_title), None)


class Stopped(Exception):
    """정지했거나 게임 창이 뒤로 갔다."""


class Reached(Exception):
    """목표 점수에 닿았다. 만들던 커피를 버리고 영업을 종료한다."""


class Macro:
    def __init__(self, settings):
        self.settings, self.running, self.quit = settings, False, False
        self.slow, self.rect, self.sct = 1.0, None, None
        self.snaps = 0
        self.next_by_click = False    # 다음을 스페이스 대신 클릭으로 누를지
        self.gate, self.scored = ScoreGate(), 0.0
        # 화면(ui.py)이 읽어 가는 상태
        self.reached = False          # 목표에 닿아 멈췄는지
        self.banked, self.round = 0, 1     # 앞선 판에서 모은 상자, 몇 번째 판
        self.leaving = ""             # "exit": 영업 종료 중, "claim": 수령 누름, "retry": 다시 도전 누름
        self.before = 0               # 이번 판을 빼고 앞서 받은 상자
        self.short = False            # 일정표가 모자라 번 상자를 다 못 고름
        self.final = None             # 끝낸 판의 목표 점수
        self.elapsed, self.since = 0.0, None
        self.order = self.next = None
        self.done = self.retries = 0
        self.message = ("", {})       # (한국어 문구, 값). 화면에서 앱 언어로 바꾼다
        self.failed, self.finished = False, False

    @property
    def note(self):
        text, values = self.message
        return text.format(**values) if values else text

    @note.setter
    def note(self, text):
        self.message = (text, {})

    def say(self, text, **values):
        """화면과 기록에 남긴다. 기록은 항상 한국어다."""
        self.message = (text, values)
        logging.info(self.note)

    def idle(self, text, **values):
        """대기 이유. 매 프레임 불리므로 바뀔 때만 기록한다."""
        if self.message != (text, values):
            self.say(text, **values)

    def state(self):
        if self.failed:
            return "오류"
        if self.reached:
            return "목표 도달"
        if not self.running:
            return "정지"
        if game_rect(self.settings["window"]) is None:
            return "창 대기"
        return "인식만" if self.settings["dry"] else "실행 중"

    def score(self):
        return self.gate.value

    def goal(self):
        """이번 판에서 채울 점수. 목표를 껐으면 None."""
        if not self.settings["target_on"]:
            return None
        if self.final is not None:
            return self.final
        left = max(self.settings.boxes - self.banked, 1)
        return min(left, BOX_MAX) * BOX_POINTS

    def progress(self):
        """전체 목표 중 채운 비율. 목표를 껐거나 점수를 아직 모르면 None."""
        if not self.settings["target_on"] or self.score() is None:
            return None
        now = 0 if self.final is not None else min(self.score(), BOX_MAX * BOX_POINTS)
        return min((self.banked * BOX_POINTS + now) / (self.settings.boxes * BOX_POINTS), 1.0)

    def target_changed(self):
        """멈춘 뒤 목표를 바꾸면 예전 "목표 도달" 표시를 지운다."""
        if self.reached:
            self.reached, self.final, self.banked, self.note = False, None, 0, ""

    def clock(self):
        """이번에 시작한 뒤 흐른 시간(초)."""
        since = self.since
        return self.elapsed if since is None else time.monotonic() - since

    # ---- 시작과 정지 ----
    def toggle(self):
        if self.running:
            self.stop("")
            return
        self.failed = self.reached = False
        self.gate = ScoreGate()
        self.done = self.retries = self.banked = 0
        self.round, self.leaving, self.final = 1, "", None
        self.since = time.monotonic()
        self.say("시작")
        self.running = True

    def stop(self, why, **values):
        self.running = False
        if self.since is not None:
            self.elapsed, self.since = time.monotonic() - self.since, None
        self.say(why, **values)

    def request_quit(self):
        self.running, self.quit = False, True

    def watch_keys(self):
        down = {}
        while not self.quit:
            for name, act in (("key_toggle", self.toggle), ("key_quit", self.request_quit)):
                key = self.settings[name]
                if not key:
                    continue
                now = bool(user32.GetAsyncKeyState(VK_F1 + int(key[1:]) - 1) & 0x8000)
                # 처음 보는 키는 이미 눌려 있어도 동작시키지 않는다 (막 설정을 바꿨을 수 있다)
                if now and not down.get(key, True):
                    act()
                down[key] = now
            time.sleep(0.01)

    def check(self):
        if self.quit or not self.running:
            raise Stopped
        self.rect = game_rect(self.settings["window"])
        if self.rect is None:
            raise Stopped

    def sleep(self, sec):
        end = time.perf_counter() + sec
        while (left := end - time.perf_counter()) > 0:
            if self.quit or not self.running:
                raise Stopped
            time.sleep(min(left, 0.02))

    # ---- 화면 ----
    def grab(self, region):
        self.check()
        x0, y0, w, h = self.rect
        sx, sy = w / v.BASE_W, h / v.BASE_H
        x, y, rw, rh = region
        shot = self.sct.grab({"left": round(x0 + x * sx), "top": round(y0 + y * sy),
                              "width": round(rw * sx), "height": round(rh * sy)})
        img = np.asarray(shot)[:, :, :3]
        return cv2.resize(img, (rw, rh), interpolation=cv2.INTER_AREA)

    def step(self):
        return v.read_step(self.grab(v.HEADER))

    def orders(self):
        cards = self.grab(v.CARDS)
        return v.read_order(cards, 0), v.read_order(cards, 1)

    def choices(self, made):
        """세 칸의 주문. 3번은 앞의 두 칸에 다음 주문이 없을 때만 읽는다."""
        cards = self.grab(v.CARDS)
        first, second = v.read_order(cards, 0), v.read_order(cards, 1)
        third = v.read_order(cards, 2) if made and first is None and second in (None, made) else None
        return first, second, third

    def track_score(self):
        """점수를 읽는다. 완료 직후에는 빛 효과에 가려서, 만드는 동안 틈틈이 부른다."""
        now = time.perf_counter()
        if now - self.scored < SCORE_EVERY:
            return
        self.scored = now
        goal = self.goal()
        self.gate.push(v.read_score(self.grab(v.SCORE)), float("inf") if goal is None else goal, now)
        if self.gate.hit and self.chained() and not self.settings["dry"]:
            raise Reached

    def check_target(self):
        """자동 종료를 껐을 때: 목표에 닿았으면 만들던 커피까지 끝내고 Step 1에서 멈춘다."""
        self.track_score()
        if self.gate.hit:
            self.bank()
            self.reached = True
            self.stop("목표에 도달해 멈춤")
            raise Stopped

    # ---- 영업 종료와 다시 도전 ----
    def chained(self):
        """판이 끝나면 수령하고, 목표가 남았으면 다시 도전하는지."""
        return self.settings["target_on"] and self.settings["auto_exit"]

    def bank(self):
        """이번 판의 상자를 더하고 영업 종료 단계로 들어간다."""
        self.final, got = self.goal(), boxes_of(self.score())
        self.before, self.short = self.banked, False
        self.banked += got
        self.leaving = "exit"
        logging.info("    %d판째: 점수 %s, 상자 %d개 (합계 %d / %d)",
                     self.round, self.score(), got, self.banked, self.settings.boxes)
        return got

    def screen(self):
        """영업을 끝낼 때 지나는 화면의 이름, 아니면 None."""
        return next((n for n, (region, _) in v.SCREENS.items() if v.is_screen(n, self.grab(region))), None)

    def leave(self):
        """Esc, 영업 종료, 확인, 결과를 지나 보상을 수령한다. 목표를 채웠으면 멈추고 아니면 다시 도전한다.
        아는 화면이 보일 때만 누르고, 도중에 게임 창이 뒤로 갔다 와도 leaving 으로 이어서 한다."""
        self.order = self.next = None
        self.idle("영업 종료 중")
        press = {"pause": EXIT_BUTTON, "end": REMAKE_BUTTON, "result": BLANK}
        claims, end = 0, time.perf_counter() + EXIT_TIMEOUT
        while time.perf_counter() < end:
            now = self.screen()
            if now == "reward":
                if self.leaving == "exit":
                    self.snap_reward()
                if v.lacks_tickets(self.grab(v.COST)):
                    self.give_up("일정표가 모자라 수령하지 않고 멈춤")
                if claims == 2:
                    self.give_up("보상 수령이 안 됨")
                self.fit_count()
                claims += 1
                self.leaving = "claim"
                self.idle("보상 수령")
                self.click(CLAIM_BUTTON)
            elif now == "claimed":
                if self.short:
                    self.leaving = ""
                    self.stop("일정표가 모자라 {n}장만 쓰고 멈춤", n=self.banked * BOX_TICKETS)
                    raise Stopped
                if self.banked >= self.settings.boxes:
                    self.leaving, self.reached = "", True
                    self.stop("일정표 {n}장 사용, 보상 수령함", n=self.banked * BOX_TICKETS)
                    raise Stopped
                self.leaving = "retry"
                self.idle("다시 도전 (일정표 {n} / {all}장)", n=self.banked * BOX_TICKETS,
                          all=self.settings.boxes * BOX_TICKETS)
                self.click(RETRY_BUTTON)
            elif now:
                self.click(press[now])
            elif self.step() is None:
                if self.leaving == "exit" and self.bar():
                    self.play_bar()           # 타이밍 바가 떠 있으면 끝내고 나간다
                self.sleep(0.05)              # 화면 전환이나 카운트다운
                continue
            elif self.leaving == "retry":     # 새 판이 열렸다
                self.leaving, self.final, self.gate = "", None, ScoreGate()
                self.round += 1
                self.say("{n}판째 시작", n=self.round)
                return
            elif self.leaving == "exit":
                self.tap(ESC)
            else:
                self.sleep(0.05)
                continue
            self.wait(lambda: self.screen() != now, 2.0)
        self.give_up("영업 종료나 다시 도전이 안 됨")

    def count(self):
        return v.read_count(self.grab(v.COUNT))

    def fit_count(self):
        """목표보다 많이 벌었으면 -를 눌러, 설정한 일정표보다 더 쓰지 않게 한다."""
        want, pressed = max(self.settings.boxes - self.before, 1), 0
        for _ in range(15):
            got = self.count()
            if got is None or got[0] > want and pressed >= 3:
                self.sleep(0.1)
                continue
            picked, earned = got
            if picked <= want:
                self.banked, self.short = self.before + picked, picked < min(earned, want)
                logging.info("    상자 %d/%d개 수령 (목표까지 %d개)", picked, earned, want)
                return
            pressed += 1
            for _ in range(picked - want):
                self.click(MINUS_BUTTON)
            self.sleep(0.2)
        if boxes_of(self.score()) + 2 < want:
            return                            # 못 읽어도 목표를 넘길 수 없는 판
        self.give_up("상자 개수를 못 맞춰 수령하지 않고 멈춤")

    def give_up(self, why):
        self.failed, self.leaving = True, ""
        self.stop(why)
        raise Stopped

    def snap_reward(self):
        """보상 화면 가운데를 저장한다 (상자 수가 맞는지 확인용)."""
        self.sleep(0.5)
        app.save_debug(f"reward_{self.round:02}.png", self.grab((600, 400, 800, 440)))

    def snap(self):
        """못 읽은 주문 카드 영역만 저장한다 (원인 확인용)."""
        if self.snaps >= SNAP_MAX:
            return
        self.snaps += 1
        cards = self.grab(v.CARDS)
        app.save_debug(f"unread_{self.snaps:02}.png", cards)
        logging.info("    판독 지연, debug/unread_%02d.png 저장 (1번: %s | 2번: %s)", self.snaps,
                     v.name_of(v.read_order(cards, 0)), v.name_of(v.read_order(cards, 1)))

    def wait(self, cond, timeout, each=None):
        end = time.perf_counter() + timeout
        while True:
            if cond():
                return True
            if time.perf_counter() > end:
                return False
            if each:
                each()
            self.sleep(0.01)

    # ---- 입력 ----
    def click(self, pos):
        self.check()
        x0, y0, w, h = self.rect
        x, y = x0 + pos[0] * w / v.BASE_W, y0 + pos[1] * h / v.BASE_H
        vx, vy, vw, vh = (user32.GetSystemMetrics(i) for i in (76, 77, 78, 79))
        mouse(0x0001 | 0x8000 | 0x4000,
              round((x - vx) * 65535 / (vw - 1)), round((y - vy) * 65535 / (vh - 1)))
        self.sleep(MOVE_DELAY * self.slow)
        self.check()
        mouse(0x0002)
        try:
            self.sleep(HOLD)
        finally:
            mouse(0x0004)
        self.sleep(CLICK_GAP * self.slow)

    def press_next(self):
        if self.next_by_click:
            self.click(NEXT_BUTTON)
            return
        self.tap(SPACE)

    def tap(self, code):
        self.check()
        key(code, False)
        try:
            self.sleep(HOLD)
        finally:
            key(code, True)

    def bar(self):
        return v.read_bar(self.grab(v.BAR))

    def play_bar(self):
        """화살표가 금색 구간에 올 때마다 스페이스. 바가 사라지면 끝 (보통 두 번)."""
        self.say("타이밍 바")
        aim, presses = BarAim(BAR_LAG), 0
        begin = seen = time.perf_counter()
        pressed = None
        trace = []
        while True:
            before = time.perf_counter()
            state = self.bar()
            now = (before + time.perf_counter()) / 2
            if state:
                seen = now
                arrow, top, bottom = state
                if pressed and now - pressed < BAR_COOLDOWN:
                    trace.append(f"{(now - pressed) * 1000:.0f}ms:{arrow}")
                elif arrow is not None and aim.push(now, arrow, top, bottom):
                    self.tap(SPACE)
                    presses, pressed = presses + 1, now
                    logging.info("    바 %d번째 누름: 화살표 %d, 금색 %d~%d, %s",
                                 presses, arrow, top, bottom, aim.info)
                    aim.clear()
            elif now - seen > 0.4:
                break
            if trace and now - pressed >= BAR_COOLDOWN:
                logging.info("    누른 뒤 화살표 %s", " ".join(trace))     # BAR_LAG 조정용
                trace = []
            if now - begin > 15:
                self.say("타이밍 바 시간 초과")
                return False
            self.sleep(0.001)
        self.say("타이밍 바 끝 ({n}번 누름)", n=presses)
        return presses > 0

    def arrived(self, target):
        """True, "bar"(타이밍 바가 뜸), False."""
        if self.step() == target:
            return True
        return "bar" if target == 1 and self.bar() else False

    def advance(self, target, each=None, slow=1.5):
        """다음을 눌러 target 단계로 간다. 씹히면 스페이스와 클릭을 번갈아 쓰고,
        통한 방법을 계속 쓴다. 중간에 타이밍 바가 뜨면 처리한다."""
        begin, got, usual = time.perf_counter(), False, self.next_by_click

        def check():
            nonlocal got
            got = self.arrived(target)
            return got

        for n, timeout in enumerate(STEP_TIMEOUTS, 1):
            self.press_next()
            if self.wait(check, timeout, each):
                break
            if self.step() != 3 - target:      # 전환 중이면 더 누르지 않는다
                self.wait(check, slow, each)
                break
            self.next_by_click = not self.next_by_click
        if got == "bar":
            self.play_bar()
            got = self.wait(lambda: self.step() == target, 4.0, self.track_score)
        logging.info("    Step %d까지 %.2f초 (%s, %d번째)%s", target, time.perf_counter() - begin,
                     "클릭" if self.next_by_click else "스페이스", n, "" if got else " 실패")
        if not got:
            self.next_by_click = usual         # 통한 방법이 없으면 원래대로
            self.say("Step {n}로 넘어가지 않음", n=target)
        return bool(got)

    def dialog(self):
        return v.is_remake_dialog(self.grab(v.DIALOG))

    def confirm_remake(self):
        """"다시 제조" 확인창을 누르고 Step 1로 돌아올 때까지 기다린다."""
        for _ in range(2):
            self.click(REMAKE_BUTTON)
            if self.wait(lambda: self.step() == 1, 1.0):
                return True
            if not self.dialog():
                break
        return self.wait(lambda: self.step() == 1, 1.0)

    def reset(self):
        self.say("초기화")
        self.click(RESET)
        if self.wait(self.dialog, 0.8):
            ok = self.confirm_remake()
        else:                     # 고른 게 없으면 확인창이 안 뜰 수 있다
            ok = self.step() == 1 or (self.step() == 2 and self.advance(1))
        if not ok:
            self.say("초기화 실패")

    # ---- 진행 ----
    def make(self, order):
        """한 잔 만들기. (제출 여부, 미리 읽은 다음 주문)"""
        peek = Peek(order)

        def look():
            peek.push(*self.orders())
            self.track_score()
            self.next = peek.order

        for item in order:
            if item in v.BEANS + v.CUPS:
                self.click(BUTTON[item])
        if not self.wait(lambda: v.next_enabled(self.grab(v.NEXT)), 0.8):
            self.say("재료 선택이 안 됨")
            self.reset()
            return False, None
        if not self.advance(2, look):
            return False, None
        for item in order:
            if item in v.TOPPINGS:
                self.click(BUTTON[item])
        look()
        if peek.order is None:
            look()
        return self.advance(1, slow=4.0 if "snowtop" in order else 1.5), peek.order

    def play(self):
        if self.leaving:          # 영업 종료 도중에 게임 창이 뒤로 갔다 왔다
            self.leave()
        while True:
            try:
                self.brew()
            except Reached:
                self.say("목표 도달, 만들던 커피 중단")
                self.bank()
                self.leave()

    def brew(self):
        made = cached = None
        if self.step() == 2:      # 중간부터 시작하면 무엇을 골랐는지 모르므로 비운다
            self.reset()
        while True:
            if not self.wait(lambda: self.step() == 1, 1.0):
                made = cached = self.order = self.next = None   # 시작 전이거나 끝난 화면
                if self.bar():
                    self.play_bar()
                    continue
                if self.dialog():
                    self.say("확인창 처리")
                    self.confirm_remake()
                    continue
                # 목표를 채우기 전에 시간이 다 되어 끝난 판
                if self.chained() and self.score() is not None and self.screen() in ("result", "reward"):
                    if not self.bank():
                        self.give_up("상자를 하나도 못 채워 멈춤")
                    self.leave()
                    continue
                self.idle("게임 화면 대기")
                continue
            self.check_target()
            begin, snapped = time.perf_counter(), False
            chooser, picked, end = Chooser(made, cached), None, begin + 3
            while picked is None and time.perf_counter() < end:
                picked = chooser.push(*self.choices(made), time.perf_counter())
                self.track_score()
                if picked is None and not snapped and time.perf_counter() - begin > SNAP_AFTER:
                    snapped = True
                    self.snap()
            if picked is None:
                made = cached = None
                self.idle("주문 판독 대기")
                continue
            order, why = picked
            logging.info("    주문 고르기 %.2f초", time.perf_counter() - begin)
            if "재시도" in why:
                self.slow = min(self.slow * 1.4, MAX_SLOW)
                self.retries += 1
            elif made:
                self.done += 1
            self.order, self.next = order, None
            self.say(why)
            logging.info("  %s (지연 x%.2f, 점수 %s)", v.name_of(order), self.slow, self.score())
            ok, cached = self.make(order)
            made = order if ok else None

    def watch(self):
        last = None
        while True:
            t = time.perf_counter()
            a, b = self.orders()
            self.track_score()
            state = (self.step(), v.next_enabled(self.grab(v.NEXT)), a, b)
            ms = (time.perf_counter() - t) * 1000
            if state != last:
                self.order, self.next = a, b
                self.say("Step {step} · 다음 버튼 {next} · {ms}ms", step=state[0] or "-",
                         next="O" if state[1] else "X", ms=round(ms))
                logging.info("  1번: %s | 2번: %s", v.name_of(a), v.name_of(b))
                last = state
            self.sleep(0.03)

    def run(self):
        """화면이 메인 스레드를 쓰므로 별도 스레드에서 돈다."""
        try:
            self.sct = mss.MSS()
            threading.Thread(target=self.watch_keys, daemon=True).start()
            while not self.quit:
                if self.running:
                    try:
                        self.slow = 1.0
                        self.watch() if self.settings["dry"] else self.play()
                    except Stopped:
                        self.order = self.next = None
                    except Exception as e:
                        logging.exception("오류")
                        self.failed = True
                        self.stop("{error} (실행 기록을 확인하세요)", error=type(e).__name__)
                time.sleep(0.05)
        finally:
            self.finished = True
