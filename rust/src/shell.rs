//! 게임 위 위젯과 트레이. 설정 창과 별도 스레드에서 돌아, 창을 닫아도 계속 움직인다.

use std::cell::RefCell;
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, AddFontMemResourceEx, BLENDFUNCTION, CreateFontW, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT,
    DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, GetTextExtentPoint32W, HDC, HFONT, MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu, DispatchMessageW,
    GetCursorPos, GetMessageW, GetSystemMetrics, HICON, HWND_TOPMOST, ICONINFO, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, PostMessageW,
    RegisterClassW, RegisterWindowMessageW, SM_CXSCREEN, SM_CXSMICON, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow, TPM_BOTTOMALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    TrackPopupMenuEx, TranslateMessage, ULW_ALPHA, UpdateLayeredWindow, WM_APP, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WM_TIMER,
    WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::game::{Mode, Shared};
use crate::lang::{Lang, tr};
use crate::look::{self, LINE, MUTED, SURFACE, Shape, TEXT, View, comma, coverage, in_round};
use crate::settings::Data;
use crate::win::{self, Canvas, Rect, wide};
use crate::{app, trf, ui, update, vision as v};

pub const HUD_WIDTH: f64 = 260.0;
pub const HUD_HEIGHT: f64 = 71.0;
const WM_TRAY: u32 = WM_APP + 1;

struct Shell {
    shared: Shared,
    window: HWND, // 트레이가 쓰는 숨은 창
    hud: HWND,
    icons: Vec<HICON>,
    /// 마지막으로 따라간 게임 창과 그때의 설정
    game: Option<Rect>,
    target: String,
    drawn: Option<(View, Rect)>,
    tray: Option<(Mode, Lang)>,
    ticks: u32,
    taskbar_created: u32,
}

thread_local! {
    static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
}

/// 게임 좌표(2000x1125) 기준 위젯 자리. 오른쪽 자리는 시작 화면의 남은 일정표를 가리지 않는다. 매크로가 읽는 영역과 겹치지 않는 두 자리만 쓰고,
/// 창이 작으면 그 자리에 들어가게 줄인다. (화면상의 x, y, w, h)
pub fn hud_place(game: Rect, right: bool, dpi_scale: f64) -> Rect {
    let k = f64::from(game.2) / v::BASE_W;
    let scale = dpi_scale.min(125.0 * k / HUD_HEIGHT).min(470.0 * k / HUD_WIDTH);
    let (w, h) = ((HUD_WIDTH * scale).round(), (HUD_HEIGHT * scale).round());
    let x = if right { 1600.0 * k - w } else { 125.0 * k };
    (game.0 + x.round() as i32, game.1 + (12.0 * k).round() as i32, w as i32, h as i32)
}

fn rgb(color: u32) -> u32 {
    color.swap_bytes() >> 8
}

fn font(size: f64, weight: i32) -> HFONT {
    static FACE: OnceLock<&str> = OnceLock::new();
    let face = FACE.get_or_init(|| {
        let (data, mut count) = (ui::font_data(), 0);
        let added = unsafe { AddFontMemResourceEx(data.as_ptr().cast(), data.len() as u32, std::ptr::null(), &mut count) };
        if added.is_null() { "Malgun Gothic" } else { "Pretendard Variable" }
    });
    // 4 = ANTIALIASED_QUALITY: 배경이 비치는 창에서는 색 번짐 없는 글자를 쓴다
    unsafe { CreateFontW(-(size.round() as i32), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 4, 0, wide(face).as_ptr()) }
}

struct Pen {
    dc: HDC,
    scale: f64,
    small: HFONT,
    bold: HFONT,
}

impl Pen {
    fn width(&self, text: &str, bold: bool) -> f64 {
        let (units, mut size) = (wide(text), SIZE { cx: 0, cy: 0 });
        unsafe {
            SelectObject(self.dc, if bold { self.bold } else { self.small });
            GetTextExtentPoint32W(self.dc, units.as_ptr(), units.len() as i32 - 1, &mut size);
        }
        f64::from(size.cx) / self.scale
    }

