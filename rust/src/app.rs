//! 앱 이름과 파일 위치, 실행 기록, 시작 메뉴 바로가기.

use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};

use crate::image::Img;

pub const NAME: &str = "SilverBarista";

fn env(name: &str) -> PathBuf {
    std::env::var_os(name).map(PathBuf::from).unwrap_or_default()
}

/// 설정, 기록, 확인용 화면을 두는 곳. SILVERBARISTA_DATA 로 바꿀 수 있다 (따로 띄워 시험할 때).
pub static DATA: LazyLock<PathBuf> = LazyLock::new(|| match std::env::var_os("SILVERBARISTA_DATA") {
    Some(dir) => dir.into(),
    None if cfg!(test) => std::env::temp_dir().join("silverbarista-test"),
    None => env("LOCALAPPDATA").join(NAME),
});

pub fn log_path() -> PathBuf {
    DATA.join("macro.log")
}

pub fn shortcut() -> PathBuf {
    env("APPDATA").join(r"Microsoft\Windows\Start Menu\Programs").join(format!("{NAME}.lnk"))
}

static LOG: Mutex<Option<File>> = Mutex::new(None);

/// 기록을 새로 시작한다. 실패해도 앱은 돈다.
pub fn start_log() {
    let _ = std::fs::create_dir_all(&*DATA);
    *LOG.lock().unwrap_or_else(|p| p.into_inner()) = File::create(log_path()).ok();
}

pub fn log(text: &str) {
    if let Some(file) = LOG.lock().unwrap_or_else(|p| p.into_inner()).as_mut() {
        let mut t = unsafe { std::mem::zeroed() };
        unsafe { GetLocalTime(&mut t) };
        let _ = file.write_all(format!("{:02}:{:02}:{:02}.{:03} {text}\n", t.wHour, t.wMinute, t.wSecond, t.wMilliseconds).as_bytes());
    }
}

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => { $crate::app::log(&format!($($arg)*)) };
}

pub fn save_debug(name: &str, img: &Img) {
    let dir = DATA.join("debug");
    if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| img.save(&dir.join(name))) {
        log!("    {name} 저장 실패: {e}");
    }
}

/// 프로그램을 바로 끝낸다. 설정과 기록은 그때그때 파일에 쓰므로 더 할 일이 없다.
/// std::process::exit 는 그리던 스레드를 끊고 그래픽 드라이버를 정리하다 멈출 때가 있다.
pub fn exit() -> ! {
    unsafe { TerminateProcess(GetCurrentProcess(), 0) };
    std::process::abort()
}

/// 들어 있는 구성 요소의 라이선스 전문을 파일로 꺼내 그 자리를 돌려준다.
pub fn licenses() -> std::io::Result<PathBuf> {
    let packed = include_bytes!(concat!(env!("OUT_DIR"), "/notices.bin"));
    let text = miniz_oxide::inflate::decompress_to_vec(packed).expect("notices");
    let path = DATA.join("licenses.txt");
    std::fs::write(&path, text)?;
    Ok(path)
}

/// 시작 메뉴 바로가기를 만들거나 지운다. 성공하면 true.
pub fn set_shortcut(on: bool) -> bool {
    use std::os::windows::process::CommandExt;
    let link = shortcut();
    if !on {
        return std::fs::remove_file(&link).is_ok() || !link.exists();
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    let script = "$l = (New-Object -ComObject WScript.Shell).CreateShortcut($env:SB_LINK);\
                  $l.TargetPath = $env:SB_EXE; $l.WorkingDirectory = Split-Path $env:SB_EXE; $l.Save()";
    let done = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .env("SB_LINK", &link)
        .env("SB_EXE", exe)
        .creation_flags(0x0800_0000) // 콘솔 창을 띄우지 않는다
        .status();
    done.is_ok_and(|s| s.success()) && link.exists()
}
