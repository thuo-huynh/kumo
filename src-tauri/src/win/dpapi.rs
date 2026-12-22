//! DPAPI: encryption only the signed-in Windows user can undo.

use windows::core::PCWSTR;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};

use crate::error::{AppError, Code, Result};

fn blob(bytes: &[u8]) -> Result<CRYPT_INTEGER_BLOB> {
    Ok(CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(bytes.len())
            .map_err(|_| AppError::new(Code::Internal, "Too large to encrypt"))?,
        // Not written to: the field is only mutable because the type is shared with output.
        pbData: bytes.as_ptr().cast_mut(),
    })
}

/// Copies what DPAPI allocated and frees it.
///
/// # Safety
/// `out` must be a blob DPAPI has just filled.
unsafe fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
    LocalFree(Some(HLOCAL(out.pbData.cast())));
    bytes
}

fn failed(error: windows::core::Error) -> AppError {
    AppError::new(Code::Internal, format!("DPAPI: {error}"))
}

pub fn protect(plain: &[u8]) -> Result<Vec<u8>> {
    let input = blob(plain)?;
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: `input` borrows `plain` for the call, and `out` is taken only on success.
    unsafe {
        CryptProtectData(
            &input,
            PCWSTR::null(),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )
        .map_err(failed)?;
        Ok(take(out))
    }
}

pub fn unprotect(sealed: &[u8]) -> Result<Vec<u8>> {
    let input = blob(sealed)?;
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: as in `protect`.
    unsafe {
        CryptUnprotectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )
        .map_err(failed)?;
        Ok(take(out))
    }
}
