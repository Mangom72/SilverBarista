"""다음에 만들 주문을 고르는 규칙 (화면/입력과 분리해 테스트 가능하게 둔다)."""


class BarAim:
    """타이밍 바: 보이는 화면은 이미 늦었으므로 lag 초 뒤의 위치를 예측해 누를 때를 정한다."""

    def __init__(self, lag, window=0.075):
        self.lag, self.window = lag, window
        self.clear()

    def clear(self):
        self.samples, self.last, self.info = [], None, ""

    def push(self, now, arrow, top, bottom):
        center, half = (top + bottom) / 2, (bottom - top) / 2
        if self.samples and self.samples[-1][1:] == (arrow, center):
            return False                       # 같은 영상 프레임을 다시 읽은 것
        self.samples.append((now, arrow, center))
        self.samples = [s for s in self.samples if now - s[0] <= self.window]
        if len(self.samples) < 3:
            return False
        ts = [s[0] - now for s in self.samples]
        a, va, err = _fit(ts, [s[1] for s in self.samples])
        c, vc, _ = _fit(ts, [s[2] for s in self.samples])
        speed = va - vc
        if abs(speed) < 20 or err > max(8, abs(va) * 0.02):
            self.last = None                   # 멈췄거나 방향을 바꾸는 중
            return False
        ahead = (a - c) + speed * self.lag     # 실제로 눌릴 때 금색 중심과의 거리
        crossed = self.last is not None and self.last * ahead < 0
        self.last = ahead
        self.info = f"속도 {va:.0f}, 예상 오차 {ahead:.0f}/{half:.0f}"
        return abs(ahead) <= half * 0.35 or (crossed and abs(ahead) <= half * 0.8)


def _fit(ts, ys):
    """직선 맞춤. (t=0의 값, 기울기, 최대 오차)"""
    n = len(ts)
    mt, my = sum(ts) / n, sum(ys) / n
    slope = sum((t - mt) * (y - my) for t, y in zip(ts, ys)) / sum((t - mt) ** 2 for t in ts)
    at0 = my - slope * mt
    return at0, slope, max(abs(at0 + slope * t - y) for t, y in zip(ts, ys))


class ScoreGate:
    """점수를 따라가며 목표에 닿았는지 본다. 잠깐 잘못 읽은 값은 믿지 않는다."""

    JUMP = 3000               # 한 잔으로 오를 수 있는 폭보다 넉넉한 값
    TIMES, SPAN = 3, 0.25     # 크게 다른 값과 목표 도달은 이만큼 이어져야 인정한다

    def __init__(self):
        self.value, self.hit, self.armed = None, False, False
        self.far = self.over = None        # (값, 처음 본 시각, 횟수)

    def _lasting(self, seen, value, now):
        first, count = (seen[1], seen[2] + 1) if seen and seen[0] == value else (now, 1)
        return (value, first, count), count >= self.TIMES and now - first >= self.SPAN

    def push(self, read, target, now):
        """이번에 읽은 점수를 넣는다. 멈춰야 하면 hit 가 True가 된다."""
        if read is None:
            return
        if self.value is None or not self.value <= read <= self.value + self.JUMP:
            self.far, sure = self._lasting(self.far, read, now)
            if not sure:
                return
        self.value, self.far = read, None
        if read < target:
            self.over, self.hit, self.armed = None, False, True
            return
        # 이미 목표를 넘긴 판에서 다시 시작했다면 계속하려는 것이므로 멈추지 않는다.
        self.over, sure = self._lasting(self.over, True, now)
        self.hit = self.armed and sure


class Stable:
    """같은 값이 연속 n번 나와야 인정한다 (카드 등장/이동 애니메이션 대비)."""

    def __init__(self, n=2):
        self.n, self.value, self.count = n, object(), 0

    def push(self, value):
        self.count = self.count + 1 if value == self.value else 1
        self.value = value
        return self.count >= self.n


class Peek:
    """첫 카드를 만드는 동안 두 번째 카드를 미리 읽어 둔다."""

    def __init__(self, current):
        self.current, self.stable, self.order = current, Stable(), None

    def push(self, first, second):
        # 첫 카드가 지금 만드는 주문일 때만 두 번째 카드가 '다음 주문'이다.
        # (완료 연출 중에는 지금 만드는 주문이 아직 두 번째 칸에 있다)
        if first == self.current and second and self.stable.push(second):
            self.order = second


class Chooser:
    """Step 1 화면이 열린 뒤 매 프레임 push 하면 (주문, 이유)를 돌려준다."""

    def __init__(self, made=None, cached=None, grace=0.6):
        self.made, self.cached, self.grace = made, cached, grace
        self.stable, self.start = Stable(), None

    def push(self, first, second, third, now):
        if self.start is None:
            self.start = now
        # 고른 결과만 안정되면 된다. 다른 카드의 판독이 흔들려도 기다리지 않는다.
        if first is not None:
            order, why = first, "1번 카드"
        elif self.cached:
            order, why = self.cached, "미리 읽은 2번"
        elif third is not None and second in (None, self.made):
            # 연달아 빨리 끝내면 완료된 카드 두 장이 아직 남아 있고 다음 주문은 3번 칸에 뜬다
            order, why = third, "3번 카드"
        else:
            order, why = second, "2번 카드"
        if not self.stable.push(order) or order is None:
            return None
        # 방금 만든 주문이 그대로면 완료 반영이 늦은 것일 수 있어 잠시 기다린다.
        if order == self.made and order != self.cached and why != "3번 카드":
            if now - self.start < self.grace:
                return None
            if first is not None:
                why = "1번 카드 재시도"
        return order, why
