//! Windows 11 virtual desktops.
//!
//! Smooth's tray host uses the `Shell_TrayWnd` class name so programs send it their
//! notification-area icons. Explorer's own Win+Ctrl+… virtual-desktop shortcuts do not
//! find the real taskbar while that window exists, so Smooth answers those few keys
//! itself and calls the same Shell virtual-desktop service Explorer uses.
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};

/// One COM call at a time: overlapping switch animations can upset Explorer.
static BUSY: AtomicBool = AtomicBool::new(false);

fn run(job: impl FnOnce() -> bool + Send + 'static) {
    if BUSY.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() {
        return;
    }
    // A plain thread, not util::thread: that helper initialises COM as multithreaded,
    // and the Shell's virtual-desktop service is happiest on a single-threaded apartment.
    let spawned = std::thread::Builder::new().name("desktop".into()).stack_size(512 * 1024).spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if com.is_ok() {
            // Let the thread end so COM uninitialises and drops winvd's cached
            // interface pointers in the right order.
            let _ = job();
        }
        BUSY.store(false, Ordering::Release);
    });
    if spawned.is_err() {
        BUSY.store(false, Ordering::Release);
    }
}

/// Switch to the virtual desktop `delta` places to the left (-1) or right (+1).
/// At either end there is nowhere to go, so the press does nothing.
pub fn switch(delta: i32) {
    run(move || match (winvd::get_desktop_count(), winvd::get_current_desktop()) {
        (Ok(count), Ok(current)) => match current.get_index() {
            Ok(index) => {
                let target = index as i32 + delta;
                if target >= 0 && target < count as i32 {
                    winvd::switch_desktop(target as u32).is_ok()
                } else {
                    false
                }
            }
            Err(_) => false,
        },
        _ => false,
    });
}

/// Create a new virtual desktop and go to it.
pub fn new_desktop() {
    run(|| match winvd::create_desktop() {
        Ok(desktop) => winvd::switch_desktop(desktop).is_ok(),
        Err(_) => false,
    });
}
