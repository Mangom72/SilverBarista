"""설정 창, 게임 위 위젯, 트레이."""
import ctypes
import os

from PySide6.QtCore import QPointF, QRectF, Qt, QTimer, Signal
from PySide6.QtGui import (QColor, QFont, QFontDatabase, QFontMetricsF, QGuiApplication, QIcon,
                           QPainter, QPen, QPixmap, QPolygonF)
from PySide6.QtWidgets import (QAbstractButton, QAbstractSpinBox, QApplication, QComboBox, QFrame,
                               QHBoxLayout, QLabel, QMenu, QPushButton, QScrollArea, QSpinBox,
                               QSystemTrayIcon, QVBoxLayout, QWidget)

import app
import lang
import macro as core
import settings as cfg
import vision as v
from lang import tr

# 색
BACKGROUND, SURFACE, RAISED, HOVER = "#171719", "#202024", "#29292e", "#303036"
LINE, TEXT, MUTED, ACCENT = "#34343a", "#eeeef1", "#a5a5b0", "#b4b0ef"
ACCENT_HOVER, ON_ACCENT, DANGER, SUCCESS = "#c6c2fb", "#202027", "#f197a0", "#a5ccb4"

# 상태: (모양, 색)
LOOK = {"실행 중": ("play", ACCENT), "인식만": ("dot", ACCENT), "창 대기": ("pause", MUTED),
        "정지": ("stop", MUTED), "목표 도달": ("done", SUCCESS), "오류": ("failed", DANGER)}
HUD_WIDTH, HUD_HEIGHT = 260, 71

_family = None


def font(size, weight=400):
    global _family
    if _family is None:
        path = app.ASSETS / "fonts/PretendardVariable.ttf"
        families = QFontDatabase.applicationFontFamilies(QFontDatabase.addApplicationFont(str(path)))
        _family = families[0] if families else "Malgun Gothic"
    f = QFont(_family)
    f.setPixelSize(size)
    f.setWeight(QFont.Weight(weight))
    return f


def draw_state(p, state, x, y, size):
    """상태 아이콘 (12칸 격자)."""
    shape, color = LOOK[state]
    k = size / 12

    def at(a, b):
        return QPointF(x + a * k, y + b * k)

    p.setPen(Qt.NoPen)
    p.setBrush(QColor(color))
    if shape == "play":
        p.drawPolygon(QPolygonF([at(2.5, 1), at(11, 6), at(2.5, 11)]))
    elif shape == "dot":
        p.drawEllipse(QRectF(at(1, 1), at(11, 11)))
    elif shape == "pause":
        p.drawRoundedRect(QRectF(at(2, 1.5), at(5, 10.5)), k * 0.8, k * 0.8)
        p.drawRoundedRect(QRectF(at(7, 1.5), at(10, 10.5)), k * 0.8, k * 0.8)
    elif shape == "stop":
        p.drawRoundedRect(QRectF(at(2, 2), at(10, 10)), k, k)
    elif shape == "done":
        p.drawRoundedRect(QRectF(at(0, 0), at(12, 12)), k * 2, k * 2)
        p.setPen(QPen(QColor(SURFACE), k * 1.8, Qt.SolidLine, Qt.RoundCap, Qt.RoundJoin))
        p.drawPolyline(QPolygonF([at(3, 6.2), at(5.2, 8.4), at(9.2, 3.8)]))
    else:
        p.drawPolygon(QPolygonF([at(6, 0.5), at(11.8, 11), at(0.2, 11)]))
        p.setBrush(QColor(SURFACE))
        p.drawRect(QRectF(at(5.3, 4), at(6.7, 7.6)))
        p.drawRect(QRectF(at(5.3, 8.6), at(6.7, 10)))


def coffee_icon(color, size=64):
    """트레이와 작업표시줄 아이콘: 상태 색 위의 커피잔."""
    pix = QPixmap(size, size)
    pix.fill(Qt.transparent)
    p = QPainter(pix)
    p.scale(size / 64, size / 64)
    p.setRenderHint(QPainter.Antialiasing)
    p.setPen(Qt.NoPen)
    p.setBrush(QColor(color))
    p.drawRoundedRect(QRectF(2, 2, 60, 60), 16, 16)
    p.setBrush(Qt.NoBrush)
    p.setPen(QPen(QColor(ON_ACCENT), 5))
    p.drawEllipse(QRectF(38, 24, 13, 14))
    p.setPen(Qt.NoPen)
    p.setBrush(QColor(ON_ACCENT))
    p.drawRoundedRect(QRectF(15, 19, 29, 26), 7, 7)
    p.drawRoundedRect(QRectF(13, 48, 34, 4), 2, 2)
    p.end()
    return QIcon(pix)


