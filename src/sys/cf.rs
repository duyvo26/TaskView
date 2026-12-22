//! Minimal CoreFoundation FFI helpers shared by the IOKit and IOHID readers.
//!
//! Only the handful of functions needed for property lookups are declared.
//! Every object created with a Create/Copy function is wrapped in [`CfOwned`]
//! so it is released exactly once.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr;

use libc::{c_double, c_long};

pub type CFTypeRef = *const c_void;
pub type CFAllocatorRef = *const c_void;
pub type CFStringRef = *const c_void;
pub type CFDictionaryRef = *const c_void;
pub type CFMutableDictionaryRef = *mut c_void;
pub type CFArrayRef = *const c_void;
pub type CFNumberRef = *const c_void;
pub type CFIndex = isize;
pub type CFBoolean = u8;
pub type CFTypeID = usize;

/// `NULL` selects the default allocator.
pub const CF_ALLOCATOR_DEFAULT: CFAllocatorRef = ptr::null();
pub const CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
pub const CF_NUMBER_SINT32_TYPE: c_int = 3;
pub const CF_NUMBER_DOUBLE_TYPE: c_int = 13;

/// Opaque type for CoreFoundation callback tables exported as data symbols.
#[repr(C)]
pub struct CFOpaque {
    _private: [u8; 0],
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    pub fn CFRelease(cf: CFTypeRef);
    pub fn CFRetain(cf: CFTypeRef) -> CFTypeRef;
    pub fn CFGetTypeID(cf: CFTypeRef) -> CFTypeID;
    pub fn CFStringGetTypeID() -> CFTypeID;
    pub fn CFDictionaryGetTypeID() -> CFTypeID;
    pub fn CFNumberGetTypeID() -> CFTypeID;
    pub fn CFArrayGetTypeID() -> CFTypeID;

    pub fn CFStringCreateWithCString(
        alloc: CFAllocatorRef,
        c_str: *const c_char,
        encoding: u32,
    ) -> CFStringRef;
    pub fn CFStringGetCString(
        string: CFStringRef,
        buffer: *mut c_char,
        buffer_size: CFIndex,
        encoding: u32,
    ) -> CFBoolean;
    pub fn CFStringGetLength(string: CFStringRef) -> CFIndex;
    pub fn CFStringGetMaximumSizeForEncoding(length: CFIndex, encoding: u32) -> CFIndex;

    pub fn CFDictionaryCreate(
        alloc: CFAllocatorRef,
        keys: *const *const c_void,
        values: *const *const c_void,
        num_values: CFIndex,
        key_callbacks: *const CFOpaque,
        value_callbacks: *const CFOpaque,
    ) -> CFDictionaryRef;
    pub fn CFDictionaryGetValue(dictionary: CFDictionaryRef, key: *const c_void) -> *const c_void;

    pub fn CFArrayGetCount(array: CFArrayRef) -> CFIndex;
    pub fn CFArrayGetValueAtIndex(array: CFArrayRef, index: CFIndex) -> *const c_void;

    pub fn CFNumberCreate(
        alloc: CFAllocatorRef,
        the_type: c_int,
        value_ptr: *const c_void,
    ) -> CFNumberRef;
    pub fn CFNumberGetValue(
        number: CFNumberRef,
        the_type: c_int,
        value_ptr: *mut c_void,
    ) -> CFBoolean;

    pub static kCFTypeDictionaryKeyCallBacks: CFOpaque;
    pub static kCFTypeDictionaryValueCallBacks: CFOpaque;
}

/// RAII guard around a retained CoreFoundation object.
#[derive(Debug)]
pub struct CfOwned(pub CFTypeRef);

impl CfOwned {
    /// Takes ownership of a +1 retained reference. Returns `None` for NULL.
    ///
    /// # Safety
    /// `ptr` must be a valid CoreFoundation object owned by the caller.
    pub unsafe fn from_owned(ptr: CFTypeRef) -> Option<Self> {
        if ptr.is_null() { None } else { Some(Self(ptr)) }
    }

    /// Wraps a borrowed reference by retaining it first.
    ///
    /// # Safety
    /// `ptr` must be NULL or point to a live CoreFoundation object.
    pub unsafe fn from_borrowed(ptr: CFTypeRef) -> Option<Self> {
        if ptr.is_null() {
            None
        } else {
            unsafe { CFRetain(ptr) };
            Some(Self(ptr))
        }
    }

    pub fn as_type_ref(&self) -> CFTypeRef {
        self.0
    }

    pub fn is_kind(&self, type_id_fn: unsafe extern "C" fn() -> CFTypeID) -> bool {
        // SAFETY: self.0 is a live CoreFoundation object.
        unsafe { CFGetTypeID(self.0) == type_id_fn() }
    }
}

impl Drop for CfOwned {
    fn drop(&mut self) {
        // SAFETY: we own one reference, released exactly once here.
        unsafe { CFRelease(self.0) };
    }
}

