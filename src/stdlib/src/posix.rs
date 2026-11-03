//! # POSIX Utility Functions
//! ## Overview
//! All of the POSIX system calls are listed here no matter what category. That
//! groups the raw system calls under one namespace.
//! ## Authors
//! * © Stephen Marz - 10 August 2026

use alloc::{
    ffi::CString,
    string::{String, ToString},
};
use core::{ffi::CStr, slice::from_raw_parts_mut};

use crate::{
    dir::RawDirEntry,
    error::Error,
    fs::{FileDescriptor, IoResult, OpenFlags, Read, SeekFrom, Write},
    mem,
    process::{Pid, Priority, ProcList, Process},
    signal::{Action, Signal},
    stat::Stat,
    syscall::{SyscallNumbers, make_syscall},
};

/// # Terminate the calling process
///
/// Typically, you do not call this directly. Instead,
/// it will be called when `main` returns.
#[unsafe(no_mangle)]
pub extern "C" fn exit(code: isize) -> ! {
    let _ = make_syscall!(SyscallNumbers::Exit, code);
    // We should never get here, but if we do, just loop forever.
    panic!("Exit returned!");
}

/// Result of a `fork()` system call.
#[derive(Debug)]
pub enum ForkResult {
    Parent(Pid),
    Child,
    Error(isize),
}
impl ForkResult {
    pub const fn is_child(&self) -> bool {
        matches!(self, &ForkResult::Child)
    }
    pub const fn is_parent(&self) -> bool {
        matches!(self, &ForkResult::Parent(_))
    }
    pub const fn is_err(&self) -> bool {
        matches!(self, &ForkResult::Error(_))
    }
    pub fn get_child_pid(&self) -> Pid {
        match self {
            &ForkResult::Parent(child_pid) => child_pid,
            _ => panic!("Unwrapping child pid from non-Parent fork result."),
        }
    }
    pub fn unwrap(&self) -> Pid {
        self.get_child_pid()
    }
    pub fn get_error(&self) -> isize {
        match self {
            &ForkResult::Error(e) => e,
            _ => panic!("Unwrapping error from non-Error fork result."),
        }
    }
}

/// # Fork a new process
///
/// Children inherit their parents' resource control block. This
/// means all FD mappings, memory mappings, and so forth are copied
/// to the child.
pub fn fork() -> ForkResult {
    match make_syscall!(SyscallNumbers::Fork) {
        Err(e) => ForkResult::Error(isize::from(e)),
        Ok(o) if o > 0 => ForkResult::Parent(o as Pid),
        _ => ForkResult::Child,
    }
}

/// Wait status (return status from waitpid or wait).
#[derive(Debug, Clone)]
pub struct WaitStatus {
    pub exit_code: u8,
    pub exit_status: u8,
}
/// # Wait for any child to change state
pub fn waitpid(pid: Pid, nohang: bool) -> Result<(Pid, WaitStatus), Error> {
    let mut status = 0_u32;
    let flags = if nohang { 1_isize } else { 0_isize };
    let status_buffer = &raw mut status;
    let pid = make_syscall!(
        SyscallNumbers::WaitPid,
        pid as isize,
        status_buffer as isize,
        flags
    )? as Pid;
    let packed = WaitStatus {
        exit_code: (status & 0xff) as u8,
        exit_status: ((status >> 8) & 0xff) as u8,
    };
    Ok((pid, packed))
}

/// # Wait for any child to change state
///
/// Same as calling [`waitpid`] with pid of -1. However, the [`Pid`] data type
/// is unsigned, so [`wait`] is a better option.
pub fn wait(nohang: bool) -> Result<(Pid, WaitStatus), Error> {
    let mut status = 0_u32;
    let flags = if nohang { 1_isize } else { 0_isize };
    let status_buffer = &raw mut status;
    let pid = make_syscall!(
        SyscallNumbers::WaitPid,
        -1_isize,
        status_buffer as isize,
        flags
    )? as Pid;
    let packed = WaitStatus {
        exit_code: (status & 0xff) as u8,
        exit_status: ((status >> 8) & 0xff) as u8,
    };
    Ok((pid, packed))
}

/// # Get the calling process' ID
pub fn get_pid() -> Result<Pid, Error> {
    let result = make_syscall!(SyscallNumbers::GetPid)?;
    Ok(result as Pid)
}