def clock_text(seconds):
    m, s = divmod(int(seconds), 60)
    return f"{m // 60}:{m % 60:02}:{s:02}" if m >= 60 else f"{m:02}:{s:02}"


def action_text(view):
    """시작/정지 버튼 글자."""
    if view["running"]:
        return "Stop" if lang.current == "en" else tr("정지")      # 상태 "정지"(Stopped)와 구분
    return tr("시작")


def view_of(macro):
    """매크로 상태를 화면에 쓸 값으로. 창과 위젯이 같은 값을 보여 준다."""
    s, score, state = macro.settings, macro.score(), macro.state()
    if state == "창 대기":
        detail = tr("게임 화면을 클릭하면 이어서 진행합니다")
    elif macro.order:
        detail = " + ".join(tr(v.KOREAN[i]) for i in macro.order)
    else:
        text, values = macro.message
        detail = tr(text, **values) if text else tr("{key}를 누르면 시작합니다", key=s["key_toggle"])
    return dict(
        state=state, title=tr("{state} · {n}판째", state=tr(state), n=macro.round) if macro.round > 1 else tr(state),
        clock=clock_text(macro.clock()), key=s["key_toggle"], detail=detail,
        done=macro.done, retries=macro.retries, score=score, target=macro.goal(),
        running=macro.running, ratio=macro.progress())


# ---------------------------------------------------------------- 위젯

class Hud(QWidget):
    """게임 위 위젯. 클릭은 통과하고 포커스를 가져가지 않는다."""

    def __init__(self, macro):
        super().__init__(None, Qt.Tool | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
                         | Qt.WindowTransparentForInput | Qt.WindowDoesNotAcceptFocus)
        self.setAttribute(Qt.WA_TranslucentBackground)
        self.setAttribute(Qt.WA_ShowWithoutActivating)
        self.macro, self.view = macro, view_of(macro)
        self.zoom, self.game = 1.0, None
        self.resize(HUD_WIDTH, HUD_HEIGHT)

    def follow(self):
        """게임 창이 앞에 있으면 그 위치를 기억해 따라간다."""
        game = core.game_rect(self.macro.settings["window"])
        if game and game != self.game:
            self.game = game
            self.place()

    def place(self):
        """게임 좌표(2000x1125) 기준. 매크로가 읽는 영역과 겹치지 않는 두 자리만 쓰고,
        창이 작으면 그 자리에 들어가게 줄인다."""
        screen = QGuiApplication.primaryScreen()
        area, ratio = screen.geometry(), screen.devicePixelRatio()
        x0, y0, width = area.x(), area.y(), area.width()
        if self.game:
            x0, y0, width = (n / ratio for n in self.game[:3])
        k = width / v.BASE_W
        self.zoom = min(1.0, 125 * k / HUD_HEIGHT, 660 * k / HUD_WIDTH)
        self.resize(round(HUD_WIDTH * self.zoom), round(HUD_HEIGHT * self.zoom))
        right = self.macro.settings["widget_pos"] == "right"
        x = 1795 * k - self.width() if right else 125 * k
        self.move(round(x0 + x), round(y0 + 12 * k))

    def update_view(self, view):
        if view != self.view:
            self.view = view
            self.update()

    def paintEvent(self, _):
        p = QPainter(self)
        p.setRenderHints(QPainter.Antialiasing | QPainter.TextAntialiasing)
        p.scale(self.zoom, self.zoom)
        view, w, h = self.view, HUD_WIDTH, HUD_HEIGHT
        p.setPen(QPen(QColor(LINE), 1))
        p.setBrush(QColor(32, 32, 36, 242))
        p.drawRoundedRect(QRectF(0.5, 0.5, w - 1, h - 1), 8, 8)
        left, right, top = 13, w - 13, 9
        small, bold = font(11), font(13, 600)

        def text(string, f, color, x0, x1, y, height, align=Qt.AlignLeft):
            metrics = QFontMetricsF(f)
            p.setFont(f)
            p.setPen(QColor(color))
            if metrics.horizontalAdvance(string) > x1 - x0:
                string = metrics.elidedText(string, Qt.ElideRight, x1 - x0)
            p.drawText(QRectF(x0, y, x1 - x0, height), align | Qt.AlignVCenter, string)
            return metrics.horizontalAdvance(string)

        # 1행: 상태, 시간, 진행률, 시작/정지 키
        draw_state(p, view["state"], left, top + 2.5, 12)
        x = left + 24
        x += max(text(view["clock"], bold, TEXT, x, right, top, 17), 40) + 12
        key_w = QFontMetricsF(small).horizontalAdvance(view["key"])
        text(view["key"], small, MUTED, right - key_w - 1, right + 1, top, 17, Qt.AlignRight)
        end = right - key_w - 13
        p.setPen(Qt.NoPen)
        p.setBrush(QColor(MUTED))
        if view["running"]:
            p.drawRect(QRectF(end, top + 4.5, 8, 8))
        else:
            p.drawPolygon(QPolygonF([QPointF(end, top + 4), QPointF(end + 8, top + 8.5),
                                     QPointF(end, top + 13)]))
        if view["ratio"] is not None:
            text(f"{view['ratio']:.0%}", small, MUTED, end - 44, end - 12, top, 17, Qt.AlignRight)
        text(view["title"], small, MUTED, x, end - 44, top, 17)
        # 2행: 완료, 재시도, 점수
        y = top + 21
        text(tr("완료 {n}", n=view["done"]), small, MUTED, left, left + 60, y, 14)
        text(tr("재시도 {n}", n=view["retries"]), small, MUTED, left + 62, left + 124, y, 14)
        score = "-" if view["score"] is None else f"{view['score']:,}"
        if view["target"]:
            score += f" / {view['target']:,}"
        text(score, small, MUTED, left + 126, right, y, 14, Qt.AlignRight)
        # 3행: 지금 만드는 주문
        text(view["detail"], small, MUTED, left, right, y + 18, 14)


