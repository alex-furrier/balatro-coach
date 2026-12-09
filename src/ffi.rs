//! Panic-safe C ABI for calling `balatro-coach` from LuaJIT FFI.

use std::cell::RefCell;
use std::ffi::{c_char, c_void, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

use balatro_coach_obs::json_input::build_from_public_json_with_joker_moves;
use serde_json::Value;

use crate::advisor::{advise, JokerMoveTracker};
use crate::hint::{format_advice, format_cash_out, format_unsupported, is_round_eval};
use crate::onnx_policy::OnnxPolicy;

struct CoachHandle {
    policy: OnnxPolicy,
    tracker: JokerMoveTracker,
}

thread_local! {
    static LAST_ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn set_last_error(err: Option<String>) { LAST_ERROR.with(|slot| *slot.borrow_mut() = err); }

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() { format!("panic: {s}") }
    else if let Some(s) = payload.downcast_ref::<String>() { format!("panic: {s}") }
    else { "panic: unknown payload".to_string() }
}

fn to_c_string(s: String) -> Result<*mut c_char, String> {
    CString::new(s).map(CString::into_raw).map_err(|e| format!("cstring conversion failed: {e}"))
}

unsafe fn cstr_to_str<'a>(ptr: *const c_char, name: &str) -> Result<&'a str, String> {
    if ptr.is_null() { return Err(format!("{name} is null")); }
    CStr::from_ptr(ptr).to_str().map_err(|e| format!("{name} is not valid UTF-8: {e}"))
}

/// Load an SP320M ONNX policy model. Returns an opaque handle or null on failure.
#[no_mangle]
pub unsafe extern "C" fn balatro_coach_init(weights_path: *const c_char) -> *mut c_void {
    set_last_error(None);
    let res = catch_unwind(AssertUnwindSafe(|| -> Result<*mut c_void, String> {
        let path = cstr_to_str(weights_path, "weights_path")?;
        let policy = OnnxPolicy::load(Path::new(path))?;
        let handle = CoachHandle {
            policy,
            tracker: JokerMoveTracker::default(),
        };
        Ok(Box::into_raw(Box::new(handle)) as *mut c_void)
    }));
    match res {
        Ok(Ok(ptr)) => ptr,
        Ok(Err(e)) => {
            set_last_error(Some(e));
            std::ptr::null_mut()
        }
        Err(p) => {
            set_last_error(Some(panic_message(p)));
            std::ptr::null_mut()
        }
    }
}

/// Score a `public_hand.json` string and return a newly allocated `policy_hint.json` C string.
/// Caller must free non-null return values with `balatro_coach_free_string`.
#[no_mangle]
pub unsafe extern "C" fn balatro_coach_advise(
    handle: *mut c_void,
    request_json: *const c_char,
    top_k: u32,
) -> *mut c_char {
    set_last_error(None);
    let res = catch_unwind(AssertUnwindSafe(|| -> Result<*mut c_char, String> {
        let raw = cstr_to_str(request_json, "request_json")?;
        let payload: Value =
            serde_json::from_str(raw).map_err(|e| format!("invalid request json: {e}"))?;
        let hint = if is_round_eval(&payload) {
            if !handle.is_null() {
                let state = &mut *(handle as *mut CoachHandle);
                state.tracker.reset();
            }
            format_cash_out(raw, &payload)
        } else {
            if handle.is_null() {
                return Err("policy handle is null".into());
            }
            let state = &mut *(handle as *mut CoachHandle);
            let joker_moves = state.tracker.observe(&payload);
            match build_from_public_json_with_joker_moves(&payload, joker_moves) {
                Ok(bundle) => match advise(&mut state.policy, &bundle, (top_k as usize).max(1)) {
                    Ok(advice) => format_advice(&advice, &payload, raw),
                    Err(e) => format_unsupported(raw, &payload, &e),
                },
                Err(e) => format_unsupported(raw, &payload, &e),
            }
        };
        let json = serde_json::to_string(&hint).map_err(|e| format!("serialize hint: {e}"))?;
        to_c_string(json)
    }));
    match res {
        Ok(Ok(ptr)) => ptr,
        Ok(Err(e)) => {
            set_last_error(Some(e));
            std::ptr::null_mut()
        }
        Err(p) => {
            set_last_error(Some(panic_message(p)));
            std::ptr::null_mut()
        }
    }
}

/// Free a string previously returned by `balatro_coach_advise` or `balatro_coach_last_error`.
#[no_mangle]
pub unsafe extern "C" fn balatro_coach_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| drop(CString::from_raw(ptr))));
    }
}

/// Destroy a policy handle returned by `balatro_coach_init`.
#[no_mangle]
pub unsafe extern "C" fn balatro_coach_destroy(handle: *mut c_void) {
    if !handle.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            drop(Box::from_raw(handle as *mut CoachHandle))
        }));
    }
}

/// Return the last thread-local error message as a newly allocated C string, or null if none.
#[no_mangle]
pub extern "C" fn balatro_coach_last_error() -> *mut c_char {
    LAST_ERROR.with(|slot| match slot.borrow().as_deref() {
        Some(msg) => CString::new(msg.replace('\0', " "))
            .map(CString::into_raw)
            .unwrap_or(std::ptr::null_mut()),
        None => std::ptr::null_mut(),
    })
}
