use std::{
    ffi::c_void,
    mem, ptr,
    sync::{
        OnceLock,
        atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering},
    },
};

use crate::{logger::Logger, windows};

type HResult = i32;
type CreateFactory = unsafe extern "system" fn(*const Guid, *mut *mut c_void) -> HResult;
type QueryInterface =
    unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> HResult;
type CreateSwapChain =
    unsafe extern "system" fn(*mut c_void, *mut c_void, *const c_void, *mut *mut c_void) -> HResult;
type CreateSwapChainForHwnd = unsafe extern "system" fn(
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *const c_void,
    *const c_void,
    *mut c_void,
    *mut *mut c_void,
) -> HResult;
type CreateSwapChainForCoreWindow = unsafe extern "system" fn(
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *const c_void,
    *mut c_void,
    *mut *mut c_void,
) -> HResult;
type CreateSwapChainForComposition = unsafe extern "system" fn(
    *mut c_void,
    *mut c_void,
    *const c_void,
    *mut c_void,
    *mut *mut c_void,
) -> HResult;
type Present = unsafe extern "system" fn(*mut c_void, u32, u32) -> HResult;
type GetFullscreenState =
    unsafe extern "system" fn(*mut c_void, *mut i32, *mut *mut c_void) -> HResult;
type SetFullscreenState = unsafe extern "system" fn(*mut c_void, i32, *mut c_void) -> HResult;
type GetSwapChainDesc = unsafe extern "system" fn(*mut c_void, *mut SwapChainDesc) -> HResult;
type ResizeTarget = unsafe extern "system" fn(*mut c_void, *const ModeDesc) -> HResult;
type GetContainingOutput = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HResult;
type GetDisplayModeList =
    unsafe extern "system" fn(*mut c_void, u32, u32, *mut u32, *mut ModeDesc) -> HResult;
type Release = unsafe extern "system" fn(*mut c_void) -> u32;

const S_OK_MINIMUM: HResult = 0;
const IMAGE_DIRECTORY_ENTRY_IMPORT: usize = 1;
const IMAGE_ORDINAL_FLAG64: u64 = 1 << 63;

const FACTORY_QUERY_INTERFACE_INDEX: usize = 0;
const FACTORY_CREATE_SWAP_CHAIN_INDEX: usize = 10;
const FACTORY_CREATE_SWAP_CHAIN_FOR_HWND_INDEX: usize = 15;
const FACTORY_CREATE_SWAP_CHAIN_FOR_CORE_WINDOW_INDEX: usize = 16;
const FACTORY_CREATE_SWAP_CHAIN_FOR_COMPOSITION_INDEX: usize = 24;

const SWAP_CHAIN_PRESENT_INDEX: usize = 8;
const SWAP_CHAIN_SET_FULLSCREEN_STATE_INDEX: usize = 10;
const SWAP_CHAIN_GET_FULLSCREEN_STATE_INDEX: usize = 11;
const SWAP_CHAIN_GET_DESC_INDEX: usize = 12;
const SWAP_CHAIN_RESIZE_TARGET_INDEX: usize = 14;
const SWAP_CHAIN_GET_CONTAINING_OUTPUT_INDEX: usize = 15;

const OUTPUT_RELEASE_INDEX: usize = 2;
const OUTPUT_GET_DISPLAY_MODE_LIST_INDEX: usize = 8;
const MAX_DISPLAY_MODE_COUNT: u32 = 16_384;

static LOGGER: OnceLock<Logger> = OnceLock::new();
static FACTORY_SEEN: AtomicBool = AtomicBool::new(false);
static SWAP_CHAIN_SEEN: AtomicBool = AtomicBool::new(false);
static PRESENT_SEEN: AtomicBool = AtomicBool::new(false);
static FULLSCREEN_PRESENT_SEEN: AtomicBool = AtomicBool::new(false);
static DISPLAY_MODE_SEEN: AtomicBool = AtomicBool::new(false);
static DISPLAY_MODE_ERROR_SEEN: AtomicBool = AtomicBool::new(false);
static FULLSCREEN_VSYNC: AtomicBool = AtomicBool::new(true);
static TARGET_REFRESH_RATE: AtomicU32 = AtomicU32::new(120);

static CREATE_FACTORY_ORIGINAL: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static CREATE_FACTORY1_ORIGINAL: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static FACTORY_QUERY_INTERFACE_ORIGINAL: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static CREATE_SWAP_CHAIN_ORIGINAL: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static CREATE_SWAP_CHAIN_FOR_HWND_ORIGINAL: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static CREATE_SWAP_CHAIN_FOR_CORE_WINDOW_ORIGINAL: AtomicPtr<c_void> =
    AtomicPtr::new(ptr::null_mut());
static CREATE_SWAP_CHAIN_FOR_COMPOSITION_ORIGINAL: AtomicPtr<c_void> =
    AtomicPtr::new(ptr::null_mut());
