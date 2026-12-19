"""화면 인식. 모든 좌표는 2000x1125 기준이고, 캡처 쪽에서 이 크기로 맞춰 넘긴다."""
import cv2
import numpy as np

from app import ASSETS, read_image

BASE_W, BASE_H = 2000, 1125
BEANS = ("orange", "blue", "green")
CUPS = ("small", "medium", "large")
TOPPINGS = ("milk", "ice", "water", "vanilla", "hazelnut", "caramel", "snowtop")
SYRUPS = ("vanilla", "hazelnut", "caramel")
KOREAN = dict(orange="과일향", blue="와인향", green="우디향", small="스몰", medium="미디엄",
              large="라지", milk="우유", ice="얼음", water="뜨거운 물", vanilla="바닐라",
              hazelnut="헤이즐넛", caramel="캐러멜", snowtop="스노우탑")

# 영역 (x, y, w, h)
CARDS = (150, 206, 435, 512)      # 주문 카드 세 장의 재료 칸
HEADER = (1490, 144, 190, 52)     # 패널 첫 제목 (단계 판별)
DIALOG = (910, 404, 180, 56)      # 초기화 확인창 제목
BAR = (1255, 270, 110, 575)       # 스노우탑 타이밍 바
SCORE = (1778, 42, 174, 42)       # 우상단 점수
PAUSE = (130, 996, 144, 60)        # 일시 정지 메뉴의 "영업 종료"
RESULT = (926, 484, 148, 58)      # 결과 화면의 "경영 점수"
REWARD = (932, 1000, 136, 58)     # 보상 화면의 "다시 도전"
CLAIMED = (1196, 1000, 136, 58)   # 수령한 뒤 화면의 "다시 도전"
COST = (1370, 960, 110, 32)       # "보상 수령" 위의 일정표 소모량
COUNT = (930, 608, 140, 36)       # 보상 화면의 상자 개수 "고른 수/번 수"
NEXT = (1728, 1014, 50, 30)       # "다음" 글자 (활성 여부)

SLOT_X, SLOT_Y = (210, 315, 420, 525), (290, 467, 644)
HALF_W, HALF_H = 54, 56
SHIFT = 18                        # 판에 따라 카드가 위아래로 움직이는 폭 (실측 -12)
ICON_SCALE = 0.77                 # 패널 아이콘 -> 주문 카드 아이콘
MIN_SCORE, MIN_MARGIN = 0.75, 0.08
MIN_TICK = 0.65                   # 빗금 표시: 있으면 0.9 이상, 없으면 0.4 미만


def _load(name):
    return read_image(ASSETS / f"templates/{name}.png")


ICONS = {n: cv2.resize(_load(n), None, fx=ICON_SCALE, fy=ICON_SCALE, interpolation=cv2.INTER_AREA)
         for n in BEANS + CUPS + TOPPINGS}
TICK = _load("_tick")
REMAKE = _load("_remake")
# 영업을 끝낼 때 지나는 화면: 이름 -> (영역, 글자). 배경이 움직여서 흰 글자만 남는 최소 채널로 본다.
SCREENS = {"pause": (PAUSE, _load("_pause").min(axis=2)), "end": (DIALOG, _load("_end").min(axis=2)),
           "result": (RESULT, _load("_result").min(axis=2)), "reward": (REWARD, _load("_reward").min(axis=2)),
           "claimed": (CLAIMED, _load("_claimed").min(axis=2))}
MONEY = _load("_money").min(axis=2)
DIGITS = {d: _load(f"_digit{d}")[:, :, 0] for d in "0123456789"}


def _glyph(gray):
    """글자 하나를 높이 24로 맞춰 20칸 가운데에 놓는다 (폭 비율은 그대로)."""
    h, w = gray.shape
    w = min(max(round(w * 24 / h), 1), 20)
    out = np.zeros((24, 20), np.uint8)
    left = (20 - w) // 2
    out[:, left:left + w] = cv2.resize(gray, (w, 24), interpolation=cv2.INTER_AREA)
    return out


COUNTS = {d: _glyph(_load(f"_count{d}")[:, :, 1]) for d in "0123456789"}
STEPS = {1: _load("_step1"), 2: _load("_step2")}


