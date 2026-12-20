//! 설정 창 (430x640).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, OnceLock};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Color32, ComboBox, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, FontTweak, Frame,
    Key, Label, Layout, Margin, Painter, Pos2, Rect, Response, RichText, ScrollArea, Sense, Shadow, Stroke, StrokeKind, TextEdit, Ui,
    Vec2, ViewportCommand, WidgetInfo, Role, pos2, vec2,
};
use egui::epaint::text::VariationCoords;
use egui::text::{CCursor, CCursorRange};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DwmSetWindowAttribute};
use windows_sys::Win32::UI::WindowsAndMessaging::{IsWindowVisible, SW_HIDE, SW_SHOW, SetForegroundWindow, ShowWindow, ShowWindowAsync};

use crate::game::Shared;
use crate::lang::{Lang, tr};
use crate::look::{self, Shape, View, comma};
use crate::settings::{
    BOX_MAX, BOX_POINTS, BOX_REWARD, BOX_TICKETS, Data, GFN, TICKETS_LIMIT, key_name, step_tickets,
};
use crate::{app, trf, update, win};

const SIZE: Vec2 = vec2(430.0, 640.0);

static WINDOW: AtomicUsize = AtomicUsize::new(0);
static CONTEXT: OnceLock<egui::Context> = OnceLock::new();

/// 압축해 넣어 둔 글꼴. 창과 위젯이 같이 쓴다.
static FONT: LazyLock<Arc<Vec<u8>>> = LazyLock::new(|| {
    let packed = include_bytes!(concat!(env!("OUT_DIR"), "/font.bin"));
    Arc::new(miniz_oxide::inflate::decompress_to_vec(packed).expect("font"))
});

pub fn font_data() -> &'static [u8] {
    &FONT
}

fn window() -> HWND {
    WINDOW.load(Ordering::SeqCst) as HWND
}

fn visible() -> bool {
    unsafe { IsWindowVisible(window()) != 0 }
}

/// 닫아 둔 창을 다시 연다. 어느 스레드에서나 부를 수 있다.
pub fn open_window() {
    if window().is_null() {
        return;
    }
    unsafe {
        ShowWindowAsync(window(), SW_SHOW);
        SetForegroundWindow(window());
    }
    if let Some(ctx) = CONTEXT.get() {
        ctx.request_repaint();
    }
}

const fn color(hex: u32) -> Color32 {
    let [_, r, g, b] = hex.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

const BACKGROUND: Color32 = color(look::BACKGROUND);
const SURFACE: Color32 = color(look::SURFACE);
const RAISED: Color32 = color(look::RAISED);
const HOVER: Color32 = color(look::HOVER);
const LINE: Color32 = color(look::LINE);
const TEXT: Color32 = color(look::TEXT);
const MUTED: Color32 = color(look::MUTED);
const ACCENT: Color32 = color(look::ACCENT);
const ON_ACCENT: Color32 = color(look::ON_ACCENT);
const DANGER: Color32 = color(look::DANGER);

fn font(size: f32, weight: u16) -> FontId {
    FontId::new(size, if weight == 400 { FontFamily::Proportional } else { FontFamily::Name(format!("w{weight}").into()) })
}

fn style(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::empty();
    for weight in [400u16, 500, 600, 700] {
        let name = format!("w{weight}");
        let tweak = FontTweak { coords: VariationCoords::new([(b"wght", f32::from(weight))]), ..Default::default() };
        fonts.font_data.insert(name.clone(), Arc::new(FontData::from_blob(FONT.clone(), 0).tweak(tweak)));
        fonts.families.insert(FontFamily::Name(name.as_str().into()), vec![name.clone()]);
        if weight == 400 {
            fonts.families.insert(FontFamily::Proportional, vec![name.clone()]);
            fonts.families.insert(FontFamily::Monospace, vec![name]);
        }
    }
    ctx.set_fonts(fonts);
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BACKGROUND;
    visuals.window_fill = RAISED;
    visuals.extreme_bg_color = SURFACE;
    visuals.selection.bg_fill = HOVER;
    visuals.selection.stroke = Stroke::new(1.0, TEXT);
    visuals.window_stroke = Stroke::new(1.0, LINE);
    visuals.popup_shadow = Shadow::NONE;
    visuals.menu_corner_radius = CornerRadius::same(6);
    let w = &mut visuals.widgets;
    for (widget, fill) in
        [(&mut w.noninteractive, SURFACE), (&mut w.inactive, SURFACE), (&mut w.hovered, RAISED), (&mut w.active, RAISED), (&mut w.open, RAISED)]
    {
        widget.bg_fill = LINE;
        widget.weak_bg_fill = fill;
        widget.corner_radius = CornerRadius::same(6);
        widget.fg_stroke = Stroke::new(1.0, TEXT);
        widget.bg_stroke = Stroke::new(1.0, LINE);
        widget.expansion = 0.0;
    }
    ctx.set_visuals(visuals);
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = vec2(8.0, 8.0);
        style.spacing.button_padding = vec2(8.0, 4.0);
        style.spacing.scroll = egui::style::ScrollStyle::thin();
        for id in style.text_styles.values_mut() {
            *id = font(13.0, 500);
        }
    });
}

