//! # Userspace System Call Interface
//! ## Authors
//! * © Stephen Marz - 10 October 2026

use crate::error::Error;
use core::arch::asm;

/// Make a system call
macro_rules! make_syscall {
    ($num:expr, $arg0:expr, $arg1:expr, $arg2:expr, $arg3:expr, $arg4:expr, $arg5:expr) => {
        $crate::syscall::syscall($num, $arg0, $arg1, $arg2, $arg3, $arg4, $arg5)
    };
    // Fewer than 6 args: pad with 0 and recurse
    ($num:expr $(, $args:expr)* $(,)?) => (
        $crate::syscall::make_syscall!($num $(, $args)*, 0_isize)
    );
}
pub(crate) use make_syscall;

/// Make a system call.
///
/// All arguments are `isize` for maximum compatibility.
#[inline(always)]
pub fn syscall(
    scall: SyscallNumbers,
    arg0: isize,
    arg1: isize,
    arg2: isize,
    arg3: isize,
    arg4: isize,
    arg5: isize,
) -> Result<isize, Error> {
    unsafe {
        let ret: isize;
        let num = isize::from(scall);
        let scr: isize;
        asm!(
            "ecall",
            in("a7") num,
            in("a0") arg0,
            in("a1") arg1,
            in("a2") arg2,
            in("a3") arg3,
            in("a4") arg4,
            in("a5") arg5,
            lateout("a0") ret,
            lateout("a7") scr,
        );
        // The a7 register detects if there was an invalid system call.
        match scr {
            0xdeadbeefcafe => Err(Error::InvalidSystemCall),
            _ => {
                if ret < 0 {
                    Err(Error::from(ret))
                } else {
                    Ok(ret)
                }
            }
        }
    }
}

#[derive(Copy, Clone, Debug)]
#[repr(isize)]
pub enum SyscallNumbers {
    // Standard System Calls
    Exit = 0,
    Fork,
    Execve,
    WaitPid,
    GetPid,
    GetPpid, // 5
    Open,
    Close,
    Read,
    Write,
    Seek, // 10
    Stat,
    Fstat,
    Unlink,
    Mkdir,
    Rmdir, // 15
    Chdir,
    GetCwd,
    Chmod,
    Mknod,
    Mmap, // 20
    Munmap,
    GetDents,
    Dup,
    Kill,
    SigAction, // 25
    SigReturn,
    SigProcMask,
    Pause,
    Sleep,
    SetBreak, // 30
    Sync,
    GetEnv,
    SetEnv,
    Link,
    SymLink, // 35
    ReadLink,
    GetTime,
    GetTicks,
    GetFreq,
    SetPriority, // 40
    GetPriority,
    SetUmask,
    Flush,
    // Test invalid system call
    Invalid = 999,
    // Non-standard System Calls
    Mount = 1000,
    UnMount,
    TickSleep,
    RunElf,
    FTruncate,
    Pipe, // 1005
    Poll,
    // Custom System Calls
    CustomBoundary = 4096,
}
impl From<SyscallNumbers> for isize {
    fn from(value: SyscallNumbers) -> Self {
        value as Self
    }
}