def _score(img, tmpl):
    return float(cv2.matchTemplate(img, tmpl, cv2.TM_CCOEFF_NORMED).max())


def _tint(img, mask):
    """mask(병 부분)에서 채도로 가중한 평균 색의 (B, G, R) 비율."""
    px = img[mask].astype(np.float32)
    weight = px.max(axis=1) - px.min(axis=1)
    mean = (px * weight[:, None]).sum(axis=0) / max(float(weight.sum()), 1.0)
    return mean / max(float(mean.sum()), 1.0)


BOTTLE = {n: ICONS[n].max(axis=2) > 90 for n in SYRUPS}     # 비치는 배경색을 빼기 위한 병 모양
TINTS = {n: _tint(ICONS[n], BOTTLE[n]) for n in SYRUPS}


def _which_syrup(win, matched):
    """시럽은 병 모양이 같아서 색으로 구분한다. 애매하면 None."""
    tmpl = ICONS[matched]
    _, _, _, (x, y) = cv2.minMaxLoc(cv2.matchTemplate(win, tmpl, cv2.TM_CCOEFF_NORMED))
    h, w = tmpl.shape[:2]
    tint = _tint(win[y:y + h, x:x + w], BOTTLE[matched])
    (d1, name), (d2, _), _ = sorted((float(np.abs(tint - t).sum()), n) for n, t in TINTS.items())
    return name if d1 < 0.6 * d2 else None


def read_slot(win):
    """재료 이름, 빈 칸이면 "", 판독 불가면 None."""
    # 카드가 반투명이라 빈 칸의 밝기는 배경에 따라 변한다. 재료마다 붙는 빗금으로 판정한다.
    if _score(win[6:60, 72:108], TICK) < MIN_TICK:
        return ""
    ranked = sorted(((_score(win, t), n) for n, t in ICONS.items()), reverse=True)
    best, name = ranked[0]
    if name in SYRUPS:
        rival = next(s for s, n in ranked if n not in SYRUPS)
    else:
        rival = ranked[1][0]
    if best >= MIN_SCORE and best - rival >= MIN_MARGIN:
        return _which_syrup(win, name) if name in SYRUPS else name
    return None


def _row_center(cards, row):
    """첫 재료의 빗금 위치로 카드 높이를 맞춘다. 첫 재료가 없으면 None."""
    cy, cx = SLOT_Y[row] - CARDS[1], SLOT_X[0] - CARDS[0]
    top = cy - 40 - SHIFT             # 빗금은 칸 중심보다 40 위에서 시작한다
    area = cards[top:cy - 8 + SHIFT, cx + 18:cx + 54]
    _, score, _, (_, y) = cv2.minMaxLoc(cv2.matchTemplate(area, TICK, cv2.TM_CCOEFF_NORMED))
    return top + y + 40 if score >= MIN_TICK else None


def read_order(cards, row):
    """카드 한 장 -> 재료 튜플. 하나라도 애매하면 None (일부만 읽고 만들지 않는다)."""
    cy = _row_center(cards, row)
    if cy is None:
        return None
    items = []
    for x in SLOT_X:
        cx = x - CARDS[0]
        got = read_slot(cards[cy - HALF_H:cy + HALF_H, cx - HALF_W:cx + HALF_W])
        if got is None:
            return None
        if got == "":
            break
        items.append(got)
    beans = sum(i in BEANS for i in items)
    cups = sum(i in CUPS for i in items)
    syrups = sum(i in SYRUPS for i in items)
    if beans != 1 or cups > 1 or syrups > 1 or len(set(items)) != len(items):
        return None
    return tuple(items)


def read_step(header):
    """1, 2, 또는 게임 화면이 아니면 None."""
    best, step = max((_score(header, t), s) for s, t in STEPS.items())
    return step if best >= 0.75 else None


def is_remake_dialog(region):
    return _score(region, REMAKE) >= 0.75


def is_screen(name, region):
    return _score(region.min(axis=2), SCREENS[name][1]) >= 0.75


def lacks_tickets(region):
    """일정표가 모자라면 소모량이 빨간색이다."""
    b, g, r = (region[:, :, i].astype(int) for i in range(3))
    return int((r - np.maximum(b, g) > 70).sum()) >= 15


