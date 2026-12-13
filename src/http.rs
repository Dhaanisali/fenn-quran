use std::{ffi::c_void, io, mem, ptr};
use windows_sys::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);
impl Handle {
    fn new(pointer: *mut c_void) -> io::Result<Self> {
        if pointer.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(pointer))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
fn ok(result: i32) -> io::Result<()> {
    if result == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
pub fn get(host: &str, path: &str) -> Result<(u32, Vec<u8>), String> {
    if !matches!(
        host,
        "api.alquran.cloud" | "api.quran.com" | "quranenc.com" | "everyayah.com"
    ) {
        return Err("Unknown Quran provider.".into());
    }
    let host = wide(host);
    let path = wide(path);
    let agent = wide("Fenn-Quran/2.0");
    // All handles are confined to this blocking worker call. WinHTTP validates TLS.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            ptr::null(),
            ptr::null(),
            0,
        ))
        .map_err(|e| e.to_string())?;
        ok(WinHttpSetTimeouts(session.0, 8000, 12000, 15000, 15000)).map_err(|e| e.to_string())?;
        let connection = Handle::new(WinHttpConnect(session.0, host.as_ptr(), 443, 0))
            .map_err(|e| e.to_string())?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            ptr::null(),
            path.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))
        .map_err(|e| e.to_string())?;
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        ok(WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&raw const policy).cast(),
            mem::size_of::<u32>() as u32,
        ))
        .map_err(|e| e.to_string())?;
        ok(WinHttpSendRequest(
            request.0,
            ptr::null(),
            0,
            ptr::null(),
            0,
            0,
            0,
        ))
        .map_err(|e| e.to_string())?;
        ok(WinHttpReceiveResponse(request.0, ptr::null_mut())).map_err(|e| e.to_string())?;
        let mut status = 0u32;
        let mut size = 4u32;
        ok(WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            ptr::null(),
            (&raw mut status).cast(),
            &mut size,
            ptr::null_mut(),
        ))
        .map_err(|e| e.to_string())?;
        let mut body = Vec::new();
        if status == 200 {
            let mut chunk = [0u8; 8192];
            loop {
                let mut read = 0;
                ok(WinHttpReadData(
                    request.0,
                    chunk.as_mut_ptr().cast(),
                    chunk.len() as u32,
                    &mut read,
                ))
                .map_err(|e| e.to_string())?;
                if read == 0 {
                    break;
                }
                if body.len() + read as usize > 8 * 1024 * 1024 {
                    return Err("Quran provider response is too large.".into());
                }
                body.extend_from_slice(&chunk[..read as usize]);
            }
        }
        Ok((status, body))
    }
}
