use crate::input::wide;
use std::{io, os::windows::ffi::OsStrExt, path::Path, ptr::null_mut};
use windows_sys::Win32::{Foundation::*, System::Registry::*};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "WinCorrect";
pub const ARG: &str = "--startup";

fn command(path: &Path) -> Vec<u16> {
    let mut value = vec![b'"' as u16];
    value.extend(path.as_os_str().encode_wide());
    value.extend(wide(&format!("\" {ARG}")));
    value
}

// The registry is the source of truth. Never overwrite another program's value.
fn registered() -> io::Result<Option<Vec<u16>>> {
    let mut buf = vec![0u16; 512];
    let mut bytes = (buf.len() * 2) as u32;
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(RUN).as_ptr(),
            wide(NAME).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    match code {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
        ERROR_SUCCESS => {
            buf.truncate(bytes as usize / 2);
            Ok(Some(buf))
        }
        _ => Err(io::Error::from_raw_os_error(code as i32)),
    }
}

pub fn enabled() -> io::Result<bool> {
    Ok(registered()?.as_ref() == Some(&command(&std::env::current_exe()?)))
}

pub fn set(on: bool) -> io::Result<()> {
    let value = command(&std::env::current_exe()?);
    let existing = registered()?;
    if let Some(old) = existing.as_ref() {
        if old != &value {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists,
                "Another startup entry named WinCorrect already exists. Disable it in the original copy first."));
        }
    }
    if on == existing.is_some() {
        return Ok(());
    }
    if on && value.len() > 260 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Move WinCorrect to a shorter folder path first.",
        ));
    }
    let code = unsafe {
        if on {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                wide(RUN).as_ptr(),
                wide(NAME).as_ptr(),
                REG_SZ,
                value.as_ptr().cast(),
                (value.len() * 2) as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(NAME).as_ptr())
        }
    };
    if code != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(code as i32));
    }
    Ok(())
}

#[test]
fn quoted_sign_in_command() {
    assert_eq!(
        command(Path::new(r"C:\My apps\स्वर\WinCorrect.exe")),
        wide(r#""C:\My apps\स्वर\WinCorrect.exe" --startup"#)
    );
}