/// # Get the calling process' parent's ID
pub fn get_parent_pid() -> Result<Pid, Error> {
    let result = make_syscall!(SyscallNumbers::GetPpid)?;
    Ok(result as Pid)
}

/// # Sleep for the given number of milliseconds
pub fn usleep(millisecs: u64) -> Result<isize, Error> {
    nanosleep(millisecs * 1000)
}

/// # Sleep for the given number of nanoseconds
///
/// Since we don't have a nanosleep system call, this derives it
/// by using the tick frequency and nanoseconds being `10^-6` seconds.
pub fn nanosleep(nsecs: u64) -> Result<isize, Error> {
    let freq = getfreq()?;
    let amount = freq * nsecs / 1_000_000;
    make_syscall!(SyscallNumbers::TickSleep, amount as isize)
}

/// # Set the break point of the data section.
///
/// We generally don't use this function because `mmap` is much
/// easier since it gives us a pointer instead of an offset.
pub fn sbrk(amt: isize) -> Result<*mut u8, Error> {
    make_syscall!(SyscallNumbers::SetBreak, amt).map(|x| x as *mut u8)
}

/// # Flush all dirty blocks and inodes from block cache to disk(s).
pub fn sync() -> Result<(), Error> {
    make_syscall!(SyscallNumbers::Sync).map(|_| ())
}

/// # Read from a file stream.
pub fn read(fd: isize, buffer: &mut [u8]) -> IoResult<usize> {
    let len = buffer.len() as isize;
    let buffer_ptr = &raw mut buffer[0] as isize;
    make_syscall!(SyscallNumbers::Read, fd, buffer_ptr, len).map(|x| x as usize)
}

/// # Write to a file stream.
pub fn write(fd: isize, buffer: &[u8]) -> IoResult<usize> {
    let len = buffer.len() as isize;
    let buffer_ptr = &raw const buffer[0] as isize;
    make_syscall!(SyscallNumbers::Write, fd, buffer_ptr, len).map(|x| x as usize)
}

/// # Seek within a file stream.
pub fn seek(fd: isize, from: SeekFrom) -> IoResult<usize> {
    let (offset, whence) = match from {
        SeekFrom::Start(x) => (x as isize, 0),
        SeekFrom::Current(x) => (x, 1),
        SeekFrom::End(x) => (x, 2),
    };
    make_syscall!(SyscallNumbers::Seek, fd, offset, whence).map(|x| x as usize)
}

/// # Get the stats on a file by its path
pub fn stat(path: &str) -> Result<Stat, Error> {
    let c_path = CString::new(path).map_err(|_| Error::OutOfMemory)?;
    let path_ptr = c_path.as_ptr() as isize;
    let mut stat = Stat::default();
    let stat_ptr = &raw mut stat as isize;
    make_syscall!(SyscallNumbers::Stat, path_ptr, stat_ptr).map(|_| stat)
}

/// # Get the stats on a file by its file descriptor.
pub fn fstat(fd: &FileDescriptor) -> Result<Stat, Error> {
    let mut stat = Stat::default();
    let stat_ptr = &raw mut stat as isize;
    make_syscall!(SyscallNumbers::Fstat, fd.fd(), stat_ptr).map(|_| stat)
}

/// Execute a new ELF program given by `path` with arguments `argv` and environment `envp`.
///
/// This should not return. If it does return, an error occured, and the exit
/// code (negative code) will be returned.
///
/// The kernel copies memory, so after `execve`, all of the passed data will already be
/// freed.
pub fn execve(path: &str, argv: *const *const u8, envp: *const *const u8) -> Result<(), Error> {
    let c_path = CString::new(path).map_err(|_| Error::OutOfMemory)?;
    let c_path_ptr = c_path.as_ptr();
    let _ = make_syscall!(
        SyscallNumbers::Execve,
        c_path_ptr as isize,
        argv as isize,
        envp as isize
    )?;
    Err(Error::InvalidArgument)
}

