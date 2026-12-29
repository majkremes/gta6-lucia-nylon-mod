//! `LuciaNylon.log`: this run's lines, a few hundred at most.

use std::collections::VecDeque;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

use windows::Win32::System::SystemInformation::GetLocalTime;

const MOST: u32 = 400;

/// The last lines that tell of a fault, for the report.
const KEPT: usize = 16;
static FAULTS: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

static OUT: Mutex<Option<(File, u32)>> = Mutex::new(None);

/// Starts the log of this run; the last run's becomes `LuciaNylon.old.log`.
pub fn open(dir: &Path) {
    let path = dir.join("LuciaNylon.log");
    let _ = std::fs::rename(&path, dir.join("LuciaNylon.old.log"));
    *OUT.lock().unwrap_or_else(|e| e.into_inner()) = File::create(path).ok().map(|f| (f, 0));
}

/// Those lines, the oldest first.
pub fn faults() -> Vec<String> {
    FAULTS.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect()
}

fn keep(text: &str) {
    if ["WARN ", "ERROR ", "CONFLICT "].iter().any(|w| text.starts_with(w)) {
        let mut faults = FAULTS.lock().unwrap_or_else(|e| e.into_inner());
        if faults.len() == KEPT {
            faults.pop_front();
        }
        faults.push_back(text.into());
    }
}

pub fn line(text: std::fmt::Arguments) {
    let text = text.to_string();
    keep(&text);
    // SAFETY: no arguments, returns a value.
    let t = unsafe { GetLocalTime() };
    let mut out = OUT.lock().unwrap_or_else(|e| e.into_inner());
    let Some((file, lines)) = out.as_mut() else { return };
    if *lines >= MOST {
        return;
    }
    *lines += 1;
    let last = if *lines == MOST { "\n(no more lines in this run)" } else { "" };
    // (One write a line: whole lines only, also after a kill.)
    let text = format!("{:02}:{:02}:{:02}.{:03} {text}{last}\n", t.wHour, t.wMinute, t.wSecond, t.wMilliseconds);
    let _ = file.write_all(text.as_bytes());
}

#[macro_export]
macro_rules! say {
    ($($t:tt)*) => { $crate::log::line(format_args!($($t)*)) };
}