// ---- 부품 ----
fn text(ui: &mut Ui, text: impl Into<String>, size: f32, weight: u16, color: Color32) -> Response {
    ui.add(Label::new(RichText::new(text).font(font(size, weight)).color(color)).selectable(false))
}

/// 넘치면 여러 줄로.
fn note(ui: &mut Ui, content: impl Into<String>) {
    ui.add(Label::new(RichText::new(content).font(font(11.0, 400)).color(MUTED)).wrap().selectable(false));
}

/// 넘치면 줄임표.
fn clipped(ui: &mut Ui, content: &str, size: f32) {
    ui.add(Label::new(RichText::new(content).font(font(size, 400)).color(MUTED)).truncate().selectable(false));
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Plain,
    Primary,
    Flat,
    Quit,
}

fn button(ui: &mut Ui, label: &str, (size, weight): (f32, u16), dims: Vec2, look: Look) -> Response {
    let (rect, response) = ui.allocate_exact_size(dims, Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    let hovered = response.hovered() && enabled;
    let (fill, line, ink, focus) = match look {
        Look::Plain => (if hovered { HOVER } else { RAISED }, LINE, TEXT, ACCENT),
        Look::Primary => (if hovered { color(look::ACCENT_HOVER) } else { ACCENT }, ACCENT, ON_ACCENT, TEXT),
        Look::Flat => (if hovered { HOVER } else { Color32::TRANSPARENT }, Color32::TRANSPARENT, TEXT, ACCENT),
        Look::Quit => (if hovered { color(look::DANGER_HOVER) } else { Color32::TRANSPARENT }, Color32::TRANSPARENT, DANGER, DANGER),
    };
    let line = if response.has_focus() { focus } else { line };
    let painter = ui.painter();
    painter.rect(rect, 6, fill, Stroke::new(1.0, line), StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, label, font(size, weight), ink);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn switch(ui: &mut Ui, on: bool, label: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(46.0, 26.0), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::Switch, enabled, on, label));
    let line = match (on, response.has_focus()) {
        (true, true) => TEXT,
        (false, false) => LINE,
        _ => ACCENT,
    };
    let painter = ui.painter();
    painter.rect(rect, 13, if on { ACCENT } else { SURFACE }, Stroke::new(1.0, line), StrokeKind::Inside);
    painter.circle_filled(rect.left_center() + vec2(if on { 33.0 } else { 13.0 }, 0.0), 10.5, TEXT);
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// 펼쳐서 고르기. 새로 고른 값을 돌려준다. 펼쳐져 있는 동안 open 이 true가 된다.
fn combo<T: PartialEq + Clone>(ui: &mut Ui, id: &str, now: &T, options: &[(T, String)], width: Option<f32>, open: &mut bool) -> Option<T> {
    let widest = options
        .iter()
        .map(|(_, name)| ui.painter().layout_no_wrap(name.clone(), font(13.0, 500), TEXT).size().x)
        .fold(0.0, f32::max);
    let current = options.iter().find(|(x, _)| x == now).map_or("", |(_, name)| name.as_str());
    let mut picked = None;
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 32.0;
        let inner = ComboBox::from_id_salt(id)
            .selected_text(RichText::new(current).font(font(13.0, 500)))
            .width(width.unwrap_or(widest + 44.0))
            .height(300.0)
            .truncate()
            .icon(|ui, rect, _, _| {
                let c = rect.center();
                let points = [vec2(-4.0, -2.0), vec2(0.0, 2.0), vec2(4.0, -2.0)].map(|d| c + d);
                ui.painter().line(points.to_vec(), Stroke::new(1.8, TEXT));
            })
            .show_ui(ui, |ui| {
                for (value, name) in options {
                    if ui.selectable_label(value == now, name).clicked() {
                        picked = Some(value.clone());
                    }
                }
            });
        *open = inner.inner.is_some();
        inner.response.on_hover_cursor(CursorIcon::PointingHand);
    });
    picked.filter(|x| x != now)
}

