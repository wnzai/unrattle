//! CLI-only cancellation. Signal handlers only touch a lock-free atomic.
//! Writers return normally so all threads join before StageDirGuard cleans up.
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

static CANCELLED: AtomicBool = AtomicBool::new(false);
static OUTPUT: OnceLock<PathBuf> = OnceLock::new();
static PUBLISHED: AtomicBool = AtomicBool::new(false);

pub fn install(out: &Path) -> io::Result<()> {
    OUTPUT.get_or_init(|| out.to_owned());
    platform::install()
}

pub fn check() -> io::Result<()> {
    if CANCELLED.load(Ordering::Relaxed) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    Ok(())
}

pub fn cancelled_output() -> Option<&'static Path> {
    if check().is_err() && !PUBLISHED.load(Ordering::Relaxed) {
        return OUTPUT.get().map(PathBuf::as_path);
    }
    None
}

// The final rename is the commit point. Nested batch stages don't count.
// Restore normal Ctrl-C handling before running any generated program.
pub fn published(target: &Path) {
    if OUTPUT.get().is_some_and(|out| out == target) {
        PUBLISHED.store(true, Ordering::Relaxed);
        platform::restore();
    }
}

pub use platform::definitely_dead;

#[cfg(unix)]
mod platform {
    use super::*;

    const SIGINT: i32 = 2;
    const SIGTERM: i32 = 15;
    const ESRCH: i32 = 3;

    unsafe extern "C" {
        fn _exit(status: i32) -> !;
        fn signal(sig: i32, handler: usize) -> usize;
        fn kill(pid: i32, sig: i32) -> i32;
    }

    extern "C" fn cancel(_: i32) {
        if CANCELLED.swap(true, Ordering::Relaxed) {
            // SAFETY: _exit is async-signal-safe. A second signal explicitly
            // skips cleanup. Abandoned stages are recovered on the next run.
            unsafe { _exit(130) }
        }
    }

    pub fn install() -> io::Result<()> {
        for sig in [SIGINT, SIGTERM] {
            // SAFETY: static C handler with the POSIX signal ABI. SIG_ERR is -1.
            if unsafe { signal(sig, cancel as *const () as usize) } == usize::MAX {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }

    pub fn restore() {
        for sig in [SIGINT, SIGTERM] {
            // SAFETY: SIG_DFL is the null handler on supported Unix targets.
            unsafe { signal(sig, 0) };
        }
    }

    pub fn definitely_dead(pid: u32) -> bool {
        // SAFETY: signal zero probes a single positive PID without signalling it.
        pid <= i32::MAX as u32
            && unsafe { kill(pid as i32, 0) } == -1
            && io::Error::last_os_error().raw_os_error() == Some(ESRCH)
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn ExitProcess(code: u32) -> !;
        fn SetConsoleCtrlHandler(handler: extern "system" fn(u32) -> i32, add: i32) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn WaitForSingleObject(handle: *mut c_void, millis: u32) -> u32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    extern "system" fn cancel(event: u32) -> i32 {
        if event == 0 {
            // CTRL_C_EVENT
            if CANCELLED.swap(true, Ordering::Relaxed) {
                // SAFETY: force termination of this process on repeated Ctrl-C.
                unsafe { ExitProcess(130) }
            }
            return 1;
        }
        0
    }

    pub fn install() -> io::Result<()> {
        // SAFETY: static callback with the console control handler ABI.
        if unsafe { SetConsoleCtrlHandler(cancel, 1) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub fn restore() {
        // SAFETY: unregister the same static callback.
        unsafe { SetConsoleCtrlHandler(cancel, 0) };
    }

    pub fn definitely_dead(pid: u32) -> bool {
        const SYNCHRONIZE: u32 = 0x0010_0000;
        const WAIT_OBJECT_0: u32 = 0;
        // SAFETY: request only synchronization rights. An absent PID yields
        // ERROR_INVALID_PARAMETER. Access denied remains inconclusive.
        let handle = unsafe { OpenProcess(SYNCHRONIZE, 0, pid) };
        if handle.is_null() {
            return io::Error::last_os_error().raw_os_error() == Some(87);
        }
        // An exited process can still be opened while another handle exists.
        // SAFETY: this handle stays valid throughout the nonblocking wait.
        let result = unsafe { WaitForSingleObject(handle, 0) };
        unsafe { CloseHandle(handle) };
        result == WAIT_OBJECT_0
    }
}

#[cfg(not(any(unix, windows)))]
mod platform {
    pub fn install() -> std::io::Result<()> {
        Ok(())
    }
    pub fn restore() {}
    pub fn definitely_dead(_: u32) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn distinguishes_live_and_reaped_pids() {
        assert!(!definitely_dead(std::process::id()));
        let mut child = Command::new(std::env::current_exe().unwrap())
            .arg("--list")
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id();
        assert!(child.wait().unwrap().success());
        assert!(definitely_dead(pid));
        drop(child);
        assert!(definitely_dead(pid));
    }

    #[cfg(unix)]
    #[test]
    fn second_signal_forces_exit_without_polling() {
        const CHILD: &str = "UNRATTLE_TEST_SECOND_SIGNAL";
        if std::env::var_os(CHILD).is_some() {
            unsafe extern "C" {
                fn raise(sig: i32) -> i32;
            }
            install(Path::new("out")).unwrap();
            // SAFETY: synchronous signals on this isolated test process.
            unsafe { raise(2) };
            assert!(check().is_err());
            unsafe { raise(15) };
            return;
        }
        let start = std::time::Instant::now();
        let result = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "interrupt::tests::second_signal_forces_exit_without_polling",
            ])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(130));
        assert!(start.elapsed() < std::time::Duration::from_secs(2));
    }
}