static PRESENT_ORIGINAL: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static SET_FULLSCREEN_STATE_ORIGINAL: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static RESIZE_TARGET_ORIGINAL: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

#[derive(Clone, Copy)]
pub struct Settings {
    pub fullscreen_vsync: bool,
    pub refresh_rate: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Rational {
    numerator: u32,
    denominator: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct ModeDesc {
    width: u32,
    height: u32,
    refresh_rate: Rational,
    format: u32,
    scanline_ordering: u32,
    scaling: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct SampleDesc {
    count: u32,
    quality: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct SwapChainDesc {
    buffer_desc: ModeDesc,
    sample_desc: SampleDesc,
    buffer_usage: u32,
    buffer_count: u32,
    output_window: *mut c_void,
    windowed: i32,
    swap_effect: u32,
    flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const IID_IDXGI_FACTORY2: Guid = guid(
    0x50c83a1c,
    0xe072,
    0x4c48,
    [0x87, 0xb0, 0x36, 0x30, 0xfa, 0x36, 0xa6, 0xd0],
);
const IID_IDXGI_FACTORY3: Guid = guid(
    0x25483823,
    0xcd46,
    0x4c7d,
    [0x86, 0xca, 0x47, 0xaa, 0x95, 0xb8, 0x37, 0xbd],
);
const IID_IDXGI_FACTORY4: Guid = guid(
    0x1bc6ea02,
    0xef36,
    0x464f,
    [0xbf, 0x0c, 0x21, 0xca, 0x39, 0xe5, 0x16, 0x8a],
);
const IID_IDXGI_FACTORY5: Guid = guid(
    0x7632e1f5,
    0xee65,
    0x4dca,
    [0x87, 0xfd, 0x84, 0xcd, 0x75, 0xf8, 0x83, 0x8d],
);
const IID_IDXGI_FACTORY6: Guid = guid(
    0xc1b6694f,
    0xff09,
    0x44a9,
    [0xb0, 0x3c, 0x77, 0x90, 0x0a, 0x0a, 0x1d, 0x17],
);
const IID_IDXGI_FACTORY7: Guid = guid(
    0xa4966eed,
    0x76db,
    0x44da,
    [0x84, 0xc1, 0xee, 0x9a, 0x7a, 0xfb, 0x20, 0xa8],
);

const fn guid(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Guid {
    Guid {
        data1,
        data2,
        data3,
        data4,
    }
}

pub unsafe fn install(logger: &Logger, settings: Settings) -> Result<usize, String> {
    let _ = LOGGER.set(logger.clone());
    FULLSCREEN_VSYNC.store(settings.fullscreen_vsync, Ordering::Release);
    TARGET_REFRESH_RATE.store(settings.refresh_rate, Ordering::Release);
    let image = unsafe { Image::main_module()? };
    let mut installed = 0usize;

    for import in unsafe { image.imports("dxgi.dll")? } {
        let (replacement, original) = match import.name.as_str() {
            "CreateDXGIFactory" => (
                create_dxgi_factory_hook as *const () as *mut c_void,
                &CREATE_FACTORY_ORIGINAL,
            ),
            "CreateDXGIFactory1" => (
                create_dxgi_factory1_hook as *const () as *mut c_void,
                &CREATE_FACTORY1_ORIGINAL,
            ),
            _ => continue,
        };

        original.store(import.current, Ordering::Release);
        unsafe { windows::write_pointer(import.slot, replacement) }?;
        installed += 1;
    }

    if installed == 0 {
        Err("eldenring.exe imports neither CreateDXGIFactory nor CreateDXGIFactory1".to_owned())
    } else {
        Ok(installed)
    }
}

unsafe extern "system" fn create_dxgi_factory_hook(
    riid: *const Guid,
    factory: *mut *mut c_void,
) -> HResult {
    unsafe { create_factory_common(&CREATE_FACTORY_ORIGINAL, riid, factory) }
}

unsafe extern "system" fn create_dxgi_factory1_hook(
    riid: *const Guid,
    factory: *mut *mut c_void,
) -> HResult {
    unsafe { create_factory_common(&CREATE_FACTORY1_ORIGINAL, riid, factory) }
}

unsafe fn create_factory_common(
    original: &AtomicPtr<c_void>,
    riid: *const Guid,
    factory: *mut *mut c_void,
) -> HResult {
    let Some(function) = (unsafe { load_function::<CreateFactory>(original) }) else {
        return -1;
    };
    let result = unsafe { function(riid, factory) };
    if result >= S_OK_MINIMUM && !factory.is_null() {
        let object = unsafe { *factory };
        if !object.is_null() {
            let extended = !riid.is_null() && is_extended_factory(unsafe { &*riid });
            match unsafe { patch_factory(object, extended) } {
                Ok(()) => log_once(
                    &FACTORY_SEEN,
                    if extended {
                        "captured and hooked an IDXGIFactory2+ object"
                    } else {
                        "captured and hooked an IDXGIFactory/IDXGIFactory1 object"
                    },
                ),
                Err(error) => log(format!("cannot hook the DXGI factory: {error}")),
            }
        }
    }
    result
}

unsafe extern "system" fn factory_query_interface_hook(
    this: *mut c_void,
    riid: *const Guid,
    object: *mut *mut c_void,
) -> HResult {
    let Some(function) =
        (unsafe { load_function::<QueryInterface>(&FACTORY_QUERY_INTERFACE_ORIGINAL) })
    else {
        return -1;
    };
    let result = unsafe { function(this, riid, object) };
    if result >= S_OK_MINIMUM && !riid.is_null() && !object.is_null() {
        let object = unsafe { *object };
        if !object.is_null()
            && is_extended_factory(unsafe { &*riid })
            && let Err(error) = unsafe { patch_factory(object, true) }
        {
            log(format!(
                "cannot hook the queried IDXGIFactory2+ interface: {error}"
            ));
        }
    }
    result
}

unsafe fn patch_factory(factory: *mut c_void, extended: bool) -> Result<(), String> {
    let vtable = unsafe { object_vtable(factory)? };
    unsafe {
        patch_vtable_slot(
            vtable,
            FACTORY_QUERY_INTERFACE_INDEX,
            factory_query_interface_hook as *const () as *mut c_void,
            &FACTORY_QUERY_INTERFACE_ORIGINAL,
            "IDXGIFactory::QueryInterface",
        )?;
        patch_vtable_slot(
            vtable,
            FACTORY_CREATE_SWAP_CHAIN_INDEX,
            create_swap_chain_hook as *const () as *mut c_void,
            &CREATE_SWAP_CHAIN_ORIGINAL,
            "IDXGIFactory::CreateSwapChain",
        )?;
    }

    if extended {
        unsafe {
            patch_vtable_slot(
                vtable,
                FACTORY_CREATE_SWAP_CHAIN_FOR_HWND_INDEX,
                create_swap_chain_for_hwnd_hook as *const () as *mut c_void,
                &CREATE_SWAP_CHAIN_FOR_HWND_ORIGINAL,
                "IDXGIFactory2::CreateSwapChainForHwnd",
            )?;
            patch_vtable_slot(
                vtable,
                FACTORY_CREATE_SWAP_CHAIN_FOR_CORE_WINDOW_INDEX,
                create_swap_chain_for_core_window_hook as *const () as *mut c_void,
                &CREATE_SWAP_CHAIN_FOR_CORE_WINDOW_ORIGINAL,
                "IDXGIFactory2::CreateSwapChainForCoreWindow",
            )?;
            patch_vtable_slot(
                vtable,
                FACTORY_CREATE_SWAP_CHAIN_FOR_COMPOSITION_INDEX,
                create_swap_chain_for_composition_hook as *const () as *mut c_void,
                &CREATE_SWAP_CHAIN_FOR_COMPOSITION_ORIGINAL,
                "IDXGIFactory2::CreateSwapChainForComposition",
            )?;
        }
    }

    Ok(())
}

unsafe extern "system" fn create_swap_chain_hook(
    this: *mut c_void,
    device: *mut c_void,
    description: *const c_void,
    swap_chain: *mut *mut c_void,
) -> HResult {
    let Some(function) = (unsafe { load_function::<CreateSwapChain>(&CREATE_SWAP_CHAIN_ORIGINAL) })
    else {
        return -1;
    };
    let result = unsafe { function(this, device, description, swap_chain) };
    unsafe { capture_swap_chain(result, swap_chain) };
    result
}

unsafe extern "system" fn create_swap_chain_for_hwnd_hook(
    this: *mut c_void,
    device: *mut c_void,
    window: *mut c_void,
    description: *const c_void,
    fullscreen_description: *const c_void,
    restrict_to_output: *mut c_void,
    swap_chain: *mut *mut c_void,
) -> HResult {
    let Some(function) =
        (unsafe { load_function::<CreateSwapChainForHwnd>(&CREATE_SWAP_CHAIN_FOR_HWND_ORIGINAL) })
    else {
        return -1;
    };
    let result = unsafe {
        function(
            this,
            device,
            window,
            description,
            fullscreen_description,
            restrict_to_output,
            swap_chain,
        )
    };
    unsafe { capture_swap_chain(result, swap_chain) };
    result
}

unsafe extern "system" fn create_swap_chain_for_core_window_hook(
    this: *mut c_void,
    device: *mut c_void,
    window: *mut c_void,
    description: *const c_void,
    restrict_to_output: *mut c_void,
    swap_chain: *mut *mut c_void,
) -> HResult {
    let Some(function) = (unsafe {
        load_function::<CreateSwapChainForCoreWindow>(&CREATE_SWAP_CHAIN_FOR_CORE_WINDOW_ORIGINAL)
    }) else {
        return -1;
    };
    let result = unsafe {
        function(
            this,
            device,
            window,
            description,
            restrict_to_output,
            swap_chain,
        )
    };
    unsafe { capture_swap_chain(result, swap_chain) };
    result
}

unsafe extern "system" fn create_swap_chain_for_composition_hook(
    this: *mut c_void,
    device: *mut c_void,
    description: *const c_void,
    restrict_to_output: *mut c_void,
    swap_chain: *mut *mut c_void,
) -> HResult {
    let Some(function) = (unsafe {
        load_function::<CreateSwapChainForComposition>(&CREATE_SWAP_CHAIN_FOR_COMPOSITION_ORIGINAL)
    }) else {
        return -1;
    };
    let result = unsafe { function(this, device, description, restrict_to_output, swap_chain) };
    unsafe { capture_swap_chain(result, swap_chain) };
    result
}

unsafe fn capture_swap_chain(result: HResult, output: *mut *mut c_void) {
    if result < S_OK_MINIMUM || output.is_null() {
        return;
    }
    let swap_chain = unsafe { *output };
    if swap_chain.is_null() {
        return;
    }
    match unsafe { patch_swap_chain(swap_chain) } {
        Ok(()) => log_once(
            &SWAP_CHAIN_SEEN,
            "captured the game swap chain; fullscreen refresh-rate and VSync hooks are active",
        ),
        Err(error) => log(format!("cannot patch the game swap chain: {error}")),
    }
}

unsafe fn patch_swap_chain(swap_chain: *mut c_void) -> Result<(), String> {
    let vtable = unsafe { object_vtable(swap_chain)? };
    unsafe {
        patch_vtable_slot(
            vtable,
            SWAP_CHAIN_PRESENT_INDEX,
            present_hook as *const () as *mut c_void,
            &PRESENT_ORIGINAL,
            "IDXGISwapChain::Present",
        )?;
        patch_vtable_slot(
            vtable,
            SWAP_CHAIN_SET_FULLSCREEN_STATE_INDEX,
            set_fullscreen_state_hook as *const () as *mut c_void,
            &SET_FULLSCREEN_STATE_ORIGINAL,
            "IDXGISwapChain::SetFullscreenState",
        )?;
        patch_vtable_slot(
            vtable,
            SWAP_CHAIN_RESIZE_TARGET_INDEX,
            resize_target_hook as *const () as *mut c_void,
            &RESIZE_TARGET_ORIGINAL,
            "IDXGISwapChain::ResizeTarget",
        )?;
    }
    Ok(())
}

unsafe extern "system" fn present_hook(
    this: *mut c_void,
    sync_interval: u32,
    flags: u32,
) -> HResult {
    let Some(function) = (unsafe { load_function::<Present>(&PRESENT_ORIGINAL) }) else {
        return -1;
    };
    let fullscreen = unsafe { is_fullscreen(this) };
    let effective_interval = if fullscreen {
        u32::from(FULLSCREEN_VSYNC.load(Ordering::Acquire))
    } else {
        sync_interval
    };
    log_first_present(sync_interval, effective_interval, fullscreen);
    unsafe { function(this, effective_interval, flags) }
}

unsafe extern "system" fn set_fullscreen_state_hook(
    this: *mut c_void,
    fullscreen: i32,
    target: *mut c_void,
) -> HResult {
    let Some(function) =
        (unsafe { load_function::<SetFullscreenState>(&SET_FULLSCREEN_STATE_ORIGINAL) })
    else {
        return -1;
    };
    let result = unsafe { function(this, fullscreen, target) };
    if result >= S_OK_MINIMUM
        && fullscreen != 0
        && let Err(error) = unsafe { apply_preferred_display_mode(this) }
    {
        log_display_mode_error_once(format!(
            "cannot apply the preferred mode after SetFullscreenState: {error}"
        ));
    }
    result
}

unsafe extern "system" fn resize_target_hook(
    this: *mut c_void,
    requested: *const ModeDesc,
) -> HResult {
    let Some(function) = (unsafe { load_function::<ResizeTarget>(&RESIZE_TARGET_ORIGINAL) }) else {
        return -1;
    };
    if requested.is_null() {
        return unsafe { function(this, requested) };
    }

    match unsafe { preferred_display_mode(this, *requested) } {
        Ok(mode) => {
            let result = unsafe { function(this, &mode) };
            if result >= S_OK_MINIMUM {
                log_display_mode_once(&mode, "ResizeTarget");
            } else {
                log_display_mode_error_once(format!(
                    "ResizeTarget rejected the selected {}x{} mode at {:.3} Hz (HRESULT 0x{:08X})",
                    mode.width,
                    mode.height,
                    refresh_hz(mode.refresh_rate).unwrap_or_default(),
                    result as u32
                ));
            }
            result
        }
        Err(error) => {
            log_display_mode_error_once(format!(
                "cannot select a preferred mode during ResizeTarget: {error}; using the game's mode"
            ));
            unsafe { function(this, requested) }
        }
    }
}

unsafe fn apply_preferred_display_mode(swap_chain: *mut c_void) -> Result<(), String> {
    let description = unsafe { swap_chain_description(swap_chain)? };
    let mode = unsafe { preferred_display_mode(swap_chain, description.buffer_desc)? };
    let current_hz = refresh_hz(description.buffer_desc.refresh_rate);
    let selected_hz = refresh_hz(mode.refresh_rate)
        .ok_or_else(|| "selected mode has an invalid refresh-rate ratio".to_owned())?;

    if current_hz.is_some_and(|current| (current - selected_hz).abs() < 0.01) {
        log_display_mode_once(&mode, "SetFullscreenState (already active)");
        return Ok(());
    }

    let function = unsafe { load_function::<ResizeTarget>(&RESIZE_TARGET_ORIGINAL) }
        .ok_or_else(|| "ResizeTarget original function is unavailable".to_owned())?;
    let result = unsafe { function(swap_chain, &mode) };
    if result < S_OK_MINIMUM {
        return Err(format!(
            "ResizeTarget returned HRESULT 0x{:08X} for {}x{} at {:.3} Hz",
            result as u32, mode.width, mode.height, selected_hz
        ));
    }
    log_display_mode_once(&mode, "SetFullscreenState");
    Ok(())
}

unsafe fn preferred_display_mode(
    swap_chain: *mut c_void,
    mut requested: ModeDesc,
) -> Result<ModeDesc, String> {
    if requested.width == 0 || requested.height == 0 || requested.format == 0 {
        let current = unsafe { swap_chain_description(swap_chain)? }.buffer_desc;
        if requested.width == 0 {
            requested.width = current.width;
        }
        if requested.height == 0 {
            requested.height = current.height;
        }
        if requested.format == 0 {
            requested.format = current.format;
        }
    }
    if requested.width == 0 || requested.height == 0 || requested.format == 0 {
        return Err("swap-chain mode has zero width, height, or format".to_owned());
    }

    let output = unsafe { containing_output(swap_chain)? };
    let selection = unsafe { select_mode_from_output(output, requested) };
    unsafe { release_com_object(output) };
    selection
}

unsafe fn swap_chain_description(swap_chain: *mut c_void) -> Result<SwapChainDesc, String> {
    let function: GetSwapChainDesc =
        unsafe { vtable_function(swap_chain, SWAP_CHAIN_GET_DESC_INDEX)? };
    let mut description = SwapChainDesc::default();
    let result = unsafe { function(swap_chain, &mut description) };
    if result < S_OK_MINIMUM {
        Err(format!(
            "IDXGISwapChain::GetDesc returned HRESULT 0x{:08X}",
            result as u32
        ))
    } else {
        Ok(description)
    }
}

unsafe fn containing_output(swap_chain: *mut c_void) -> Result<*mut c_void, String> {
    let function: GetContainingOutput =
        unsafe { vtable_function(swap_chain, SWAP_CHAIN_GET_CONTAINING_OUTPUT_INDEX)? };
    let mut output = ptr::null_mut();
    let result = unsafe { function(swap_chain, &mut output) };
    if result < S_OK_MINIMUM || output.is_null() {
        Err(format!(
            "IDXGISwapChain::GetContainingOutput returned HRESULT 0x{:08X}",
            result as u32
        ))
    } else {
        Ok(output)
    }
}

unsafe fn select_mode_from_output(
    output: *mut c_void,
    requested: ModeDesc,
) -> Result<ModeDesc, String> {
    let function: GetDisplayModeList =
        unsafe { vtable_function(output, OUTPUT_GET_DISPLAY_MODE_LIST_INDEX)? };
    let mut count = 0u32;
    let result = unsafe { function(output, requested.format, 0, &mut count, ptr::null_mut()) };
    if result < S_OK_MINIMUM {
        return Err(format!(
            "IDXGIOutput::GetDisplayModeList(count) returned HRESULT 0x{:08X}",
            result as u32
        ));
    }
    if count == 0 || count > MAX_DISPLAY_MODE_COUNT {
        return Err(format!("display reported an invalid mode count of {count}"));
    }

    let mut modes = vec![ModeDesc::default(); count as usize];
    let result = unsafe { function(output, requested.format, 0, &mut count, modes.as_mut_ptr()) };
    if result < S_OK_MINIMUM {
        return Err(format!(
            "IDXGIOutput::GetDisplayModeList(data) returned HRESULT 0x{:08X}",
            result as u32
        ));
    }
    modes.truncate((count as usize).min(modes.len()));

    let target = f64::from(TARGET_REFRESH_RATE.load(Ordering::Acquire));
    select_closest_mode(&modes, requested, target)
}

fn select_closest_mode(
    modes: &[ModeDesc],
    requested: ModeDesc,
    target: f64,
) -> Result<ModeDesc, String> {
    let mut best: Option<(ModeDesc, f64, f64)> = None;
    for &mode in modes {
        if mode.width != requested.width || mode.height != requested.height {
            continue;
        }
        let Some(hz) = refresh_hz(mode.refresh_rate) else {
            continue;
        };
        let difference = (hz - target).abs();
        let replace = best.as_ref().is_none_or(|(_, best_hz, best_difference)| {
            difference < *best_difference - 0.000_1
                || ((difference - *best_difference).abs() < 0.000_1 && hz > *best_hz)
        });
        if replace {
            best = Some((mode, hz, difference));
        }
    }

    best.map(|(mode, _, _)| mode).ok_or_else(|| {
        format!(
            "display has no enumerated {}x{} mode for DXGI format {}",
            requested.width, requested.height, requested.format
        )
    })
}

unsafe fn release_com_object(object: *mut c_void) {
    if let Ok(function) = unsafe { vtable_function::<Release>(object, OUTPUT_RELEASE_INDEX) } {
        let _ = unsafe { function(object) };
    }
}

unsafe fn vtable_function<T: Copy>(object: *mut c_void, index: usize) -> Result<T, String> {
    let vtable = unsafe { object_vtable(object)? };
    let pointer = unsafe { *vtable.add(index) };
    if pointer.is_null() {
        Err(format!("COM vtable entry {index} is null"))
    } else {
        Ok(unsafe { mem::transmute_copy::<*mut c_void, T>(&pointer) })
    }
}

fn refresh_hz(refresh_rate: Rational) -> Option<f64> {
    (refresh_rate.numerator != 0 && refresh_rate.denominator != 0)
        .then(|| f64::from(refresh_rate.numerator) / f64::from(refresh_rate.denominator))
}

fn log_display_mode_once(mode: &ModeDesc, source: &str) {
    if DISPLAY_MODE_SEEN
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
    {
        log(format!(
            "selected {}x{} exclusive-fullscreen mode at {:.3} Hz via {source} (requested {} Hz)",
            mode.width,
            mode.height,
            refresh_hz(mode.refresh_rate).unwrap_or_default(),
            TARGET_REFRESH_RATE.load(Ordering::Acquire)
        ));
    }
}

fn log_display_mode_error_once(message: impl AsRef<str>) {
    if DISPLAY_MODE_ERROR_SEEN
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
    {
        log(message);
    }
}

unsafe fn is_fullscreen(swap_chain: *mut c_void) -> bool {
    let Ok(vtable) = (unsafe { object_vtable(swap_chain) }) else {
        return false;
    };
    let function = unsafe { *vtable.add(SWAP_CHAIN_GET_FULLSCREEN_STATE_INDEX) };
    if function.is_null() {
        return false;
    }
    let function: GetFullscreenState = unsafe { mem::transmute(function) };
    let mut fullscreen = 0i32;
    (unsafe { function(swap_chain, &mut fullscreen, ptr::null_mut()) }) >= S_OK_MINIMUM
        && fullscreen != 0
}

fn log_first_present(original: u32, effective: u32, fullscreen: bool) {
    if PRESENT_SEEN
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
    {
        log(format!(
            "first Present intercepted: fullscreen={fullscreen}, SyncInterval {original} -> {effective}"
        ));
    }
    if fullscreen
        && FULLSCREEN_PRESENT_SEEN
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    {
        log(format!(
            "exclusive fullscreen detected: Present SyncInterval {original} -> {effective}"
        ));
    }
}

unsafe fn patch_vtable_slot(
    vtable: *mut *mut c_void,
    index: usize,
    replacement: *mut c_void,
    original: &AtomicPtr<c_void>,
    name: &str,
) -> Result<(), String> {
    let slot = unsafe { vtable.add(index) };
    let current = unsafe { *slot };
    if current == replacement {
        return Ok(());
    }
    if current.is_null() {
        return Err(format!("{name} vtable entry is null"));
    }

    let saved = original.load(Ordering::Acquire);
    if saved.is_null() {
        original.store(current, Ordering::Release);
    } else if saved != current {
        return Err(format!(
            "{name} uses an unexpected second implementation; refusing an unsafe hook"
        ));
    }
    unsafe { windows::write_pointer(slot, replacement) }
}

unsafe fn object_vtable(object: *mut c_void) -> Result<*mut *mut c_void, String> {
    if object.is_null() {
        return Err("COM object is null".to_owned());
    }
    let vtable = unsafe { *object.cast::<*mut *mut c_void>() };
    if vtable.is_null() {
        Err("COM vtable is null".to_owned())
    } else {
        Ok(vtable)
    }
}

unsafe fn load_function<T: Copy>(slot: &AtomicPtr<c_void>) -> Option<T> {
    let pointer = slot.load(Ordering::Acquire);
    if pointer.is_null() {
        None
    } else {
        Some(unsafe { mem::transmute_copy::<*mut c_void, T>(&pointer) })
    }
}

fn is_extended_factory(riid: &Guid) -> bool {
    [
        IID_IDXGI_FACTORY2,
        IID_IDXGI_FACTORY3,
        IID_IDXGI_FACTORY4,
        IID_IDXGI_FACTORY5,
        IID_IDXGI_FACTORY6,
        IID_IDXGI_FACTORY7,
    ]
    .contains(riid)
}

fn log_once(flag: &AtomicBool, message: &str) {
    if flag
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
    {
        log(message);
    }
}

fn log(message: impl AsRef<str>) {
    if let Some(logger) = LOGGER.get() {
        logger.line(message);
    }
}

struct Import {
    name: String,
    slot: *mut *mut c_void,
    current: *mut c_void,
}

struct Image {
    base: *mut u8,
    size: usize,
    import_rva: usize,
    import_size: usize,
}

impl Image {
    unsafe fn main_module() -> Result<Self, String> {
        let base = unsafe { windows::main_module()? }.cast::<u8>();
        if unsafe { read_u16(base, 0) } != 0x5a4d {
            return Err("main module has no MZ signature".to_owned());
        }
        let nt = unsafe { read_u32(base, 0x3c) } as usize;
        if unsafe { read_u32(base, nt) } != 0x0000_4550 {
            return Err("main module has no PE signature".to_owned());
        }
        let optional = nt + 24;
        if unsafe { read_u16(base, optional) } != 0x20b {
            return Err("main module is not PE32+".to_owned());
        }
        let size = unsafe { read_u32(base, optional + 56) } as usize;
        let directory = optional + 112 + IMAGE_DIRECTORY_ENTRY_IMPORT * 8;
        let import_rva = unsafe { read_u32(base, directory) } as usize;
        let import_size = unsafe { read_u32(base, directory + 4) } as usize;
        if size == 0 || import_rva == 0 || import_size < 20 {
            return Err("main module has no usable import directory".to_owned());
        }
        if import_rva
            .checked_add(import_size)
            .is_none_or(|end| end > size)
        {
            return Err("main module import directory is outside the image".to_owned());
        }
        Ok(Self {
            base,
            size,
            import_rva,
            import_size,
        })
    }

    unsafe fn imports(&self, requested_module: &str) -> Result<Vec<Import>, String> {
        let mut result = Vec::new();
        let descriptor_count = self.import_size / 20;
        for index in 0..descriptor_count {
            let descriptor = self.import_rva + index * 20;
            let original_first_thunk = unsafe { self.u32_at(descriptor)? } as usize;
            let name_rva = unsafe { self.u32_at(descriptor + 12)? } as usize;
            let first_thunk = unsafe { self.u32_at(descriptor + 16)? } as usize;
            if original_first_thunk == 0 && name_rva == 0 && first_thunk == 0 {
                break;
            }
            if name_rva == 0 || first_thunk == 0 {
                continue;
            }
            let module = unsafe { self.string_at(name_rva, 128)? };
            if !module.eq_ignore_ascii_case(requested_module) {
                continue;
            }
            if original_first_thunk == 0 {
                return Err(format!(
                    "{requested_module} import has no original thunk table"
                ));
            }

            for thunk_index in 0..4096usize {
                let offset = thunk_index * mem::size_of::<u64>();
                let name_thunk = unsafe { self.u64_at(original_first_thunk + offset)? };
                if name_thunk == 0 {
                    break;
                }
                if name_thunk & IMAGE_ORDINAL_FLAG64 != 0 {
                    continue;
                }
                let name = unsafe { self.string_at(name_thunk as usize + 2, 256)? };
                let slot_rva = first_thunk
                    .checked_add(offset)
                    .ok_or_else(|| "IAT slot overflow".to_owned())?;
                let slot = unsafe { self.pointer_at(slot_rva)? };
                result.push(Import {
                    name,
                    slot,
                    current: unsafe { *slot },
                });
            }
        }
        Ok(result)
    }

    unsafe fn u32_at(&self, rva: usize) -> Result<u32, String> {
        self.range(rva, 4)?;
        Ok(unsafe { read_u32(self.base, rva) })
    }

    unsafe fn u64_at(&self, rva: usize) -> Result<u64, String> {
        self.range(rva, 8)?;
        Ok(unsafe { ptr::read_unaligned(self.base.add(rva).cast::<u64>()) })
    }

    unsafe fn pointer_at(&self, rva: usize) -> Result<*mut *mut c_void, String> {
        self.range(rva, mem::size_of::<usize>())?;
        Ok(unsafe { self.base.add(rva).cast() })
    }

    unsafe fn string_at(&self, rva: usize, maximum: usize) -> Result<String, String> {
        self.range(rva, 1)?;
        let available = (self.size - rva).min(maximum);
        let bytes = unsafe { std::slice::from_raw_parts(self.base.add(rva), available) };
        let length = bytes
            .iter()
            .position(|byte| *byte == 0)
            .ok_or_else(|| "unterminated import string".to_owned())?;
        let name = &bytes[..length];
        if !name.is_ascii() {
            return Err("non-ASCII import string".to_owned());
        }
        Ok(unsafe { std::str::from_utf8_unchecked(name) }.to_owned())
    }

    fn range(&self, rva: usize, length: usize) -> Result<(), String> {
        if rva.checked_add(length).is_some_and(|end| end <= self.size) {
            Ok(())
        } else {
            Err("import table reference is outside the image".to_owned())
        }
    }
}

unsafe fn read_u16(base: *mut u8, offset: usize) -> u16 {
    unsafe { ptr::read_unaligned(base.add(offset).cast::<u16>()) }
}

unsafe fn read_u32(base: *mut u8, offset: usize) -> u32 {
    unsafe { ptr::read_unaligned(base.add(offset).cast::<u32>()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put_u32(bytes: &mut [u8], offset: usize, value: u32) {
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn put_u64(bytes: &mut [u8], offset: usize, value: u64) {
        bytes[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
    }

    fn mode(width: u32, height: u32, numerator: u32, denominator: u32) -> ModeDesc {
        ModeDesc {
            width,
            height,
            refresh_rate: Rational {
                numerator,
                denominator,
            },
            format: 28,
            scanline_ordering: 0,
            scaling: 0,
        }
    }

    #[test]
    fn identifies_extended_factory_interfaces() {
        assert!(is_extended_factory(&IID_IDXGI_FACTORY4));
        assert!(!is_extended_factory(&Guid {
            data1: 0,
            data2: 0,
            data3: 0,
            data4: [0; 8],
        }));
    }

    #[test]
    fn dxgi_struct_layout_matches_the_windows_abi() {
        assert_eq!(mem::size_of::<Rational>(), 8);
        assert_eq!(mem::size_of::<ModeDesc>(), 28);
        assert_eq!(mem::size_of::<SwapChainDesc>(), 72);
        assert_eq!(mem::offset_of!(SwapChainDesc, output_window), 48);
        assert_eq!(mem::offset_of!(SwapChainDesc, windowed), 56);
    }

    #[test]
    fn chooses_the_supported_refresh_rate_closest_to_the_target() {
        let requested = mode(2560, 1440, 60, 1);
        let modes = [
            mode(1920, 1080, 120, 1),
            mode(2560, 1440, 60, 1),
            mode(2560, 1440, 120_000, 1001),
            mode(2560, 1440, 144, 1),
        ];

        let selected = select_closest_mode(&modes, requested, 120.0).unwrap();
        assert_eq!(selected.refresh_rate.numerator, 120_000);
        assert_eq!(selected.refresh_rate.denominator, 1001);
    }

    #[test]
    fn refresh_rate_ties_prefer_the_higher_mode() {
        let requested = mode(1920, 1080, 60, 1);
        let modes = [mode(1920, 1080, 100, 1), mode(1920, 1080, 140, 1)];

        let selected = select_closest_mode(&modes, requested, 120.0).unwrap();
        assert_eq!(selected.refresh_rate.numerator, 140);
    }

    #[test]
    fn locates_named_import_slots_in_a_loaded_image() {
        let mut bytes = vec![0u8; 0x800];
        put_u32(&mut bytes, 0x200, 0x300);
        put_u32(&mut bytes, 0x20c, 0x280);
        put_u32(&mut bytes, 0x210, 0x400);
        bytes[0x280..0x289].copy_from_slice(b"dxgi.dll\0");
        put_u64(&mut bytes, 0x300, 0x500);
        bytes[0x502..0x515].copy_from_slice(b"CreateDXGIFactory1\0");
        put_u64(&mut bytes, 0x400, 0x1234_5678);

        let image = Image {
            base: bytes.as_mut_ptr(),
            size: bytes.len(),
            import_rva: 0x200,
            import_size: 40,
        };
        let imports = unsafe { image.imports("DXGI.DLL") }.unwrap();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].name, "CreateDXGIFactory1");
        assert_eq!(imports[0].current as usize, 0x1234_5678);
        assert_eq!(imports[0].slot as usize, bytes.as_ptr() as usize + 0x400);
    }
}
