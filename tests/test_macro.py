import ast
import atexit
import os
import random
import re
import shutil
import sys
import tempfile
import unittest
from pathlib import Path
import cv2
import numpy as np

ROOT = Path(__file__).resolve().parent.parent
SAMPLES = ROOT / "tests/samples"
sys.path.insert(0, str(ROOT / "src"))
import vision as v
import lang
import macro
from logic import BarAim, Chooser, Peek, ScoreGate
from settings import DEFAULTS, POSITIONS, Settings, boxes_of

A, B, C = ("orange", "medium"), ("green", "vanilla"), ("blue",)


def temp_settings(**values):
    """실제 settings.json 을 건드리지 않는 설정."""
    folder = tempfile.mkdtemp()
    atexit.register(shutil.rmtree, folder, True)
    s = Settings(Path(folder) / "settings.json")
    s.data.update({"lang": "ko", **values})
    return s


def sample(n, via_1440p=False):
    img = cv2.imread(str(SAMPLES / f"{n}.webp"))
    if via_1440p:
        img = cv2.resize(cv2.resize(img, (2560, 1440)), (2000, 1125), interpolation=cv2.INTER_AREA)
    return img


def crop(frame, region):
    x, y, w, h = region
    return frame[y:y + h, x:x + w]


def add_tick(cards, x, y):
    """(x, y)는 칸 중심 (카드 영역 좌표). 샘플과 같은 자리에 빗금을 그린다."""
    cards[y - 40:y - 8, x + 30:x + 54] = v.TICK