    /// [x0, x1] 칸 안에 쓴다. 넘치면 줄임표.
    fn text(&self, text: &str, bold: bool, x: [f64; 2], y: f64, height: f64, right: bool) {
        let px = |n: f64| (n * self.scale).round() as i32;
        let mut rect = RECT { left: px(x[0]), top: px(y), right: px(x[1]) + 1, bottom: px(y + height) };
        let align = if right { DT_RIGHT } else { DT_LEFT };
        unsafe {
            SelectObject(self.dc, if bold { self.bold } else { self.small });
            SetTextColor(self.dc, rgb(if bold { TEXT } else { MUTED }));
            DrawTextW(self.dc, wide(text).as_ptr(), -1, &mut rect, align | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
        }
    }
}

/// 위젯 그림 (알파가 곱해진 B, G, R, A).
pub fn paint_hud(view: &View, w: usize, h: usize) -> Option<Canvas> {
    let mut canvas = Canvas::new(w, h)?;
    let scale = w as f64 / HUD_WIDTH;
    let [_, r, g, b] = SURFACE.to_be_bytes();
    canvas.pixels().chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[b, g, r, 0]));
    let pen = Pen { dc: canvas.dc, scale, small: font(11.0 * scale, 400), bold: font(13.0 * scale, 600) };
    unsafe { SetBkMode(canvas.dc, TRANSPARENT as i32) };
    let (left, right, top) = (13.0, HUD_WIDTH - 13.0, 9.0);
    // 1행: 상태, 시간, 진행률, 시작/정지 키
    let mut x = left + 24.0;
    pen.text(&view.clock, true, [x, right], top, 17.0, false);
    x += pen.width(&view.clock, true).max(40.0) + 12.0;
    let key = pen.width(&view.key, false);
    pen.text(&view.key, false, [right - key - 1.0, right], top, 17.0, true);
    let end = right - key - 13.0;
    if let Some(ratio) = view.ratio {
        pen.text(&format!("{:.0}%", ratio * 100.0), false, [end - 44.0, end - 12.0], top, 17.0, true);
    }
    pen.text(&view.title, false, [x, end - 44.0], top, 17.0, false);
    // 2행: 완료, 재시도, 점수
    let y = top + 21.0;
    pen.text(&trf!(view.lang, "완료 {n}", n = view.done), false, [left, left + 60.0], y, 14.0, false);
    pen.text(&trf!(view.lang, "재시도 {n}", n = view.retries), false, [left + 62.0, left + 124.0], y, 14.0, false);
    let mut score = view.score.map_or("-".into(), comma);
    if let Some(target) = view.target {
        score += &format!(" / {}", comma(target));
    }
    pen.text(&score, false, [left + 126.0, right], y, 14.0, true);
    // 3행: 지금 만드는 주문
    pen.text(&view.detail, false, [left, right], y + 18.0, 14.0, false);
    unsafe {
        windows_sys::Win32::Graphics::Gdi::GdiFlush();
        DeleteObject(pen.small);
        DeleteObject(pen.bold);
    }

    let s = scale as f32;
    let pixels = canvas.pixels();
    pixels.chunks_exact_mut(4).for_each(|p| p[3] = 255);
    look::draw(pixels, w, &view.mode.shapes(), (left as f32 * s, (top as f32 + 2.5) * s), 12.0, s);
    let mark = if view.running {
        Shape::Round(MUTED, [0.0, 0.5, 8.0, 8.5], 0.0)
    } else {
        Shape::Poly(MUTED, vec![[0.0, 0.0], [8.0, 4.5], [0.0, 9.0]])
    };
    look::draw(pixels, w, &[mark], (end as f32 * s, (top as f32 + 4.0) * s), 9.0, s);
    // 테두리와 둥근 모서리. 안쪽은 게임이 살짝 비친다.
    let (edge, radius) = (s.max(1.0), 8.5 * s);
    let [_, lr, lg, lb] = LINE.to_be_bytes();
    for (i, p) in pixels.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i % w, i / w);
        let outer = [0.0, 0.0, w as f32, h as f32];
        let inner = [edge, edge, w as f32 - edge, h as f32 - edge];
        let corner = |n: usize, size: usize| n < radius as usize + 2 || n + radius as usize + 2 > size;
        let near = x < 3 + edge as usize || y < 3 + edge as usize || x + 3 + edge as usize >= w || y + 3 + edge as usize >= h;
        let (all, body) = if near || (corner(x, w) && corner(y, h)) {
            (coverage(x, y, |px, py| in_round(px, py, outer, radius)), coverage(x, y, |px, py| in_round(px, py, inner, radius - edge)))
        } else {
            (1.0, 1.0)
        };
        for (old, line) in p.iter_mut().zip([lb, lg, lr, 255]) {
            *old = (f32::from(*old) * body * 0.95 + f32::from(line) * (all - body)).round() as u8;
        }
    }
    Some(canvas)
}

