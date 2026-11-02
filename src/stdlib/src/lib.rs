//! Standard Library for COSC562
//!
//! # Entry Point
//! In no-std Rust, it is also "no main", meaning you will have to write that yourself
//! and disable name mangling. The return code will automatically be sent to the `exit`
//! system call.
//! ```rust
//! #![no_std]
//! #![no_main]
//!
//! #[unsafe(no_mangle)]
//! fn main() -> isize {
//! }
//! ```
//!
//! # Prelude
//! The standard library has a *prelude* you may use to import common things. Since we
//! are no-std, Rust won't do it automatically, so you need to import it for each
//! and every program you write that uses the standard library.
//!
//! ```rust
//! use stdlib::prelude::*;
//!
//! fn make_something() -> Vec<String> {
//!     // No need to import Vec or String since it's in the prelude. So
//!     // is the vec! macro.
//!     vec![]
//! }
//! ```
//! # Authors
//! * © Stephen Marz - 10 August 2026
#![no_std]

/// How should the library allocate the heap?
///
/// * [`crate::mem::Hgm::Mmap`] - Use `mmap` with anonymous mappings.
/// * [`crate::mem::Hgm::SetBreak`] - Use `sbrk` to move the data partition.
const HEAP_ALLOC_METHOD: crate::mem::Hgm = crate::mem::Hgm::SetBreak;
/// What chunk size should the heap allocator use?
pub const CHUNK_SIZE: usize = 8;
/// How many *bytes* should the heap be?
pub const HEAP_SIZE: usize = CHUNK_SIZE * 1_000_000;
/// How many *bytes* are in a page?
pub const PAGE_SIZE: usize = 4096;
/// The maximum number of [`crate::process::Process`] that can be added to a [`crate::process::ProcList`]
pub const MAX_PS_LIST: usize = 16;
/// Maximum number of arguments (max value of argc)
pub const MAX_ARGUMENTS: usize = 16;
/// Maximum number of environment variables
pub const MAX_ENVIRONMENT_SIZE: usize = 32;
/// Max C-string size
pub const MAX_C_STRING_SIZE: usize = 64;
/// Max Path size
pub const MAX_PATH_SIZE: usize = MAX_C_STRING_SIZE * 8;
/// Max number of directory entries per call
pub const MAX_DIRENTS: usize = 64;
/// Framebuffer controller device
pub const FBCON_DEV_FL: &str = "/dev/fbcon";
/// Framebuffer device
pub const FB_DEV_FL: &str = "/dev/fb";
/// Keyboard input device
pub const KEYBOARD_DEV_FL: &str = "/dev/keyboard";
/// Mouse input device (as relative pointer)
pub const MOUSE_DEV_FL: &str = "/dev/mouse";
/// Tablet input device (as absolute pointer)
pub const TABLET_DEV_FL: &str = "/dev/tablet";

core::arch::global_asm!(include_str!("start.s"));

#[macro_use]
pub extern crate alloc;
use alloc::{
    collections::BTreeMap,
    string::{String, ToString},
    vec::Vec,
};

use crate::{
    fs::{FileDescriptor, OpenFlags},
    sync::{Mutex, OnceLock},
};

/// Re-exports via a prelude to get standard functions
pub mod prelude {
    pub use crate::dir::DirEntry;
    pub use crate::draw::{
        Font, Framebuffer, Matrix, Pixel, Point, Rectangle, Vector, get_fb_dimensions,
    };
    pub use crate::env::{args, copy_args, copy_env, env};
    pub use crate::error::Error;
    pub use crate::event::{
        InputEvent, event_codes::*, event_key_codes::*, event_types::*, event_values::*,
    };
    pub use crate::fs::{FileDescriptor, Flush, OpenFlags, Poll, Read, Seek, SeekFrom, Write};
    pub use crate::posix::{
        Filesystem, ForkResult, chdir, chmod, execve, exit, fork, getcwd, getticks, gettime, link,
        mkdir, mount, nanosleep, poweroff, readlink, rmdir, sleep, symlink, umount, unlink, usleep,
        wait, waitpid,
    };
    pub use crate::process::{Duplex, Pid, spawn};
    pub use crate::stat::Stat;
    pub use crate::sync::{Mutex, OnceLock, OnceMutex};
    pub use crate::time::RealTime;
    pub use crate::{
        FB_DEV_FL, FBCON_DEV_FL, KEYBOARD_DEV_FL, MOUSE_DEV_FL, STDERR, STDIN, STDOUT,
        TABLET_DEV_FL, bounding_box, eprint, eprintln, print, println,
    };
    pub use alloc::{
        self,
        boxed::Box,
        string::{String, ToString},
        vec,
        vec::Vec,
    };
}

#[macro_use]
pub mod printer;

pub mod dir;
pub mod draw;
pub mod env;
pub mod error;
pub mod event;
pub mod fs;
pub mod mem;
pub mod panic;
pub mod path;
pub mod posix;
pub mod process;
pub mod signal;
pub mod stat;
pub mod sync;
mod syscall;
pub mod time;

