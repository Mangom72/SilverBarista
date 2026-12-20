//! 자동 업데이트. GitHub의 최신 릴리스가 더 새것이면 받아서 exe를 바꿔 둔다.
//! 새 버전은 다음에 켤 때, 또는 창에서 "다시 시작"을 누를 때 쓰인다.

use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use serde_json::Value;
use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};

use crate::game::Shared;
use crate::win::wide;
use crate::{app, log};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const API: &str = "/repos/Mangom72/SilverBarista/releases/latest";
const DOWNLOADS: &str = "https://github.com/Mangom72/SilverBarista/releases/download/";
const EVERY: Duration = Duration::from_secs(6 * 3600);

type Version = (u32, u32, u32);

fn version_of(text: &str) -> Option<Version> {
    let mut parts = text.trim_start_matches('v').split('.').map(|p| p.parse().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

#[derive(Debug, PartialEq)]
pub struct Release {
    pub version: String,
    /// github.com 아래의 경로
    path: String,
    sha256: String,
}

/// 지금보다 새 릴리스. 파일이나 SHA-256이 없으면 건너뛴다.
pub fn newer(json: &[u8], now: &str) -> Option<Release> {
    let json: Value = serde_json::from_slice(json).ok()?;
    let version = json["tag_name"].as_str()?.trim_start_matches('v').to_string();
    if version_of(&version)? <= version_of(now)? {
        return None;
    }
    let asset = json["assets"].as_array()?.iter().find(|a| a["name"] == format!("{}.exe", app::NAME))?;
    let url = asset["browser_download_url"].as_str()?;
    let sha256 = asset["digest"].as_str()?.strip_prefix("sha256:")?.to_lowercase();
    let good = url.starts_with(DOWNLOADS) && sha256.len() == 64;
    good.then(|| Release { version, path: url["https://github.com".len()..].into(), sha256 })
}

pub fn sha256(data: &[u8]) -> Option<String> {
    let mut out = [0u8; 32];
    let status = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, data.as_ptr(), data.len() as u32, out.as_mut_ptr(), 32) };
    (status == 0).then(|| out.iter().map(|b| format!("{b:02x}")).collect())
}

struct Handle(*mut core::ffi::c_void);

impl Handle {
    fn new(raw: *mut core::ffi::c_void) -> Result<Handle, String> {
        if raw.is_null() { Err(last("연결")) } else { Ok(Handle(raw)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn last(what: &str) -> String {
    format!("{what} 안 됨 ({})", std::io::Error::last_os_error().raw_os_error().unwrap_or(0))
}

/// HTTPS로 받는다. 인증서는 Windows가 확인한다.
fn get(host: &str, path: &str, limit: usize) -> Result<Vec<u8>, String> {
    let check = |ok: i32, what: &str| if ok == 0 { Err(last(what)) } else { Ok(()) };
    unsafe {
        let agent = wide(&format!("{}/{VERSION}", app::NAME));
        let session = Handle::new(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 30_000);
        let server = Handle::new(WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0))?;
        let (verb, path) = (wide("GET"), wide(path));
        let request =
            Handle::new(WinHttpOpenRequest(server.0, verb.as_ptr(), path.as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE))?;
        check(WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0), "요청")?;
        check(WinHttpReceiveResponse(request.0, null_mut()), "응답")?;
        let (mut status, mut size) = (0u32, 4u32);
        let what = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
        check(WinHttpQueryHeaders(request.0, what, null(), (&raw mut status).cast(), &mut size, null_mut()), "응답")?;
        if status != 200 {
            return Err(format!("서버 응답 {status}"));
        }
        let (mut out, mut part) = (Vec::new(), vec![0u8; 64 * 1024]);
        loop {
            let mut read = 0;
            check(WinHttpReadData(request.0, part.as_mut_ptr().cast(), part.len() as u32, &mut read), "받기")?;
            if read == 0 {
                return Ok(out);
            }
            out.extend_from_slice(&part[..read as usize]);
            if out.len() > limit {
                return Err("파일이 너무 큼".into());
            }
        }
    }
}

fn beside(exe: &Path, extension: &str) -> PathBuf {
    exe.with_extension(extension)
}

/// 새 파일을 확인하고 exe와 바꾼다. 실행 중인 exe도 이름은 바꿀 수 있다.
pub fn install(exe: &Path, data: &[u8], want: &str) -> Result<(), String> {
    if !data.starts_with(b"MZ") || sha256(data).as_deref() != Some(want) {
        return Err("받은 파일이 릴리스와 다름".into());
    }
    let (new, old) = (beside(exe, "new"), beside(exe, "old"));
    let say = |e: std::io::Error| format!("파일을 바꾸지 못함: {e}");
    let _ = std::fs::remove_file(&old);
    std::fs::write(&new, data).map_err(say)?;
    std::fs::rename(exe, &old).map_err(|e| {
        let _ = std::fs::remove_file(&new);
        say(e)
    })?;
    std::fs::rename(&new, exe).map_err(|e| {
        let _ = std::fs::rename(&old, exe); // 되돌린다
        say(e)
    })
}

fn check(exe: &Path, now: &str) -> Result<Option<String>, String> {
    let Some(release) = newer(&get("api.github.com", API, 1 << 20)?, now) else { return Ok(None) };
    install(exe, &get("github.com", &release.path, 100 << 20)?, &release.sha256)?;
    Ok(Some(release.version))
}

/// 별도 스레드에서 돈다. 켠 직후와 6시간마다 확인한다.
pub fn watch(shared: &Shared) {
    let Ok(exe) = std::env::current_exe() else { return };
    // 개발 중이거나 따로 띄워 시험할 때는 exe를 바꾸지 않는다
    let testing = cfg!(debug_assertions) || std::env::var_os("SILVERBARISTA_DATA").is_some();
    if testing && std::env::var_os("SILVERBARISTA_UPDATE").is_none() {
        return;
    }
    std::thread::sleep(Duration::from_secs(3));
    let _ = std::fs::remove_file(beside(&exe, "old")); // 지난번 업데이트가 남긴 것
    let mut checked: Option<Instant> = None;
    loop {
        let (on, quit) = {
            let s = shared.lock();
            (s.data().auto_update, s.quit)
        };
        if quit {
            return;
        }
        if on && checked.is_none_or(|t| t.elapsed() > EVERY) {
            checked = Some(Instant::now());
            match check(&exe, VERSION) {
                Ok(None) => {}
                Ok(Some(version)) => {
                    log!("    {version} 버전을 받음. 다시 시작하면 쓰인다");
                    shared.lock().updated = Some(version);
                    return;
                }
                Err(why) => log!("    업데이트 확인: {why}"),
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// 바꿔 둔 exe를 켠다. 이 프로그램이 끝나기를 새 프로그램이 기다린다.
pub fn restart() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).arg("--restarted").spawn();
    }
}