fn tray_icon(color: u32) -> HICON {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16) as usize;
    let Some(mut canvas) = Canvas::new(size, size) else { return std::ptr::null_mut() };
    for (to, from) in canvas.pixels().chunks_exact_mut(4).zip(look::coffee_rgba(color, size).chunks_exact(4)) {
        to.copy_from_slice(&[from[2], from[1], from[0], from[3]]);
    }
    let Some(mask) = Canvas::new(size, size) else { return std::ptr::null_mut() };
    let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask.bitmap, hbmColor: canvas.bitmap };
    unsafe { CreateIconIndirect(&info) }
}

impl Shell {
    fn notify(&self, action: u32, mode: Mode, lang: Lang) {
        let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = self.window;
        data.uID = 1;
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = WM_TRAY;
        data.hIcon = self.icons[mode as usize];
        let tip = format!("{} - {}", app::NAME, tr(lang, mode.korean()));
        for (slot, unit) in data.szTip.iter_mut().zip(tip.encode_utf16().take(127)) {
            *slot = unit;
        }
        unsafe { Shell_NotifyIconW(action, &data) };
    }

    fn tick(&mut self) {
        let (view, data, finished, searching) = {
            let s = self.shared.lock();
            (View::of(&s), s.data().clone(), s.finished, !s.settings.chosen && !s.running)
        };
        if finished {
            self.notify(NIM_DELETE, view.mode, view.lang);
            if self.shared.lock().restart {
                update::restart();
            }
            app::exit();
        }
        let shown = (view.mode, view.lang);
        if self.tray != Some(shown) {
            // 탐색기가 아직 안 떴으면 추가가 실패하므로, 바꿀 때마다 없으면 다시 넣는다
            self.notify(if self.tray.is_none() { NIM_ADD } else { NIM_MODIFY }, view.mode, view.lang);
            self.tray = Some(shown);
        }
        self.place_hud(view, &data);
        self.ticks += 1;
        if self.ticks % 10 == 1 {
            if searching {
                self.find_game();
            }
            let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
            unsafe { SetWindowPos(self.hud, HWND_TOPMOST, 0, 0, 0, 0, flags) };
        }
    }

    /// 창을 고른 적이 없으면 SilverPalace를 먼저 고른다. 아직 안 켰으면 켜질 때까지 찾는다.
    fn find_game(&mut self) {
        let windows = win::list_windows();
        if let Some(exe) = win::find_silver_palace(&windows) {
            let _ = self.shared.lock().settings.pick(exe);
        }
    }

    fn place_hud(&mut self, view: View, data: &Data) {
        if !data.widget {
            if self.drawn.take().is_some() {
                unsafe { ShowWindow(self.hud, SW_HIDE) };
            }
            return;
        }
        if self.target != data.window {
            (self.target, self.game) = (data.window.clone(), None);
        }
        self.game = win::game_rect(&data.window).or(self.game);
        let game = self.game.unwrap_or_else(|| {
            let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
            (0, 0, width, width * 9 / 16)
        });
        let (mut dpi, mut other) = (96, 96);
        unsafe {
            let monitor = MonitorFromPoint(POINT { x: game.0 + game.2 / 2, y: game.1 + game.3 / 2 }, MONITOR_DEFAULTTOPRIMARY);
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut other);
        }
        let rect = hud_place(game, data.widget_right, f64::from(dpi) / 96.0);
        let now = Some((view, rect));
        if self.drawn == now {
            return;
        }
        let first = self.drawn.is_none();
        self.drawn = now;
        let Some((view, (x, y, w, h))) = &self.drawn else { return };
        let Some(canvas) = paint_hud(view, *w as usize, *h as usize) else { return };
        let (to, from, size) = (POINT { x: *x, y: *y }, POINT { x: 0, y: 0 }, SIZE { cx: *w, cy: *h });
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(self.hud, std::ptr::null_mut(), &to, &size, canvas.dc, &from, 0, &blend, ULW_ALPHA);
            if first {
                ShowWindow(self.hud, SW_SHOWNOACTIVATE);
            }
        }
    }
}

