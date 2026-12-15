//! The step-text mirror and the crash handlers.
//!
//! This mirrors the C bridge (`app-android/jni/bridge.cpp`):
//! plain static byte buffers for the step file path and the
//! current step text, written with plain unsynchronized writes,
//! so the crash handler can read them from inside a signal
//! handler exactly like the C code read its `g_step` /
//! `g_step_path` globals. The step file itself is written
//! through pa-diagnostics; the CRASH note the handler leaves is
//! "CRASH signal {sig} during: {step}", the bridge's format.

use std::sync::Once;

use pa_diagnostics::write_step_file;

// ----------------------------------------------------------------
// Step-text mirror. This mirrors the C bridge: static byte
// buffers, plain writes, no locking, so the crash handler below
// can read them safely from signal context.
// ----------------------------------------------------------------

/// Length of the step text buffer, matching the C bridge's
/// `g_step[160]`.
const STEP_TEXT_LEN: usize = 160;
/// Length of the step path buffer, matching the C bridge's
/// `g_step_path[512]`.
const STEP_PATH_LEN: usize = 512;

/// The bridge's initial step text, "bridge not started", laid
/// into a zero-padded buffer at compile time.
const fn initial_step_text() -> [u8; STEP_TEXT_LEN] {
    let mut buf = [0u8; STEP_TEXT_LEN];
    let text = b"bridge not started";
    let mut i = 0;
    while i < text.len() {
        buf[i] = text[i];
        i += 1;
    }
    buf
}

// Plain static buffers, written without synchronization, exactly
// like the C bridge's globals. The writers are the JNI calls on
// their calling threads; the reader is the crash handler.
static mut STEP_TEXT: [u8; STEP_TEXT_LEN] = initial_step_text();
static mut STEP_PATH: [u8; STEP_PATH_LEN] = [0u8; STEP_PATH_LEN];

/// Copy `text` into a zero-padded fixed buffer of `len` bytes,
/// truncating to fit with the last byte left as the NUL
/// terminator, mirroring the C bridge's
/// `snprintf(buf, sizeof(buf), "%s", text)`. Raw pointer writes
/// only, like the C code: no reference to the static buffers is
/// ever created, which is what keeps the crash handler's reads
/// sound.
///
/// # Safety
///
/// `buf` must point at a writable buffer of at least `len`
/// bytes that stays valid for the call.
unsafe fn copy_c_string(buf: *mut u8, len: usize, text: &str) {
    for i in 0..len {
        unsafe { *buf.add(i) = 0 };
    }
    let bytes = text.as_bytes();
    let n = bytes.len().min(len - 1);
    for (i, &b) in bytes[..n].iter().enumerate() {
        unsafe { *buf.add(i) = b };
    }
}

/// Point the step mirror at a new step file path, mirroring the
/// C bridge's `snprintf(g_step_path, ..., "%s", path)`.
pub fn set_step_path(path: &str) {
    // SAFETY: plain write to a static buffer, mirroring the C
    // bridge. Writers are JNI calls; the crash handler only reads.
    unsafe {
        copy_c_string((&raw mut STEP_PATH).cast::<u8>(), STEP_PATH_LEN, path);
    }
}

/// The current step path as text, or "" when none was set.
fn step_path_string() -> String {
    // SAFETY: plain read of a static buffer, mirroring the C
    // bridge. The buffer is always NUL padded by `copy_c_string`.
    let buf = unsafe { STEP_PATH };
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

/// Set the current step: update the mirror, then write the step
/// file through pa-diagnostics. This is the callback handed to
/// `Session::load` and `Session::generate`, and the JNI exports
/// call it directly for their own markers. Mirrors the C
/// bridge's `set_step`.
pub fn set_step(text: &str) {
    // SAFETY: plain write to a static buffer, mirroring the C
    // bridge (see `set_step_path`).
    unsafe {
        copy_c_string((&raw mut STEP_TEXT).cast::<u8>(), STEP_TEXT_LEN, text);
    }
    let path = step_path_string();
    if !path.is_empty() {
        write_step_file(std::path::Path::new(&path), text);
    }
}

/// Install the crash handlers once: SIGSEGV, SIGABRT, SIGBUS,
/// mirroring the C bridge's `nativeSetDiagPath` sigaction calls.
pub fn install_crash_handlers() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = crash_handler as *const () as usize;
        libc::sigemptyset(&mut sa.sa_mask);
        sa.sa_flags = 0;
        libc::sigaction(libc::SIGSEGV, &sa, std::ptr::null_mut());
        libc::sigaction(libc::SIGABRT, &sa, std::ptr::null_mut());
        libc::sigaction(libc::SIGBUS, &sa, std::ptr::null_mut());
    });
}

/// The crash handler, mirroring the C bridge's `crash_handler`:
/// write "CRASH signal {sig} during: {step}" to the step file
/// with raw open/write/close syscalls, then `_exit(128 + sig)`.
/// Only async-signal-safe calls happen here.
extern "C" fn crash_handler(sig: i32) {
    // SAFETY: signal context. Everything below is plain buffer
    // reads and raw syscalls, like the C original; no allocation,
    // no locks, no Rust runtime calls.
    unsafe {
        let mut buf = [0u8; 256];
        let mut n = 0usize;
        let mut push = |bytes: &[u8]| {
            for &b in bytes {
                if n < buf.len() {
                    buf[n] = b;
                    n += 1;
                }
            }
        };
        push(b"CRASH signal ");
        // Format the signal number by hand: no formatting
        // machinery is safe to call from a signal handler.
        let mut digits = [0u8; 12];
        let mut d = 0usize;
        let mut v = sig.unsigned_abs();
        if v == 0 {
            digits[d] = b'0';
            d += 1;
        }
        let mut rev = [0u8; 12];
        let mut r = 0usize;
        while v > 0 {
            rev[r] = b'0' + (v % 10) as u8;
            r += 1;
            v /= 10;
        }
        while r > 0 {
            r -= 1;
            digits[d] = rev[r];
            d += 1;
        }
        push(&digits[..d]);
        push(b" during: ");
        let step = STEP_TEXT;
        let end = step.iter().position(|&b| b == 0).unwrap_or(step.len());
        push(&step[..end]);

        let path = STEP_PATH;
        if path[0] != 0 {
            let fd = libc::open(
                path.as_ptr() as *const libc::c_char,
                libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC,
                0o644,
            );
            if fd >= 0 {
                let _ = libc::write(fd, buf.as_ptr() as *const libc::c_void, n);
                libc::close(fd);
            }
        }
        libc::_exit(128 + sig);
    }
}
