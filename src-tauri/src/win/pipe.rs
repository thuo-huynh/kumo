//! Looking into a named pipe without reading from it.

use std::fs::File;
use std::os::windows::io::AsRawHandle;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Pipes::PeekNamedPipe;

pub fn waiting(pipe: &File) -> std::io::Result<bool> {
    let mut bytes = 0;
    unsafe {
        PeekNamedPipe(
            HANDLE(pipe.as_raw_handle()),
            None,
            0,
            None,
            Some(&mut bytes),
            None,
        )
    }
    .map_err(std::io::Error::other)?;
    Ok(bytes > 0)
}
