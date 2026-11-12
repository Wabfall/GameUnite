//! Windows: job objects, process list, closing windows.

use std::io;
use std::os::windows::io::AsRawHandle;
use std::path::PathBuf;
use std::process::Child;
use windows::core::{BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectBasicProcessIdList,
    QueryInformationJobObject, TerminateJobObject,
};
use windows::Win32::System::Threading::{
    OpenProcess, OpenThread, QueryFullProcessImageNameW, ResumeThread, TerminateProcess,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    THREAD_SUSPEND_RESUME,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
};

/// A job object holding a game's processes. Without `KILL_ON_JOB_CLOSE`: closing it
/// (or GameUnite crashing) leaves the game running.
/// Lets a process started with `CREATE_SUSPENDED` run.
pub fn resume(pid: u32) -> io::Result<()> {
    let snap =
        unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) }.map_err(io::Error::other)?;
    let mut e: THREADENTRY32 = unsafe { std::mem::zeroed() };
    e.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
    let mut found = false;
    let mut ok = unsafe { Thread32First(snap, &mut e) }.is_ok();
    while ok {
        if e.th32OwnerProcessID == pid {
            if let Ok(thread) = unsafe { OpenThread(THREAD_SUSPEND_RESUME, false, e.th32ThreadID) }
            {
                unsafe { ResumeThread(thread) };
                let _ = unsafe { CloseHandle(thread) };
                found = true;
            }
        }
        ok = unsafe { Thread32Next(snap, &mut e) }.is_ok();
    }
    let _ = unsafe { CloseHandle(snap) };
    if found {
        Ok(())
    } else {
        Err(io::Error::other("no thread to resume"))
    }
}

pub struct Job(isize);

impl Job {
    pub fn new() -> io::Result<Self> {
        let h = unsafe { CreateJobObjectW(None, PCWSTR::null()) }.map_err(io::Error::other)?;
        Ok(Self(h.0 as isize))
    }

    fn handle(&self) -> HANDLE {
        HANDLE(self.0 as *mut _)
    }

    pub fn assign(&self, child: &Child) -> io::Result<()> {
        unsafe { AssignProcessToJobObject(self.handle(), HANDLE(child.as_raw_handle())) }
            .map_err(io::Error::other)
    }

    /// Processes still alive in the job.
    pub fn pids(&self) -> Vec<u32> {
        #[repr(C)]
        struct List {
            assigned: u32,
            listed: u32,
            ids: [usize; 512],
        }
        let mut list = List {
            assigned: 0,
            listed: 0,
            ids: [0; 512],
        };
        let r = unsafe {
            QueryInformationJobObject(
                Some(self.handle()),
                JobObjectBasicProcessIdList,
                &mut list as *mut List as *mut _,
                std::mem::size_of::<List>() as u32,
                None,
            )
        };
        if r.is_err() && list.listed == 0 {
            return Vec::new();
        }
        list.ids[..(list.listed as usize).min(512)]
            .iter()
            .map(|&p| p as u32)
            .collect()
    }

    pub fn terminate(&self) {
        let _ = unsafe { TerminateJobObject(self.handle(), 1) };
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.handle()) };
    }
}

fn snapshot() -> Vec<PROCESSENTRY32W> {
    let mut out = Vec::new();
    let Ok(snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return out;
    };
    let mut e: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut ok = unsafe { Process32FirstW(snap, &mut e) }.is_ok();
    while ok {
        out.push(e);
        ok = unsafe { Process32NextW(snap, &mut e) }.is_ok();
    }
    let _ = unsafe { CloseHandle(snap) };
    out
}

/// `(pid, executable file name)` of every process.
pub fn process_names() -> Vec<(u32, String)> {
    snapshot()
        .iter()
        .map(|e| {
            let len = e
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(e.szExeFile.len());
            (
                e.th32ProcessID,
                String::from_utf16_lossy(&e.szExeFile[..len]),
            )
        })
        .collect()
}

fn image_path(pid: u32) -> Option<PathBuf> {
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let r = unsafe {
        QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
    };
    let _ = unsafe { CloseHandle(h) };
    r.ok()?;
    Some(PathBuf::from(String::from_utf16_lossy(
        &buf[..len as usize],
    )))
}

/// `(pid, full executable path)` of every process this user may query.
pub fn processes() -> Vec<(u32, PathBuf)> {
    snapshot()
        .iter()
        .filter(|e| e.th32ProcessID != 0)
        .filter_map(|e| image_path(e.th32ProcessID).map(|p| (e.th32ProcessID, p)))
        .collect()
}

struct Search {
    pids: Vec<u32>,
    found: Vec<isize>,
}

unsafe extern "system" fn collect_window(hwnd: HWND, lp: LPARAM) -> BOOL {
    let search = unsafe { &mut *(lp.0 as *mut Search) };
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if search.pids.contains(&pid) && unsafe { IsWindowVisible(hwnd) }.as_bool() {
        search.found.push(hwnd.0 as isize);
    }
    BOOL(1)
}

/// Sends `WM_CLOSE` to the visible top-level windows of `pids`; returns how many.
pub fn close_windows(pids: &[u32]) -> usize {
    let mut search = Search {
        pids: pids.to_vec(),
        found: Vec::new(),
    };
    let _ = unsafe {
        EnumWindows(
            Some(collect_window),
            LPARAM(&mut search as *mut Search as isize),
        )
    };
    for h in &search.found {
        let _ = unsafe { PostMessageW(Some(HWND(*h as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
    search.found.len()
}

pub fn terminate(pids: &[u32]) {
    for &pid in pids {
        if let Ok(h) = unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) } {
            let _ = unsafe { TerminateProcess(h, 1) };
            let _ = unsafe { CloseHandle(h) };
        }
    }
}