/// Run a program from a buffer.
///
/// Functions identically with `execve` except instead of getting the ELF
/// on a block device, it is passed as a buffer.
pub fn run_elf(
    name: &str,
    buffer: &[u8],
    argv: *const *const u8,
    envp: *const *const u8,
) -> Result<(), Error> {
    let c_name = CString::new(name).map_err(|_| Error::OutOfMemory)?;
    let n = c_name.as_ptr() as isize;
    let l = buffer.len() as isize;
    let b = buffer.as_ptr() as isize;

    let _ = make_syscall!(
        SyscallNumbers::RunElf,
        n,
        b,
        l,
        argv as isize,
        envp as isize
    )?;
    Err(Error::InvalidArgument)
}

/// # Send a signal to a process
///
/// * `pid` the process ID of the receiver
/// * `sig` the signal to send to the receiver
pub fn kill(pid: Pid, sig: crate::signal::Signal) -> Result<bool, Error> {
    let signum = isize::from(sig);
    make_syscall!(SyscallNumbers::Kill, pid as isize, signum).map(|x| x != 0)
}

/// # Yield until a signal
pub fn pause() -> Result<(), Error> {
    make_syscall!(SyscallNumbers::Pause).map(|_| ())
}

/// # Sleep for the given number of seconds
pub fn sleep(secs: isize) -> Result<(), Error> {
    make_syscall!(SyscallNumbers::Sleep, secs).map(|_| ())
}

/// # Yield the scheduler
///
/// This gives the OS the opportunity to schedule someone else.
/// We cannot guarantee this won't be us, however.
pub fn sched_yield() -> Result<(), Error> {
    make_syscall!(SyscallNumbers::Sleep, 0).map(|_| ())
}

/// # Get tick timer
pub fn getticks() -> Result<u64, Error> {
    make_syscall!(SyscallNumbers::GetTicks).map(|x| x as u64)
}

/// # Get the frequency of the tick timer
pub fn getfreq() -> Result<u64, Error> {
    make_syscall!(SyscallNumbers::GetFreq).map(|x| x as u64)
}

/// # Set the umask
pub fn setumask(to: u16) -> Result<u16, Error> {
    make_syscall!(SyscallNumbers::SetUmask, to as isize).map(|x| x as u16)
}

/// # Get the current umask
pub fn getumask() -> Result<u16, Error> {
    // [`setumask`] returns the *old* mask, so we can trick into getting the current umask
    let result = setumask(0)?;
    setumask(result)
}

/// # Power off the machine using `/dev/shutdown`
pub fn poweroff() -> ! {
    match FileDescriptor::write("/dev/shutdown") {
        Err(_) => panic!("Unable to open shutdown device"),
        fd => {
            let _ = fd.unwrap().write(&[0_u8]);
        }
    }
    // Writing anything causes this to power off.
    loop {
        // Should not get here.
        let _ = sleep(10);
    }
}

/// Get the process list through the special `/dev/proc_list` file.
pub fn ps() -> Result<ProcList, Error> {
    let mut fd = FileDescriptor::read("/dev/proc_list")?;
    let mut one_process = Process::default();
    let process_buffer =
        unsafe { from_raw_parts_mut(&raw mut one_process as *mut u8, size_of::<Process>()) };
    let mut ret: ProcList = vec![];
    for _ in 0..crate::MAX_PS_LIST {
        let result = fd.read(process_buffer)?;
        if result == size_of::<Process>() {
            ret.push(one_process.clone());
        }
    }
    Ok(ret)
}

/// Grow or shrink an open regular file given by `fds`.
pub fn ftruncate(fd: isize, size: isize) -> Result<isize, Error> {
    make_syscall!(SyscallNumbers::FTruncate, fd, size)
}

/// # Make a hard link between `from` and `to`
pub fn link(from: &str, to: &str) -> Result<(), Error> {
    let c_from = CString::new(from).map_err(|_| Error::OutOfMemory)?;
    let c_to = CString::new(to).map_err(|_| Error::OutOfMemory)?;
    let c_from_ptr = c_from.as_ptr() as isize;
    let c_to_ptr = c_to.as_ptr() as isize;
    make_syscall!(SyscallNumbers::Link, c_from_ptr, c_to_ptr).map(|_| ())
}

