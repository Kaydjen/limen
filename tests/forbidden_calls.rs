//! The app must stay an ordinary desktop program next to games with anti-cheat software:
//! none of these calls may appear in its source.

use std::path::Path;

const FORBIDDEN: [&str; 17] = [
    "SetWindowsHookEx",
    "SetWinEventHook",
    "OpenProcess",
    "ReadProcessMemory",
    "WriteProcessMemory",
    "CreateRemoteThread",
    "VirtualAllocEx",
    "SendInput",
    "keybd_event",
    "mouse_event",
    "RegisterRawInputDevices",
    "SetWindowDisplayAffinity",
    "WDA_EXCLUDEFROMCAPTURE",
    "EnumProcesses",
    "CreateToolhelp32Snapshot",
    "QueryFullProcessImageName",
    "GetKeyboardState",
];

fn search(dir: &Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            search(&path, found);
        } else {
            let text = std::fs::read_to_string(&path).unwrap();
            found.extend(FORBIDDEN.iter().filter(|f| text.contains(**f)).map(|f| format!("{f} in {}", path.display())));
        }
    }
}

#[test]
fn the_source_uses_no_call_that_anti_cheats_react_to() {
    let mut found = Vec::new();
    search(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
    assert!(found.is_empty(), "{found:?}");
}

/// The screen and the mouse buttons are read in one place each, behind the game check.
#[test]
fn guarded_calls_live_in_one_file_each() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/platform/windows");
    for (call, home) in [("BitBlt(", "screen.rs"), ("GetAsyncKeyState(", "pointer.rs")] {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let used = std::fs::read_to_string(&path).unwrap().contains(call);
            assert!(!used || path.ends_with(home), "{call} in {}", path.display());
        }
    }
}
