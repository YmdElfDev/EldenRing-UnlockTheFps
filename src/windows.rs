use std::{
    ffi::{OsString, c_void},
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    ptr,
    sync::atomic::{AtomicPtr, Ordering},
};

pub type Module = *mut c_void;
pub type Handle = *mut c_void;
pub type ThreadStart = unsafe extern "system" fn(*mut c_void) -> u32;

const PAGE_EXECUTE_READWRITE: u32 = 0x40;
const GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT: u32 = 0x0000_0002;
const GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS: u32 = 0x0000_0004;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CloseHandle(object: Handle) -> i32;
    fn CreateThread(
        thread_attributes: *const c_void,
        stack_size: usize,
        start_address: Option<ThreadStart>,
        parameter: *mut c_void,
        creation_flags: u32,
        thread_id: *mut u32,
    ) -> Handle;
    fn DisableThreadLibraryCalls(module: Module) -> i32;
    fn FlushInstructionCache(process: Handle, base_address: *const c_void, size: usize) -> i32;
    fn GetCurrentProcess() -> Handle;
    fn GetModuleFileNameW(module: Module, filename: *mut u16, size: u32) -> u32;
    fn GetModuleHandleExW(
        flags: u32,
        module_name_or_address: *const u16,
        module: *mut Module,
    ) -> i32;
    fn GetModuleHandleW(module_name: *const u16) -> Module;
    fn Sleep(milliseconds: u32);
    fn VirtualProtect(
        address: *mut c_void,
        size: usize,
        new_protect: u32,
        old_protect: *mut u32,
    ) -> i32;
}

pub unsafe fn disable_thread_notifications(module: Module) {
    let _ = unsafe { DisableThreadLibraryCalls(module) };
}

pub unsafe fn spawn_thread(start: ThreadStart) -> bool {
    let handle = unsafe {
        CreateThread(
            ptr::null(),
            0,
            Some(start),
            ptr::null_mut(),
            0,
            ptr::null_mut(),
        )
    };
    if handle.is_null() {
        return false;
    }

    let _ = unsafe { CloseHandle(handle) };
    true
}

pub fn sleep(milliseconds: u32) {
    unsafe { Sleep(milliseconds) };
}

pub unsafe fn main_module() -> Result<Module, String> {
    let module = unsafe { GetModuleHandleW(ptr::null()) };
    if module.is_null() {
        Err("GetModuleHandleW(NULL) failed".to_owned())
    } else {
        Ok(module)
    }
}

pub unsafe fn address_is_in_module(address: *const c_void, module_name: &str) -> bool {
    if address.is_null() {
        return false;
    }

    let wide_name = module_name
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect::<Vec<_>>();
    let expected = unsafe { GetModuleHandleW(wide_name.as_ptr()) };
    if expected.is_null() {
        return false;
    }

    let mut actual = ptr::null_mut();
    let flags =
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    unsafe {
        GetModuleHandleExW(flags, address.cast::<u16>(), &mut actual) != 0 && actual == expected
    }
}

pub unsafe fn module_path(module: Module) -> Result<PathBuf, String> {
    let mut capacity = 512usize;

    loop {
        let mut buffer = vec![0u16; capacity];
        let length = unsafe { GetModuleFileNameW(module, buffer.as_mut_ptr(), capacity as u32) };
        if length == 0 {
            return Err("GetModuleFileNameW failed".to_owned());
        }
        if (length as usize) < capacity - 1 {
            buffer.truncate(length as usize);
            return Ok(PathBuf::from(OsString::from_wide(&buffer)));
        }

        capacity *= 2;
        if capacity > 32_768 {
            return Err("module path exceeds the Windows path limit".to_owned());
        }
    }
}

pub unsafe fn write_memory(address: *mut u8, bytes: &[u8]) -> Result<(), String> {
    if address.is_null() || bytes.is_empty() {
        return Err("invalid memory patch range".to_owned());
    }

    let mut old_protect = 0u32;
    if unsafe {
        VirtualProtect(
            address.cast(),
            bytes.len(),
            PAGE_EXECUTE_READWRITE,
            &mut old_protect,
        )
    } == 0
    {
        return Err("VirtualProtect(PAGE_EXECUTE_READWRITE) failed".to_owned());
    }

    unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), address, bytes.len()) };
    let process = unsafe { GetCurrentProcess() };
    let flush_ok = unsafe { FlushInstructionCache(process, address.cast(), bytes.len()) } != 0;

    let mut ignored = 0u32;
    let restore_ok =
        unsafe { VirtualProtect(address.cast(), bytes.len(), old_protect, &mut ignored) } != 0;

    if !flush_ok {
        return Err("FlushInstructionCache failed after applying the patch".to_owned());
    }
    if !restore_ok {
        return Err("VirtualProtect failed to restore page protection".to_owned());
    }

    Ok(())
}

pub unsafe fn write_pointer(address: *mut *mut c_void, value: *mut c_void) -> Result<(), String> {
    unsafe { write_memory(address.cast(), &usize::to_ne_bytes(value as usize)) }
}

pub unsafe fn compare_exchange_pointer(
    address: *mut *mut c_void,
    expected: *mut c_void,
    replacement: *mut c_void,
) -> Result<bool, String> {
    if address.is_null() || !address.is_aligned() {
        return Err("invalid atomic pointer slot".to_owned());
    }
    let atomic = unsafe { AtomicPtr::from_ptr(address) };
    Ok(atomic
        .compare_exchange(expected, replacement, Ordering::AcqRel, Ordering::Acquire)
        .is_ok())
}