# ---------------------------------------------------------------- 창 부품

def label(string, size=13, weight=400, color=TEXT, wrap=False):
    w = QLabel(string)
    w.setFont(font(size, weight))
    w.setStyleSheet(f"color: {color}; background: transparent;")
    w.setWordWrap(wrap)
    return w


class Switch(QAbstractButton):
    def __init__(self, on, name):
        super().__init__()
        self.setCheckable(True)
        self.setChecked(on)
        self.setFixedSize(46, 26)
        self.setCursor(Qt.PointingHandCursor)
        self.setAccessibleName(name)

    def paintEvent(self, _):
        p = QPainter(self)
        p.setRenderHint(QPainter.Antialiasing)
        p.setOpacity(1 if self.isEnabled() else 0.4)
        on = self.isChecked()
        edge = TEXT if on and self.hasFocus() else ACCENT if on or self.hasFocus() else LINE
        p.setPen(QPen(QColor(edge), 1))
        p.setBrush(QColor(ACCENT if on else SURFACE))
        p.drawRoundedRect(QRectF(0.5, 0.5, 45, 25), 12.5, 12.5)
        p.setPen(Qt.NoPen)
        p.setBrush(QColor(TEXT))
        p.drawEllipse(QPointF(33 if on else 13, 13), 10.5, 10.5)


class Combo(QComboBox):
    def __init__(self, options, current, name):
        super().__init__()
        self.setFont(font(13, 500))
        for value, title in options:
            self.addItem(title, value)
        self.setCurrentIndex(self.findData(current))
        self.view().setFont(font(13, 500))
        self.setFixedHeight(32)
        self.setCursor(Qt.PointingHandCursor)
        self.setAccessibleName(name)

    def wheelEvent(self, event):
        event.ignore()        # 스크롤하다 값이 바뀌지 않게

    def paintEvent(self, event):
        super().paintEvent(event)
        p = QPainter(self)
        p.setRenderHint(QPainter.Antialiasing)
        p.setPen(QPen(QColor(TEXT), 1.8, Qt.SolidLine, Qt.RoundCap, Qt.RoundJoin))
        x, y = self.width() - 19, self.height() / 2 - 2
        p.drawPolyline(QPolygonF([QPointF(x, y), QPointF(x + 4, y + 4), QPointF(x + 8, y)]))


class WindowCombo(Combo):
    """게임 창 고르기. 펼칠 때마다 지금 열린 창을 다시 찾는다."""

    def __init__(self, current, name):
        super().__init__([], None, name)
        self.setFixedWidth(230)
        self.fill(current)

    def fill(self, current):
        found = core.list_windows()
        titles = {cfg.GFN: "GeForce NOW"}
        for exe in [current, *found]:
            titles.setdefault(exe, found.get(exe, exe))
        metrics = QFontMetricsF(self.font())
        self.blockSignals(True)
        self.clear()
        for exe, title in titles.items():
            self.addItem(metrics.elidedText(title, Qt.ElideRight, 180), exe)
            self.setItemData(self.count() - 1, f"{title}\n{exe}", Qt.ToolTipRole)
        self.setCurrentIndex(self.findData(current))
        self.blockSignals(False)

    def showPopup(self):
        self.fill(self.currentData())
        super().showPopup()