/// # Make a symbolic link between `from` and `to`
pub fn symlink(from: &str, to: &str) -> Result<(), Error> {
    let c_from = CString::new(from).map_err(|_| Error::OutOfMemory)?;
    let c_to = CString::new(to).map_err(|_| Error::OutOfMemory)?;
    let c_from_ptr = c_from.as_ptr() as isize;
    let c_to_ptr = c_to.as_ptr() as isize;
    make_syscall!(SyscallNumbers::SymLink, c_from_ptr, c_to_ptr).map(|_| ())
}

/// # Read the value of a symbolic link
pub fn readlink(path: &str, buffer: &mut [u8]) -> Result<usize, Error> {
    let c_path = CString::new(path).map_err(|_| Error::OutOfMemory)?;
    let c_path_ptr = c_path.as_ptr() as isize;
    let len = buffer.len() as isize;
    let buffer_ptr = buffer.as_mut_ptr() as isize;
    make_syscall!(SyscallNumbers::ReadLink, c_path_ptr, buffer_ptr, len).map(|x| x as usize)
}

/// # Decrement the hard link count of the given file.
pub fn unlink(path: &str) -> Result<(), Error> {
    let c_path = CString::new(path).map_err(|_| Error::OutOfMemory)?;
    let c_path_ptr = c_path.as_ptr() as isize;
    make_syscall!(SyscallNumbers::Unlink, c_path_ptr).map(|_| ())
}

/// # Make a directory
pub fn mkdir(path: &str) -> Result<(), Error> {
    let c_path = CString::new(path).map_err(|_| Error::OutOfMemory)?;
    let c_path_ptr = c_path.as_ptr() as isize;
    make_syscall!(SyscallNumbers::Mkdir, c_path_ptr).map(|_| ())
}

/// # Remove a directory
pub fn rmdir(path: &str) -> Result<(), Error> {
    let c_path = CString::new(path).map_err(|_| Error::OutOfMemory)?;
    let c_path_ptr = c_path.as_ptr() as isize;
    make_syscall!(SyscallNumbers::Rmdir, c_path_ptr).map(|_| ())
}

/// # Change current working directory (cwd)
pub fn chdir(path: &str) -> Result<(), Error> {
    let c_path = CString::new(path).map_err(|_| Error::OutOfMemory)?;
    let c_path_ptr = c_path.as_ptr() as isize;
    make_syscall!(SyscallNumbers::Chdir, c_path_ptr).map(|_| ())
}

/// # Get current working directory (cwd)
pub fn getcwd() -> Result<String, Error> {
    let mut buffer = [0_u8; crate::MAX_PATH_SIZE];
    let buffer_len = buffer.len() as isize;
    let buffer_ptr = &raw mut buffer as isize;
    let result = make_syscall!(SyscallNumbers::GetCwd, buffer_ptr, buffer_len)? as usize;
    let ret = CStr::from_bytes_until_nul(&buffer[..result])
        .map_err(|_| Error::InvalidArgument)?
        .to_string_lossy()
        .into_owned();
    Ok(ret)
}

/// # Change the permissions (mode) of a file
pub fn chmod(path: &str, to: u16) -> Result<(), Error> {
    let c_path = CString::new(path).map_err(|_| Error::OutOfMemory)?;
    let c_path_ptr = c_path.as_ptr() as isize;
    make_syscall!(SyscallNumbers::Chmod, c_path_ptr, to as isize).map(|_| ())
}

/// # Make a file node (mknod)
pub fn mknod(path: &str, node_type: u8, major: u8, minor: u8) -> Result<(), Error> {
    let c_path = CString::new(path).map_err(|_| Error::OutOfMemory)?;
    let c_path_ptr = c_path.as_ptr() as isize;
    let dev = ((major as u16) << 8 | (minor as u16 & 0xff)) as isize;
    let ntype = node_type as isize;
    make_syscall!(SyscallNumbers::Mknod, c_path_ptr, ntype, dev).map(|_| ())
}

/// # Get UNIX time
pub fn gettime() -> Result<u64, Error> {
    make_syscall!(SyscallNumbers::GetTime).map(|x| x as u64)
}

