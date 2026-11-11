//! Other systems (v2): no job objects nor window handling yet.

use std::io;
use std::path::PathBuf;
use std::process::Child;

pub struct Job;

impl Job {
    pub fn new() -> io::Result<Self> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "job objects are Windows-only",
        ))
    }
    pub fn assign(&self, _child: &Child) -> io::Result<()> {
        Ok(())
    }
    pub fn pids(&self) -> Vec<u32> {
        Vec::new()
    }
    pub fn terminate(&self) {}
}

pub fn process_names() -> Vec<(u32, String)> {
    Vec::new()
}

pub fn processes() -> Vec<(u32, PathBuf)> {
    Vec::new()
}

pub fn close_windows(_pids: &[u32]) -> usize {
    0
}

pub fn terminate(_pids: &[u32]) {}