class Vision(unittest.TestCase):
    def test_score(self):
        for hi in (False, True):
            for n, want in {1: 828, 2: 828, 3: 456, 4: None, 5: 4890}.items():
                self.assertEqual(v.read_score(crop(sample(n, hi), v.SCORE)), want, (n, hi))

    def test_score_with_effects(self):
        """게임에서 캡처한 빛 효과. 가려졌거나 굴러가는 숫자는 틀리지 말고 None."""
        files = sorted((SAMPLES / "score").glob("*.png"))
        self.assertGreater(len(files), 30)
        for path in files:
            kind, text = path.stem.split("_")[:2]
            want = None if kind == "none" else int(text)
            self.assertEqual(v.read_score(cv2.imread(str(path))), want, path.name)

    def test_score_all_digits(self):
        """스크린샷에 없는 숫자와 5자리 (합성). 지폐 아이콘은 실제 화면에서 옮긴다."""
        src = sample(3)
        for number in (0, 7, 13, 371, 1737, 9999, 10317, 25500, 31773):
            text = str(number)
            f = np.full_like(src, 30)
            shift = 21 * (len(text) - 3)
            f[50:84, 1818 - shift:1868 - shift] = src[50:84, 1818:1868]
            for k, ch in enumerate(reversed(text)):
                x = round(1941.5 - 21 * k) - 22
                cell = f[46:80, x:x + 22]
                cell[:] = np.maximum(cell, v.DIGITS[ch][:, :, None])
            f[10:133, 1395:1795] = 34          # 위젯이 지폐 아이콘 왼쪽을 가린 상태
            self.assertEqual(v.read_score(crop(f, v.SCORE)), number)

    def test_bar(self):
        for hi in (False, True):
            for n in (1, 2, 3, 4):
                self.assertIsNone(v.read_bar(crop(sample(n, hi), v.BAR)), n)
            arrow, top, bottom = v.read_bar(crop(sample(5, hi), v.BAR))
            self.assertAlmostEqual(arrow, 452 - 270, delta=2)
            self.assertAlmostEqual(top, 431 - 270, delta=2)
            self.assertAlmostEqual(bottom, 486 - 270, delta=2)

    def test_bar_arrow_anywhere(self):
        """화살표를 바 전체로 옮겨 가며 위치를 맞게 읽는지 (합성)."""
        f = sample(5)
        patch = f[425:480, 1264:1334].copy()
        mask = cv2.dilate(v._arrow_mask(patch), np.ones((3, 3))) > 0
        clean = f.copy()
        clean[425:480, 1264:1313][mask[:, :49]] = (60, 80, 100)
        clean[431:487, 1313:1334] = f[431:487, 1338:1340].mean(axis=(0, 1))
        for y in range(300, 815, 5):
            g = clean.copy()
            g[y - 27:y + 28, 1264:1334][mask] = patch[mask]
            got = v.read_bar(crop(g, v.BAR))
            self.assertIsNotNone(got, y)
            self.assertIsNotNone(got[0], y)
            self.assertAlmostEqual(got[0], y - 270, delta=2)

    def test_remake_dialog(self):
        for hi in (False, True):
            for n in (1, 2, 3, 4):
                f = sample(n, hi)
                self.assertEqual(v.is_remake_dialog(crop(f, v.DIALOG)), n == 4)
            self.assertIsNone(v.read_step(crop(sample(4, hi), v.HEADER)))

    def test_exit_screens(self):
        """종료 화면은 서로, 그리고 게임 화면과 헷갈리지 않는다."""
        names = {6: "pause", 7: "end", 8: "result", 9: "reward", 10: "reward", 11: "claimed"}
        for hi in (False, True):
            for n in range(1, 12):
                img = sample(n, hi)
                got = [k for k, (region, _) in v.SCREENS.items() if v.is_screen(k, crop(img, region))]
                self.assertEqual(got, [names[n]] if n in names else [], (n, hi))
                if n in names:
                    self.assertIsNone(v.read_step(crop(img, v.HEADER)))
                    self.assertFalse(v.is_remake_dialog(crop(img, v.DIALOG)))
                    self.assertIsNone(v.read_bar(crop(img, v.BAR)))

    def test_count(self):
        """글자 모양은 결과 화면에서 만들었고, 아래 보상 화면들은 만들 때 쓰지 않았다."""
        part = cv2.imread(str(SAMPLES / "count_26_27.png"))
        self.assertEqual(v.read_count(part), (26, 27))
        self.assertEqual(v.read_count(cv2.imread(str(SAMPLES / "count_1_50.png"))), (1, 50))
        for hi in (False, True):
            self.assertEqual(v.read_count(crop(sample(9, hi), v.COUNT)), (1, 1))
            self.assertEqual(v.read_count(crop(sample(10, hi), v.COUNT)), (6, 6))
            for n in (1, 2, 3, 4, 5, 6, 7, 8, 11):
                self.assertIsNone(v.read_count(crop(sample(n, hi), v.COUNT)), n)

    def test_count_all_digits(self):
        """보상 화면에 없는 숫자 (합성)."""
        base = crop(sample(9), v.COUNT)
        for n in range(1, 51):
            f = np.full_like(base, 20)
            at = 64 - (17 if n < 10 else 0) // 2          # 자릿수가 다르면 빗금도 밀린다
            f[:, at - 1:at + 13] = base[:, 63:77]
            for text, x in ((str(n), at - 2 - 17 * len(str(n))), ("50", at + 14)):
                for ch in text:
                    g = cv2.resize(cv2.imread(str(ROOT / f"assets/templates/_count{ch}.png")), None, fx=22 / 34, fy=22 / 34,
                                   interpolation=cv2.INTER_AREA) if ch != "9" else cv2.resize(
                        cv2.imread(str(ROOT / "assets/templates/_count9.png")), (14, 22))
                    h, w = g.shape[:2]
                    f[6:6 + h, x:x + w] = g
                    x += 17
            self.assertEqual(v.read_count(f), (n, 50))

    def test_ticket_shortage(self):
        for hi in (False, True):
            self.assertTrue(v.lacks_tickets(crop(sample(9, hi), v.COST)))       # 빨간 2
            self.assertFalse(v.lacks_tickets(crop(sample(10, hi), v.COST)))     # 흰 12

    def test_bright_background_bleed(self):
        """카드가 반투명이라 밝은 배경이 비쳐도 읽어야 한다."""
        rng = np.random.default_rng(0)           # 크고 흐릿한 얼룩 (합성 배경)
        backgrounds = [cv2.resize(rng.integers(20, 256, (4, 5, 3), np.uint8), (v.CARDS[2], 330),
                                  interpolation=cv2.INTER_CUBIC) for _ in range(6)]
        backgrounds = [np.vstack([b, b])[:v.CARDS[3]] for b in backgrounds]
        for n, want in {1: (A, B), 2: (None, A)}.items():
            cards = crop(sample(n), v.CARDS).astype(float)
            for bg in backgrounds:
                for gain in (0.05, 0.1, 0.15, 0.2, 0.3):
                    c = np.clip(cards + bg * gain, 0, 255).astype(np.uint8)
                    self.assertEqual((v.read_order(c, 0), v.read_order(c, 1)), want, (n, gain))

    def test_samples(self):
        want = {1: (2, True, A, B), 2: (1, False, None, A), 3: (2, True, A, None)}
        for hi in (False, True):
            for n, w in want.items():
                f = sample(n, hi)
                cards = crop(f, v.CARDS)
                got = (v.read_step(crop(f, v.HEADER)), v.next_enabled(crop(f, v.NEXT)),
                       v.read_order(cards, 0), v.read_order(cards, 1))
                self.assertEqual(got, w, (n, hi))

    def test_every_icon_in_every_slot(self):
        """실제 카드 샘플이 없는 재료는 패널 아이콘을 카드 크기로 합성해 확인."""
        base = crop(sample(1), v.CARDS)
        for slot, x in enumerate(v.SLOT_X):
            for name in v.CUPS + v.TOPPINGS + v.BEANS:
                for scale in (0.75, 0.77, 0.79):
                    card = base.copy()
                    cy, cx = v.SLOT_Y[0] - v.CARDS[1], x - v.CARDS[0]
                    card[cy - 56:cy + 56, cx - 54:cx + 54] = 12
                    icon = cv2.resize(v._load(name), None, fx=scale, fy=scale, interpolation=cv2.INTER_AREA)
                    icon = cv2.GaussianBlur(icon, (3, 3), 0)
                    h, w = icon.shape[:2]
                    card[cy - h // 2:cy - h // 2 + h, cx - w // 2:cx - w // 2 + w] = icon
                    add_tick(card, cx, cy)
                    win = card[cy - 56:cy + 56, cx - 54:cx + 54]
                    self.assertEqual(v.read_slot(win), name, (slot, scale))

    def test_four_items(self):
        cards = crop(sample(1), v.CARDS).copy()
        want = ("orange", "medium", "ice", "caramel")
        for x, name in zip(v.SLOT_X[2:], want[2:]):
            icon = v.ICONS[name]
            h, w = icon.shape[:2]
            y0, x0 = v.SLOT_Y[0] - v.CARDS[1] - h // 2, x - v.CARDS[0] - w // 2
            cards[y0:y0 + h, x0:x0 + w] = icon
            add_tick(cards, x - v.CARDS[0], v.SLOT_Y[0] - v.CARDS[1])
        self.assertEqual(v.read_order(cards, 0), want)

    def test_shifted_card(self):
        """실제로 못 읽었던 화면 (카드가 12픽셀 위). 저장 당시 영역은 y=230부터였다."""
        real = cv2.imread(str(SAMPLES / "bean_only_card.png"))
        x, y, w, h = v.CARDS
        pad = np.zeros((h, w, 3), np.uint8) + 20
        pad[230 - y:230 - y + 300] = real
        self.assertEqual(v.read_order(pad, 0), ("orange",))
        self.assertIsNone(v.read_order(pad, 1))
        for dy in range(-16, 17, 4):
            f = np.roll(sample(1), dy, axis=0)
            got = v.read_order(crop(f, v.CARDS), 0), v.read_order(crop(f, v.CARDS), 1)
            self.assertEqual(got, (A, B), dy)

    def test_third_row(self):
        """게임에서 캡처한 화면: 1번은 완료 문구, 2번은 완료 연출, 3번이 다음 주문."""
        cards = cv2.imread(str(SAMPLES / "third_card.png"))
        self.assertEqual([v.read_order(cards, row) for row in range(3)], [None, None, ("green", "milk")])
        self.assertIsNone(v.read_order(crop(sample(1), v.CARDS), 2))

    def test_bean_only_and_black(self):
        cards = crop(sample(1), v.CARDS).copy()
        cards[:154, 118:] = 12
        self.assertEqual(v.read_order(cards, 0), ("orange",))
        self.assertIsNone(v.read_order(np.zeros_like(cards), 0))


class Logic(unittest.TestCase):
    def feed(self, ch, frames):
        for i, (a, b, *c) in enumerate(frames):
            if r := ch.push(a, b, c[0] if c else None, i * 0.1):
                return i, r[0], r[1]

    def test_success_uses_cached_second(self):
        self.assertEqual(self.feed(Chooser(A, B), [(None, B)] * 5), (1, B, "미리 읽은 2번"))

    def test_success_second_unreadable_uses_cache(self):
        self.assertEqual(self.feed(Chooser(A, B), [(None, None)] * 5)[1], B)

    def test_no_cache_reads_second_then_first(self):
        self.assertEqual(self.feed(Chooser(A), [(None, None)] * 3 + [(None, B)] * 3)[1], B)
        self.assertEqual(self.feed(Chooser(A), [(None, None)] * 3 + [(C, None)] * 3)[1], C)

    def test_third_card(self):
        """완료된 카드 두 장이 남아 있으면 3번 칸이 다음 주문이다."""
        for second in (A, None):                                     # 방금 만든 카드가 빛나기 전 / 빛나는 중
            self.assertEqual(self.feed(Chooser(A), [(None, second, C)] * 3), (1, C, "3번 카드"))
        self.assertEqual(self.feed(Chooser(A), [(None, A, A)] * 3), (1, A, "3번 카드"))      # 같은 주문이 또 나옴
        self.assertEqual(self.feed(Chooser(A), [(None, A, C), (None, C, None)]), (1, C, "2번 카드"))   # 당겨지는 중
        self.assertEqual(self.feed(Chooser(A), [(None, B, C)] * 3)[1], B)         # 2번이 다음 주문이면 2번
        self.assertEqual(self.feed(Chooser(A, B), [(None, None, C)] * 3)[1], B)   # 미리 읽은 것이 먼저
        self.assertEqual(self.feed(Chooser(A), [(A, B, C)] * 20)[1], A)           # 실패하면 1번 다시

    def test_failure_retries_first(self):
        i, order, why = self.feed(Chooser(A, B), [(A, B)] * 20)
        self.assertEqual((order, why), (A, "1번 카드 재시도"))
        self.assertGreaterEqual(i, 6)

    def test_late_success_is_not_failure(self):
        self.assertEqual(self.feed(Chooser(A, B), [(A, B)] * 3 + [(None, B)] * 3)[1], B)

    def test_flicker_on_other_card_does_not_block(self):
        self.assertEqual(self.feed(Chooser(A), [(C, B), (C, None)] * 5), (1, C, "1번 카드"))

    def test_first_start(self):
        self.assertEqual(self.feed(Chooser(), [(A, None)] * 3)[1], A)

    def test_peek_ignores_current_order_in_second_slot(self):
        p = Peek(B)
        for _ in range(3):
            p.push(None, B)
        self.assertIsNone(p.order)
        for _ in range(2):
            p.push(B, C)
        self.assertEqual(p.order, C)


class Target(unittest.TestCase):
    def run_gate(self, reads, target=1000):
        """0.15초마다 읽는다. (멈춘 시점, 마지막 점수)"""
        g = ScoreGate()
        for i, x in enumerate(reads):
            g.push(x, target, i * 0.15)
            if g.hit:
                return i, g.value
        return None, g.value

    def test_stops(self):
        self.assertEqual(self.run_gate([0] * 3 + [400, 800, 1010, None, 1010, 1010]), (8, 1010))

    def test_stops_while_score_keeps_rising(self):
        self.assertEqual(self.run_gate([0] * 3 + [900, 1010, 1300, 1600]), (6, 1600))

    def test_brief_misread_does_not_stop(self):
        self.assertEqual(self.run_gate([0] * 3 + [400, 9400, 9400, 400, 450, None, 480], 5000), (None, 480))

    def test_catches_up_after_missing_many_reads(self):
        """실제로 240에 갇혔던 경우: 한참 못 읽다가 10110이 보인다."""
        self.assertEqual(self.run_gate([240] * 3 + [None] * 50 + [10110] * 3, 25500), (None, 10110))

    def test_recovers_from_high_misread(self):
        self.assertEqual(self.run_gate([14160] * 3 + [14460] + [14160] * 3, 25500), (None, 14160))

    def test_restart_after_target_keeps_going(self):
        self.assertEqual(self.run_gate([1200] * 4 + [1300, 1400, 1500]), (None, 1500))
        self.assertEqual(self.run_gate([1200] * 4 + [0] * 3 + [500] + [1100] * 3), (10, 1100))

    def test_macro_stops(self):
        for on in (True, False):
            m = macro.Macro(temp_settings(target_on=on, tickets=4, auto_exit=False))
            m.toggle()
            m.grab = lambda region: None
            reads, clock = iter([900] * 4 + [1005] * 4), [0.0]
            old = v.read_score, macro.time.perf_counter
            v.read_score, macro.time.perf_counter = lambda _: next(reads), lambda: clock[0]
            try:
                for _ in range(8):
                    clock[0] += 0.15
                    m.check_target()
            except macro.Stopped:
                pass
            finally:
                v.read_score, macro.time.perf_counter = old
            self.assertEqual((m.running, m.reached, m.score()), (not on, on, 1005))

    def test_interrupts_while_brewing(self):
        """자동 종료를 켰으면 Step 1까지 기다리지 않고, 목표에 닿은 순간 중단한다."""
        for dry in (False, True):
            m = macro.Macro(temp_settings(tickets=4, dry=dry))
            m.toggle()
            m.grab = lambda region: None
            reads, clock = iter([900] * 4 + [1005] * 4), [0.0]
            old = v.read_score, macro.time.perf_counter
            v.read_score, macro.time.perf_counter = lambda _: next(reads), lambda: clock[0]
            hit = False
            try:
                for _ in range(8):
                    clock[0] += 0.15
                    m.track_score()
            except macro.Reached:
                hit = True
            finally:
                v.read_score, macro.time.perf_counter = old
            self.assertEqual(hit, not dry)

    def test_goal_per_round(self):
        m = macro.Macro(temp_settings(tickets=240))
        self.assertEqual(m.goal(), 25000)
        m.banked = 100
        self.assertEqual(m.goal(), 10000)
        m.settings.data["target_on"] = False
        self.assertIsNone(m.goal())


class Leave(unittest.TestCase):
    """영업 종료 -> 보상 수령 -> 정지나 다시 도전. 입력은 보내지 않는다."""

    def game(self, **settings):
        g = FakeGame(set())
        g.settings.data.update(settings)
        g.running, g.at, g.log = True, "game", []
        g.step = lambda: 1 if g.at == "game" else None
        g.screen = lambda: None if g.at == "game" else g.at
        g.snap_reward = lambda: None
        g.earned, g.picked, g.tickets = None, 1, 50
        g.count = lambda: (g.picked, g.earned)
        cost = crop(sample(10), v.COST)
        g.grab = lambda region: cost
        path = {macro.EXIT_BUTTON: ("pause", "end"), macro.REMAKE_BUTTON: ("end", "result"),
                macro.BLANK: ("result", "reward"), macro.CLAIM_BUTTON: ("reward", "claimed"),
                macro.RETRY_BUTTON: ("claimed", "game")}

        def click(pos):
            if pos == macro.MINUS_BUTTON:
                self.assertEqual(g.at, "reward")
                g.log.append("-")
                g.picked -= 1
                return
            before, after = path[pos]
            if pos == macro.BLANK:                # 따로 정하지 않으면 번 만큼 모두 고른 상태
                g.earned = g.earned or boxes_of(g.gate.value)
                g.picked = min(g.earned, g.tickets)
            self.assertEqual(g.at, before)
            g.log.append(after)
            g.at = after

        def tap(code):
            self.assertEqual((code, g.at), (macro.ESC, "game"))
            g.log.append("pause")
            g.at = "pause"
        g.click, g.tap = click, tap
        return g

    def finish(self, g, score):
        """만드는 도중 목표에 닿은 상황. 새 판이 시작되면 True."""
        g.gate.value, g.earned = score, g.earned if g.round == 1 else None

        def brew():
            g.brew = lambda: (_ for _ in ()).throw(StopIteration)
            raise macro.Reached
        g.brew = brew
        try:
            g.play()
        except StopIteration:
            return True

    def test_reached_claims_and_stops(self):
        g = self.game(tickets=100)
        self.assertRaises(macro.Stopped, self.finish, g, 25120)
        self.assertEqual(g.log, ["pause", "end", "result", "reward", "claimed"])
        self.assertEqual((g.running, g.reached, g.banked, g.progress()), (False, True, 50, 1.0))

    def test_many_rounds_claim_every_time(self):
        g = self.game(tickets=240)
        for want, goal in ((50, 25000), (100, 10000)):
            self.assertTrue(self.finish(g, 25120))
            self.assertEqual((g.at, g.banked, g.goal(), g.score()), ("game", want, goal, None))
        self.assertEqual(g.round, 3)
        self.assertRaises(macro.Stopped, self.finish, g, 10100)
        self.assertEqual((g.at, g.banked, g.reached), ("claimed", 120, True))
        self.assertEqual((g.log.count("game"), g.log.count("claimed")), (2, 3))

    def test_no_claim_without_tickets(self):
        g = self.game(tickets=240)
        g.grab = lambda region: crop(sample(9), v.COST)
        self.assertRaises(macro.Stopped, self.finish, g, 25120)
        self.assertEqual((g.at, g.running, g.state()), ("reward", False, "오류"))

    def test_never_claims_more_than_set(self):
        """실제 있었던 판: 목표 26개인데 27개를 벌었다."""
        g = self.game(tickets=52)
        g.earned = 27
        self.assertRaises(macro.Stopped, self.finish, g, 13314)
        self.assertEqual(g.log, ["pause", "end", "result", "reward", "-", "claimed"])
        self.assertEqual((g.picked, g.banked, g.reached), (26, 26, True))

    def test_stops_when_tickets_run_out(self):
        g = self.game(tickets=240)
        g.tickets = 20
        self.assertRaises(macro.Stopped, self.finish, g, 25120)
        self.assertEqual((g.at, g.banked, g.running, g.failed), ("claimed", 20, False, False))

    def test_unreadable_count_is_not_claimed(self):
        g = self.game(tickets=52)
        g.count = lambda: None
        self.assertRaises(macro.Stopped, self.finish, g, 13314)
        self.assertEqual((g.at, g.state()), ("reward", "오류"))

    def test_claim_is_not_repeated_forever(self):
        g = self.game(tickets=100)
        g.at, g.leaving, clicks, g.earned, g.picked = "reward", "exit", [], 50, 50
        g.click, g.wait = clicks.append, lambda *a: False
        self.assertRaises(macro.Stopped, g.leave)
        self.assertEqual(clicks, [macro.CLAIM_BUTTON] * 2)

    def test_resumes_after_losing_focus(self):
        """다시 도전을 누른 직후 게임 창이 뒤로 갔다 와도 새 판에서 Esc를 누르지 않는다."""
        g = self.game(tickets=240)
        click = g.click

        def lose(pos):
            click(pos)
            if pos == macro.RETRY_BUTTON:
                raise macro.Stopped
        g.click = lose
        self.assertRaises(macro.Stopped, self.finish, g, 25120)
        g.leave()
        self.assertEqual((g.at, g.round, g.banked, g.leaving), ("game", 2, 50, ""))
        self.assertEqual(g.log.count("pause"), 1)

    def test_gives_up_on_unknown_screen(self):
        g = self.game(tickets=100)
        g.at, g.leaving, g.screen = "unknown", "exit", lambda: None
        old, macro.EXIT_TIMEOUT = macro.EXIT_TIMEOUT, 0.1
        try:
            self.assertRaises(macro.Stopped, g.leave)
        finally:
            macro.EXIT_TIMEOUT = old
        self.assertEqual((g.log, g.state()), ([], "오류"))

    def test_round_ended_by_timer(self):
        for boxes, score, want in ((120, 20100, (True, 40, 2)), (50, 20100, (True, 40, 2)), (50, 300, (False, 0, 1))):
            g = self.game(tickets=boxes * 2)
            g.at, g.gate.value, g.dialog = "result", score, lambda: False

            def stop_here():
                raise macro.Stopped
            g.track_score = stop_here          # 새 판의 첫 확인에서 빠져나온다
            self.assertRaises(macro.Stopped, g.play)
            self.assertEqual((g.running, g.banked, g.round), want)


class Windows(unittest.TestCase):
    def test_only_the_chosen_window(self):
        """앞에 있는 창이 고른 프로그램일 때만 좌표를 준다."""
        hwnd = macro.user32.GetForegroundWindow()
        self.assertIsNone(macro.game_rect("no-such-game.exe"))
        if hwnd and (exe := macro.exe_of(hwnd)):
            rect = macro.game_rect(exe)
            self.assertTrue(rect is None or rect[2] >= 640)
        for exe, title in macro.list_windows().items():
            self.assertTrue(exe == exe.lower() and title)


class Language(unittest.TestCase):
    CALLS = {"tr", "say", "idle", "stop", "give_up", "section", "toggle", "row", "combo"}

    def texts(self):
        for path in ("main.py", "macro.py", "ui.py", "settings.py"):
            for node in ast.walk(ast.parse((ROOT / "src" / path).read_text("utf-8"))):
                if isinstance(node, ast.Call) and node.args:
                    name = getattr(node.func, "attr", getattr(node.func, "id", ""))
                    if name in self.CALLS:
                        first = node.args[0]
                        self.assertNotIsInstance(first, ast.JoinedStr, (path, node.lineno))
                        if isinstance(first, ast.Constant) and isinstance(first.value, str):
                            yield first.value

    def test_every_text_is_translated(self):
        import ui
        texts = set(self.texts()) | set(ui.LOOK) | set(v.KOREAN.values()) | set(POSITIONS.values())
        hangul = {t for t in texts if re.search("[가-힣]", t)} - {"언어 / Language"}
        self.assertGreater(len(hangul), 70)
        self.assertEqual(hangul - set(lang.EN), set())

    def test_same_values(self):
        for ko, en in lang.EN.items():
            self.assertEqual(set(re.findall(r"{(\w+)}", ko)), set(re.findall(r"{(\w+)}", en)), ko)
            self.assertIsNone(re.search("[가-힣]", en), en)


class FirstWindow(unittest.TestCase):
    def test_finds_silver_palace(self):
        find = macro.find_silver_palace
        self.assertEqual(find({"geforcenow.exe": "GeForce NOW", "silverpalace-win64-shipping.exe": "x"}),
                         "silverpalace-win64-shipping.exe")
        self.assertEqual(find({"client.exe": "Silver Palace"}), "client.exe")
        self.assertIsNone(find({"chrome.exe": "Silver Palace 공략 - Chrome", "geforcenow.exe": "GeForce NOW"}))

    def test_choice_is_kept(self):
        s = temp_settings()
        self.assertFalse(s.chosen)
        s.set("tickets", 10)                       # 다른 설정을 저장해도 아직 고른 것이 아니다
        self.assertFalse(Settings(s.path).chosen)
        s.set("window", "geforcenow.exe")
        self.assertTrue(Settings(s.path).chosen)


class SettingsFile(unittest.TestCase):
    def test_saves_and_loads(self):
        s = temp_settings()
        self.assertEqual(s.set("tickets", 240), "")
        self.assertEqual(Settings(s.path)["tickets"], 240)

    def test_odd_ticket_is_dropped(self):
        self.assertEqual(temp_settings(tickets=59).boxes, 29)

    def test_rejects_bad_values(self):
        s = temp_settings()
        for key, value in (("tickets", 1), ("tickets", "x"), ("key_toggle", ""), ("key_quit", "F8"), ("widget", 1), ("window", ""), ("window", "a.txt")):
            self.assertTrue(s.set(key, value), (key, value))
        self.assertEqual(s.data, {**DEFAULTS, "lang": "ko"})

    def test_broken_file(self):
        s = temp_settings()
        for text in ("{", "[]", '{"target": "x", "key_toggle": "F9", "old": 1}'):
            s.path.write_text(text, "utf-8")
            self.assertEqual(Settings(s.path).data, DEFAULTS)

    def test_reward(self):
        # 672점 -> 1개, 1704점 -> 3개, 3428점 -> 6개는 실제 결과 화면
        self.assertEqual([boxes_of(x) for x in (None, 672, 1704, 3428, 30000)], [0, 1, 3, 6, 50])


class Screen(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        os.environ["QT_QPA_PLATFORM"] = "offscreen"
        import ui
        cls.ui = ui
        cls.macro = macro.Macro(temp_settings())
        cls.app = ui.App(cls.macro)

    def test_controls_save(self):
        m, w = self.macro, self.app.window
        w.controls["tickets"].setValue(59)       # 홀수면 한 장이 남는다
        self.assertIn("일정표 58장 (1장 남음) · 상자 29개", w.hint.text())
        for start, up, down in ((57, 58, 56), (58, 60, 56), (3, 4, 2), (2, 4, 2), (999, 1000, 998)):
            for step, want in ((w.controls["tickets"].stepUp, up), (w.controls["tickets"].stepDown, down)):
                w.controls["tickets"].setValue(start)
                step()
                self.assertEqual(m.settings["tickets"], want)
        w.controls["tickets"].setValue(100)
        self.assertIn("일정표 100장 · 상자 50개", w.hint.text())
        w.controls["tickets"].stepUp()
        self.assertIn("2판", w.hint.text())
        self.assertFalse(w.progress.isHidden())  # 점수를 아직 몰라도 막대 자리는 그대로
        m.reached, m.note = True, "목표에 도달해 멈춤"
        w.controls["tickets"].stepUp()             # 목표를 바꾸면 예전 "목표 도달"이 남지 않는다
        self.assertEqual(m.state(), "정지")
        w.controls["target_on"].click()
        self.assertFalse(w.goal_box.isEnabled() or w.controls["auto_exit"].isEnabled())
        w.controls["widget"].click()
        saved = Settings(m.settings.path)
        self.assertEqual((saved["tickets"], saved["target_on"], saved["widget"]), (104, False, False))
        self.assertFalse(self.app.hud.isVisible())
        combo = w.controls["key_quit"]          # 이미 쓰는 키는 되돌린다
        combo.setCurrentIndex(combo.findData("F8"))
        combo.activated.emit(combo.currentIndex())
        self.assertEqual((combo.currentData(), m.settings["key_quit"]), ("F9", "F9"))
        self.assertIn("F8", w.notice.text())
        w.start.click()
        self.assertTrue(m.running)
        w.start.click()
        self.assertFalse(m.running)

    def test_widget_stays_out_of_read_areas(self):
        hud, s = self.app.hud, self.macro.settings
        old = dict(s.data)
        # 720p 창부터 4K까지, Windows 배율 100~200%를 창 폭으로 바꿔 본다. 창이 화면 구석에 있어도 된다.
        for width in (640, 1280, 1463, 1707, 2048, 2560, 3840):
            for pos in ("right", "left"):
                s.data["widget_pos"], hud.game = pos, (300, 200, width, width * 9 // 16)
                hud.place()
                k = width / v.BASE_W
                x, y, w, h = (hud.x() - 300) / k, (hud.y() - 200) / k, hud.width() / k, hud.height() / k
                for name in ("CARDS", "HEADER", "DIALOG", "BAR", "NEXT", "PAUSE", "RESULT", "REWARD", "CLAIMED",
                             "COST", "COUNT"):
                    rx, ry, rw, rh = getattr(v, name)
                    overlap = x < rx + rw and rx < x + w and y < ry + rh and ry < y + h
                    self.assertFalse(overlap, (width, pos, name))
                self.assertTrue(x + w < 875 or x > 1125, (width, pos))      # 타이머를 가리지 않는다
                self.assertLess(x + w, 1799 if pos == "right" else 875)
        s.data.update(old)
        hud.game = None

    def test_switch_language(self):
        from PySide6.QtWidgets import QAbstractButton, QLabel
        app, m = self.app, self.macro
        old, m.message = app.window, ("일정표 {n}장 사용, 보상 수령함", {"n": 52})
        combo = old.controls["lang"]
        combo.setCurrentIndex(combo.findData("en"))
        combo.activated.emit(combo.currentIndex())
        try:
            app.qt.processEvents()
            self.assertIsNot(app.window, old)
            self.assertEqual(Settings(m.settings.path)["lang"], "en")
            app.tick()
            w = app.window
            w.refresh(self.ui.view_of(m))
            self.assertEqual(w.detail.text(), "Claimed with 52 tickets")
            shown = [x.text() for x in w.findChildren(QLabel) + w.findChildren(QAbstractButton)]
            shown += [x.accessibleName() + x.toolTip() for x in w.findChildren(QAbstractButton)]
            shown += [a.text() for a in app.menu.actions()] + [w.windowTitle(), app.tray.toolTip()]
            for key in ("widget_pos", "key_toggle", "key_quit"):
                shown += [w.controls[key].itemText(i) for i in range(w.controls[key].count())]
            left = [t for t in shown if re.search("[가-힣]", t) and t != "언어 / Language"]
            self.assertEqual(left, [])
        finally:
            m.settings.set("lang", "ko")
            app.retranslate()
            m.note = ""
        self.assertEqual(app.window.windowTitle(), "SilverBarista")

    def test_first_run_picks_silver_palace(self):
        app, s = self.app, self.macro.settings
        old, macro.list_windows = macro.list_windows, lambda: {"chrome.exe": "a", "silverpalace.exe": "SilverPalace"}
        chosen, s.chosen = s.chosen, True
        try:
            app.find_game()                        # 이미 골랐으면 건드리지 않는다
            self.assertEqual(s["window"], "geforcenow.exe")
            s.chosen = False
            app.find_game()
            self.assertEqual((s["window"], s.chosen), ("silverpalace.exe", True))
            self.assertEqual(app.window.controls["window"].currentData(), "silverpalace.exe")
        finally:
            macro.list_windows = old
            s.set("window", "geforcenow.exe")
            s.chosen = chosen

    def test_pick_window(self):
        m, pick = self.macro, self.app.window.controls["window"]
        old = macro.list_windows
        macro.list_windows = lambda: {"game.exe": "게임 " * 30, "geforcenow.exe": "GeForce NOW 에서 게임"}
        try:
            pick.fill("geforcenow.exe")
            self.assertEqual([pick.itemData(i) for i in range(pick.count())], ["geforcenow.exe", "game.exe"])
            pick.setCurrentIndex(1)
            pick.activated.emit(1)
            self.assertEqual(Settings(m.settings.path)["window"], "game.exe")
            macro.list_windows = dict                  # 창을 닫아도 고른 것은 남는다
            pick.fill("game.exe")
            self.assertEqual(pick.currentData(), "game.exe")
        finally:
            macro.list_windows = old
            m.settings.set("window", "geforcenow.exe")


class Bar(unittest.TestCase):
    """60fps 영상이 늦게 보이고 입력도 늦게 닿는 가상 게임에서 금색에 맞는지."""

    def play(self, speed, zone, drift, delay, seed, lag=macro.BAR_LAG):
        rng = random.Random(seed)
        phase = rng.random() * 1000

        def arrow(t):
            p = (phase + speed * t) % 1000
            return 37 + (p if p < 500 else 1000 - p)

        def center(t):
            return zone + drift * np.sin(t)
        aim, t = BarAim(lag), 0.0
        while t < 20:
            shown = np.floor((t - delay * 0.65) * 60) / 60
            c = center(shown)
            if aim.push(t, round(arrow(shown)), round(c - 28), round(c + 28)):
                real = t + delay * 0.35
                return arrow(real) - center(real)
            t += rng.uniform(0.008, 0.022)

    def rate(self, delay, speeds, drift=0):
        miss = [self.play(s, z, drift, delay, seed)
                for s in speeds for z in (120, 190, 300, 450) for seed in range(40)]
        self.assertNotIn(None, miss)
        return sum(abs(m) <= 28 for m in miss) / len(miss)

    def test_expected_delay(self):
        for speeds in ((200, 400), (600, 800)):
            self.assertGreaterEqual(self.rate(0.07, speeds), 0.97, speeds)

    def test_delay_off_by_20ms(self):
        for delay in (0.05, 0.09):
            self.assertGreaterEqual(self.rate(delay, (200, 400, 600)), 0.95, delay)

    def test_moving_zone(self):
        self.assertGreaterEqual(self.rate(0.07, (300, 600), drift=60), 0.95)


class FakeGame(macro.Macro):
    """입력은 보내지 않고, works 에 있는 방법만 통하는 가짜 화면."""

    def __init__(self, works):
        super().__init__(temp_settings())
        self.works, self.now, self.presses = works, 1, []

    def step(self):
        return self.now

    def bar(self):
        return None

    def sleep(self, sec):
        macro.time.sleep(min(sec, 0.005))

    def press_next(self):
        how = "click" if self.next_by_click else "space"
        self.presses.append(how)
        if how in self.works:
            self.now = 3 - self.now


class NextKey(unittest.TestCase):
    def test_total_failure_keeps_usual_way(self):
        for usual in (False, True):
            g = FakeGame(set())
            g.next_by_click = usual
            self.assertFalse(g.advance(2))
            self.assertEqual((len(g.presses), g.next_by_click), (3, usual))


class Reset(unittest.TestCase):
    def game(self, start, has_dialog):
        g = FakeGame({"space"})
        g.now, g.open, g.clicks = start, False, []
        g.dialog = lambda: g.open

        def click(pos):
            g.clicks.append(pos)
            if pos == macro.RESET and has_dialog:
                g.open, g.now = True, None
            elif pos == macro.REMAKE_BUTTON and g.open:
                g.open, g.now = False, 1
        g.click = click
        return g

    def test_confirms_dialog(self):
        for start in (1, 2):
            g = self.game(start, True)
            g.reset()
            self.assertEqual((g.now, g.clicks), (1, [macro.RESET, macro.REMAKE_BUTTON]))

    def test_no_dialog(self):
        g = self.game(1, False)
        g.reset()
        self.assertEqual((g.now, g.clicks, g.presses), (1, [macro.RESET], []))


class Advance(unittest.TestCase):
    def test_space(self):
        g = FakeGame({"space"})
        self.assertTrue(g.advance(2) and g.advance(1))
        self.assertEqual(g.presses, ["space", "space"])

    def test_falls_back_to_click_and_keeps_it(self):
        g = FakeGame({"click"})
        self.assertTrue(g.advance(2) and g.advance(1))
        self.assertEqual(g.presses, ["space", "click", "click"])

    def test_gives_up(self):
        g = FakeGame(set())
        self.assertFalse(g.advance(2))
        self.assertEqual(len(g.presses), 3)

    def test_bar_on_the_way(self):
        g = FakeGame({"space"})
        g.now, shown = 2, []

        def press():
            g.now = None
            shown.append(1)

        def play():
            shown.clear()
            g.now = 1
        g.press_next, g.play_bar, g.bar = press, play, lambda: bool(shown)
        self.assertTrue(g.advance(1))

    def test_does_not_press_again_during_transition(self):
        g = FakeGame(set())
        g.now = None
        self.assertFalse(g.advance(2))
        self.assertEqual(len(g.presses), 1)


if __name__ == "__main__":
    unittest.main()
