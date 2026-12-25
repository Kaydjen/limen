//! Single instance, autostart, the state folder, clocks, keep-awake and font files.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::{SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM};
use windows_sys::Win32::Globalization::{GetLocaleInfoEx, LOCALE_SSHORTTIME};
use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::System::WindowsProgramming::QueryInterruptTime;
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, PostMessageW};

use super::input::second_instance_msg;
use super::util::{NAME, from_wide, wide};

const MUTEX_NAME: &str = "Local\\limen-single-instance";
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "limen";
const DWM_KEY: &str = "Software\\Microsoft\\Windows\\DWM";
const ACCENT_VALUE: &str = "AccentColor";

/// Per-monitor DPI awareness (v2), set by call instead of a manifest. Call before any window.
pub fn set_dpi_aware() {
    // SAFETY: a plain call.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// Holds the named mutex for as long as it lives.
pub struct SingleInstance(HANDLE);

impl SingleInstance {
    /// `Some` for the first copy. For a second copy it posts the call to the first one's
    /// window and returns `None`: the caller exits.
    pub fn acquire() -> Option<SingleInstance> {
        // SAFETY: a named mutex; the handle is closed here or in `drop`.
        let (h, err) = unsafe {
            let h = CreateMutexW(null(), 0, wide(MUTEX_NAME).as_ptr());
            (h, GetLastError())
        };
        if h.is_null() {
            return None;
        }
        if err == ERROR_ALREADY_EXISTS {
            // SAFETY: the handle is ours and not used again.
            unsafe { CloseHandle(h) };
            call_first();
            return None;
        }
        Some(SingleInstance(h))
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        // SAFETY: the handle is ours and closed once.
        unsafe { CloseHandle(self.0) };
    }
}

unsafe extern "system" fn post_to_ours(hwnd: HWND, msg: LPARAM) -> i32 {
    let mut buf = [0u16; 16];
    // SAFETY: buffer and length match.
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if from_wide(&buf[..n.max(0) as usize]) == NAME {
        // SAFETY: a plain post to a window that was just listed.
        unsafe { PostMessageW(hwnd, msg as u32, 0, 0) };
    }
    1
}

fn call_first() {
    // SAFETY: the callback runs inside this call.
    unsafe { EnumWindows(Some(post_to_ours), second_instance_msg() as LPARAM) };
}

/// Quotes a path for the Run key.
fn quoted(path: &Path) -> String {
    format!("\"{}\"", path.display())
}

fn run_key(access: u32) -> Option<HKEY> {
    let mut key: HKEY = null_mut();
    // SAFETY: the key is closed by the callers through `with_run_key`.
    let r = unsafe { RegCreateKeyExW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), 0, null(), 0, access, null(), &mut key, null_mut()) };
    (r == 0).then_some(key)
}

/// The command stored in the Run key, if any.
pub fn autostart_get() -> Option<String> {
    let key = run_key(KEY_READ)?;
    let mut buf = [0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    // SAFETY: the buffer and its byte length match; the key is closed after the read.
    let r = unsafe {
        let r = RegQueryValueExW(key, wide(RUN_VALUE).as_ptr(), null(), null_mut(), buf.as_mut_ptr().cast(), &mut len);
        RegCloseKey(key);
        r
    };
    (r == 0).then(|| from_wide(&buf[..len as usize / 2]))
}

/// Autostart is on when the stored command is this very executable.
pub fn autostart_enabled() -> bool {
    let me = std::env::current_exe().ok().map(|p| quoted(&p));
    autostart_get().is_some() && autostart_get() == me
}

pub fn autostart_set() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let Some(key) = run_key(KEY_WRITE) else { return false };
    let value = wide(&quoted(&exe));
    // SAFETY: the byte length covers the NUL-terminated string; the key is closed after.
    unsafe {
        let r = RegSetValueExW(key, wide(RUN_VALUE).as_ptr(), 0, REG_SZ, value.as_ptr().cast(), (value.len() * 2) as u32);
        RegCloseKey(key);
        r == 0
    }
}

pub fn autostart_remove() -> bool {
    let Some(key) = run_key(KEY_WRITE) else { return false };
    // SAFETY: a plain call; the key is closed after.
    unsafe {
        let r = RegDeleteValueW(key, wide(RUN_VALUE).as_ptr());
        RegCloseKey(key);
        r == 0 || r == 2
    }
}