/// Creates a `CFString` from a Rust string. Caller owns the result.
pub fn cfstring(text: &str) -> Option<CfOwned> {
    let cstr = CString::new(text).ok()?;
    // SAFETY: cstr is NUL terminated and lives for the duration of the call.
    let ptr = unsafe {
        CFStringCreateWithCString(CF_ALLOCATOR_DEFAULT, cstr.as_ptr(), CF_STRING_ENCODING_UTF8)
    };
    // SAFETY: Create rule, non-null pointer is owned.
    unsafe { CfOwned::from_owned(ptr) }
}

/// Creates a `CFNumber` holding an `i32`. Caller owns the result.
pub fn cfnumber_i32(value: i32) -> Option<CfOwned> {
    // SAFETY: pointer to a live i32 for the duration of the call.
    let ptr = unsafe {
        CFNumberCreate(
            CF_ALLOCATOR_DEFAULT,
            CF_NUMBER_SINT32_TYPE,
            &value as *const i32 as *const c_void,
        )
    };
    // SAFETY: Create rule, non-null pointer is owned.
    unsafe { CfOwned::from_owned(ptr) }
}

/// Copies a `CFString` into a Rust `String`.
///
/// # Safety
/// `string` must be NULL or a valid `CFStringRef`.
pub unsafe fn cfstring_to_string(string: CFStringRef) -> Option<String> {
    if string.is_null() {
        return None;
    }
    // SAFETY: type checked before reading.
    if unsafe { CFGetTypeID(string) } != unsafe { CFStringGetTypeID() } {
        return None;
    }
    let len = unsafe { CFStringGetLength(string) };
    let max = unsafe { CFStringGetMaximumSizeForEncoding(len, CF_STRING_ENCODING_UTF8) };
    if max < 0 || max > 64 * 1024 {
        return None;
    }
    let mut buf = vec![0u8; max as usize + 1];
    // SAFETY: buf is large enough for the UTF-8 conversion plus NUL terminator.
    let ok = unsafe {
        CFStringGetCString(
            string,
            buf.as_mut_ptr() as *mut c_char,
            buf.len() as CFIndex,
            CF_STRING_ENCODING_UTF8,
        )
    };
    if ok == 0 {
        return None;
    }
    // SAFETY: CFStringGetCString NUL terminates on success.
    let cstr = unsafe { CStr::from_ptr(buf.as_ptr() as *const c_char) };
    cstr.to_str().ok().map(|s| s.to_owned())
}

/// Reads a numeric `CFNumber` as `f64` (CoreFoundation converts between number types).
///
/// # Safety
/// `number` must be NULL or a valid `CFNumberRef`.
pub unsafe fn cfnumber_to_f64(number: CFNumberRef) -> Option<f64> {
    if number.is_null() {
        return None;
    }
    // SAFETY: type checked before reading.
    if unsafe { CFGetTypeID(number) } != unsafe { CFNumberGetTypeID() } {
        return None;
    }
    let mut value: c_double = 0.0;
    // SAFETY: value is a valid f64 destination for kCFNumberDoubleType.
    let ok = unsafe {
        CFNumberGetValue(
            number,
            CF_NUMBER_DOUBLE_TYPE,
            &mut value as *mut c_double as *mut c_void,
        )
    };
    if ok != 0 { Some(value) } else { None }
}

/// Looks up a borrowed value inside a dictionary and returns it as `f64`.
///
/// # Safety
/// `dict` must be a valid `CFDictionaryRef`, `key` a valid `CFStringRef`.
pub unsafe fn dict_get_f64(dict: CFDictionaryRef, key: CFStringRef) -> Option<f64> {
    // SAFETY: both arguments are valid CoreFoundation objects.
    let value = unsafe { CFDictionaryGetValue(dict, key) };
    // SAFETY: CFDictionaryGetValue returns a borrowed CFNumber or NULL.
    unsafe { cfnumber_to_f64(value as CFNumberRef) }
}

/// Looks up a borrowed value inside a dictionary and returns it as `String`.
///
/// # Safety
/// `dict` must be a valid `CFDictionaryRef`, `key` a valid `CFStringRef`.
pub unsafe fn dict_get_string(dict: CFDictionaryRef, key: CFStringRef) -> Option<String> {
    // SAFETY: both arguments are valid CoreFoundation objects.
    let value = unsafe { CFDictionaryGetValue(dict, key) };
    // SAFETY: CFDictionaryGetValue returns a borrowed CFString or NULL.
    unsafe { cfstring_to_string(value as CFStringRef) }
}

/// Convenience for reading a `c_long` sized value from a `CFNumber`.
///
/// # Safety
/// `number` must be NULL or a valid `CFNumberRef`.
#[allow(dead_code)]
pub unsafe fn cfnumber_to_long(number: CFNumberRef) -> Option<c_long> {
    if number.is_null() {
        return None;
    }
    let mut value: c_long = 0;
    // SAFETY: kCFNumberLongType is 10 on 64-bit Darwin; let CoreFoundation convert.
    let ok = unsafe { CFNumberGetValue(number, 10, &mut value as *mut c_long as *mut c_void) };
    if ok != 0 { Some(value) } else { None }
}
