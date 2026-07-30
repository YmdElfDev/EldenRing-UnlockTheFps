use std::{
    ffi::c_void,
    mem, ptr,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicUsize, Ordering},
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

const UNKNOWN_RELEASE_INDEX: usize = 2;
const SWAP_CHAIN_QUERY_INTERFACE_INDEX: usize = 0;
const SWAP_CHAIN_PRESENT_INDEX: usize = 8;
const SWAP_CHAIN_SET_FULLSCREEN_STATE_INDEX: usize = 10;
const SWAP_CHAIN_GET_FULLSCREEN_STATE_INDEX: usize = 11;
const SWAP_CHAIN_GET_DESC_INDEX: usize = 12;
const SWAP_CHAIN_RESIZE_TARGET_INDEX: usize = 14;
const SWAP_CHAIN_GET_CONTAINING_OUTPUT_INDEX: usize = 15;

const FACTORY_VTABLE_LEN: usize = 12;
const FACTORY1_VTABLE_LEN: usize = 14;
const FACTORY2_VTABLE_LEN: usize = 25;
const FACTORY3_VTABLE_LEN: usize = 26;
const FACTORY4_VTABLE_LEN: usize = 28;
const FACTORY5_VTABLE_LEN: usize = 29;
const FACTORY6_VTABLE_LEN: usize = 30;
const FACTORY7_VTABLE_LEN: usize = 32;

const SWAP_CHAIN_VTABLE_LEN: usize = 18;
const SWAP_CHAIN1_VTABLE_LEN: usize = 29;
const SWAP_CHAIN2_VTABLE_LEN: usize = 36;
const SWAP_CHAIN3_VTABLE_LEN: usize = 40;
const SWAP_CHAIN4_VTABLE_LEN: usize = 41;

const OUTPUT_GET_DISPLAY_MODE_LIST_INDEX: usize = 8;
const MAX_DISPLAY_MODE_COUNT: u32 = 16_384;
const MAX_VTABLE_CLONE_REGION_SIZE: usize = 1024 * 1024;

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
static SHADOW_INSTALL_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static SHADOW_RECORDS: AtomicPtr<ShadowRecord> = AtomicPtr::new(ptr::null_mut());