class Number(QSpinBox):
    def stepBy(self, steps):
        """단위에 맞지 않는 값(홀수)에서는 누른 방향의 가장 가까운 단위로 먼저 간다."""
        unit, value = self.singleStep(), self.value()
        base = value // unit if steps > 0 else -(-value // unit)
        self.setValue((base + steps) * unit)

    def wheelEvent(self, event):
        event.ignore()


class Progress(QWidget):
    def __init__(self):
        super().__init__()
        self.ratio = 0.0
        self.setFixedHeight(4)

    def paintEvent(self, _):
        p = QPainter(self)
        p.setRenderHint(QPainter.Antialiasing)
        p.setPen(Qt.NoPen)
        p.setBrush(QColor(LINE))
        p.drawRoundedRect(QRectF(self.rect()), 2, 2)
        if self.ratio > 0:
            p.setBrush(QColor(SUCCESS if self.ratio >= 1 else ACCENT))
            p.drawRoundedRect(QRectF(0, 0, max(self.width() * self.ratio, 4), 4), 2, 2)


class StateIcon(QWidget):
    def __init__(self):
        super().__init__()
        self.state = "정지"
        self.setFixedSize(14, 14)

    def paintEvent(self, _):
        p = QPainter(self)
        p.setRenderHint(QPainter.Antialiasing)
        draw_state(p, self.state, 1, 1, 12)


class CloseButton(QPushButton):
    def paintEvent(self, event):
        super().paintEvent(event)
        p = QPainter(self)
        p.setRenderHint(QPainter.Antialiasing)
        p.setPen(QPen(QColor(TEXT), 1.8, Qt.SolidLine, Qt.RoundCap))
        c = QPointF(self.width() / 2, self.height() / 2)
        for dx in (-4, 4):
            p.drawLine(c + QPointF(dx, -4), c + QPointF(-dx, 4))


STYLE = f"""
QPushButton {{ background: {RAISED}; color: {TEXT}; border: 1px solid {LINE}; border-radius: 6px; padding: 0 12px; }}
QPushButton:hover {{ background: {HOVER}; }}
QPushButton:focus {{ border-color: {ACCENT}; }}
QPushButton#primary {{ background: {ACCENT}; color: {ON_ACCENT}; border-color: {ACCENT}; }}
QPushButton#primary:hover {{ background: {ACCENT_HOVER}; }}
QPushButton#primary:focus {{ border-color: {TEXT}; }}
QPushButton#flat {{ background: transparent; border-color: transparent; padding: 0; }}
QPushButton#flat:hover {{ background: {HOVER}; }}
QPushButton#flat:focus {{ border-color: {ACCENT}; }}
QPushButton#quit {{ background: transparent; border-color: transparent; color: {DANGER}; }}
QPushButton#quit:hover {{ background: #422a30; }}
QPushButton#quit:focus {{ border-color: {DANGER}; }}
QComboBox, QSpinBox {{ background: {SURFACE}; color: {TEXT}; border: 1px solid {LINE}; border-radius: 6px;
  padding: 0 8px; selection-background-color: {ACCENT}; selection-color: {ON_ACCENT}; }}
QPushButton:disabled, QSpinBox:disabled {{ color: #66666f; }}
QComboBox {{ padding-right: 28px; }}
QComboBox:hover {{ background: {RAISED}; }}
QComboBox:focus, QSpinBox:focus {{ border-color: {ACCENT}; }}
QComboBox::drop-down {{ border: none; width: 0; }}
QComboBox QAbstractItemView {{ background: {RAISED}; color: {TEXT}; border: 1px solid {LINE}; outline: none;
  selection-background-color: {HOVER}; selection-color: {TEXT}; }}
QScrollArea, QWidget#page {{ background: transparent; border: none; }}
QScrollBar:vertical {{ background: transparent; width: 6px; margin: 0; }}
QScrollBar::handle:vertical {{ background: {LINE}; border-radius: 3px; min-height: 30px; }}
QScrollBar::add-line, QScrollBar::sub-line, QScrollBar::add-page, QScrollBar::sub-page {{ background: none; height: 0; }}
QFrame#card {{ background: {SURFACE}; border: 1px solid {LINE}; border-radius: 8px; }}
QFrame#rule {{ background: {LINE}; border: none; }}
QMenu {{ background: {RAISED}; color: {TEXT}; border: 1px solid {LINE}; padding: 4px; }}
QMenu::item {{ padding: 6px 24px 6px 12px; border-radius: 4px; }}
QMenu::item:selected {{ background: {HOVER}; }}
QMenu::item:disabled {{ color: {MUTED}; }}
QMenu::separator {{ height: 1px; background: {LINE}; margin: 4px 0; }}
QToolTip {{ background: {RAISED}; color: {TEXT}; border: 1px solid {LINE}; padding: 4px 8px; }}
"""