/// # Get directory entries for the given path.
pub fn getdirents(path: &str, buffer: &mut [RawDirEntry]) -> Result<usize, Error> {
    let c_path = CString::new(path).map_err(|_| Error::OutOfMemory)?;
    let c_path_ptr = c_path.as_ptr() as isize;
    let len = buffer.len();
    let dirent_buffer_ptr = &raw mut buffer[0] as isize;
    make_syscall!(
        SyscallNumbers::GetDents,
        c_path_ptr,
        dirent_buffer_ptr,
        len as isize
    )
    .map(|x| x as usize)
}

/// # Map memory, including anonymous pages.
pub fn mmap(
    addr: usize,
    length: usize,
    prot: mem::Protection,
    flags: mem::Flags,
    fd: isize,
    offset: isize,
) -> Result<usize, Error> {
    let fvalue = isize::from(flags);
    let pvalue = isize::from(prot);
    make_syscall!(
        SyscallNumbers::Mmap,
        addr as isize,
        length as isize,
        pvalue,
        fvalue,
        fd,
        offset
    )
    .map(|x| x as usize)
}

/// # Unmap a previous `mmap`'ed memory address.
pub fn munmap(addr: usize, length: usize) -> Result<(), Error> {
    make_syscall!(SyscallNumbers::Munmap, addr as isize, length as isize).map(|_| ())
}

/// # Open a path with the given flags
pub fn open(path: &str, flags: OpenFlags, mode: u16) -> IoResult<FileDescriptor> {
    let c_path = CString::new(path).map_err(|_| Error::OutOfMemory)?;
    let c_path_ptr = c_path.as_ptr() as isize;
    let result = make_syscall!(
        SyscallNumbers::Open,
        c_path_ptr,
        isize::from(flags),
        mode as isize
    )?;
    IoResult::Ok(unsafe { FileDescriptor::wrap(result, flags) })
}

/// # Close a file descriptor
pub fn close(fd: isize) -> Result<(), Error> {
    make_syscall!(SyscallNumbers::Close, fd).map(|_| ())
}

/// # Duplicate a file descriptor
/// ## Arguments
/// * `old` - the source file descriptor.
/// * `new` - the destination file descriptor or `-1` to use the smallest number.
/// ## Returns
/// * [`core::result::Result::Err`] - the error code if it did not succeed.
/// * [`core::result::Result::Ok`] - the new file descriptor wrapped in `Ok(new)`.
pub fn dup(old: isize, new: isize) -> Result<isize, Error> {
    make_syscall!(SyscallNumbers::Dup, old, new)
}

/// # Get an environment variable by name
pub fn getenv(which: &str) -> Result<String, Error> {
    let key = CString::new(which).map_err(|_| Error::OutOfMemory)?;
    let mut buffer = [0_u8; crate::MAX_C_STRING_SIZE];
    let buffer_len = buffer.len() as isize;
    let buffer_ptr = &raw mut buffer as isize;
    let key_ptr = key.as_ptr() as isize;
    let result = make_syscall!(SyscallNumbers::GetEnv, key_ptr, buffer_ptr, buffer_len)? as usize;
    Ok(String::from_utf8_lossy(&buffer[..result]).to_string())
}

/// # Set an environment variable to the given name
pub fn setenv(which: &str, to: &str) -> Result<(), Error> {
    let key = CString::new(which).map_err(|_| Error::OutOfMemory)?;
    let value = CString::new(to).map_err(|_| Error::OutOfMemory)?;
    let key_ptr = key.as_ptr() as isize;
    let value_ptr = value.as_ptr() as isize;
    make_syscall!(SyscallNumbers::SetEnv, key_ptr, value_ptr).map(|_| ())
}

/// # Set a signal action
pub fn sigaction(signal: Signal, action: Action) -> Result<(), Error> {
    let action_ptr = &raw const action as isize;
    let signal_num = isize::from(signal);
    make_syscall!(SyscallNumbers::SigAction, signal_num, action_ptr).map(|_| ())
}

/// # Return from a signal within a signal handler
pub fn sigreturn() -> Result<(), Error> {
    make_syscall!(SyscallNumbers::SigReturn).map(|_| ())
}

/// # Fetch or change signal mask
/// ## Arguments
/// * `how` - how to set the proc mask (block, unblock, or replace)
/// * `set_mask` - a bitset of signal values
/// ## Returns
/// * Old set mask or error
pub fn sigprocmask(how: crate::signal::SigProcMaskHow, set_mask: isize) -> Result<isize, Error> {
    let mut old_set_mask = 0_isize;
    let old_set_mask_ptr = &raw mut old_set_mask as isize;
    let how = isize::from(how);
    make_syscall!(SyscallNumbers::SigProcMask, how, set_mask, old_set_mask_ptr)
        .map(|_| old_set_mask)
}

