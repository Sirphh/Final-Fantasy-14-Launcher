use super::*;
use std::io;
use std::{
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::ExitStatusExt,
    },
    process::ExitStatus,
};
use windows_sys::Win32::{
    Foundation::{ERROR_ELEVATION_REQUIRED, WAIT_OBJECT_0},
    System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
    UI::Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW},
};

pub struct WindowsChild(OwnedHandle);

impl WindowsChild {
    pub fn wait(&mut self) -> io::Result<ExitStatus> {
        let handle = self.0.as_raw_handle();
        let mut status = 0;
        // SAFETY: the owned process handle stays live and status is writable.
        if unsafe { WaitForSingleObject(handle, INFINITE) } != WAIT_OBJECT_0
            || unsafe { GetExitCodeProcess(handle, &mut status) } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(ExitStatus::from_raw(status))
    }
}

impl CommandSpec {
    pub fn spawn(&self) -> Result<WindowsChild, String> {
        let result = match self.command(Stdio::null()).spawn() {
            Ok(child) => Ok(WindowsChild(child.into())),
            // An installer with a requireAdministrator manifest needs the standard
            // Windows consent dialog. Never elevate Aethergate or a custom runner.
            Err(error)
                if error.raw_os_error() == Some(ERROR_ELEVATION_REQUIRED as i32)
                    && self.program.is_absolute()
                    && is_setup(&self.program)
                    && self.args.is_empty()
                    && self.env.is_empty() =>
            {
                self.open_installer()
            }
            Err(error) => Err(error),
        };
        result.map_err(|e| format!("Could not start {}: {e}", self.program.display()))
    }

    fn open_installer(&self) -> io::Result<WindowsChild> {
        let wide = |path: &Path| {
            path.as_os_str()
                .encode_wide()
                .chain([0])
                .collect::<Vec<_>>()
        };
        let file = wide(&self.program);
        let directory = wide(self.program.parent().ok_or(io::ErrorKind::InvalidInput)?);
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            lpFile: file.as_ptr(),
            lpDirectory: directory.as_ptr(),
            nShow: 1,
            ..Default::default()
        };
        // SAFETY: the terminated strings and structure remain valid until the
        // synchronous call returns. NOCLOSEPROCESS transfers the handle to us.
        if unsafe { ShellExecuteExW(&mut info) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if info.hProcess.is_null() {
            return Err(io::Error::other("Windows returned no installer process"));
        }
        Ok(WindowsChild(unsafe {
            OwnedHandle::from_raw_handle(info.hProcess)
        }))
    }
}
