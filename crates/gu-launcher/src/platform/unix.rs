//! macOS and Linux: a process group per game, the process list, signals. The macOS polite
//! quit lives in `macos.rs`.

use std::cell::Cell;
use std::collections::HashSet;
use std::io;
use std::path::PathBuf;
use std::process::Child;
use sysinfo::{Pid, ProcessStatus, ProcessesToUpdate, System};

fn system() -> Option<System> {
    let mut sys = System::new().ok()?;
    sys.refresh_processes(ProcessesToUpdate::All, true);
    Some(sys)
}

/// The process group of a game. The child is the group leader (`process_group(0)` in
/// `spawn`), so helpers that leave the parent chain still belong to it.
#[derive(Default)]
pub struct Job {
    root: Cell<u32>,
}

impl Job {
    pub fn new() -> io::Result<Self> {
        Ok(Self::default())
    }

    pub fn assign(&self, child: &Child) -> io::Result<()> {
        self.root.set(child.id());
        Ok(())
    }

    /// The group leader and its members, plus the descendants of the leader.
    pub fn pids(&self) -> Vec<u32> {
        let root = self.root.get();
        if root == 0 {
            return Vec::new();
        }
        let Some(sys) = system() else {
            return Vec::new();
        };
        let mut out = HashSet::new();
        // Zombies have ended: a helper not yet waited for by its parent must not keep the game on.
        let alive = |pid: Pid| {
            sys.process(pid)
                .is_some_and(|p| p.status() != ProcessStatus::Zombie)
        };
        for (pid, p) in sys.processes() {
            if p.status() == ProcessStatus::Zombie {
                continue;
            }
            let pid = pid.as_u32();
            let same_group = unsafe { libc::getpgid(pid as libc::pid_t) } == root as libc::pid_t;
            if same_group {
                out.insert(pid);
            }
        }
        // Some emulators start helpers in another group: follow the parent chain too.
        let mut frontier = vec![Pid::from_u32(root)];
        while let Some(pid) = frontier.pop() {
            if sys.process(pid).is_some() {
                // An ended leader's helpers still count: walk through it, do not keep it.
                if alive(pid) {
                    out.insert(pid.as_u32());
                }
                for child in sys.processes().keys() {
                    if child.as_u32() != pid.as_u32()
                        && sys.process(*child).and_then(|c| c.parent()) == Some(pid)
                    {
                        frontier.push(*child);
                    }
                }
            }
        }
        out.into_iter().collect()
    }

    pub fn terminate(&self) {
        let root = self.root.get();
        if root == 0 {
            return;
        }
        unsafe {
            libc::kill(-(root as libc::pid_t), libc::SIGKILL);
        }
        for pid in self.pids() {
            unsafe {
                libc::kill(pid as libc::pid_t, libc::SIGKILL);
            }
        }
    }
}

/// `(pid, executable file name)` of every process.
pub fn process_names() -> Vec<(u32, String)> {
    let Some(sys) = system() else {
        return Vec::new();
    };
    sys.processes()
        .iter()
        .map(|(pid, p)| (pid.as_u32(), p.name().to_string_lossy().into_owned()))
        .collect()
}

/// `(pid, full executable path)` of every process this user may query.
pub fn processes() -> Vec<(u32, PathBuf)> {
    let Some(sys) = system() else {
        return Vec::new();
    };
    sys.processes()
        .iter()
        .filter_map(|(pid, p)| p.exe().map(|e| (pid.as_u32(), e.to_path_buf())))
        .collect()
}

pub fn terminate(pids: &[u32]) {
    for &pid in pids {
        unsafe {
            libc::kill(pid as libc::pid_t, libc::SIGKILL);
        }
    }
}
