//! The Windows keyboard: a TSF text service, loaded by Windows into every app.
//!
//! Rules for this crate:
//! - A panic must never leave it. Every entry point goes through [`guard`].
//! - Never hold a `RefCell` borrow while calling TSF: TSF calls back into us.
//! - Never log or store what the user types. The one exception is a suggestion the user picked
//!   (`settings::picks`): never in private windows, and the user can switch it off.

mod keys;
mod list_window;
mod mode_button;
mod old_box;
mod register;
mod service;

use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};

use windows::core::{implement, Interface, Ref, BOOL, GUID, HRESULT};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows::Win32::UI::TextServices::ITfTextInputProcessorEx;

pub const CLSID_KEYBOARD: GUID = GUID::from_u128(0x3c27f1dc4b614026a54839035208596e);
pub const GUID_PROFILE: GUID = GUID::from_u128(0x7f5a8d0699744867bb32197d20e9545f);
/// Marks the word being typed, so apps underline it.
pub(crate) const GUID_TYPING: GUID = GUID::from_u128(0xb1bdf0e69d6e4dee94d56e7da837aa7c);

/// Where Windows keeps "Shobdo types English now", for all apps together and until the user signs out.
pub(crate) const GUID_ENGLISH: GUID = GUID::from_u128(0x5e0c7a5f3f0b4c5e9d1ba4c2f6d87e13);

static MODULE: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

pub(crate) fn module() -> HMODULE {
    HMODULE(MODULE.load(std::sync::atomic::Ordering::Relaxed) as *mut c_void)
}

/// Runs `f`; a panic becomes `None` instead of taking the host app down.
pub(crate) fn guard<T>(f: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(f)).ok()
}

pub fn new_text_service() -> ITfTextInputProcessorEx {
    service::Service::default().into()
}

/// For `tests/`, where the keyboard is not installed.
#[doc(hidden)]
pub fn new_text_service_for_tests() -> ITfTextInputProcessorEx {
    service::Service::for_tests().into()
}

#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, outer: Ref<'_, windows::core::IUnknown>, iid: *const GUID, object: *mut *mut c_void) -> windows::core::Result<()> {
        if object.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe { *object = std::ptr::null_mut() };
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        match guard(new_text_service) {
            Some(service) => unsafe { service.query(iid, object).ok() },
            None => Err(E_FAIL.into()),
        }
    }

    fn LockServer(&self, _lock: BOOL) -> windows::core::Result<()> {
        Ok(())
    }
}

#[no_mangle]
extern "system" fn DllMain(module: HMODULE, reason: u32, _: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        MODULE.store(module.0 as isize, std::sync::atomic::Ordering::Relaxed);
    }
    true.into()
}

/// # Safety
/// Called by COM with valid pointers.
#[no_mangle]
unsafe extern "system" fn DllGetClassObject(clsid: *const GUID, iid: *const GUID, object: *mut *mut c_void) -> HRESULT {
    if clsid.is_null() || iid.is_null() || object.is_null() {
        return E_POINTER;
    }
    *object = std::ptr::null_mut();
    if *clsid != CLSID_KEYBOARD {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = Factory.into();
    factory.query(iid, object)
}

/// Always "no": unloading while a window class or callback of ours is still
/// known to Windows would crash the app. The cost is a few MB until it closes.
#[no_mangle]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}

#[no_mangle]
extern "system" fn DllRegisterServer() -> HRESULT {
    let result = guard(register::register).unwrap_or_else(|| Err(E_FAIL.into()));
    if result.is_err() {
        let _ = guard(register::unregister);
    }
    result.into()
}

#[no_mangle]
extern "system" fn DllUnregisterServer() -> HRESULT {
    guard(register::unregister).unwrap_or_else(|| Err(E_FAIL.into())).into()
}

#[cfg(test)]
mod tests {
    #[test]
    fn install_script_has_the_same_ids() {
        let script = include_str!("../../../dev.ps1");
        let tip = format!("0845:{{{:?}}}{{{:?}}}", super::CLSID_KEYBOARD, super::GUID_PROFILE);
        assert!(script.contains(&tip), "dev.ps1 must contain {tip}");
        assert_eq!(settings::TIP, tip);
    }
}