/// 상태 그림을 size 크기로.
fn paint_state(painter: &Painter, shapes: &[Shape], at: Pos2, size: f32) {
    let k = size / 12.0;
    let to = |p: &[f32; 2]| at + vec2(p[0] * k, p[1] * k);
    for shape in shapes {
        match shape {
            Shape::Poly(c, points) => {
                painter.add(egui::Shape::convex_polygon(points.iter().map(to).collect(), color(*c), Stroke::NONE));
            }
            Shape::Round(c, r, radius) => {
                painter.rect_filled(Rect::from_min_max(to(&[r[0], r[1]]), to(&[r[2], r[3]])), radius * k, color(*c));
            }
            Shape::Line(c, points, width) => {
                painter.line(points.iter().map(to).collect(), Stroke::new(width * k, color(*c)));
            }
        }
    }
}

/// 왼쪽에 이름, 오른쪽에 높이가 height인 조작.
fn row<R>(ui: &mut Ui, title: &str, height: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.set_height(height);
        text(ui, title, 13.0, 400, TEXT);
        ui.with_layout(Layout::right_to_left(Align::Center), add).inner
    })
    .inner
}

/// 목표 설명.
pub fn hint(d: &Data) -> String {
    let (lang, boxes) = (d.lang, d.boxes());
    let tickets = |boxes: u32| {
        let (n, left) = (boxes * BOX_TICKETS, d.tickets - boxes * BOX_TICKETS);
        if left > 0 { trf!(lang, "일정표 {n}장 ({left}장 남음)", n = comma(n), left = comma(left)) } else { trf!(lang, "일정표 {n}장", n = comma(n)) }
    };
    let points = |boxes: u32| trf!(lang, "{n}점", n = comma(boxes * BOX_POINTS));
    if !d.target_on {
        return tr(lang, "목표 없이 계속 만듭니다.").into();
    }
    let (parts, rule) = if d.auto_exit {
        let rounds = boxes.div_ceil(BOX_MAX);
        let size = if rounds > 1 { trf!(lang, "{n}판", n = rounds) } else { points(boxes) };
        let reward = trf!(lang, "보상 {n}", n = comma(boxes * BOX_REWARD));
        let rule = "목표를 채우면 수령 후 멈추고, 못 채운 채 판이 끝나면 수령 후 다시 도전합니다.";
        (vec![tickets(boxes), trf!(lang, "상자 {n}개", n = boxes), size, reward], rule)
    } else {
        let n = boxes.min(BOX_MAX);
        (vec![tickets(n), trf!(lang, "상자 {n}개", n = n), points(n)], "한 판에서 채우면 멈춥니다. 종료와 수령은 직접 하세요.")
    };
    format!("{}\n{}", parts.join(" · "), tr(lang, rule))
}

// ---- 창 ----
pub struct Window {
    shared: Shared,
    windows: Vec<(String, String)>,
    picking: bool,
    /// 고치는 중인 일정표 수
    typing: Option<String>,
    /// 버튼을 누르고 있을 때 다음에 값을 바꿀 시각
    repeat: Option<Instant>,
    error: Option<String>,
    shortcut: bool,
}

impl Window {
    pub fn new(shared: Shared) -> Self {
        Window {
            shared,
            windows: win::list_windows(),
            picking: false,
            typing: None,
            repeat: None,
            error: None,
            shortcut: app::shortcut().exists(),
        }
    }