/// # Set the priority of a given process ID.
/// ## Arguments
/// * `pid` - the pid of the process to set.
/// * `priority` - the priority to set.
/// ## Priorities
/// * Lower numbers are higher priority.
/// * 0 is the highest.
pub fn setpriority(pid: Pid, priority: Priority) -> Result<(), Error> {
    make_syscall!(SyscallNumbers::SetPriority, pid as isize, priority as isize).map(|_| ())
}

/// # Get the priority of a given process ID.
/// ## Arguments
/// * `pid` - the pid of the process to get.
pub fn getpriority(pid: Pid) -> Result<Priority, Error> {
    make_syscall!(SyscallNumbers::GetPriority, pid as isize).map(|x| x as Priority)
}

/// # Flush the given file descriptor
/// ## Arguments
/// * `fd` - the file descriptor number to flush
pub fn flush(fd: isize) -> Result<(), Error> {
    make_syscall!(SyscallNumbers::Flush, fd).map(|_| ())
}

/// # Create a simplex pipe
/// ## Returns
/// * [`Ok`] - returns a tuple: `.0` is the read end and `.1` is the write end.
/// * [`Err`] - if creation of the pipe failed.
pub fn pipe() -> Result<(isize, isize), Error> {
    let mut buffer = [0_u32; 2];
    let buffer_ptr = &raw mut buffer as isize;
    make_syscall!(SyscallNumbers::Pipe, buffer_ptr)
        .map(|_| (buffer[0] as isize, buffer[1] as isize))
}

/// # Poll a file descriptor for data
/// ## Arguments
/// * `fd` - an open file descriptor
/// ## Returns
/// * [`Ok`] - the number of bytes immediately available to read.
/// * [`Err`] - if the polling failed or polling cannot be completed on this file descriptor.
pub fn poll(fd: isize) -> Result<usize, Error> {
    make_syscall!(SyscallNumbers::Poll, fd).map(|x| x as usize)
}

/// # The file system option to the mount system call
pub enum Filesystem {
    /// Automatically detect (by header magic) the file system
    AutoDetect,
    /// Force the Minix 3 file system driver
    Minix3,
    /// Force the FAT 16 file system driver
    Fat16,
}
impl From<Filesystem> for isize {
    fn from(value: Filesystem) -> Self {
        match value {
            Filesystem::AutoDetect => 0b000,
            Filesystem::Minix3 => 0b010,
            Filesystem::Fat16 => 0b110,
        }
    }
}

/// # Mount a drive to a given path with the given options.
/// ## Arguments
/// * `dev` - the device to mount
/// * `path` - the path in the VFS hierarchy to mount into
/// * `fs_type` - the [`Filesystem`] or auto detection
/// * `read_only` - `true` mounts read-only, `false` mounts read-write
/// ## Returns
/// * [`Ok`] - unit type on success
/// * [`Err`] - an [`Error`] if mounting fails
pub fn mount(dev: &str, path: &str, fs_type: Filesystem, read_only: bool) -> Result<(), Error> {
    let dev_str = CString::new(dev).expect("unable to read device string");
    let path_str = CString::new(path).expect("unable to read path string");
    let dev_ptr = dev_str.as_ptr() as isize;
    let path_ptr = path_str.as_ptr() as isize;
    let flags = isize::from(fs_type) | isize::from(read_only);
    make_syscall!(SyscallNumbers::Mount, dev_ptr, path_ptr, flags).map(|_| ())
}

/// # Unmount the file system at the given path
/// ## Arguments
/// * `path` - the device path or mount point to unmount
/// ## Returns
/// * [`Ok`] - unit type on success
/// * [`Err`] - an [`Error`] if unmounting fails
pub fn umount(path: &str) -> Result<(), Error> {
    let path_str = CString::new(path).expect("unable to read path string");
    let path_ptr = path_str.as_ptr() as isize;
    make_syscall!(SyscallNumbers::UnMount, path_ptr).map(|_| ())
}
