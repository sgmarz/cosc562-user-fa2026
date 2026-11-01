//! # Process utilities
//! ## Authors
//! * © Stephen Marz - 10 August 2026

use core::ffi::CStr;

use alloc::{string::String, vec::Vec};

use crate::{
    error::Error,
    fs::{FileDescriptor, OpenFlags, Poll, Read, Write},
    path::PathBuf,
    posix::{ForkResult, close, exit, fork, pipe},
};

pub type Pid = u16;
pub type Priority = u16;
pub type Quantum = u16;

/// Reported process state
#[repr(u16)]
#[derive(Copy, Clone, Debug)]
pub enum ProcState {
    Ready = 0,
    Running = 1,
    Sleeping = 2,
    Blocked = 3,
    Zombie = 4,
}

/// A process data in memory.
#[repr(C)]
#[derive(Clone, Debug)]
pub struct Process {
    pub name: [u8; crate::MAX_C_STRING_SIZE],
    pub on_hart: u16, // Only valid if state == Running
    pub pid: Pid,
    pub ppid: Pid,
    pub state: ProcState,
    pub priority: Priority,
    pub quantum: Quantum,
    pub umask: u16,
    pub num_image_pages_allocated: u16,
    pub num_mem_pages_allocated: u16,
    pub num_children: u16,
    pub num_signals_pending: u16,
    pub reserved: u16,
    pub num_context_switches: u32,
    pub runtime_ticks: u64,
    pub cwd: [u8; crate::MAX_PATH_SIZE],
}
impl Process {
    pub fn get_name(&self) -> String {
        match CStr::from_bytes_until_nul(&self.name) {
            Err(_) => String::from(""),
            Ok(x) => x.to_string_lossy().into_owned(),
        }
    }
    pub fn get_cwd(&self) -> PathBuf {
        let s = match CStr::from_bytes_until_nul(&self.cwd) {
            Err(_) => return PathBuf::new(),
            Ok(x) => x,
        };
        let st = match s.to_str() {
            Err(_) => return PathBuf::new(),
            Ok(x) => x,
        };
        PathBuf::from(st)
    }
}
impl Default for Process {
    fn default() -> Self {
        Self {
            name: [0_u8; crate::MAX_C_STRING_SIZE],
            on_hart: 0,
            pid: 0,
            ppid: 0,
            state: ProcState::Blocked,
            priority: 0,
            quantum: 0,
            umask: 0,
            num_image_pages_allocated: 0,
            num_mem_pages_allocated: 0,
            num_children: 0,
            num_signals_pending: 0,
            reserved: 0,
            num_context_switches: 0,
            runtime_ticks: 0,
            cwd: [0_u8; crate::MAX_PATH_SIZE],
        }
    }
}
const _: () = assert!(core::mem::size_of::<Process>() == 616);
/// The process list we get back is a vector of the process structs above.
pub type ProcList = Vec<Process>;

pub fn spawn<F>(f: F) -> Result<(Pid, Duplex), Error>
where
    F: FnOnce(Duplex) -> isize,
{
    let (parent_read, child_write) = pipe()?;
    let (child_read, parent_write) = pipe()?;
    match fork() {
        ForkResult::Child => {
            // Close the parent end of the pipes.
            let _ = close(parent_read);
            let _ = close(parent_write);
            let simplex = Duplex::new(child_read, child_write);
            let exit_code = f(simplex);
            exit(exit_code);
        }
        ForkResult::Parent(pid) => {
            // Close the child end of the pipes.
            let _ = close(child_read);
            let _ = close(child_write);
            Ok((pid as Pid, Duplex::new(parent_read, parent_write)))
        }
        ForkResult::Error(x) => Err(Error::from(x)),
    }
}

/// # A two-way Duplex, which is implemented using two pipes.
pub struct Duplex {
    /// The read-only end of the Duplex
    read: FileDescriptor,
    /// The write-only end of the Duplex
    write: FileDescriptor,
}
impl Duplex {
    pub fn new(read_fd: isize, write_fd: isize) -> Self {
        let read = unsafe { FileDescriptor::wrap(read_fd, OpenFlags::new().read()) };
        let write = unsafe { FileDescriptor::wrap(write_fd, OpenFlags::new().write()) };
        Self { read, write }
    }
    pub fn poll_read(&self) -> crate::fs::IoResult<usize> {
        self.read.poll()
    }
}
impl Read for Duplex {
    fn read(&mut self, data: &mut [u8]) -> crate::fs::IoResult<usize> {
        self.read.read(data)
    }
    fn read_exact(&mut self, data: &mut [u8]) -> crate::fs::IoResult<usize> {
        self.read.read_exact(data)
    }
}
impl Write for Duplex {
    fn write(&mut self, data: &[u8]) -> crate::fs::IoResult<usize> {
        self.write.write(data)
    }
    fn write_all(&mut self, data: &[u8]) -> crate::fs::IoResult<usize> {
        self.write.write_all(data)
    }
}