    fn save(&mut self, new: Data) {
        let mut s = self.shared.lock();
        let old = s.data().clone();
        self.error = s.settings.set(new).err();
        let goal = |d: &Data| (d.target_on, d.tickets, d.auto_exit);
        if goal(&old) != goal(s.data()) {
            s.target_changed();
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let (view, data) = {
            let s = self.shared.lock();
            #[cfg(debug_assertions)]
            let view = if std::env::var_os("SILVERBARISTA_SNAP").is_some() { View::example(s.data().lang) } else { View::of(&s) };
            #[cfg(not(debug_assertions))]
            let view = View::of(&s);
            (view, s.data().clone())
        };
        let full = ui.max_rect();
        let head = Rect::from_min_size(full.min, vec2(full.width(), 54.0));
        if ui.interact(head, ui.scope_id().with("move"), Sense::drag()).drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        Frame::new().inner_margin(Margin { left: 16, right: 16, top: 14, bottom: 12 }).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            ui.horizontal(|ui| {
                ui.set_height(32.0);
                text(ui, app::NAME, 16.0, 700, TEXT);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let close = button(ui, "", (13.0, 400), vec2(32.0, 32.0), Look::Flat);
                    let c = close.rect.center();
                    for dx in [-4.0, 4.0] {
                        ui.painter().line_segment([c + vec2(dx, -4.0), c + vec2(-dx, 4.0)], Stroke::new(1.8, TEXT));
                    }
                    if close.on_hover_text(tr(data.lang, "창 닫기 (트레이에서 계속 실행)")).clicked() {
                        hide();
                    }
                });
            });
            self.status(ui, &view);
            let look = if view.running { Look::Plain } else { Look::Primary };
            let label = format!("{}   {}", view.action(), view.key);
            if button(ui, &label, (13.0, 600), vec2(ui.available_width(), 36.0), look).clicked() {
                self.shared.lock().toggle();
            }
            let (updated, running) = {
                let s = self.shared.lock();
                (s.updated.clone(), s.running)
            };
            if let Some(version) = updated {
                let title = trf!(data.lang, "새 버전 {v}을 받았습니다", v = version);
                let press = |ui: &mut Ui| {
                    ui.add_enabled_ui(!running, |ui| button(ui, tr(data.lang, "다시 시작"), (13.0, 500), vec2(84.0, 32.0), Look::Plain)).inner
                };
                if row(ui, &title, 32.0, press).clicked() {
                    let mut s = self.shared.lock();
                    if !s.running {
                        s.restart = true;
                        s.request_quit();
                    }
                }
            }
            let height = ui.available_height() - 28.0 - 12.0;
            ScrollArea::vertical().max_height(height).min_scrolled_height(height).auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                Frame::new().inner_margin(Margin { right: 10, bottom: 4, ..Margin::ZERO }).show(ui, |ui| self.options(ui, data.clone()));
            });
            ui.horizontal(|ui| {
                ui.set_height(28.0);
                match &self.error {
                    Some(error) => text(ui, error, 11.0, 400, DANGER),
                    None => text(ui, tr(data.lang, "자동으로 저장됩니다"), 11.0, 400, MUTED),
                };
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    // 글자 오른쪽 끝을 다른 조작과 맞춘다
                    let label = tr(data.lang, "프로그램 종료");
                    let width = if data.lang == Lang::En { 56.0 } else { 96.0 };
                    if button(ui, label, (12.0, 500), vec2(width, 28.0), Look::Quit).clicked() {
                        self.shared.lock().request_quit();
                    }
                });
            });
        });
    }

    fn status(&self, ui: &mut Ui, view: &View) {
        let lang = view.lang;
        Frame::new().fill(SURFACE).stroke(Stroke::new(1.0, LINE)).corner_radius(8).inner_margin(Margin::symmetric(14, 12)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.horizontal(|ui| {
                let (icon, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                paint_state(ui.painter(), &view.mode.shapes(), icon.min + vec2(1.0, 1.0), 12.0);
                text(ui, &view.title, 13.0, 600, TEXT);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| text(ui, &view.clock, 13.0, 600, MUTED));
            });
            // 큰 점수와 작은 글자의 아랫줄을 맞춘다
            let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 29.0), Sense::hover());
            let painter = ui.painter();
            let score = view.score.map_or("-".into(), comma);
            let big = painter.text(line.left_center(), Align2::LEFT_CENTER, score, font(24.0, 700), TEXT);
            let goal = match view.target {
                Some(n) => format!("/ {}", trf!(lang, "{n}점", n = comma(n))),
                None => tr(lang, "점").into(),
            };
            painter.text(pos2(big.right() + 6.0, line.bottom() - 4.0), Align2::LEFT_BOTTOM, goal, font(12.0, 500), MUTED);
            let counts = format!("{} · {}", trf!(lang, "완료 {n}", n = view.done), trf!(lang, "재시도 {n}", n = view.retries));
            painter.text(line.right_bottom() - vec2(0.0, 4.0), Align2::RIGHT_BOTTOM, counts, font(12.0, 500), MUTED);
            if view.target.is_some() {
                let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
                ui.painter().rect_filled(bar, 2, LINE);
                if let Some(ratio) = view.ratio.filter(|r| *r > 0.0) {
                    let done = Rect::from_min_size(bar.min, vec2((bar.width() * ratio).max(4.0), 4.0));
                    ui.painter().rect_filled(done, 2, if ratio >= 1.0 { color(look::SUCCESS) } else { ACCENT });
                }
            }
            clipped(ui, &view.detail, 12.0);
        });
    }

    fn options(&mut self, ui: &mut Ui, data: Data) {
        let lang = data.lang;
        let t = |text: &'static str| tr(lang, text);
        let mut new = data.clone();
        let mut open = false;
        let toggle = |ui: &mut Ui, title: &'static str, on: &mut bool| {
            if row(ui, t(title), 26.0, |ui| switch(ui, *on, t(title))) {
                *on = !*on;
            }
        };

        section(ui, t("목표"), true);
        toggle(ui, "목표 사용", &mut new.target_on);
        ui.add_enabled_ui(data.target_on, |ui| {
            row(ui, t("사용할 일정표"), 32.0, |ui| self.stepper(ui, lang, &mut new.tickets));
            toggle(ui, "자동으로 영업 종료하고 수령", &mut new.auto_exit);
        });
        note(ui, hint(&data));
        toggle(ui, "시작 화면에서 남은 일정표 모두 쓰기", &mut new.use_all);
        if data.use_all {
            note(ui, trf!(lang, "'제조 시작' 화면에서 {key}를 누르면 남은 일정표를 읽어 모두 씁니다.", key = key_name(data.key_toggle)));
        }

        section(ui, t("게임 창"), false);
        self.pick_window(ui, &data);
        note(ui, t("이 창이 앞에 있을 때만 입력합니다. 게임 화면이 16:9여야 합니다."));
        note(ui, t("게임 UI 언어를 한국어로 설정하세요. 다른 언어는 인식하지 못합니다."));

        section(ui, t("위젯"), false);
        toggle(ui, "게임 위에 위젯 표시", &mut new.widget);
        let places = [(true, t("점수 왼쪽").into()), (false, t("화면 왼쪽 위").into())];
        if let Some(right) = row(ui, t("위치"), 32.0, |ui| combo(ui, "place", &data.widget_right, &places, None, &mut open)) {
            new.widget_right = right;
        }

        section(ui, t("단축키"), false);
        let mut keys: Vec<(u8, String)> = (1..=12).map(|k| (k, key_name(k))).collect();
        if let Some(key) = row(ui, t("시작 / 정지"), 32.0, |ui| combo(ui, "toggle", &data.key_toggle, &keys, None, &mut open)) {
            new.key_toggle = key;
        }
        keys.insert(0, (0, t("없음").into()));
        if let Some(key) = row(ui, t("프로그램 종료"), 32.0, |ui| combo(ui, "quit", &data.key_quit, &keys, None, &mut open)) {
            new.key_quit = key;
        }

        section(ui, t("고급"), false);
        let langs = Lang::ALL.map(|l| (l, l.name().to_string()));
        if let Some(lang) = row(ui, "언어 / Language", 32.0, |ui| combo(ui, "lang", &lang, &langs, None, &mut open)) {
            new.lang = lang;
        }
        toggle(ui, "자동 업데이트", &mut new.auto_update);
        note(ui, trf!(lang, "지금 버전 {v}. 새 버전이 있으면 GitHub에서 받아 둡니다.", v = update::VERSION));
        toggle(ui, "인식만 하기 (입력 안 함)", &mut new.dry);
        if row(ui, t("실행 기록"), 32.0, |ui| button(ui, t("열기"), (13.0, 500), vec2(64.0, 32.0), Look::Plain)).clicked() {
            let _ = std::process::Command::new("notepad").arg(app::log_path()).spawn();
        }
        let label = t(if self.shortcut { "제거" } else { "추가" });
        if row(ui, t("시작 메뉴와 Windows 검색"), 32.0, |ui| button(ui, label, (13.0, 500), vec2(74.0, 32.0), Look::Plain)).clicked() {
            let done = app::set_shortcut(!self.shortcut);
            self.error = (!done).then(|| t("시작 메뉴를 바꾸지 못했습니다.").into());
            self.shortcut = app::shortcut().exists();
        }
        if row(ui, t("라이선스"), 32.0, |ui| {
            ui.push_id("licenses", |ui| button(ui, t("열기"), (13.0, 500), vec2(64.0, 32.0), Look::Plain)).inner
        })
        .clicked()
            && let Ok(path) = app::licenses()
        {
            let _ = std::process::Command::new("notepad").arg(path).spawn();
        }
        if new != data {
            self.save(new);
        }
    }

    /// 게임 창 고르기. 펼칠 때마다 지금 열린 창을 다시 찾는다.
    fn pick_window(&mut self, ui: &mut Ui, data: &Data) {
        #[cfg(debug_assertions)]
        if std::env::var_os("SILVERBARISTA_SNAP").is_some() {
            self.windows = vec![("silverpalace.exe".into(), "SilverPalace".into())]; // 문서 그림의 예시
        }
        let mut options = vec![(GFN.to_string(), "GeForce NOW".to_string())];
        let title = |exe: &str| self.windows.iter().find(|(e, _)| e == exe).map_or(exe, |(_, t)| t).to_string();
        for exe in std::iter::once(&data.window).chain(self.windows.iter().map(|(exe, _)| exe)) {
            if options.iter().all(|(e, _)| e != exe) {
                options.push((exe.clone(), title(exe)));
            }
        }
        // 긴 제목은 줄인다
        for (_, name) in &mut options {
            if name.chars().count() > 28 {
                *name = name.chars().take(27).chain(['…']).collect();
            }
        }
        let was = self.picking;
        let picked = row(ui, tr(data.lang, "매크로를 쓸 창"), 32.0, |ui| combo(ui, "window", &data.window, &options, Some(230.0), &mut self.picking));
        if self.picking && !was {
            self.windows = win::list_windows();
        }
        if let Some(exe) = picked {
            self.error = self.shared.lock().settings.pick(&exe).err();
        }
    }

    /// [−] 100장 [+]. 오른쪽부터 놓인다.
    fn stepper(&mut self, ui: &mut Ui, lang: Lang, tickets: &mut u32) {
        ui.spacing_mut().item_spacing.x = 4.0;
        let up = button(ui, "+", (15.0, 600), vec2(32.0, 32.0), Look::Plain);
        let id = ui.scope_id().with("tickets");
        let editing = ui.memory(|m| m.has_focus(id));
        let mut shown = match &self.typing {
            Some(text) if editing => text.clone(),
            _ if editing => tickets.to_string(),
            _ => format!("{tickets}{}", tr(lang, "장")),
        };
        let edit = TextEdit::singleline(&mut shown)
            .id(id)
            .font(font(13.0, 600))
            .text_color(if ui.is_enabled() { TEXT } else { color(0x66666f) })
            .align(Align2::CENTER_CENTER)
            .char_limit(4)
            .margin(Margin::symmetric(8, 4));
        let field = ui.add_sized(vec2(84.0, 32.0), edit);
        if field.gained_focus() {
            // 바로 새 숫자를 쓸 수 있게 전체를 고른다
            let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            let all = CCursorRange::two(CCursor::new(0), CCursor::new(TICKETS_LIMIT.to_string().len()));
            state.cursor.set_char_range(Some(all));
            state.store(ui.ctx(), id);
        }
        let down = button(ui, "−", (15.0, 600), vec2(32.0, 32.0), Look::Plain);
        if field.gained_focus() {
            self.typing = Some(tickets.to_string());
        } else if field.changed() {
            self.typing = Some(shown.chars().filter(char::is_ascii_digit).collect());
        }
        if field.lost_focus()
            && let Some(n) = self.typing.take().and_then(|t| t.parse::<u32>().ok())
        {
            *tickets = n.clamp(BOX_TICKETS, TICKETS_LIMIT);
        }
        // 누르고 있으면 계속 바뀐다
        let held = [&up, &down].into_iter().any(|b| b.is_pointer_button_down_on());
        let now = Instant::now();
        let again = held && self.repeat.is_some_and(|at| now >= at);
        for (response, is_up) in [(&up, true), (&down, false)] {
            let first = response.is_pointer_button_down_on() && self.repeat.is_none();
            let by_key = response.clicked() && !response.clicked_by(egui::PointerButton::Primary);
            if first || by_key || (again && response.is_pointer_button_down_on()) {
                *tickets = step_tickets(*tickets, is_up);
                self.repeat = Some(now + Duration::from_millis(if first { 300 } else { 100 }));
            }
        }
        if held {
            ui.ctx().request_repaint_after(Duration::from_millis(30));
        } else {
            self.repeat = None;
        }
    }
}