/// 트레이 메뉴의 글자들. 비어 있으면 구분선이다.
pub fn menu_texts(view: &View, widget: bool) -> [String; 8] {
    let lang = view.lang;
    [
        trf!(lang, "상태: {state}", state = tr(lang, view.mode.korean())),
        String::new(),
        format!("{} ({})", view.action(), view.key),
        tr(lang, "창 열기").into(),
        tr(lang, if widget { "위젯 숨기기" } else { "위젯 표시" }).into(),
        String::new(),
        tr(lang, "프로그램 종료").into(),
        String::new(),
    ]
}

/// 메뉴가 떠 있는 동안에도 타이머가 돌므로 SHELL을 빌린 채로 부르지 않는다.
fn show_menu(hwnd: HWND, shared: &Shared) {
    let texts = {
        let s = shared.lock();
        menu_texts(&View::of(&s), s.data().widget)
    };
    let chosen = unsafe {
        let menu = CreatePopupMenu();
        for (i, text) in texts[..7].iter().enumerate() {
            let flags = if text.is_empty() { MF_SEPARATOR } else { MF_STRING | if i == 0 { MF_GRAYED } else { 0 } };
            AppendMenuW(menu, flags, i, wide(text).as_ptr());
        }
        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        SetForegroundWindow(hwnd); // 바깥을 누르면 닫히게
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN;
        let chosen = TrackPopupMenuEx(menu, flags, at.x, at.y, hwnd, std::ptr::null());
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        chosen
    };
    match chosen {
        2 => shared.lock().toggle(),
        3 => ui::open_window(),
        4 => {
            let mut s = shared.lock();
            let data = Data { widget: !s.data().widget, ..s.data().clone() };
            let _ = s.settings.set(data);
        }
        6 => shared.lock().request_quit(),
        _ => {}
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_TIMER => SHELL.with(|s| {
            if let Ok(mut s) = s.try_borrow_mut()
                && let Some(shell) = s.as_mut()
            {
                shell.tick();
            }
        }),
        WM_TRAY if lparam as u32 == WM_LBUTTONUP => ui::open_window(),
        WM_TRAY if lparam as u32 == WM_RBUTTONUP => {
            let shared = SHELL.with(|s| s.borrow().as_ref().map(|s| s.shared.clone()));
            if let Some(shared) = shared {
                show_menu(hwnd, &shared);
            }
        }
        _ => {
            // 탐색기가 다시 켜지면 아이콘을 다시 넣는다
            SHELL.with(|s| {
                if let Ok(mut s) = s.try_borrow_mut()
                    && let Some(shell) = s.as_mut()
                    && message == shell.taskbar_created
                {
                    shell.tray = None;
                }
            });
            return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
        }
    }
    0
}

/// 위젯과 트레이를 만들고 프로그램이 끝날 때까지 돈다.
pub fn run(shared: Shared) {
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class = wide("SilverBaristaShell");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(procedure), hInstance: instance, lpszClassName: class.as_ptr(), ..std::mem::zeroed() });
        let create = |style: u32| {
            let (title, none) = (wide(app::NAME), std::ptr::null_mut());
            CreateWindowExW(style, class.as_ptr(), title.as_ptr(), WS_POPUP, 0, 0, 0, 0, none, none, instance, std::ptr::null())
        };
        let window = create(WS_EX_TOOLWINDOW);
        // 클릭은 통과하고 포커스를 가져가지 않는다
        let hud = create(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE);
        let shell = Shell {
            shared,
            window,
            hud,
            icons: Mode::ALL.iter().map(|m| tray_icon(m.color())).collect(),
            game: None,
            target: String::new(),
            drawn: None,
            tray: None,
            ticks: 0,
            taskbar_created: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
        };
        SHELL.with(|s| {
            let mut s = s.borrow_mut();
            s.insert(shell).tick();
        });
        SetTimer(window, 1, 100, None);
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        for icon in &self.icons {
            unsafe { DestroyIcon(*icon) };
        }
    }
}
