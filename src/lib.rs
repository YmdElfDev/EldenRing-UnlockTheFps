#![deny(unsafe_op_in_unsafe_fn)]
// The crate name controls the requested `UnlockTheFps.dll` filename, and Windows requires the
// mixed-case `DllMain` entry-point spelling.
#![allow(non_snake_case)]

mod config;
mod dxgi;
mod logger;
mod patch;
mod windows;

use std::{
    ffi::c_void,
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    sync::atomic::{AtomicPtr, AtomicU8, Ordering},
    time::Instant,
};

use config::Config;
use logger::Logger;
use windows::Module;

const DLL_PROCESS_ATTACH: u32 = 1;
const PATCH_ATTEMPTS: u32 = 30;
const PATCH_RETRY_DELAY_MS: u32 = 500;
const INITIALIZER_WAIT_TIMEOUT_MS: u32 = PATCH_ATTEMPTS * PATCH_RETRY_DELAY_MS + 5_000;

// 0 = not started, 1 = running, 2 = succeeded, 3 = failed.
static INIT_STATE: AtomicU8 = AtomicU8::new(0);
static DLL_MODULE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

#[unsafe(no_mangle)]
/// Windows loader entry point.
///
/// # Safety
///
/// This function is called only by the Windows loader with the standard `DllMain` arguments.
pub unsafe extern "system" fn DllMain(module: Module, reason: u32, _reserved: *mut c_void) -> i32 {
    if reason == DLL_PROCESS_ATTACH {
        DLL_MODULE.store(module, Ordering::Release);
        unsafe { windows::disable_thread_notifications(module) };
        start_initialization();
    }

    1
}

/// ModEngine3 initializer used by the exclusive-fullscreen integration.
///
/// `DllMain` starts the background worker for compatibility with the simple native
/// configuration. When ModEngine3 names this export explicitly, waiting here guarantees that
/// `before_game_main` does not return until the frame-rate and refresh-rate patches are applied.
#[unsafe(no_mangle)]
pub extern "C" fn unlock_the_fps_init() -> bool {
    start_initialization();
    wait_for_initialization()
}

fn wait_for_initialization() -> bool {
    let started = Instant::now();

    loop {
        match INIT_STATE.load(Ordering::Acquire) {
            2 => return true,
            3 => return false,
            _ if started.elapsed().as_millis() >= u128::from(INITIALIZER_WAIT_TIMEOUT_MS) => {
                return false;
            }
            _ => windows::sleep(1),
        }
    }
}

fn start_initialization() {
    if INIT_STATE
        .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }

    if !unsafe { windows::spawn_thread(initialization_thread) } {
        INIT_STATE.store(3, Ordering::Release);
    }
}

unsafe extern "system" fn initialization_thread(_parameter: *mut c_void) -> u32 {
    let succeeded = catch_unwind(AssertUnwindSafe(initialize))
        .ok()
        .and_then(Result::ok)
        .is_some();
    INIT_STATE.store(if succeeded { 2 } else { 3 }, Ordering::Release);
    0
}

fn initialize() -> Result<(), String> {
    let module = DLL_MODULE.load(Ordering::Acquire);
    if module.is_null() {
        return Err("DLL module handle is unavailable".to_owned());
    }

    let dll_path = unsafe { windows::module_path(module) }?;
    let ini_path = dll_path.with_extension("ini");
    let log_path = dll_path.with_extension("log");
    let logger = Logger::new(&log_path);
    logger.line(format!(
        "UnlockTheFps {} starting from {}",
        env!("CARGO_PKG_VERSION"),
        dll_path.display()
    ));

    let exe_path = unsafe { windows::module_path(std::ptr::null_mut()) }?;
    if !is_elden_ring(&exe_path) {
        let message = format!(
            "refusing to patch unexpected executable: {}",
            exe_path.display()
        );
        logger.line(&message);
        return Err(message);
    }

    let (config, created) = match Config::load_or_create(&ini_path) {
        Ok(result) => result,
        Err(error) => {
            logger.line(format!("configuration error: {error}"));
            return Err(error);
        }
    };
    if created {
        logger.line(format!(
            "created default configuration at {}",
            ini_path.display()
        ));
    }
    logger.line(format!(
        "configuration: target_framerate={}, unlock_refresh_rate={}, fullscreen_vsync={}, fullscreen_refresh_rate={}",
        config.target_framerate,
        config.unlock_refresh_rate,
        config.fullscreen_vsync,
        config.fullscreen_refresh_rate
    ));

    for attempt in 1..=PATCH_ATTEMPTS {
        match unsafe { patch::apply(config.target_framerate, config.unlock_refresh_rate) } {
            Ok(result) => {
                logger.line(format!(
                    "frame lock patched at eldenring.exe+0x{:X}; previous limit approximately {:.2} FPS; new limit {} FPS",
                    result.frame_rva, result.previous_framerate, config.target_framerate
                ));
                match (config.unlock_refresh_rate, result.refresh_rva) {
                    (true, Some(rva)) => logger.line(format!(
                        "fullscreen 60 Hz constant patched at eldenring.exe+0x{rva:X}"
                    )),
                    (true, None) => logger.line(
                        "warning: fullscreen 60 Hz pattern was not found; frame-rate patch remains active",
                    ),
                    (false, _) => logger.line("fullscreen 60 Hz patch disabled by configuration"),
                }
                let refresh_rate = if config.fullscreen_refresh_rate == 0 {
                    config.target_framerate
                } else {
                    config.fullscreen_refresh_rate
                };
                match unsafe {
                    dxgi::install(
                        &logger,
                        dxgi::Settings {
                            fullscreen_vsync: config.fullscreen_vsync,
                            refresh_rate,
                        },
                    )
                } {
                    Ok(count) => logger.line(format!(
                        "DXGI factory hooks installed through {count} import(s); waiting for the game's swap chain"
                    )),
                    Err(error) => {
                        logger.line(format!("cannot install DXGI hooks: {error}"));
                        return Err(error);
                    }
                }
                logger.line("initialization completed successfully");
                return Ok(());
            }
            Err(error) if error.retryable() && attempt < PATCH_ATTEMPTS => {
                if attempt == 1 || attempt % 10 == 0 {
                    logger.line(format!(
                        "patch target is not ready ({error}); retry {attempt}/{PATCH_ATTEMPTS}"
                    ));
                }
                windows::sleep(PATCH_RETRY_DELAY_MS);
            }
            Err(error) => {
                let message = format!("cannot apply patch: {error}");
                logger.line(&message);
                return Err(message);
            }
        }
    }

    Err("patch attempts exhausted".to_owned())
}

fn is_elden_ring(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case("eldenring.exe"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_target_executable_name_case_insensitively() {
        assert!(is_elden_ring(Path::new(r"C:\Game\ELDENRING.EXE")));
        assert!(!is_elden_ring(Path::new(
            r"C:\Game\start_protected_game.exe"
        )));
    }
}