fn section(ui: &mut Ui, title: &str, first: bool) {
    if !first {
        ui.add_space(6.0);
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter().rect_filled(line, 0, LINE);
        ui.add_space(2.0);
    }
    text(ui, title, 12.0, 600, MUTED);
}

fn hide() {
    unsafe { ShowWindow(window(), SW_HIDE) };
}

impl eframe::App for Window {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        BACKGROUND.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            hide();
        }
        let busy = ctx.memory(|m| m.focused().is_some()) || egui::Popup::is_any_open(&ctx);
        self.show(ui);
        if !busy && ctx.input(|i| i.key_pressed(Key::Escape)) {
            hide();
        }
        // 숨겨 둔 동안에는 그리지 않는다. 다시 열 때 open_window 가 깨운다.
        if visible() || ctx.cumulative_pass_nr() < 3 {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        #[cfg(debug_assertions)]
        snapshot(&ctx);
    }
}

/// 개발용: SILVERBARISTA_SNAP 에 적힌 파일로 창을 찍고 끝낸다. (README 그림)
#[cfg(debug_assertions)]
fn snapshot(ctx: &egui::Context) {
    let Some(path) = std::env::var_os("SILVERBARISTA_SNAP") else { return };
    if ctx.cumulative_pass_nr() == 10 {
        ctx.request_screenshot(move |image| {
            let data = image.pixels().iter().flat_map(|p| [p.b(), p.g(), p.r()]).collect();
            crate::image::Img::new(image.resolution()[0], image.resolution()[1], 3, data).save(path.as_ref()).expect("snapshot");
            app::exit();
        });
    }
}