def _arrow_mask(img):
    """화살표의 연한 노란색만 남긴다 (금색 구간과 회색 배경은 빠진다)."""
    b, g, r = (img[:, :, i].astype(int) for i in range(3))
    return ((r > 236) & (g > 222) & (b > 140) & (b < 232) & (r - b > 25)).astype(np.float32)


ARROW = _arrow_mask(_load("_arrow"))
ARROW_TIP = 27                    # 템플릿 위쪽에서 화살표 중심까지


def read_bar(img):
    """타이밍 바가 있으면 (화살표 y 또는 None, 금색 위, 금색 아래), 없으면 None."""
    col = img[:, 83:91].astype(int)
    rows = col.mean(axis=1)
    flat = col.max(axis=1) - col.min(axis=1)
    inside = slice(26, 548)       # 바의 둥근 양 끝은 뺀다
    black = rows.max(axis=1) < 45
    gold = np.abs(rows - (135, 194, 226)).max(axis=1) < 22
    brown = np.abs(rows - (90, 135, 167)).max(axis=1) < 22
    known = (black | gold | brown) & (flat.max(axis=1) < 30)
    if known[inside].mean() < 0.93 or black[inside].mean() < 0.3:
        return None
    ys = np.flatnonzero(gold)
    if len(ys) < 12 or ys[-1] - ys[0] + 1 > len(ys) + 6:
        return None
    _, score, _, (_, y) = cv2.minMaxLoc(
        cv2.matchTemplate(_arrow_mask(img), ARROW, cv2.TM_CCOEFF_NORMED))
    return (y + ARROW_TIP if score >= 0.6 else None), int(ys[0]), int(ys[-1])


def read_score(img):
    """우상단 점수. 숫자는 오른쪽 정렬이고, 지폐 아이콘 위치로 자릿수를 안다.
    한 자리라도 애매하면 None (잘린 숫자를 점수로 착각하지 않는다)."""
    gray = img.min(axis=2)                    # 노란 빛 효과는 파랑이 낮아 가장 덜 번진다
    right, pitch = 1941.5 - SCORE[0], 21.0
    best, count = 0.0, 0
    for n in range(1, 6):
        x = round(1843 - SCORE[0] - pitch * (n - 3))
        part = gray[10:, max(x - 3, 0):x + 24]
        best, count = max((best, count), (_score(part, MONEY), n))
    if best < 0.6:
        return None
    text = ""
    for k in range(count):
        x1 = right - pitch * k
        cell = gray[2:40, round(x1 - pitch) - 3:round(x1) + 3]
        ranked = sorted(((_score(cell, t), d) for d, t in DIGITS.items()), reverse=True)
        if ranked[0][0] < 0.6 or ranked[0][0] - ranked[1][0] < 0.04:
            return None
        text = ranked[0][1] + text
    return int(text)


def read_count(img):
    """보상 화면의 (고른 상자, 번 상자). 한 글자라도 애매하면 None."""
    gray = img[:, :, 1]
    n, _, stats, _ = cv2.connectedComponentsWithStats((gray > 120).astype(np.uint8))
    parts = sorted(tuple(int(i) for i in s) for s in stats[1:] if s[4] > 30)
    # 전체가 가운데 정렬이라 "1/50"처럼 자릿수가 다르면 빗금이 한 글자의 반만큼 밀린다
    slash = [p for p in parts if p[3] >= 27 and 54 <= p[0] + p[2] / 2 <= 86]
    if len(slash) != 1:
        return None
    sides = ["", ""]
    for p in parts:
        if p is slash[0]:
            continue
        x, y, w, h, _ = p
        if not (19 <= h <= 26 and w <= 18):
            return None
        ranked = sorted(((_score(_glyph(gray[y:y + h, x:x + w]), t), d) for d, t in COUNTS.items()), reverse=True)
        if ranked[0][0] < 0.7 or ranked[0][0] - ranked[1][0] < 0.08:
            return None
        sides[x > slash[0][0]] += ranked[0][1]
    if not all(1 <= len(s) <= 2 for s in sides):
        return None
    picked, earned = map(int, sides)
    return (picked, earned) if 1 <= picked <= earned <= 50 else None


def next_enabled(region):
    return float(np.percentile(region.max(axis=2), 97)) > 170


def name_of(order):
    return " + ".join(KOREAN[i] for i in order) if order else "-"
