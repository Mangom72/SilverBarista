//! Windows: 창 찾기, 화면 캡처, 마우스와 키보드 입력.

use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{
    BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, ClientToScreen, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GdiFlush, GetDC, HBITMAP, HDC, ReleaseDC, SRCCOPY, SelectObject,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP, MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_VIRTUALDESK, MOUSEINPUT, SendInput, VK_F1,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetClientRect, GetForegroundWindow, GetSystemMetrics, GetWindowLongW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    WS_EX_TOOLWINDOW,
};

use crate::image::Img;

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn owner(hwnd: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    pid
}

/// 창을 띄운 프로그램의 실행 파일 이름 (소문자), 알 수 없으면 "".
pub fn exe_of(hwnd: HWND) -> String {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, owner(hwnd));
        if process.is_null() {
            return String::new();
        }
        let (mut path, mut size) = ([0u16; 1024], 1024);
        let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut size) != 0;
        CloseHandle(process);
        let path = String::from_utf16_lossy(&path[..if ok { size as usize } else { 0 }]);
        path.rsplit('\\').next().unwrap_or("").to_lowercase()
    }
}

/// 화면상의 (x, y, w, h)
pub type Rect = (i32, i32, i32, i32);

/// exe의 창이 앞에 있으면 그 화면 영역, 아니면 None.
pub fn game_rect(exe: &str) -> Option<Rect> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() || exe_of(hwnd) != exe {
            return None;
        }
        let (mut rect, mut origin) = (RECT::default(), POINT { x: 0, y: 0 });
        GetClientRect(hwnd, &mut rect);
        ClientToScreen(hwnd, &mut origin);
        (rect.right >= 640 && rect.bottom >= 360).then_some((origin.x, origin.y, rect.right, rect.bottom))
    }
}

/// 고를 수 있는 창: (실행 파일 이름, 창 제목). 앞에 있는 창부터.
pub fn list_windows() -> Vec<(String, String)> {
    unsafe extern "system" fn visit(hwnd: HWND, found: LPARAM) -> i32 {
        unsafe {
            let found = &mut *(found as *mut Vec<(String, String)>);
            if owner(hwnd) == GetCurrentProcessId()
                || IsWindowVisible(hwnd) == 0
                || GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0
            {
                return 1;
            }
            let mut cloaked = 0u32; // 숨겨진 스토어 앱
            DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4);
            let mut title = [0u16; 200];
            let len = GetWindowTextW(hwnd, title.as_mut_ptr(), 200);
            if cloaked != 0 || len <= 0 {
                return 1;
            }
            let exe = exe_of(hwnd);
            if !exe.is_empty() && exe != "explorer.exe" && found.iter().all(|(e, _)| *e != exe) {
                found.push((exe, String::from_utf16_lossy(&title[..len as usize])));
            }
            1
        }
    }
    let mut found = Vec::new();
    unsafe { EnumWindows(Some(visit), (&raw mut found) as LPARAM) };
    found
}

/// 열린 창 목록에서 SilverPalace의 실행 파일 이름.
pub fn find_silver_palace(found: &[(String, String)]) -> Option<&str> {
    let plain = |text: &str| text.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let names = ["silverpalace", "실버팰리스"];
    let by_exe = found.iter().find(|(exe, _)| names.iter().any(|n| plain(exe).contains(n)));
    // 제목은 정확히 같을 때만 (게임 이름이 들어간 웹페이지를 고르지 않게)
    by_exe.or_else(|| found.iter().find(|(_, title)| names.contains(&plain(title).as_str()))).map(|(exe, _)| exe.as_str())
}

/// 32비트 그림판 (위에서 아래로). 화면 캡처와 위젯 그리기에 쓴다.
pub struct Canvas {
    pub dc: HDC,
    pub bitmap: HBITMAP,
    old: *mut core::ffi::c_void,
    bits: *mut u8,
    pub w: usize,
    pub h: usize,
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Option<Canvas> {
        unsafe {
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                ..std::mem::zeroed()
            };
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(std::ptr::null_mut(), &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                return None;
            }
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            let old = SelectObject(dc, bitmap);
            Some(Canvas { dc, bitmap, old, bits: bits.cast(), w, h })
        }
    }

    /// 픽셀 (B, G, R, A).
    pub fn pixels(&mut self) -> &mut [u8] {
        // SAFETY: CreateDIBSection이 준 w*h*4 바이트이고, 이 값이 사라질 때까지 살아 있다.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.w * self.h * 4)
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteDC(self.dc);
            DeleteObject(self.bitmap);
        }
    }
}

/// 화면의 한 부분 (B, G, R).
pub fn capture((x, y, w, h): Rect) -> Result<Img, String> {
    let mut canvas = Canvas::new(w as usize, h as usize).ok_or("화면을 담을 그림판을 만들지 못함")?;
    let copied = unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let ok = BitBlt(canvas.dc, 0, 0, w, h, screen, x, y, SRCCOPY | CAPTUREBLT) != 0;
        ReleaseDC(std::ptr::null_mut(), screen);
        ok
    };
    if !copied {
        return Err("화면 캡처 실패".into());
    }
    let data = canvas.pixels().chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    Ok(Img::new(w as usize, h as usize, 3, data))
}

fn send(input: INPUT) -> Result<(), String> {
    match unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) } {
        1 => Ok(()),
        _ => Err(format!("SendInput 실패 ({})", std::io::Error::last_os_error())),
    }
}

fn mouse(flags: MOUSE_EVENT_FLAGS, dx: i32, dy: i32) -> Result<(), String> {
    let mi = MOUSEINPUT { dx, dy, mouseData: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 };
    send(INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } })
}

pub fn move_to(x: f64, y: f64) -> Result<(), String> {
    let [vx, vy, vw, vh] = [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN]
        .map(|i| f64::from(unsafe { GetSystemMetrics(i) }));
    let to = |at: f64, start: f64, size: f64| ((at - start) * 65535.0 / (size - 1.0)).round() as i32;
    mouse(MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK, to(x, vx, vw), to(y, vy, vh))
}

pub fn button(down: bool) -> Result<(), String> {
    mouse(if down { MOUSEEVENTF_LEFTDOWN } else { MOUSEEVENTF_LEFTUP }, 0, 0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Space,
    Esc,
}

pub fn key(key: Key, down: bool) -> Result<(), String> {
    let (code, scan) = match key {
        Key::Space => (0x20, 0x39),
        Key::Esc => (0x1B, 0x01),
    };
    let ki = KEYBDINPUT { wVk: code, wScan: scan, dwFlags: if down { 0 } else { KEYEVENTF_KEYUP }, time: 0, dwExtraInfo: 0 };
    send(INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } })
}

/// F1~F12가 눌려 있는지.
pub fn f_key_down(n: u8) -> bool {
    unsafe { GetAsyncKeyState(i32::from(VK_F1) + i32::from(n) - 1) < 0 }
}
