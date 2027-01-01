//! CLI-only cancellation. First signal requests cleanup. Repeated signals
//! stop registered downloads and force exit using signal-safe operations.
//! Writers return normally so all threads join before StageDirGuard cleans up.
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

static CANCELLED: AtomicBool = AtomicBool::new(false);
static OUTPUT: OnceLock<PathBuf> = OnceLock::new();
static PUBLISHED: AtomicBool = AtomicBool::new(false);

// Never signal a PID after wait has made it available for reuse, or exit
// between spawn and registration. The high bit freezes the registry. If a
// signal interrupts an update, its last writer performs the forced exit.
const FORCING: usize = 1 << (usize::BITS - 1);
static UPDATES: AtomicUsize = AtomicUsize::new(0);
static CURLS: [AtomicUsize; crate::github::TREE_CONCURRENCY] =
    [const { AtomicUsize::new(0) }; crate::github::TREE_CONCURRENCY];

pub fn updating<T>(f: impl FnOnce() -> T) -> T {
    let mut n = UPDATES.load(Ordering::SeqCst);
    loop {
        if n & FORCING != 0 {
            // The registry is frozen and another thread is exiting the process.
            std::thread::park();
            continue;
        }
        match UPDATES.compare_exchange_weak(n, n + 1, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => break,
            Err(actual) => n = actual,
        }
    }
    let result = f();
    if UPDATES.fetch_sub(1, Ordering::SeqCst) == FORCING + 1 {
        force_exit();
    }
    result
}

fn repeated_signal() {
    if UPDATES.fetch_or(FORCING, Ordering::SeqCst) == 0 {
        force_exit();
    }
}

fn force_exit() -> ! {
    for slot in &CURLS {
        let id = slot.load(Ordering::Relaxed);
        if id != 0 {
            platform::stop(id);
        }
    }
    #[cfg(unix)]
    for path in &DOWNLOADS {
        let ptr = path.load(Ordering::Acquire);
        if !ptr.is_null() {
            platform::unlink_download(ptr);
        }
    }
    platform::exit()
}

#[cfg(unix)]
static DOWNLOADS: [std::sync::atomic::AtomicPtr<std::ffi::c_char>; 2] =
    [const { std::sync::atomic::AtomicPtr::new(std::ptr::null_mut()) }; 2];

#[cfg(unix)]
pub struct DownloadPath(usize, std::ffi::CString);

#[cfg(unix)]
impl DownloadPath {
    pub fn new(index: usize, path: &Path) -> io::Result<Self> {
        use std::os::unix::ffi::OsStrExt;
        let name = std::ffi::CString::new(path.as_os_str().as_bytes())?;
        DOWNLOADS[index].store(name.as_ptr().cast_mut(), Ordering::Release);
        Ok(Self(index, name))
    }
}

#[cfg(unix)]
impl Drop for DownloadPath {
    fn drop(&mut self) {
        updating(|| {
            let _ = DOWNLOADS[self.0].compare_exchange(
                self.1.as_ptr().cast_mut(),
                std::ptr::null_mut(),
                Ordering::Relaxed,
                Ordering::Relaxed,
            );
        });
    }
}

// Called inside updating(), with the process still owned by Child.
pub fn register(child: &std::process::Child) -> Option<&'static AtomicUsize> {
    // Only convert installs handlers. Independent update probes and tests
    // have no process-wide transfer limit and need no signal registration.
    if OUTPUT.get().is_none() {
        static UNTRACKED: AtomicUsize = AtomicUsize::new(0);
        return Some(&UNTRACKED);
    }
    #[cfg(windows)]
    let id = std::os::windows::io::AsRawHandle::as_raw_handle(child) as usize;
    #[cfg(not(windows))]
    let id = child.id() as usize;
    CURLS.iter().find(|slot| {
        slot.compare_exchange(0, id, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
    })
}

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
        fn unlink(path: *const std::ffi::c_char) -> i32;
        fn _exit(status: i32) -> !;
        fn signal(sig: i32, handler: usize) -> usize;
        fn kill(pid: i32, sig: i32) -> i32;
    }

    extern "C" fn cancel(_: i32) {
        if CANCELLED.swap(true, Ordering::Relaxed) {
            repeated_signal();
        }
    }

    pub fn unlink_download(path: *const std::ffi::c_char) {
        // SAFETY: registered CString lives until the registry is unfrozen.
        // unlink is async-signal-safe and never follows the final symlink.
        unsafe { unlink(path) };
    }

    pub fn stop(pid: usize) {
        // SAFETY: only registered, unreaped curl PIDs. kill is signal-safe.
        unsafe { kill(pid as i32, 9) };
    }

    pub fn exit() -> ! {
        // SAFETY: _exit is async-signal-safe.
        unsafe { _exit(130) }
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
        fn TerminateProcess(handle: *mut c_void, code: u32) -> i32;
        fn ExitProcess(code: u32) -> !;
        fn SetConsoleCtrlHandler(handler: extern "system" fn(u32) -> i32, add: i32) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn WaitForSingleObject(handle: *mut c_void, millis: u32) -> u32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    pub(super) extern "system" fn cancel(event: u32) -> i32 {
        if event == 0 {
            // CTRL_C_EVENT
            if CANCELLED.swap(true, Ordering::Relaxed) {
                repeated_signal();
            }
            return 1;
        }
        0
    }

    pub fn stop(handle: usize) {
        // SAFETY: Child owns this registered process handle until deregistration.
        unsafe { TerminateProcess(handle as *mut c_void, 130) };
    }

    pub fn exit() -> ! {
        // SAFETY: force termination of this process on repeated Ctrl-C.
        unsafe { ExitProcess(130) }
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
    pub fn stop(_: usize) {}
    pub fn exit() -> ! {
        std::process::exit(130)
    }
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

    #[cfg(any(unix, windows))]
    #[test]
    fn second_signal_forces_exit_without_polling() {
        const CHILD: &str = "UNRATTLE_TEST_SECOND_SIGNAL";
        if std::env::var_os(CHILD).is_some() {
            let dir = crate::TempDirGuard::new("unrattle-signal").unwrap();
            let out = dir.0.join("out");
            install(&out).unwrap();
            let stage = crate::StageDirGuard::new(&out).unwrap();
            let partial = stage.path().to_owned();
            std::fs::write(partial.join("partial"), "partial").unwrap();
            #[cfg(unix)]
            unsafe extern "C" {
                fn raise(sig: i32) -> i32;
            }
            #[cfg(unix)]
            // SAFETY: synchronous signals on this isolated test process.
            unsafe {
                raise(2)
            };
            #[cfg(windows)]
            assert_eq!(platform::cancel(0), 1);
            assert!(check().is_err());
            drop(stage);
            assert!(!partial.exists() && !out.exists());
            drop(dir);
            #[cfg(unix)]
            unsafe {
                raise(15)
            };
            #[cfg(windows)]
            platform::cancel(0);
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