class Window(QWidget):
    changed = Signal(str)        # 바뀐 설정 이름

    def __init__(self, macro):
        super().__init__(None, Qt.Window | Qt.FramelessWindowHint)
        self.macro, self.settings = macro, macro.settings
        self.setWindowTitle(app.NAME)
        self.setAttribute(Qt.WA_TranslucentBackground)
        self.setFixedSize(430, 640)
        self.controls = {}
        root = QVBoxLayout(self)
        root.setContentsMargins(16, 14, 16, 12)
        root.setSpacing(12)
        root.addLayout(self.header())
        root.addWidget(self.status_card())
        self.start = QPushButton()
        self.start.setObjectName("primary")
        self.start.setFont(font(13, 600))
        self.start.setFixedHeight(36)
        self.start.setCursor(Qt.PointingHandCursor)
        self.start.clicked.connect(lambda: macro.toggle())
        root.addWidget(self.start)
        root.addWidget(self.options(), 1)
        root.addLayout(self.footer())
        self.start.setFocus()
        self.refresh(view_of(macro))

    # ---- 구역 ----
    def header(self):
        row = QHBoxLayout()
        row.addWidget(label(app.NAME, 16, 700))
        row.addStretch()
        close = CloseButton()
        close.setObjectName("flat")
        close.setFixedSize(32, 32)
        close.setToolTip(tr("창 닫기 (트레이에서 계속 실행)"))
        close.setAccessibleName(tr("창 닫기"))
        close.clicked.connect(lambda: self.hide())
        row.addWidget(close)
        return row

    def status_card(self):
        card = QFrame()
        card.setObjectName("card")
        box = QVBoxLayout(card)
        box.setContentsMargins(14, 12, 14, 12)
        box.setSpacing(8)
        top = QHBoxLayout()
        top.setSpacing(8)
        self.icon, self.state_text = StateIcon(), label("", 13, 600)
        self.clock = label("", 13, 600, MUTED)
        top.addWidget(self.icon)
        top.addWidget(self.state_text)
        top.addStretch()
        top.addWidget(self.clock)
        mid = QHBoxLayout()
        mid.setSpacing(6)
        self.score, self.goal = label("", 24, 700), label("", 12, 500, MUTED)
        self.counts = label("", 12, 500, MUTED)
        for w in (self.goal, self.counts):
            w.setContentsMargins(0, 0, 0, 4)
        mid.addWidget(self.score)
        mid.addWidget(self.goal, 0, Qt.AlignBottom)
        mid.addStretch()
        mid.addWidget(self.counts, 0, Qt.AlignBottom)
        self.progress = Progress()
        self.detail = label("", 12, 400, MUTED)
        box.addLayout(top)
        box.addLayout(mid)
        box.addWidget(self.progress)
        box.addWidget(self.detail)
        return card

    def options(self):
        page = QWidget()
        page.setObjectName("page")
        self.box = QVBoxLayout(page)
        self.box.setContentsMargins(0, 0, 10, 4)
        self.box.setSpacing(8)
        self.section("목표", first=True)
        self.toggle("목표 사용", "target_on")
        self.goal_box = self.stepper()
        self.row("사용할 일정표", self.goal_box)
        self.toggle("자동으로 영업 종료하고 수령", "auto_exit")
        self.hint = label("", 11, 400, MUTED, wrap=True)
        self.box.addWidget(self.hint)
        self.section("게임 창")
        pick = WindowCombo(self.settings["window"], tr("매크로를 쓸 창"))
        pick.activated.connect(lambda _: self.save("window", pick.currentData()))
        self.controls["window"] = pick
        self.row("매크로를 쓸 창", pick)
        self.box.addWidget(label(tr("이 창이 앞에 있을 때만 입력합니다. 게임 화면이 16:9여야 합니다."),
                                 11, 400, MUTED, wrap=True))
        note = label(tr("게임 UI 언어를 한국어로 설정하세요. 다른 언어는 인식하지 못합니다."), 11, 400, MUTED, wrap=True)
        self.box.addWidget(note)
        self.section("위젯")
        self.toggle("게임 위에 위젯 표시", "widget")
        self.combo("위치", "widget_pos", list(cfg.POSITIONS.items()))
        self.section("단축키")
        keys = [(k, k) for k in cfg.KEYS]
        self.combo("시작 / 정지", "key_toggle", [(k, t) for k, t in keys])
        self.combo("프로그램 종료", "key_quit", [("", "없음")] + keys)
        self.section("고급")
        self.combo("언어 / Language", "lang", list(lang.NAMES.items()))
        self.toggle("인식만 하기 (입력 안 함)", "dry")
        log = QPushButton(tr("열기"))
        log.setFont(font(13, 500))
        log.setFixedHeight(32)
        log.setAccessibleName(tr("실행 기록 열기"))
        log.clicked.connect(lambda: self.open_log())
        self.row("실행 기록", log)
        if app.FROZEN:                       # 바로가기는 exe 일 때만 뜻이 있다
            self.shortcut = QPushButton()
            self.shortcut.setFont(font(13, 500))
            self.shortcut.setFixedHeight(32)
            self.shortcut.setAccessibleName(tr("시작 메뉴와 Windows 검색"))
            self.shortcut.clicked.connect(lambda: self.switch_shortcut())
            self.row("시작 메뉴와 Windows 검색", self.shortcut)
            self.show_shortcut()
        self.box.addStretch()
        self.show_hint()
        area = QScrollArea()
        area.setWidgetResizable(True)
        area.setHorizontalScrollBarPolicy(Qt.ScrollBarAlwaysOff)
        area.setFrameShape(QFrame.NoFrame)
        area.setWidget(page)
        area.viewport().setAutoFillBackground(False)
        page.setAutoFillBackground(False)
        return area

    def footer(self):
        row = QHBoxLayout()
        self.notice = label(tr("자동으로 저장됩니다"), 11, 400, MUTED)
        quit_button = QPushButton(tr("프로그램 종료"))
        quit_button.setObjectName("quit")
        quit_button.setFont(font(12, 500))
        quit_button.setFixedHeight(28)
        quit_button.clicked.connect(lambda: self.macro.request_quit())
        row.addWidget(self.notice)
        row.addStretch()
        row.addWidget(quit_button)
        return row

    # ---- 설정 행 ----
    def section(self, title, first=False):
        if not first:
            self.box.addSpacing(6)
            rule = QFrame()
            rule.setObjectName("rule")
            rule.setFixedHeight(1)
            self.box.addWidget(rule)
            self.box.addSpacing(2)
        self.box.addWidget(label(tr(title), 12, 600, MUTED))

    def row(self, title, control):
        line = QHBoxLayout()
        line.addWidget(label(tr(title)))
        line.addStretch()
        line.addWidget(control)
        self.box.addLayout(line)

    def toggle(self, title, key):
        switch = Switch(self.settings[key], tr(title))
        switch.toggled.connect(lambda on: self.save(key, on))
        self.controls[key] = switch
        self.row(title, switch)

    def combo(self, title, key, options):
        combo = Combo([(x, tr(t)) for x, t in options], self.settings[key], tr(title))
        combo.activated.connect(lambda _: self.save(key, combo.currentData()))
        self.controls[key] = combo
        self.row(title, combo)

    def stepper(self):
        holder = QWidget()
        line = QHBoxLayout(holder)
        line.setContentsMargins(0, 0, 0, 0)
        line.setSpacing(4)
        number = Number()
        number.setRange(cfg.BOX_TICKETS, cfg.TICKETS_LIMIT)
        number.setSingleStep(cfg.BOX_TICKETS)
        number.setSuffix(tr("장"))
        number.setKeyboardTracking(False)
        number.setButtonSymbols(QAbstractSpinBox.NoButtons)
        number.setAlignment(Qt.AlignCenter)
        number.setFont(font(13, 600))
        number.setFixedSize(84, 32)
        number.setAccessibleName(tr("사용할 일정표 수"))
        number.setValue(self.settings["tickets"])
        number.valueChanged.connect(lambda n: self.save("tickets", n))
        self.controls["tickets"] = number

        def button(sign, name, step):
            b = QPushButton(sign)
            b.setFont(font(15, 600))
            b.setFixedSize(32, 32)
            b.setStyleSheet("padding: 0;")
            b.setAutoRepeat(True)
            b.setAccessibleName(name)
            b.clicked.connect(lambda: step())
            return b

        line.addWidget(button("−", tr("일정표 줄이기"), number.stepDown))
        line.addWidget(number)
        line.addWidget(button("+", tr("일정표 늘리기"), number.stepUp))
        return holder

    def save(self, key, value):
        error = self.settings.set(key, value)
        self.notice.setText(error or tr("자동으로 저장됩니다"))
        self.notice.setStyleSheet(f"color: {DANGER if error else MUTED}; background: transparent;")
        if error:
            self.restore(key)
            return
        self.show_hint()
        self.changed.emit(key)

    def restore(self, key):
        """저장하지 못한 값을 원래대로 되돌린다."""
        w, value = self.controls[key], self.settings[key]
        w.blockSignals(True)
        if isinstance(w, Switch):
            w.setChecked(value)
        elif isinstance(w, Combo):
            w.setCurrentIndex(w.findData(value))
        else:
            w.setValue(value)
        w.blockSignals(False)
        w.update()

    def show_hint(self):
        on, boxes = self.settings["target_on"], self.settings.boxes
        self.goal_box.setEnabled(on)
        self.controls["auto_exit"].setEnabled(on)
        rounds = -(-boxes // cfg.BOX_MAX)

        def tickets(n):
            left = self.settings["tickets"] - n * cfg.BOX_TICKETS
            used = f"{n * cfg.BOX_TICKETS:,}"
            return tr("일정표 {n}장 ({left}장 남음)", n=used, left=f"{left:,}") if left else tr("일정표 {n}장", n=used)

        if not on:
            text = tr("목표 없이 계속 만듭니다.")
        elif self.settings["auto_exit"]:
            size = tr("{n}판", n=rounds) if rounds > 1 else tr("{n}점", n=f"{boxes * cfg.BOX_POINTS:,}")
            parts = (tickets(boxes), tr("상자 {n}개", n=boxes), size, tr("보상 {n}", n=f"{boxes * cfg.BOX_REWARD:,}"))
            text = " · ".join(parts) + "\n" + tr(
                "목표를 채우면 수령 후 멈추고, 못 채운 채 판이 끝나면 수령 후 다시 도전합니다.")
        else:
            n = min(boxes, cfg.BOX_MAX)
            parts = tickets(n), tr("상자 {n}개", n=n), tr("{n}점", n=f"{n * cfg.BOX_POINTS:,}")
            text = " · ".join(parts) + "\n" + tr("한 판에서 채우면 멈춥니다. 종료와 수령은 직접 하세요.")
        self.hint.setText(text)

    def open_log(self):
        if app.LOG.exists():
            os.startfile(app.LOG)

    def show_shortcut(self):
        self.shortcut.setText(tr("제거" if app.SHORTCUT.exists() else "추가"))

    def switch_shortcut(self):
        done = app.set_shortcut(not app.SHORTCUT.exists())
        self.notice.setText(tr("자동으로 저장됩니다" if done else "시작 메뉴를 바꾸지 못했습니다."))
        self.show_shortcut()

    # ---- 갱신 ----
    def refresh(self, view):
        self.icon.state = view["state"]
        self.icon.update()
        self.state_text.setText(view["title"])
        self.clock.setText(view["clock"])
        self.score.setText("-" if view["score"] is None else f"{view['score']:,}")
        self.goal.setText("/ " + tr("{n}점", n=f"{view['target']:,}") if view["target"] else tr("점"))
        self.counts.setText(tr("완료 {n}", n=view["done"]) + " · " + tr("재시도 {n}", n=view["retries"]))
        self.progress.ratio = view["ratio"] or 0.0
        self.progress.setVisible(view["target"] is not None)
        self.progress.update()
        metrics = QFontMetricsF(self.detail.font())
        self.detail.setText(metrics.elidedText(view["detail"], Qt.ElideRight, 360))
        self.start.setText(f"{action_text(view)}   {view['key']}")
        name = "secondary" if view["running"] else "primary"
        if self.start.objectName() != name:
            self.start.setObjectName(name)
            self.start.style().unpolish(self.start)
            self.start.style().polish(self.start)

    def paintEvent(self, _):
        p = QPainter(self)
        p.setRenderHint(QPainter.Antialiasing)
        p.setPen(QPen(QColor(LINE), 1))
        p.setBrush(QColor(BACKGROUND))
        p.drawRoundedRect(QRectF(self.rect()).adjusted(0.5, 0.5, -0.5, -0.5), 12, 12)

    def mousePressEvent(self, event):
        if event.button() == Qt.LeftButton and event.position().y() < 54 and self.windowHandle():
            self.windowHandle().startSystemMove()

    def keyPressEvent(self, event):
        if event.key() == Qt.Key_Escape:
            self.hide()
        else:
            super().keyPressEvent(event)

    def closeEvent(self, event):
        event.ignore()
        self.hide()

    def open(self):
        self.show()
        self.raise_()
        self.activateWindow()


# ---------------------------------------------------------------- 트레이와 앱

class App:
    def __init__(self, macro):
        lang.use(macro.settings["lang"])
        ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID(app.NAME)
        self.qt = QApplication.instance() or QApplication([])
        self.qt.setQuitOnLastWindowClosed(False)
        self.qt.setFont(font(13))
        self.qt.setStyleSheet(STYLE)
        self.qt.setWindowIcon(coffee_icon(ACCENT))
        self.macro = macro
        self.window, self.hud = Window(macro), Hud(macro)
        self.window.changed.connect(self.apply)
        self.icons = {state: coffee_icon(color) for state, (_, color) in LOOK.items()}
        self.build_menu()
        self.tray = QSystemTrayIcon(self.icons["정지"])
        self.tray.setContextMenu(self.menu)
        self.tray.activated.connect(self.tray_clicked)
        self.shown_state, self.ticks = None, 0
        self.timer = QTimer()
        self.timer.timeout.connect(self.tick)

    def build_menu(self):
        self.menu = QMenu()
        self.menu.setFont(font(13))
        self.m_state = self.menu.addAction("")
        self.m_state.setEnabled(False)
        self.menu.addSeparator()
        self.m_toggle = self.menu.addAction("")
        self.m_toggle.triggered.connect(lambda: self.macro.toggle())
        self.menu.addAction(tr("창 열기")).triggered.connect(lambda: self.window.open())
        self.m_widget = self.menu.addAction("")
        self.m_widget.triggered.connect(lambda: self.window.controls["widget"].toggle())
        self.menu.addSeparator()
        self.menu.addAction(tr("프로그램 종료")).triggered.connect(lambda: self.macro.request_quit())

    def retranslate(self):
        """언어를 바꾸면 창과 메뉴를 새로 만든다 (위치와 스크롤은 그대로)."""
        lang.use(self.macro.settings["lang"])
        old, shown = self.window, self.window.isVisible()
        scroll = old.findChild(QScrollArea).verticalScrollBar().value()
        self.window = Window(self.macro)
        self.window.changed.connect(self.apply)
        self.window.move(old.pos())
        if shown:
            self.window.open()
            self.qt.processEvents()
            self.window.findChild(QScrollArea).verticalScrollBar().setValue(scroll)
        old.hide()
        old.deleteLater()
        self.build_menu()
        self.tray.setContextMenu(self.menu)
        self.shown_state = None

    def find_game(self):
        """창을 고른 적이 없으면 SilverPalace를 먼저 고른다. 아직 안 켰으면 켜질 때까지 찾는다."""
        s = self.macro.settings
        if s.chosen or self.macro.running:
            return
        exe = core.find_silver_palace(core.list_windows())
        if exe and not s.set("window", exe):
            self.window.controls["window"].fill(exe)
            self.apply("window")

    def tray_clicked(self, why):
        if why == QSystemTrayIcon.Trigger:
            self.window.open()

    def apply(self, key):
        if key == "lang":
            QTimer.singleShot(0, self.retranslate)      # 지금 창의 신호 처리가 끝난 뒤에
        if key == "window":
            self.hud.game = None
        if key in ("window", "widget", "widget_pos"):
            self.hud.follow()
            self.hud.place()
            self.hud.setVisible(self.macro.settings["widget"])
        elif key in ("target_on", "tickets", "auto_exit"):
            self.macro.target_changed()

    def tick(self):
        if self.macro.finished:
            self.tray.hide()
            self.qt.quit()
            return
        view = view_of(self.macro)
        self.hud.follow()
        self.hud.update_view(view)
        if self.window.isVisible():
            self.window.refresh(view)
        self.m_state.setText(tr("상태: {state}", state=tr(view["state"])))
        self.m_toggle.setText(f"{action_text(view)} ({view['key']})")
        self.m_widget.setText(tr("위젯 숨기기") if self.macro.settings["widget"] else tr("위젯 표시"))
        if view["state"] != self.shown_state:
            self.shown_state = view["state"]
            self.tray.setIcon(self.icons[self.shown_state])
            self.tray.setToolTip(f"{app.NAME} - {tr(self.shown_state)}")
        self.ticks += 1
        if self.ticks % 10 == 0:
            self.find_game()
            if self.hud.isVisible():
                self.hud.raise_()

    def exec(self):
        self.find_game()
        self.apply("widget")
        self.tick()
        self.tray.show()
        self.window.open()
        self.timer.start(100)
        self.qt.exec()