#[derive(Clone, Copy)]
pub struct Settings {
    pub fullscreen_vsync: bool,
    pub refresh_rate: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShadowKind {
    Factory,
    SwapChain,
}

struct ShadowRecord {
    object: usize,
    kind: ShadowKind,
    // Records and vtables intentionally live until process exit. Release only
    // retires the address so allocator reuse cannot inherit an old hook chain.
    active: AtomicBool,
    entry_count: AtomicUsize,
    root_original_vtable: usize,
    live_root_slots: AtomicBool,
    originals: AtomicPtr<c_void>,
    generations: AtomicPtr<ShadowGeneration>,
    next: *mut ShadowRecord,
}

struct ShadowGeneration {
    vtable: usize,
    entry_count: usize,
    entry_capacity: usize,
    region_base: usize,
    region_size: usize,
    next: *mut ShadowGeneration,
}

struct VtableHook {
    index: usize,
    replacement: *mut c_void,
    name: &'static str,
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

const IID_IDXGI_FACTORY: Guid = guid(
    0x7b7166ec,
    0x21c7,
    0x44ae,
    [0xb2, 0x1a, 0xc9, 0xae, 0x32, 0x1a, 0xe3, 0x69],
);
const IID_IDXGI_FACTORY1: Guid = guid(
    0x770aae78,
    0xf26f,
    0x4dba,
    [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87],
);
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

const IID_IDXGI_SWAP_CHAIN: Guid = guid(
    0x310d36a0,
    0xd2e7,
    0x4c0a,
    [0xaa, 0x04, 0x6a, 0x9d, 0x23, 0xb8, 0x88, 0x6a],
);
const IID_IDXGI_SWAP_CHAIN1: Guid = guid(
    0x790a45f7,
    0x0d42,
    0x4876,
    [0x98, 0x3a, 0x0a, 0x55, 0xcf, 0xe6, 0xf4, 0xaa],
);
const IID_IDXGI_SWAP_CHAIN2: Guid = guid(
    0xa8be2ac4,
    0x199f,
    0x4946,
    [0xb3, 0x31, 0x79, 0x59, 0x9f, 0xb9, 0x8d, 0xe7],
);
const IID_IDXGI_SWAP_CHAIN3: Guid = guid(
    0x94d99bdb,
    0xf1f8,
    0x4ab0,
    [0xb2, 0x36, 0x7d, 0xa0, 0x17, 0x0e, 0xda, 0xb1],
);
const IID_IDXGI_SWAP_CHAIN4: Guid = guid(
    0x3d585d5a,
    0xbd4a,
    0x489e,
    [0xb1, 0xf4, 0x3d, 0xbc, 0xb6, 0x45, 0x2f, 0xfb],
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
    if result >= S_OK_MINIMUM && !riid.is_null() && !factory.is_null() {
        let object = unsafe { *factory };
        if !object.is_null() {
            let interface = unsafe { &*riid };
            if let Some(entry_count) = factory_vtable_len(interface) {
                match unsafe { patch_factory(object, entry_count) } {
                    Ok(()) => log_once(
                        &FACTORY_SEEN,
                        "captured the game's DXGI factory with an object-local shadow vtable",
                    ),
                    Err(error) => log(format!("cannot hook the DXGI factory: {error}")),
                }
            } else {
                log(
                    "DXGI factory creation returned an unrecognized interface; leaving it unmodified",
                );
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
    let Some(function) = (unsafe {
        load_object_function::<QueryInterface>(
            this,
            ShadowKind::Factory,
            FACTORY_QUERY_INTERFACE_INDEX,
        )
    }) else {
        return -1;
    };
    let result = unsafe { function(this, riid, object) };
    if result >= S_OK_MINIMUM && !riid.is_null() && !object.is_null() {
        let object = unsafe { *object };
        if !object.is_null() {
            let interface = unsafe { &*riid };
            if let Some(entry_count) = factory_vtable_len(interface)
                && let Err(error) = unsafe { patch_factory(object, entry_count) }
            {
                log(format!(
                    "cannot hook the queried DXGI factory interface: {error}"
                ));
            }
        }
    }
    result
}

unsafe fn patch_factory(factory: *mut c_void, entry_count: usize) -> Result<(), String> {
    let mut hooks = vec![
        VtableHook {
            index: FACTORY_QUERY_INTERFACE_INDEX,
            replacement: factory_query_interface_hook as *const () as *mut c_void,
            name: "IDXGIFactory::QueryInterface",
        },
        VtableHook {
            index: UNKNOWN_RELEASE_INDEX,
            replacement: factory_release_hook as *const () as *mut c_void,
            name: "IDXGIFactory::Release",
        },
        VtableHook {
            index: FACTORY_CREATE_SWAP_CHAIN_INDEX,
            replacement: create_swap_chain_hook as *const () as *mut c_void,
            name: "IDXGIFactory::CreateSwapChain",
        },
    ];
    if entry_count > FACTORY_CREATE_SWAP_CHAIN_FOR_COMPOSITION_INDEX {
        hooks.extend([
            VtableHook {
                index: FACTORY_CREATE_SWAP_CHAIN_FOR_HWND_INDEX,
                replacement: create_swap_chain_for_hwnd_hook as *const () as *mut c_void,
                name: "IDXGIFactory2::CreateSwapChainForHwnd",
            },
            VtableHook {
                index: FACTORY_CREATE_SWAP_CHAIN_FOR_CORE_WINDOW_INDEX,
                replacement: create_swap_chain_for_core_window_hook as *const () as *mut c_void,
                name: "IDXGIFactory2::CreateSwapChainForCoreWindow",
            },
            VtableHook {
                index: FACTORY_CREATE_SWAP_CHAIN_FOR_COMPOSITION_INDEX,
                replacement: create_swap_chain_for_composition_hook as *const () as *mut c_void,
                name: "IDXGIFactory2::CreateSwapChainForComposition",
            },
        ]);
    }
    unsafe { install_shadow_vtable(factory, ShadowKind::Factory, entry_count, &hooks) }
}

unsafe extern "system" fn factory_release_hook(this: *mut c_void) -> u32 {
    unsafe { release_shadow_object(this, ShadowKind::Factory) }
}

unsafe extern "system" fn create_swap_chain_hook(
    this: *mut c_void,
    device: *mut c_void,
    description: *const c_void,
    swap_chain: *mut *mut c_void,
) -> HResult {
    let Some(function) = (unsafe {
        load_object_function::<CreateSwapChain>(
            this,
            ShadowKind::Factory,
            FACTORY_CREATE_SWAP_CHAIN_INDEX,
        )
    }) else {
        return -1;
    };
    let result = unsafe { function(this, device, description, swap_chain) };
    unsafe { capture_swap_chain(result, swap_chain, SWAP_CHAIN_VTABLE_LEN) };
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
    let Some(function) = (unsafe {
        load_object_function::<CreateSwapChainForHwnd>(
            this,
            ShadowKind::Factory,
            FACTORY_CREATE_SWAP_CHAIN_FOR_HWND_INDEX,
        )
    }) else {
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
    unsafe { capture_swap_chain(result, swap_chain, SWAP_CHAIN1_VTABLE_LEN) };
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
        load_object_function::<CreateSwapChainForCoreWindow>(
            this,
            ShadowKind::Factory,
            FACTORY_CREATE_SWAP_CHAIN_FOR_CORE_WINDOW_INDEX,
        )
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
    unsafe { capture_swap_chain(result, swap_chain, SWAP_CHAIN1_VTABLE_LEN) };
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
        load_object_function::<CreateSwapChainForComposition>(
            this,
            ShadowKind::Factory,
            FACTORY_CREATE_SWAP_CHAIN_FOR_COMPOSITION_INDEX,
        )
    }) else {
        return -1;
    };
    let result = unsafe { function(this, device, description, restrict_to_output, swap_chain) };
    unsafe { capture_swap_chain(result, swap_chain, SWAP_CHAIN1_VTABLE_LEN) };
    result
}

unsafe fn capture_swap_chain(result: HResult, output: *mut *mut c_void, entry_count: usize) {
    if result < S_OK_MINIMUM || output.is_null() {
        return;
    }
    let swap_chain = unsafe { *output };
    if swap_chain.is_null() {
        return;
    }
    match unsafe { patch_swap_chain(swap_chain, entry_count) } {
        Ok(()) => log_once(
            &SWAP_CHAIN_SEEN,
            "captured the game swap chain with an object-local shadow vtable; fullscreen refresh-rate and VSync hooks are active",
        ),
        Err(error) => log(format!("cannot patch the game swap chain: {error}")),
    }
}

unsafe fn patch_swap_chain(swap_chain: *mut c_void, entry_count: usize) -> Result<(), String> {
    let hooks = [
        VtableHook {
            index: SWAP_CHAIN_QUERY_INTERFACE_INDEX,
            replacement: swap_chain_query_interface_hook as *const () as *mut c_void,
            name: "IDXGISwapChain::QueryInterface",
        },
        VtableHook {
            index: UNKNOWN_RELEASE_INDEX,
            replacement: swap_chain_release_hook as *const () as *mut c_void,
            name: "IDXGISwapChain::Release",
        },
        VtableHook {
            index: SWAP_CHAIN_PRESENT_INDEX,
            replacement: present_hook as *const () as *mut c_void,
            name: "IDXGISwapChain::Present",
        },
        VtableHook {
            index: SWAP_CHAIN_SET_FULLSCREEN_STATE_INDEX,
            replacement: set_fullscreen_state_hook as *const () as *mut c_void,
            name: "IDXGISwapChain::SetFullscreenState",
        },
        VtableHook {
            index: SWAP_CHAIN_RESIZE_TARGET_INDEX,
            replacement: resize_target_hook as *const () as *mut c_void,
            name: "IDXGISwapChain::ResizeTarget",
        },
    ];
    unsafe { install_shadow_vtable(swap_chain, ShadowKind::SwapChain, entry_count, &hooks) }
}

unsafe extern "system" fn swap_chain_release_hook(this: *mut c_void) -> u32 {
    unsafe { release_shadow_object(this, ShadowKind::SwapChain) }
}

unsafe extern "system" fn swap_chain_query_interface_hook(
    this: *mut c_void,
    riid: *const Guid,
    object: *mut *mut c_void,
) -> HResult {
    let Some(function) = (unsafe {
        load_object_function::<QueryInterface>(
            this,
            ShadowKind::SwapChain,
            SWAP_CHAIN_QUERY_INTERFACE_INDEX,
        )
    }) else {
        return -1;
    };
    let result = unsafe { function(this, riid, object) };
    if result >= S_OK_MINIMUM && !riid.is_null() && !object.is_null() {
        let queried = unsafe { *object };
        if !queried.is_null() {
            let interface = unsafe { &*riid };
            if let Some(entry_count) = swap_chain_vtable_len(interface)
                && let Err(error) = unsafe { patch_swap_chain(queried, entry_count) }
            {
                log(format!(
                    "cannot hook the queried DXGI swap-chain interface: {error}"
                ));
            }
        }
    }
    result
}

unsafe extern "system" fn present_hook(
    this: *mut c_void,
    sync_interval: u32,
    flags: u32,
) -> HResult {
    let Some(function) = (unsafe {
        load_object_function::<Present>(this, ShadowKind::SwapChain, SWAP_CHAIN_PRESENT_INDEX)
    }) else {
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
    let Some(function) = (unsafe {
        load_object_function::<SetFullscreenState>(
            this,
            ShadowKind::SwapChain,
            SWAP_CHAIN_SET_FULLSCREEN_STATE_INDEX,
        )
    }) else {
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
    let Some(function) = (unsafe {
        load_object_function::<ResizeTarget>(
            this,
            ShadowKind::SwapChain,
            SWAP_CHAIN_RESIZE_TARGET_INDEX,
        )
    }) else {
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

    let function = unsafe {
        load_object_function::<ResizeTarget>(
            swap_chain,
            ShadowKind::SwapChain,
            SWAP_CHAIN_RESIZE_TARGET_INDEX,
        )
    }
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
    if let Ok(function) = unsafe { vtable_function::<Release>(object, UNKNOWN_RELEASE_INDEX) } {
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

unsafe fn release_shadow_object(object: *mut c_void, kind: ShadowKind) -> u32 {
    let Some(record) = (unsafe { find_shadow_record(object, kind) }) else {
        return 0;
    };
    let Some(function) =
        (unsafe { load_saved_record_function::<Release>(record, UNKNOWN_RELEASE_INDEX) })
    else {
        return 0;
    };

    let remaining = unsafe { function(object) };
    if remaining == 0 {
        unsafe { &*record }.active.store(false, Ordering::Release);
    }
    remaining
}

unsafe fn install_shadow_vtable(
    object: *mut c_void,
    kind: ShadowKind,
    entry_count: usize,
    hooks: &[VtableHook],
) -> Result<(), String> {
    let lock = SHADOW_INSTALL_LOCK.get_or_init(|| Mutex::new(()));
    let _guard = lock
        .lock()
        .map_err(|_| "shadow-vtable installation lock is poisoned".to_owned())?;
    let current_vtable = unsafe { object_vtable(object)? };
    let existing = unsafe { find_shadow_record(object, kind) };

    if entry_count == 0 {
        return Err(format!("{kind:?} has no usable original vtable"));
    }
    for hook in hooks {
        if hook.index >= entry_count {
            return Err(format!(
                "{} index {} is outside the {entry_count}-entry {kind:?} vtable",
                hook.name, hook.index
            ));
        }
    }

    if let Some(record) = existing {
        let record_ref = unsafe { &*record };
        if let Some(generation) = unsafe { find_shadow_generation(record_ref, current_vtable) } {
            if generation.entry_count >= entry_count {
                return Ok(());
            }
            return unsafe { expand_owned_shadow(record_ref, generation, entry_count, hooks) };
        }
        log(format!(
            "{kind:?} object now uses a foreign vtable; leaving the outer hook chain in control"
        ));
        return Ok(());
    }

    let root_vtable = current_vtable;
    let required_bytes = entry_count
        .checked_mul(mem::size_of::<*mut c_void>())
        .ok_or_else(|| "COM vtable size overflow".to_owned())?;
    let (shadow_region, shadow_address, shadow_region_size) = unsafe {
        windows::clone_memory_region_containing(
            root_vtable.cast(),
            mem::size_of::<*mut c_void>(),
            required_bytes,
            MAX_VTABLE_CLONE_REGION_SIZE,
        )
    }?;
    let shadow = shadow_address.cast::<*mut c_void>();
    let shadow_offset = (shadow as usize)
        .checked_sub(shadow_region as usize)
        .ok_or_else(|| "cloned COM vtable is outside its allocation".to_owned())?;
    let entry_capacity = shadow_region_size
        .checked_sub(shadow_offset)
        .ok_or_else(|| "cloned COM vtable has an invalid offset".to_owned())?
        / mem::size_of::<*mut c_void>();
    let original_entries = unsafe { std::slice::from_raw_parts(shadow, entry_count) }.to_vec();
    for hook in hooks {
        if original_entries[hook.index].is_null() {
            return Err(format!("{} original vtable entry is null", hook.name));
        }
        if original_entries[hook.index] == hook.replacement {
            return Err(format!(
                "{} original vtable entry already points at our replacement",
                hook.name
            ));
        }
    }
    for hook in hooks {
        unsafe { *shadow.add(hook.index) = hook.replacement };
    }
    unsafe { windows::protect_read_only(shadow_region, shadow_region_size) }?;

    let originals = Box::leak(original_entries.into_boxed_slice())
        .as_mut_ptr()
        .cast::<c_void>();
    let record = Box::into_raw(Box::new(ShadowRecord {
        object: object as usize,
        kind,
        active: AtomicBool::new(true),
        entry_count: AtomicUsize::new(entry_count),
        root_original_vtable: root_vtable as usize,
        live_root_slots: AtomicBool::new(unsafe {
            windows::address_is_in_module(root_vtable.cast(), "dxgi.dll")
        }),
        originals: AtomicPtr::new(originals),
        generations: AtomicPtr::new(ptr::null_mut()),
        next: ptr::null_mut(),
    }));
    unsafe { publish_shadow_record(record) };
    let record_ref = unsafe { &*record };

    let installed = match unsafe {
        windows::compare_exchange_pointer(
            object.cast::<*mut c_void>(),
            current_vtable.cast(),
            shadow.cast(),
        )
    } {
        Ok(installed) => installed,
        Err(error) => {
            record_ref.active.store(false, Ordering::Release);
            return Err(error);
        }
    };
    if !installed {
        record_ref.active.store(false, Ordering::Release);
        return Err(format!(
            "{kind:?} object vtable changed while installing its shadow; leaving the winner in control"
        ));
    }

    unsafe {
        publish_shadow_generation(
            record_ref,
            shadow,
            entry_count,
            entry_capacity,
            shadow_region,
            shadow_region_size,
        )
    };
    Ok(())
}

unsafe fn expand_owned_shadow(
    record: &ShadowRecord,
    generation: &ShadowGeneration,
    entry_count: usize,
    hooks: &[VtableHook],
) -> Result<(), String> {
    if entry_count > generation.entry_capacity {
        return Err(format!(
            "expanded COM vtable requires {entry_count} entries, but its cloned memory region only has room for {}",
            generation.entry_capacity
        ));
    }

    let shadow = generation.vtable as *mut *mut c_void;
    let old_entry_count = generation.entry_count;
    let old_originals = record
        .originals
        .load(Ordering::Acquire)
        .cast::<*mut c_void>();
    if old_originals.is_null() {
        return Err("shadow record has no original function table".to_owned());
    }

    let mut original_entries = unsafe { std::slice::from_raw_parts(shadow, entry_count) }.to_vec();
    let preserved = unsafe { std::slice::from_raw_parts(old_originals, old_entry_count) };
    original_entries[..old_entry_count].copy_from_slice(preserved);

    for hook in hooks {
        if original_entries[hook.index].is_null() {
            return Err(format!("{} original vtable entry is null", hook.name));
        }
        if original_entries[hook.index] == hook.replacement {
            return Err(format!(
                "{} original vtable entry already points at our replacement",
                hook.name
            ));
        }
    }

    let originals = Box::leak(original_entries.into_boxed_slice())
        .as_mut_ptr()
        .cast::<c_void>();
    unsafe {
        windows::protect_read_write(generation.region_base as *mut u8, generation.region_size)
    }?;
    record.originals.store(originals, Ordering::Release);
    record.entry_count.store(entry_count, Ordering::Release);

    for hook in hooks {
        let slot = unsafe { shadow.add(hook.index) };
        let current = unsafe { *slot };
        let wrapped_in_place = hook.index < old_entry_count && current != hook.replacement;
        if wrapped_in_place {
            log(format!(
                "{} is wrapped in place by another module; preserving that outer hook during interface expansion",
                hook.name
            ));
        } else if current != hook.replacement {
            unsafe { ptr::write(slot, hook.replacement) };
        }
    }

    let protection_result = unsafe {
        windows::protect_read_only(generation.region_base as *mut u8, generation.region_size)
    };
    unsafe {
        publish_shadow_generation(
            record,
            shadow,
            entry_count,
            generation.entry_capacity,
            generation.region_base as *mut u8,
            generation.region_size,
        )
    };
    protection_result
}

unsafe fn publish_shadow_record(record: *mut ShadowRecord) {
    loop {
        let head = SHADOW_RECORDS.load(Ordering::Acquire);
        unsafe { (*record).next = head };
        if SHADOW_RECORDS
            .compare_exchange_weak(head, record, Ordering::Release, Ordering::Acquire)
            .is_ok()
        {
            break;
        }
    }
}

unsafe fn publish_shadow_generation(
    record: &ShadowRecord,
    vtable: *mut *mut c_void,
    entry_count: usize,
    entry_capacity: usize,
    region_base: *mut u8,
    region_size: usize,
) {
    let head = record.generations.load(Ordering::Acquire);
    let generation = Box::into_raw(Box::new(ShadowGeneration {
        vtable: vtable as usize,
        entry_count,
        entry_capacity,
        region_base: region_base as usize,
        region_size,
        next: head,
    }));
    record.generations.store(generation, Ordering::Release);
}

unsafe fn find_shadow_record(object: *mut c_void, kind: ShadowKind) -> Option<*mut ShadowRecord> {
    let mut current = SHADOW_RECORDS.load(Ordering::Acquire);
    while !current.is_null() {
        let record = unsafe { &*current };
        if record.object == object as usize
            && record.kind == kind
            && record.active.load(Ordering::Acquire)
        {
            return Some(current);
        }
        current = record.next;
    }
    None
}

unsafe fn find_shadow_generation(
    record: &ShadowRecord,
    vtable: *mut *mut c_void,
) -> Option<&ShadowGeneration> {
    let mut current = record.generations.load(Ordering::Acquire);
    while !current.is_null() {
        let generation = unsafe { &*current };
        if generation.vtable == vtable as usize {
            return Some(generation);
        }
        current = generation.next;
    }
    None
}

fn shadow_replacement(kind: ShadowKind, index: usize) -> Option<*mut c_void> {
    match (kind, index) {
        (ShadowKind::Factory, FACTORY_QUERY_INTERFACE_INDEX) => {
            Some(factory_query_interface_hook as *const () as *mut c_void)
        }
        (ShadowKind::Factory, UNKNOWN_RELEASE_INDEX) => {
            Some(factory_release_hook as *const () as *mut c_void)
        }
        (ShadowKind::Factory, FACTORY_CREATE_SWAP_CHAIN_INDEX) => {
            Some(create_swap_chain_hook as *const () as *mut c_void)
        }
        (ShadowKind::Factory, FACTORY_CREATE_SWAP_CHAIN_FOR_HWND_INDEX) => {
            Some(create_swap_chain_for_hwnd_hook as *const () as *mut c_void)
        }
        (ShadowKind::Factory, FACTORY_CREATE_SWAP_CHAIN_FOR_CORE_WINDOW_INDEX) => {
            Some(create_swap_chain_for_core_window_hook as *const () as *mut c_void)
        }
        (ShadowKind::Factory, FACTORY_CREATE_SWAP_CHAIN_FOR_COMPOSITION_INDEX) => {
            Some(create_swap_chain_for_composition_hook as *const () as *mut c_void)
        }
        (ShadowKind::SwapChain, SWAP_CHAIN_QUERY_INTERFACE_INDEX) => {
            Some(swap_chain_query_interface_hook as *const () as *mut c_void)
        }
        (ShadowKind::SwapChain, UNKNOWN_RELEASE_INDEX) => {
            Some(swap_chain_release_hook as *const () as *mut c_void)
        }
        (ShadowKind::SwapChain, SWAP_CHAIN_PRESENT_INDEX) => {
            Some(present_hook as *const () as *mut c_void)
        }
        (ShadowKind::SwapChain, SWAP_CHAIN_SET_FULLSCREEN_STATE_INDEX) => {
            Some(set_fullscreen_state_hook as *const () as *mut c_void)
        }
        (ShadowKind::SwapChain, SWAP_CHAIN_RESIZE_TARGET_INDEX) => {
            Some(resize_target_hook as *const () as *mut c_void)
        }
        _ => None,
    }
}

unsafe fn load_saved_record_function<T: Copy>(
    record: *mut ShadowRecord,
    index: usize,
) -> Option<T> {
    let record = unsafe { &*record };
    if index >= record.entry_count.load(Ordering::Acquire) {
        return None;
    }
    let originals = record
        .originals
        .load(Ordering::Acquire)
        .cast::<*mut c_void>();
    if originals.is_null() {
        return None;
    }
    let saved = unsafe { *originals.add(index) };
    (!saved.is_null()).then(|| unsafe { mem::transmute_copy::<*mut c_void, T>(&saved) })
}

unsafe fn load_record_function<T: Copy>(record: *mut ShadowRecord, index: usize) -> Option<T> {
    let record_ref = unsafe { &*record };
    let saved_pointer = unsafe { load_saved_record_function::<*mut c_void>(record, index)? };
    let pointer = if record_ref.live_root_slots.load(Ordering::Acquire) {
        let root = record_ref.root_original_vtable as *mut *mut c_void;
        // A vtable-patching overlay such as GG may update the shared DXGI table
        // after this object's shadow was installed. Follow that live external
        // chain, while refusing to call back into our own replacement.
        let current_root = unsafe { ptr::read_volatile(root.add(index)) };
        if !current_root.is_null()
            && shadow_replacement(record_ref.kind, index) != Some(current_root)
        {
            current_root
        } else {
            saved_pointer
        }
    } else {
        saved_pointer
    };
    (!pointer.is_null()).then(|| unsafe { mem::transmute_copy::<*mut c_void, T>(&pointer) })
}

unsafe fn load_object_function<T: Copy>(
    object: *mut c_void,
    kind: ShadowKind,
    index: usize,
) -> Option<T> {
    let record = unsafe { find_shadow_record(object, kind)? };
    unsafe { load_record_function(record, index) }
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

fn factory_vtable_len(riid: &Guid) -> Option<usize> {
    match *riid {
        IID_IDXGI_FACTORY => Some(FACTORY_VTABLE_LEN),
        IID_IDXGI_FACTORY1 => Some(FACTORY1_VTABLE_LEN),
        IID_IDXGI_FACTORY2 => Some(FACTORY2_VTABLE_LEN),
        IID_IDXGI_FACTORY3 => Some(FACTORY3_VTABLE_LEN),
        IID_IDXGI_FACTORY4 => Some(FACTORY4_VTABLE_LEN),
        IID_IDXGI_FACTORY5 => Some(FACTORY5_VTABLE_LEN),
        IID_IDXGI_FACTORY6 => Some(FACTORY6_VTABLE_LEN),
        IID_IDXGI_FACTORY7 => Some(FACTORY7_VTABLE_LEN),
        _ => None,
    }
}

fn swap_chain_vtable_len(riid: &Guid) -> Option<usize> {
    match *riid {
        IID_IDXGI_SWAP_CHAIN => Some(SWAP_CHAIN_VTABLE_LEN),
        IID_IDXGI_SWAP_CHAIN1 => Some(SWAP_CHAIN1_VTABLE_LEN),
        IID_IDXGI_SWAP_CHAIN2 => Some(SWAP_CHAIN2_VTABLE_LEN),
        IID_IDXGI_SWAP_CHAIN3 => Some(SWAP_CHAIN3_VTABLE_LEN),
        IID_IDXGI_SWAP_CHAIN4 => Some(SWAP_CHAIN4_VTABLE_LEN),
        _ => None,
    }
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

    #[link(name = "dxgi")]
    unsafe extern "system" {
        #[link_name = "CreateDXGIFactory1"]
        fn system_create_dxgi_factory1(riid: *const Guid, factory: *mut *mut c_void) -> HResult;
    }

    static TEST_CHAIN_LOCK: Mutex<()> = Mutex::new(());
    static TEST_UNLOCK_CALLS: AtomicUsize = AtomicUsize::new(0);
    static TEST_EXTERNAL_CALLS: AtomicUsize = AtomicUsize::new(0);
    static TEST_BASE_CALLS: AtomicUsize = AtomicUsize::new(0);
    static TEST_BASE_A_CALLS: AtomicUsize = AtomicUsize::new(0);
    static TEST_BASE_B_CALLS: AtomicUsize = AtomicUsize::new(0);
    static TEST_RELEASE_CALLS: AtomicUsize = AtomicUsize::new(0);
    static TEST_EXTERNAL_NEXT: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
    const TEST_REGION_SIZE: usize = 64 * 1024;
    const TEST_VTABLE_OFFSET: usize = 4096 + mem::size_of::<*mut c_void>();
    const TEST_VTABLE_CAPACITY: usize = 512;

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

    fn fake_pointer(tag: usize) -> *mut c_void {
        (0x10_000usize + tag * 0x10) as *mut c_void
    }

    fn leak_vtable(entry_count: usize) -> *mut *mut c_void {
        assert!(entry_count <= TEST_VTABLE_CAPACITY);
        leak_vtable_at_offset(TEST_VTABLE_OFFSET, TEST_VTABLE_CAPACITY)
    }

    fn leak_vtable_at_offset(offset: usize, entry_capacity: usize) -> *mut *mut c_void {
        assert_eq!(offset % mem::align_of::<*mut c_void>(), 0);
        assert!(offset + entry_capacity * mem::size_of::<*mut c_void>() <= TEST_REGION_SIZE);
        let region = unsafe { windows::allocate_read_write(TEST_REGION_SIZE) }.unwrap();
        let vtable = unsafe { region.add(offset) }.cast::<*mut c_void>();
        for index in 0..entry_capacity {
            unsafe { *vtable.add(index) = fake_pointer(index + 1) };
        }
        vtable
    }

    fn leak_object(vtable: *mut *mut c_void) -> *mut c_void {
        Box::into_raw(Box::new(vtable)).cast()
    }

    fn present_pointer(function: Present) -> *mut c_void {
        function as *const () as *mut c_void
    }

    fn present_hook() -> [VtableHook; 1] {
        [VtableHook {
            index: SWAP_CHAIN_PRESENT_INDEX,
            replacement: present_pointer(test_unlock_present),
            name: "test Present",
        }]
    }

    fn reset_test_call_counts() {
        TEST_UNLOCK_CALLS.store(0, Ordering::Release);
        TEST_EXTERNAL_CALLS.store(0, Ordering::Release);
        TEST_BASE_CALLS.store(0, Ordering::Release);
        TEST_BASE_A_CALLS.store(0, Ordering::Release);
        TEST_BASE_B_CALLS.store(0, Ordering::Release);
        TEST_RELEASE_CALLS.store(0, Ordering::Release);
        TEST_EXTERNAL_NEXT.store(ptr::null_mut(), Ordering::Release);
    }

    unsafe fn call_present(object: *mut c_void) -> HResult {
        let vtable = unsafe { object_vtable(object) }.unwrap();
        let function: Present = unsafe { mem::transmute(*vtable.add(SWAP_CHAIN_PRESENT_INDEX)) };
        unsafe { function(object, 0, 0) }
    }

    unsafe extern "system" fn test_unlock_present(
        this: *mut c_void,
        sync_interval: u32,
        flags: u32,
    ) -> HResult {
        TEST_UNLOCK_CALLS.fetch_add(1, Ordering::AcqRel);
        let next = unsafe {
            load_object_function::<Present>(this, ShadowKind::SwapChain, SWAP_CHAIN_PRESENT_INDEX)
        }
        .expect("test shadow must retain its original Present");
        unsafe { next(this, sync_interval, flags) }
    }

    unsafe extern "system" fn test_base_present(
        _this: *mut c_void,
        _sync_interval: u32,
        _flags: u32,
    ) -> HResult {
        TEST_BASE_CALLS.fetch_add(1, Ordering::AcqRel);
        S_OK_MINIMUM
    }

    unsafe extern "system" fn test_base_a_present(
        _this: *mut c_void,
        _sync_interval: u32,
        _flags: u32,
    ) -> HResult {
        TEST_BASE_A_CALLS.fetch_add(1, Ordering::AcqRel);
        S_OK_MINIMUM
    }

    unsafe extern "system" fn test_base_b_present(
        _this: *mut c_void,
        _sync_interval: u32,
        _flags: u32,
    ) -> HResult {
        TEST_BASE_B_CALLS.fetch_add(1, Ordering::AcqRel);
        S_OK_MINIMUM
    }

    unsafe extern "system" fn test_external_before_present(
        this: *mut c_void,
        sync_interval: u32,
        flags: u32,
    ) -> HResult {
        TEST_EXTERNAL_CALLS.fetch_add(1, Ordering::AcqRel);
        unsafe { test_base_present(this, sync_interval, flags) }
    }

    unsafe extern "system" fn test_external_after_present(
        this: *mut c_void,
        sync_interval: u32,
        flags: u32,
    ) -> HResult {
        TEST_EXTERNAL_CALLS.fetch_add(1, Ordering::AcqRel);
        let next = TEST_EXTERNAL_NEXT.load(Ordering::Acquire);
        assert!(!next.is_null());
        let next: Present = unsafe { mem::transmute(next) };
        unsafe { next(this, sync_interval, flags) }
    }

    unsafe extern "system" fn test_release_zero(_this: *mut c_void) -> u32 {
        TEST_RELEASE_CALLS.fetch_add(1, Ordering::AcqRel);
        0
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
    fn real_dxgi_factory_survives_shadowing_and_final_release() {
        let mut factory = ptr::null_mut();
        let result = unsafe { system_create_dxgi_factory1(&IID_IDXGI_FACTORY6, &mut factory) };
        assert!(result >= S_OK_MINIMUM);
        assert!(!factory.is_null());

        let root = unsafe { object_vtable(factory) }.unwrap();
        unsafe { patch_factory(factory, FACTORY6_VTABLE_LEN) }.unwrap();
        let shadow = unsafe { object_vtable(factory) }.unwrap();
        assert_ne!(shadow, root);

        let release: Release = unsafe { mem::transmute(*shadow.add(UNKNOWN_RELEASE_INDEX)) };
        assert_eq!(unsafe { release(factory) }, 0);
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

    #[test]
    fn maps_all_dxgi_iids_to_exact_vtable_lengths() {
        let factory_interfaces = [
            (&IID_IDXGI_FACTORY, FACTORY_VTABLE_LEN),
            (&IID_IDXGI_FACTORY1, FACTORY1_VTABLE_LEN),
            (&IID_IDXGI_FACTORY2, FACTORY2_VTABLE_LEN),
            (&IID_IDXGI_FACTORY3, FACTORY3_VTABLE_LEN),
            (&IID_IDXGI_FACTORY4, FACTORY4_VTABLE_LEN),
            (&IID_IDXGI_FACTORY5, FACTORY5_VTABLE_LEN),
            (&IID_IDXGI_FACTORY6, FACTORY6_VTABLE_LEN),
            (&IID_IDXGI_FACTORY7, FACTORY7_VTABLE_LEN),
        ];
        for (iid, expected) in factory_interfaces {
            assert_eq!(factory_vtable_len(iid), Some(expected));
        }

        let swap_chain_interfaces = [
            (&IID_IDXGI_SWAP_CHAIN, SWAP_CHAIN_VTABLE_LEN),
            (&IID_IDXGI_SWAP_CHAIN1, SWAP_CHAIN1_VTABLE_LEN),
            (&IID_IDXGI_SWAP_CHAIN2, SWAP_CHAIN2_VTABLE_LEN),
            (&IID_IDXGI_SWAP_CHAIN3, SWAP_CHAIN3_VTABLE_LEN),
            (&IID_IDXGI_SWAP_CHAIN4, SWAP_CHAIN4_VTABLE_LEN),
        ];
        for (iid, expected) in swap_chain_interfaces {
            assert_eq!(swap_chain_vtable_len(iid), Some(expected));
        }

        let unknown = Guid {
            data1: 0,
            data2: 0,
            data3: 0,
            data4: [0; 8],
        };
        assert_eq!(factory_vtable_len(&unknown), None);
        assert_eq!(swap_chain_vtable_len(&unknown), None);
    }

    #[test]
    fn shadows_only_the_target_object() {
        let root = leak_vtable(SWAP_CHAIN_VTABLE_LEN);
        let original_present = unsafe { *root.add(SWAP_CHAIN_PRESENT_INDEX) };
        let first = leak_object(root);
        let second = leak_object(root);

        unsafe {
            install_shadow_vtable(
                first,
                ShadowKind::SwapChain,
                SWAP_CHAIN_VTABLE_LEN,
                &present_hook(),
            )
        }
        .unwrap();

        let first_vtable = unsafe { object_vtable(first) }.unwrap();
        let second_vtable = unsafe { object_vtable(second) }.unwrap();
        assert_ne!(first_vtable, root);
        assert_eq!(second_vtable, root);
        assert_eq!(
            unsafe { *root.add(SWAP_CHAIN_PRESENT_INDEX) },
            original_present
        );
        assert_eq!(
            unsafe { *first_vtable.add(SWAP_CHAIN_PRESENT_INDEX) },
            present_pointer(test_unlock_present)
        );
    }

    #[test]
    fn chains_external_hook_installed_before_shadow() {
        let _guard = TEST_CHAIN_LOCK.lock().unwrap();
        reset_test_call_counts();
        let root = leak_vtable(SWAP_CHAIN_VTABLE_LEN);
        unsafe {
            *root.add(SWAP_CHAIN_PRESENT_INDEX) = present_pointer(test_external_before_present);
        }
        let object = leak_object(root);

        unsafe {
            install_shadow_vtable(
                object,
                ShadowKind::SwapChain,
                SWAP_CHAIN_VTABLE_LEN,
                &present_hook(),
            )
        }
        .unwrap();
        assert_eq!(unsafe { call_present(object) }, S_OK_MINIMUM);

        assert_eq!(TEST_UNLOCK_CALLS.load(Ordering::Acquire), 1);
        assert_eq!(TEST_EXTERNAL_CALLS.load(Ordering::Acquire), 1);
        assert_eq!(TEST_BASE_CALLS.load(Ordering::Acquire), 1);
    }

    #[test]
    fn chains_external_hook_installed_after_shadow() {
        let _guard = TEST_CHAIN_LOCK.lock().unwrap();
        reset_test_call_counts();
        let root = leak_vtable(SWAP_CHAIN_VTABLE_LEN);
        unsafe {
            *root.add(SWAP_CHAIN_PRESENT_INDEX) = present_pointer(test_base_present);
        }
        let object = leak_object(root);

        unsafe {
            install_shadow_vtable(
                object,
                ShadowKind::SwapChain,
                SWAP_CHAIN_VTABLE_LEN,
                &present_hook(),
            )
        }
        .unwrap();
        let shadow = unsafe { object_vtable(object) }.unwrap();
        let unlock = unsafe { *shadow.add(SWAP_CHAIN_PRESENT_INDEX) };
        TEST_EXTERNAL_NEXT.store(unlock, Ordering::Release);
        unsafe {
            windows::write_pointer(
                shadow.add(SWAP_CHAIN_PRESENT_INDEX),
                present_pointer(test_external_after_present),
            )
        }
        .unwrap();

        assert_eq!(unsafe { call_present(object) }, S_OK_MINIMUM);
        assert_eq!(TEST_EXTERNAL_CALLS.load(Ordering::Acquire), 1);
        assert_eq!(TEST_UNLOCK_CALLS.load(Ordering::Acquire), 1);
        assert_eq!(TEST_BASE_CALLS.load(Ordering::Acquire), 1);
    }

    #[test]
    fn follows_late_root_hooks_only_for_a_known_persistent_root() {
        let _guard = TEST_CHAIN_LOCK.lock().unwrap();
        reset_test_call_counts();
        let root = leak_vtable(SWAP_CHAIN_VTABLE_LEN);
        unsafe {
            *root.add(SWAP_CHAIN_PRESENT_INDEX) = present_pointer(test_base_present);
        }
        let object = leak_object(root);

        unsafe {
            install_shadow_vtable(
                object,
                ShadowKind::SwapChain,
                SWAP_CHAIN_VTABLE_LEN,
                &present_hook(),
            )
        }
        .unwrap();
        let shadow = unsafe { object_vtable(object) }.unwrap();
        unsafe {
            *root.add(SWAP_CHAIN_PRESENT_INDEX) = present_pointer(test_external_before_present);
        }

        let record = unsafe { find_shadow_record(object, ShadowKind::SwapChain) }.unwrap();
        assert!(!unsafe { &*record }.live_root_slots.load(Ordering::Acquire));
        assert_eq!(
            unsafe { *shadow.add(SWAP_CHAIN_PRESENT_INDEX) },
            present_pointer(test_unlock_present)
        );
        assert_eq!(unsafe { call_present(object) }, S_OK_MINIMUM);
        assert_eq!(TEST_UNLOCK_CALLS.load(Ordering::Acquire), 1);
        assert_eq!(TEST_EXTERNAL_CALLS.load(Ordering::Acquire), 0);
        assert_eq!(TEST_BASE_CALLS.load(Ordering::Acquire), 1);

        reset_test_call_counts();
        unsafe { &*record }
            .live_root_slots
            .store(true, Ordering::Release);
        assert_eq!(unsafe { call_present(object) }, S_OK_MINIMUM);
        assert_eq!(TEST_UNLOCK_CALLS.load(Ordering::Acquire), 1);
        assert_eq!(TEST_EXTERNAL_CALLS.load(Ordering::Acquire), 1);
        assert_eq!(TEST_BASE_CALLS.load(Ordering::Acquire), 1);
    }

    #[test]
    fn expansion_preserves_an_outer_in_place_hook() {
        let root = leak_vtable(SWAP_CHAIN4_VTABLE_LEN);
        let root_present = unsafe { *root.add(SWAP_CHAIN_PRESENT_INDEX) };
        let root_last_swap_chain3 = unsafe { *root.add(SWAP_CHAIN3_VTABLE_LEN - 1) };
        let object = leak_object(root);

        unsafe {
            install_shadow_vtable(
                object,
                ShadowKind::SwapChain,
                SWAP_CHAIN_VTABLE_LEN,
                &present_hook(),
            )
        }
        .unwrap();
        let short_shadow = unsafe { object_vtable(object) }.unwrap();
        let outer = present_pointer(test_external_after_present);
        unsafe { windows::write_pointer(short_shadow.add(SWAP_CHAIN_PRESENT_INDEX), outer) }
            .unwrap();

        unsafe {
            install_shadow_vtable(
                object,
                ShadowKind::SwapChain,
                SWAP_CHAIN3_VTABLE_LEN,
                &present_hook(),
            )
        }
        .unwrap();
        let expanded = unsafe { object_vtable(object) }.unwrap();
        assert_eq!(expanded, short_shadow);
        assert_eq!(unsafe { *expanded.add(SWAP_CHAIN_PRESENT_INDEX) }, outer);
        assert_eq!(
            unsafe { *expanded.add(SWAP_CHAIN3_VTABLE_LEN - 1) },
            root_last_swap_chain3
        );
        assert_eq!(
            unsafe {
                load_object_function::<*mut c_void>(
                    object,
                    ShadowKind::SwapChain,
                    SWAP_CHAIN_PRESENT_INDEX,
                )
            },
            Some(root_present)
        );

        unsafe {
            *object.cast::<*mut *mut c_void>() = short_shadow;
        }
        unsafe {
            install_shadow_vtable(
                object,
                ShadowKind::SwapChain,
                SWAP_CHAIN4_VTABLE_LEN,
                &present_hook(),
            )
        }
        .unwrap();
        let expanded_from_restored_short = unsafe { object_vtable(object) }.unwrap();
        assert_eq!(
            unsafe { *expanded_from_restored_short.add(SWAP_CHAIN_PRESENT_INDEX) },
            outer
        );
        assert_eq!(
            unsafe { *expanded_from_restored_short.add(SWAP_CHAIN4_VTABLE_LEN - 1) },
            unsafe { *root.add(SWAP_CHAIN4_VTABLE_LEN - 1) }
        );
    }

    #[test]
    fn factory_expansion_installs_hooks_beyond_the_short_interface() {
        let root = leak_vtable(FACTORY4_VTABLE_LEN);
        let root_entries =
            unsafe { std::slice::from_raw_parts(root, FACTORY4_VTABLE_LEN) }.to_vec();
        let object = leak_object(root);
        let query_interface = fake_pointer(101);
        let create_swap_chain = fake_pointer(102);
        let create_for_hwnd = fake_pointer(103);
        let create_for_core_window = fake_pointer(104);
        let create_for_composition = fake_pointer(105);
        let factory1_hooks = [
            VtableHook {
                index: FACTORY_QUERY_INTERFACE_INDEX,
                replacement: query_interface,
                name: "test factory QueryInterface",
            },
            VtableHook {
                index: FACTORY_CREATE_SWAP_CHAIN_INDEX,
                replacement: create_swap_chain,
                name: "test factory CreateSwapChain",
            },
        ];
        let factory4_hooks = [
            VtableHook {
                index: FACTORY_QUERY_INTERFACE_INDEX,
                replacement: query_interface,
                name: "test factory QueryInterface",
            },
            VtableHook {
                index: FACTORY_CREATE_SWAP_CHAIN_INDEX,
                replacement: create_swap_chain,
                name: "test factory CreateSwapChain",
            },
            VtableHook {
                index: FACTORY_CREATE_SWAP_CHAIN_FOR_HWND_INDEX,
                replacement: create_for_hwnd,
                name: "test factory CreateSwapChainForHwnd",
            },
            VtableHook {
                index: FACTORY_CREATE_SWAP_CHAIN_FOR_CORE_WINDOW_INDEX,
                replacement: create_for_core_window,
                name: "test factory CreateSwapChainForCoreWindow",
            },
            VtableHook {
                index: FACTORY_CREATE_SWAP_CHAIN_FOR_COMPOSITION_INDEX,
                replacement: create_for_composition,
                name: "test factory CreateSwapChainForComposition",
            },
        ];

        unsafe {
            install_shadow_vtable(
                object,
                ShadowKind::Factory,
                FACTORY1_VTABLE_LEN,
                &factory1_hooks,
            )
        }
        .unwrap();
        let short_shadow = unsafe { object_vtable(object) }.unwrap();

        unsafe {
            install_shadow_vtable(
                object,
                ShadowKind::Factory,
                FACTORY4_VTABLE_LEN,
                &factory4_hooks,
            )
        }
        .unwrap();
        let expanded = unsafe { object_vtable(object) }.unwrap();

        assert_eq!(expanded, short_shadow);
        for (index, expected) in [
            (FACTORY_QUERY_INTERFACE_INDEX, query_interface),
            (FACTORY_CREATE_SWAP_CHAIN_INDEX, create_swap_chain),
            (FACTORY_CREATE_SWAP_CHAIN_FOR_HWND_INDEX, create_for_hwnd),
            (
                FACTORY_CREATE_SWAP_CHAIN_FOR_CORE_WINDOW_INDEX,
                create_for_core_window,
            ),
            (
                FACTORY_CREATE_SWAP_CHAIN_FOR_COMPOSITION_INDEX,
                create_for_composition,
            ),
        ] {
            assert_eq!(unsafe { *expanded.add(index) }, expected);
        }
        assert_eq!(
            unsafe { std::slice::from_raw_parts(root, FACTORY4_VTABLE_LEN) },
            root_entries
        );
    }

    #[test]
    fn supports_a_vtable_at_the_start_of_its_memory_region() {
        let root = leak_vtable_at_offset(0, SWAP_CHAIN4_VTABLE_LEN);
        let root_last_entry = unsafe { *root.add(SWAP_CHAIN4_VTABLE_LEN - 1) };
        let object = leak_object(root);

        unsafe {
            install_shadow_vtable(
                object,
                ShadowKind::SwapChain,
                SWAP_CHAIN_VTABLE_LEN,
                &present_hook(),
            )
        }
        .unwrap();

        let shadow = unsafe { object_vtable(object) }.unwrap();
        assert_ne!(shadow, root);
        assert_eq!(
            unsafe { *shadow.add(SWAP_CHAIN_PRESENT_INDEX) },
            present_pointer(test_unlock_present)
        );

        let record = unsafe { find_shadow_record(object, ShadowKind::SwapChain) }.unwrap();
        let generation = unsafe { &*record }.generations.load(Ordering::Acquire);
        assert!(!generation.is_null());
        let prefix_size = shadow as usize - unsafe { &*generation }.region_base;
        assert!(prefix_size >= mem::size_of::<*mut c_void>());
        assert!(unsafe { *shadow.sub(1) }.is_null());

        unsafe {
            install_shadow_vtable(
                object,
                ShadowKind::SwapChain,
                SWAP_CHAIN4_VTABLE_LEN,
                &present_hook(),
            )
        }
        .unwrap();
        assert_eq!(unsafe { object_vtable(object) }.unwrap(), shadow);
        assert_eq!(
            unsafe { *shadow.add(SWAP_CHAIN4_VTABLE_LEN - 1) },
            root_last_entry
        );
    }

    #[test]
    fn rejects_expansion_beyond_the_cloned_region_capacity() {
        let offset = TEST_REGION_SIZE - SWAP_CHAIN_VTABLE_LEN * mem::size_of::<*mut c_void>();
        let root = leak_vtable_at_offset(offset, SWAP_CHAIN_VTABLE_LEN);
        let object = leak_object(root);
        unsafe {
            install_shadow_vtable(
                object,
                ShadowKind::SwapChain,
                SWAP_CHAIN_VTABLE_LEN,
                &present_hook(),
            )
        }
        .unwrap();
        let short_shadow = unsafe { object_vtable(object) }.unwrap();

        let error = unsafe {
            install_shadow_vtable(
                object,
                ShadowKind::SwapChain,
                SWAP_CHAIN4_VTABLE_LEN,
                &present_hook(),
            )
        }
        .unwrap_err();

        assert!(error.contains("only has room"));
        assert_eq!(unsafe { object_vtable(object) }.unwrap(), short_shadow);
        let record = unsafe { find_shadow_record(object, ShadowKind::SwapChain) }.unwrap();
        assert_eq!(
            unsafe { &*record }.entry_count.load(Ordering::Acquire),
            SWAP_CHAIN_VTABLE_LEN
        );
    }

    #[test]
    fn dispatches_the_original_function_per_object() {
        let _guard = TEST_CHAIN_LOCK.lock().unwrap();
        reset_test_call_counts();
        let first_root = leak_vtable(SWAP_CHAIN_VTABLE_LEN);
        let second_root = leak_vtable(SWAP_CHAIN_VTABLE_LEN);
        unsafe {
            *first_root.add(SWAP_CHAIN_PRESENT_INDEX) = present_pointer(test_base_a_present);
            *second_root.add(SWAP_CHAIN_PRESENT_INDEX) = present_pointer(test_base_b_present);
        }
        let first = leak_object(first_root);
        let second = leak_object(second_root);

        unsafe {
            install_shadow_vtable(
                first,
                ShadowKind::SwapChain,
                SWAP_CHAIN_VTABLE_LEN,
                &present_hook(),
            )
        }
        .unwrap();
        unsafe {
            install_shadow_vtable(
                second,
                ShadowKind::SwapChain,
                SWAP_CHAIN_VTABLE_LEN,
                &present_hook(),
            )
        }
        .unwrap();

        assert_eq!(unsafe { call_present(first) }, S_OK_MINIMUM);
        assert_eq!(unsafe { call_present(second) }, S_OK_MINIMUM);
        assert_eq!(TEST_UNLOCK_CALLS.load(Ordering::Acquire), 2);
        assert_eq!(TEST_BASE_A_CALLS.load(Ordering::Acquire), 1);
        assert_eq!(TEST_BASE_B_CALLS.load(Ordering::Acquire), 1);
    }

    #[test]
    fn retires_a_record_before_the_same_object_address_is_reused() {
        let _guard = TEST_CHAIN_LOCK.lock().unwrap();
        reset_test_call_counts();
        let first_root = leak_vtable(SWAP_CHAIN_VTABLE_LEN);
        unsafe {
            *first_root.add(UNKNOWN_RELEASE_INDEX) = test_release_zero as *const () as *mut c_void;
            *first_root.add(SWAP_CHAIN_PRESENT_INDEX) = present_pointer(test_base_a_present);
        }
        let object = leak_object(first_root);
        let hooks = [
            VtableHook {
                index: UNKNOWN_RELEASE_INDEX,
                replacement: swap_chain_release_hook as *const () as *mut c_void,
                name: "test swap-chain Release",
            },
            VtableHook {
                index: SWAP_CHAIN_PRESENT_INDEX,
                replacement: present_pointer(test_unlock_present),
                name: "test Present",
            },
        ];

        unsafe {
            install_shadow_vtable(object, ShadowKind::SwapChain, SWAP_CHAIN_VTABLE_LEN, &hooks)
        }
        .unwrap();
        let first_shadow = unsafe { object_vtable(object) }.unwrap();
        let release: Release = unsafe { mem::transmute(*first_shadow.add(UNKNOWN_RELEASE_INDEX)) };
        assert_eq!(unsafe { release(object) }, 0);
        assert_eq!(TEST_RELEASE_CALLS.load(Ordering::Acquire), 1);

        let second_root = leak_vtable(SWAP_CHAIN_VTABLE_LEN);
        unsafe {
            *second_root.add(UNKNOWN_RELEASE_INDEX) = test_release_zero as *const () as *mut c_void;
            *second_root.add(SWAP_CHAIN_PRESENT_INDEX) = present_pointer(test_base_b_present);
            *object.cast::<*mut *mut c_void>() = second_root;
        }
        unsafe {
            install_shadow_vtable(object, ShadowKind::SwapChain, SWAP_CHAIN_VTABLE_LEN, &hooks)
        }
        .unwrap();

        assert_eq!(unsafe { call_present(object) }, S_OK_MINIMUM);
        assert_eq!(TEST_BASE_A_CALLS.load(Ordering::Acquire), 0);
        assert_eq!(TEST_BASE_B_CALLS.load(Ordering::Acquire), 1);
    }

    #[test]
    fn leaves_a_foreign_outer_vtable_in_control_without_recursive_rewrapping() {
        let _guard = TEST_CHAIN_LOCK.lock().unwrap();
        reset_test_call_counts();
        let root = leak_vtable(SWAP_CHAIN4_VTABLE_LEN);
        unsafe {
            *root.add(SWAP_CHAIN_PRESENT_INDEX) = present_pointer(test_base_present);
        }
        let object = leak_object(root);
        unsafe {
            install_shadow_vtable(
                object,
                ShadowKind::SwapChain,
                SWAP_CHAIN_VTABLE_LEN,
                &present_hook(),
            )
        }
        .unwrap();
        let shadow = unsafe { object_vtable(object) }.unwrap();
        let unlock = unsafe { *shadow.add(SWAP_CHAIN_PRESENT_INDEX) };

        let foreign = leak_vtable(SWAP_CHAIN4_VTABLE_LEN);
        unsafe {
            *foreign.add(SWAP_CHAIN_PRESENT_INDEX) = present_pointer(test_external_after_present);
            *object.cast::<*mut *mut c_void>() = foreign;
        }
        TEST_EXTERNAL_NEXT.store(unlock, Ordering::Release);
        unsafe {
            install_shadow_vtable(
                object,
                ShadowKind::SwapChain,
                SWAP_CHAIN4_VTABLE_LEN,
                &present_hook(),
            )
        }
        .unwrap();

        assert_eq!(unsafe { object_vtable(object) }.unwrap(), foreign);
        assert_eq!(unsafe { call_present(object) }, S_OK_MINIMUM);
        assert_eq!(TEST_EXTERNAL_CALLS.load(Ordering::Acquire), 1);
        assert_eq!(TEST_UNLOCK_CALLS.load(Ordering::Acquire), 1);
        assert_eq!(TEST_BASE_CALLS.load(Ordering::Acquire), 1);
    }

    #[test]
    fn rejects_an_original_entry_that_is_already_our_hook() {
        let root = leak_vtable(SWAP_CHAIN_VTABLE_LEN);
        unsafe {
            *root.add(SWAP_CHAIN_PRESENT_INDEX) = present_pointer(test_unlock_present);
        }
        let object = leak_object(root);

        let error = unsafe {
            install_shadow_vtable(
                object,
                ShadowKind::SwapChain,
                SWAP_CHAIN_VTABLE_LEN,
                &present_hook(),
            )
        }
        .unwrap_err();

        assert!(error.contains("already points at our replacement"));
        assert_eq!(unsafe { object_vtable(object) }.unwrap(), root);
    }
}
