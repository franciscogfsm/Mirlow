//! Start with Windows: a value under the user's Run key, which Windows reads
//! at sign-in. Mirlow then waits in the tray until a phone connects.

/// Passed on the command line Windows runs at sign-in.
const FLAG: &str = "--autostart";

/// True when Windows opened Mirlow at sign-in, rather than the user.
pub fn launched() -> bool {
    std::env::args().any(|arg| arg == FLAG)
}

#[cfg(windows)]
pub fn set(enabled: bool) -> Result<(), String> {
    use windows::core::w;
    use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows::Win32::System::Registry::{
        RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
    };
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let name = w!("Mirlow");
    let status = if enabled {
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        let command: Vec<u16> = format!("\"{}\" {FLAG}", exe.display())
            .encode_utf16()
            .chain(Some(0))
            .collect();
        // SAFETY: `command` is a live, NUL-terminated UTF-16 buffer of the given byte length.
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key,
                name,
                REG_SZ.0,
                Some(command.as_ptr().cast()),
                (command.len() * 2) as u32,
            )
        }
    } else {
        // SAFETY: constant, NUL-terminated strings.
        match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, name) } {
            ERROR_FILE_NOT_FOUND => return Ok(()),
            status => status,
        }
    };
    status.ok().map_err(|error| error.to_string())
}

#[cfg(not(windows))]
pub fn set(_enabled: bool) -> Result<(), String> {
    Ok(())
}
