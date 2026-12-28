use super::*;
use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::{ERROR_NO_MORE_FILES, FILETIME, GetLastError, INVALID_HANDLE_VALUE},
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
        RemoteDesktop::ProcessIdToSessionId,
        Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    },
};

fn session(pid: u32) -> Option<u32> {
    let mut id = 0;
    // SAFETY: the output pointer is valid for the entire call.
    (unsafe { ProcessIdToSessionId(pid, &mut id) } != 0).then_some(id)
}

fn process(pid: u32) -> Option<(Identity, Duration)> {
    // SAFETY: OpenProcess returns a new owned handle or null. No write access is requested.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
    let mut start = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: handle remains live and all four output buffers are distinct.
    if unsafe {
        GetProcessTimes(
            handle.as_raw_handle(),
            &mut start,
            &mut exit,
            &mut kernel,
            &mut user,
        )
    } == 0
    {
        return None;
    }
    let start_ticks = (u64::from(start.dwHighDateTime) << 32) | u64::from(start.dwLowDateTime);
    // FILETIME counts 100 ns intervals since 1601.
    let since_epoch = start_ticks.saturating_sub(116_444_736_000_000_000);
    let started = Duration::from_secs(since_epoch / 10_000_000);
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .saturating_sub(started);
    Some((Identity { pid, start_ticks }, elapsed))
}

pub fn observe(known: Option<Identity>) -> Observation {
    let Some(current) = session(std::process::id()) else {
        return Observation::Unavailable;
    };
    // SAFETY: a process snapshot is a new owned handle unless the API reports failure.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Observation::Unavailable;
    }
    let snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot) };
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut result = Observation::Absent;
    // SAFETY: both enumeration calls use the live snapshot and a correctly sized entry.
    let mut more = unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut entry) };
    while more != 0 {
        let name = &entry.szExeFile[..entry
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.szExeFile.len())];
        if matches!(name.len(), 9 | 14) {
            let name = String::from_utf16_lossy(name);
            let pid = entry.th32ProcessID;
            if (name.eq_ignore_ascii_case("ffxiv_dx11.exe")
                || name.eq_ignore_ascii_case("ffxiv.exe"))
                && session(pid) == Some(current)
            {
                match process(pid) {
                    Some((id, _)) if known == Some(id) => {
                        return Observation::Found(id, Duration::ZERO);
                    }
                    Some((id, age)) => result = Observation::Found(id, age),
                    None if result == Observation::Absent => result = Observation::Unavailable,
                    _ => {}
                }
            }
        }
        more = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) };
    }
    if unsafe { GetLastError() } == ERROR_NO_MORE_FILES {
        result
    } else {
        Observation::Unavailable
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identifies_the_current_process_without_a_game() {
        let pid = std::process::id();
        assert!(session(pid).is_some());
        let (id, _) = process(pid).unwrap();
        assert_eq!(id.pid, pid);
        assert_ne!(id.start_ticks, 0);
        assert_eq!(process(pid).unwrap().0, id);
    }
}