/// 설정 창을 띄우고 프로그램이 끝날 때까지 돈다.
pub fn run(shared: Shared) -> eframe::Result {
    let icon = egui::IconData { rgba: look::coffee_rgba(look::ACCENT, 64), width: 64, height: 64 };
    // 문서 그림은 크게 찍는다
    let zoom = if cfg!(debug_assertions) && std::env::var_os("SILVERBARISTA_SNAP").is_some() { 1.2 } else { 1.0 };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(app::NAME)
            .with_inner_size(SIZE * zoom)
            .with_resizable(false)
            .with_maximize_button(false)
            .with_decorations(false)
            .with_icon(icon),
        centered: true,
        renderer: eframe::Renderer::Glow,
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        app::NAME,
        options,
        Box::new(|cc| {
            style(&cc.egui_ctx);
            if zoom != 1.0 {
                cc.egui_ctx.set_zoom_factor(zoom);
            }
            let _ = CONTEXT.set(cc.egui_ctx.clone());
            if let Ok(handle) = cc.window_handle()
                && let RawWindowHandle::Win32(handle) = handle.as_raw()
            {
                WINDOW.store(handle.hwnd.get() as usize, Ordering::SeqCst);
                let (round, line) = (2u32, look::LINE.swap_bytes() >> 8);
                unsafe {
                    DwmSetWindowAttribute(window(), DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const round).cast(), 4);
                    DwmSetWindowAttribute(window(), DWMWA_BORDER_COLOR as u32, (&raw const line).cast(), 4);
                }
            }
            Ok(Box::new(Window::new(shared)))
        }),
    )
}

/// 테스트에서 화면 없이 그려 볼 때 쓴다.
#[cfg(test)]
pub fn test_context() -> egui::Context {
    let ctx = egui::Context::default();
    style(&ctx);
    ctx
}
