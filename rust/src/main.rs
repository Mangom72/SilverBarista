//! SilverBarista: SilverPalace 커피 공방 매크로.
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod app;
mod game;
mod image;
mod lang;
mod logic;
mod look;
#[cfg(test)]
mod parity;
mod settings;
mod shell;
#[cfg(test)]
mod tests;
mod ui;
mod update;
mod vision;
mod win;

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
use windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW;

use game::{Desktop, Macro, Shared, watch_keys};
use settings::Settings;
use win::wide;

fn alert(text: &str) {
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide(app::NAME).as_ptr(), 0x40) };
}

/// 두 번 켜면 입력이 겹친다. 파이썬 버전(1.x)과도 같은 이름을 쓴다.
fn already_running() -> bool {
    // 시험용으로 따로 띄운 것은 원래 앱과 겹쳐도 된다
    let name = if std::env::var_os("SILVERBARISTA_DATA").is_some() { format!("{}.test", app::NAME) } else { app::NAME.into() };
    // 업데이트로 다시 켜질 때는 앞의 프로그램이 끝나기를 기다린다
    let tries = if std::env::args().any(|a| a == "--restarted") { 100 } else { 1 };
    for n in 1..=tries {
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, wide(&name).as_ptr()) };
        if !handle.is_null() && unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
            return false; // 프로그램이 끝날 때까지 쥐고 있는다
        }
        if !handle.is_null() {
            unsafe { CloseHandle(handle) };
        }
        if n < tries {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    true
}

fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        SetCurrentProcessExplicitAppUserModelID(wide(app::NAME).as_ptr());
    }
    let settings = Settings::load(app::DATA.join("settings.json"));
    if already_running() {
        alert(lang::tr(settings.data.lang, "이미 실행 중입니다. 작업표시줄 트레이의 커피잔을 누르세요."));
        return;
    }
    app::start_log();
    std::panic::set_hook(Box::new(|info| log!("오류: {info}")));
    let shared = Shared::new(settings);
    let (keys, play, shell, news) = (shared.clone(), shared.clone(), shared.clone(), shared.clone());
    std::thread::spawn(move || update::watch(&news));
    std::thread::spawn(move || watch_keys(&keys));
    std::thread::spawn(move || {
        vision::warm_up();
        Macro::new(play.clone(), Desktop::new(play)).run();
    });
    std::thread::spawn(move || shell::run(shell));
    if let Err(error) = ui::run(shared.clone()) {
        log!("화면 오류: {error}");
        alert(&error.to_string());
    }
    // 조작 스레드가 누르던 키를 떼고 끝나면 shell 이 트레이를 지우고 프로그램을 끝낸다
    shared.lock().request_quit();
    std::thread::sleep(std::time::Duration::from_secs(5));
}
