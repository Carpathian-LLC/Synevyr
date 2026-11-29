//! Who may use the daemon's named pipe on Windows. The daemon creates it so only its owner can
//! open it, and a client talks only to a pipe that its own user serves, so another account
//! that claims the pipe name first never receives a request or a key.

use std::ffi::c_void;
use std::io;
use std::os::windows::io::{AsHandle, AsRawHandle};
use std::ptr;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{
    EqualSid, GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY,
    TOKEN_USER, TokenUser,
};
use windows_sys::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};

/// Full access for the pipe's owner and nobody else, with inherited entries blocked.
const OWNER_ONLY: &str = "D:P(A;;GA;;;OW)";

/// Security attributes that admit only the pipe's owner, for creating the daemon's pipe.
pub struct OwnerOnly {
    descriptor: PSECURITY_DESCRIPTOR,
    attributes: SECURITY_ATTRIBUTES,
}

impl OwnerOnly {
    /// Builds the owner-only descriptor.
    ///
    /// # Errors
    ///
    /// Fails when Windows can't build the descriptor.
    pub fn new() -> io::Result<Self> {
        let sddl: Vec<u16> = OWNER_ONLY.encode_utf16().chain([0]).collect();
        let mut descriptor: PSECURITY_DESCRIPTOR = ptr::null_mut();
        // SAFETY: `sddl` is a NUL-terminated UTF-16 string that outlives the call, and
        // `descriptor` is a valid out pointer. Windows allocates the result; `Drop` frees it.
        let built = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &raw mut descriptor,
                ptr::null_mut(),
            )
        };
        if built == 0 {
            return Err(io::Error::last_os_error());
        }
        let length = u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).map_err(io::Error::other)?;
        let attributes = SECURITY_ATTRIBUTES {
            nLength: length,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        Ok(Self { descriptor, attributes })
    }

    /// The attributes as the raw pointer pipe creation takes. Valid while `self` lives.
    pub fn as_raw(&mut self) -> *mut c_void {
        self.attributes.lpSecurityDescriptor = self.descriptor;
        ptr::from_mut(&mut self.attributes).cast::<c_void>()
    }
}

impl Drop for OwnerOnly {
    fn drop(&mut self) {
        // SAFETY: `descriptor` came from ConvertStringSecurityDescriptorToSecurityDescriptorW,
        // which documents LocalFree as its release, and nothing uses it after this.
        unsafe { LocalFree(self.descriptor) };
    }
}

/// Whether the process serving `pipe` runs as the same user as this one.
///
/// # Errors
///
/// Fails when Windows can't name the serving process or read this process's own user.
pub fn served_by_current_user(pipe: &impl AsHandle) -> io::Result<bool> {
    let mut server_id = 0_u32;
    // SAFETY: the borrow keeps the pipe handle open, and `server_id` is a valid out pointer.
    let named = unsafe {
        GetNamedPipeServerProcessId(pipe.as_handle().as_raw_handle(), &raw mut server_id)
    };
    if named == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: no pointers; a null result is checked below.
    let server = Handle(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, server_id) });
    if server.0.is_null() {
        // Another account's process refuses even this query, which already answers the question.
        return Ok(false);
    }
    let Ok(theirs) = token_user(server.0) else {
        return Ok(false);
    };
    // SAFETY: the pseudo handle for this process needs no closing and is always valid.
    let ours = token_user(unsafe { GetCurrentProcess() })?;
    // SAFETY: both buffers hold a TOKEN_USER that GetTokenInformation filled, and each SID
    // points inside its own buffer, which lives until the end of this function.
    Ok(unsafe { EqualSid(sid(&theirs), sid(&ours)) } != 0)
}

/// Closes the handle it holds when dropped.
struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the handle is open, owned here, and closed exactly once.
            unsafe { CloseHandle(self.0) };
        }
    }
}

/// The `TOKEN_USER` of `process`, in a buffer aligned for it.
fn token_user(process: HANDLE) -> io::Result<Vec<u64>> {
    let mut raw: HANDLE = ptr::null_mut();
    // SAFETY: `process` is a valid process handle and `raw` a valid out pointer.
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &raw mut raw) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let token = Handle(raw);
    let mut needed = 0_u32;
    // SAFETY: a null buffer of length zero asks only for the size, written to `needed`.
    unsafe { GetTokenInformation(token.0, TokenUser, ptr::null_mut(), 0, &raw mut needed) };
    let bytes = usize::try_from(needed).map_err(io::Error::other)?;
    let mut buffer = vec![0_u64; bytes.div_ceil(size_of::<u64>())];
    // SAFETY: `buffer` holds at least `needed` bytes, aligned for TOKEN_USER's pointers.
    let read = unsafe {
        GetTokenInformation(
            token.0,
            TokenUser,
            buffer.as_mut_ptr().cast::<c_void>(),
            needed,
            &raw mut needed,
        )
    };
    if read == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(buffer)
}

/// The SID inside a `TOKEN_USER` buffer from [`token_user`].
fn sid(buffer: &[u64]) -> *mut c_void {
    // SAFETY: the caller passes a buffer GetTokenInformation filled with a TOKEN_USER.
    unsafe { (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid }
}