/// The accent colour that Windows is set to, where it can be read.
pub fn accent_colour() -> Option<[u8; 3]> {
    let mut value = 0u32;
    let mut len = 4u32;
    // SAFETY: the value is asked for as a DWORD only and the buffer is one.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(DWM_KEY).as_ptr(),
            wide(ACCENT_VALUE).as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut len,
        )
    };
    (r == 0).then(|| from_abgr(value))
}

/// The value is stored as `0xAABBGGRR`.
fn from_abgr(v: u32) -> [u8; 3] {
    let [r, g, b, _] = v.to_le_bytes();
    [r, g, b]
}

/// `%APPDATA%\limen`, created when missing.
pub fn state_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("APPDATA")?).join("limen");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// Writes through a temporary file, then replaces the target, so a crash leaves the old file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}

/// Milliseconds on a clock that counts the time the PC sleeps and does not follow the wall clock.
pub fn monotonic_ms() -> u64 {
    let mut t = 0u64;
    // SAFETY: a valid out parameter; the value is in 100 ns units.
    unsafe { QueryInterruptTime(&mut t) };
    t / 10_000
}

/// Milliseconds since 1970 (UTC).
pub fn wall_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Milliseconds since local midnight.
pub fn local_ms_of_day() -> u32 {
    // SAFETY: a plain query.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    ms_of_day(t.wHour, t.wMinute, t.wSecond, t.wMilliseconds)
}

fn ms_of_day(h: u16, m: u16, s: u16, ms: u16) -> u32 {
    ((u32::from(h) * 60 + u32::from(m)) * 60 + u32::from(s)) * 1000 + u32::from(ms)
}

/// Keeps the PC awake (not the display) while true. Applies to the calling thread.
pub fn keep_awake(on: bool) {
    let flags = if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS };
    // SAFETY: a plain call.
    unsafe { SetThreadExecutionState(flags) };
}

/// The bytes of a font file from the Windows fonts folder.
pub fn read_font(file: &str) -> Option<Vec<u8>> {
    let dir = PathBuf::from(std::env::var_os("WINDIR").or_else(|| std::env::var_os("SystemRoot"))?);
    std::fs::read(dir.join("Fonts").join(file)).ok()
}

/// True when a time pattern of the system shows hours from 1 to 12: it has an `h` outside quotes.
fn pattern_is_12h(pattern: &str) -> bool {
    pattern.split('\'').step_by(2).any(|plain| plain.contains('h'))
}

/// How the system shows clock times now: with 12 hours, or with 24 (also when it does not say).
pub fn clock_h12() -> bool {
    // LOCALE_NAME_USER_DEFAULT is a null name
    let mut buf = [0u16; 80];
    // SAFETY: the buffer and its length belong together.
    let n = unsafe { GetLocaleInfoEx(null(), LOCALE_SSHORTTIME, buf.as_mut_ptr(), buf.len() as i32) };
    // the length counts the closing zero
    let len = usize::try_from(n - 1).unwrap_or(0);
    pattern_is_12h(&String::from_utf16_lossy(&buf[..len]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_accent_colour_is_stored_blue_first() {
        assert_eq!(from_abgr(0xff33_2211), [0x11, 0x22, 0x33]);
    }

    #[test]
    fn run_value_is_quoted() {
        assert_eq!(quoted(Path::new("C:\\Program Files\\limen.exe")), "\"C:\\Program Files\\limen.exe\"");
    }

    #[test]
    fn local_time_of_day() {
        assert_eq!(ms_of_day(0, 0, 0, 0), 0);
        assert_eq!(ms_of_day(23, 59, 59, 999), 86_399_999);
    }

    #[test]
    fn atomic_write_replaces_the_file() {
        let p = std::env::temp_dir().join(format!("limen-test-{}.txt", std::process::id()));
        write_atomic(&p, b"one").unwrap();
        write_atomic(&p, b"two").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"two");
        assert!(!p.with_extension("tmp").exists());
        std::fs::remove_file(&p).unwrap();
    }

    #[test]
    fn a_small_h_outside_quotes_means_12_hours() {
        assert!(pattern_is_12h("h:mm tt"));
        assert!(pattern_is_12h("hh:mm tt"));
        assert!(!pattern_is_12h("HH:mm"));
        assert!(!pattern_is_12h("H:mm"));
        assert!(!pattern_is_12h("HH 'h' mm"), "a quoted h is a letter");
        assert!(!pattern_is_12h(""));
    }

    #[test]
    fn clocks_move_forward() {
        let a = monotonic_ms();
        assert!(a > 0);
        assert!(wall_ms() > 1_700_000_000_000);
    }
}