/// File descriptor representing standard input (OS FD 0)
pub static STDIN: OnceLock<Mutex<FileDescriptor>> = OnceLock::new();
/// File descriptor representing standard output (OS FD 1)
pub static STDOUT: OnceLock<Mutex<FileDescriptor>> = OnceLock::new();
/// File descriptor representing standard error (OS FD 2c)
pub static STDERR: OnceLock<Mutex<FileDescriptor>> = OnceLock::new();

/// Runtime library initialization routine
///
/// ## SAFETY
///
/// `argv` and `envp` are created by the kernel, so we have no
/// way to double check and guarantee that it did it properly.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rust_stdlib_start(
    argc: u32,
    argv: *const *const u8,
    envp: *const *const u8,
) -> ! {
    unsafe extern "Rust" {
        unsafe fn main() -> isize;
    }
    // We need a heap before making the arguments using the [`alloc`] library.
    mem::init();
    let (args, env) = make_idiomatic_args(argc, argv, envp);
    env::set(args, env);
    // Even though stdin, stdout, and/or stderr may be closed before running, we can still
    // wrap it. The system call will cause the error, which will propagate into Rust.
    let (stdin, stdout, stderr) = unsafe {
        let stdin = FileDescriptor::wrap(0, OpenFlags::new().read());
        let stdout = FileDescriptor::wrap(1, OpenFlags::new().write());
        let stderr = FileDescriptor::wrap(2, OpenFlags::new().write());
        (stdin, stdout, stderr)
    };
    // Put the file descriptors into their global containers.
    let _ = STDIN.set(Mutex::new(stdin));
    let _ = STDOUT.set(Mutex::new(stdout));
    let _ = STDERR.set(Mutex::new(stderr));
    // Call `main`. This is an unsafe act because even though we expect it to be "Rust" ABI,
    // it cannot be guaranteed since it could be compiled separately.
    let retcode = unsafe { main() };
    posix::exit(retcode);
}

/// Convert the argument pointers to Rust data structures
///
/// ## Arguments
/// * `argc` - the argument count from the kernel.
/// * `argv` - the raw argument vector, NULL-terminated.
/// * `envp` - the raw environment vector, NULL-terminated.
///
/// ## Returns
/// A tuple containing (argv, envp).
/// * Produces a `Vec<String>` for arguments.
/// * Produces a `BTreeMap<String, String>` for environment key and value pairs.
///
/// ## Example
/// ```rust
/// let (args, env) = make_idiomatic_args(argc, argv, envp);
/// ```
fn make_idiomatic_args(
    raw_argc: u32,
    raw_argv: *const *const u8,
    raw_envp: *const *const u8,
) -> (Vec<String>, BTreeMap<String, String>) {
    let argc = raw_argc as usize;
    let mut ret_argv = Vec::<String>::new();
    let mut ret_envp = BTreeMap::<String, String>::new();

    // We know how many arguments there are from `argc`.
    ret_argv.reserve_exact(argc);

    // Handle argv
    for i in 0..argc.min(MAX_ARGUMENTS) {
        let a = unsafe { *raw_argv.add(i) };
        if a.is_null() {
            break;
        }
        let mut j = 0;
        // Find the null terminator (quits after 255 characters).
        let null_term_loc = loop {
            if unsafe { *a.add(j) } == 0 {
                break j;
            }
            j += 1;
            if j >= MAX_C_STRING_SIZE {
                panic!("Unable to find null terminator for argv[{}]", j);
            }
        };
        // Convert pointer into a slice, no allocations necessary.
        let slice = unsafe { core::slice::from_raw_parts(a, null_term_loc) };
        // Take ownership of the slice which allocates on the heap.
        let s = String::from_utf8_lossy(slice).to_string();
        ret_argv.push(s);
    }

    // Handle envp
    for i in 0..MAX_ENVIRONMENT_SIZE {
        let e = unsafe { *raw_envp.add(i) };
        if e.is_null() {
            break;
        }
        let mut j = 0;
        // Find the null terminator (quits after 255 characters).
        let null_term_loc = loop {
            if unsafe { *e.add(j) } == 0 {
                break j;
            }
            j += 1;
            if j >= MAX_C_STRING_SIZE {
                panic!("Unable to find null terminator for envp[{}]", j);
            }
        };
        // Convert pointer into a slice, no allocations necessary.
        let slice = unsafe { core::slice::from_raw_parts(e, null_term_loc) };
        // Take ownership of the slice which allocates on the heap.
        let s = String::from_utf8_lossy(slice).to_string();
        // Push the key, value pair
        if let Some((k, v)) = s.split_once('=') {
            let key = k.to_string();
            let val = v.to_string();
            ret_envp.insert(key, val);
        }
    }
    // argv first, then envp
    (ret_argv, ret_envp)
}
