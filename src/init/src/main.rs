//! # Initial user-space application
//! ## Overview
//! The job of `init` is to call for a shell and always be stuck at PID #1
//! ## Authors
//! * © Stephen Marz - 10 October 2026
#![no_std]
#![no_main]

use core::ptr::null;
use stdlib::{posix::wait, prelude::*};

/// Entry point for `init` after stdlib's initialization routines
///
/// Since we are `no_std`, we have to be `no_main`, and that forces
/// us to use `no_mangle` to specify main.
#[unsafe(no_mangle)]
fn main() -> ! {
    loop {
        match fork() {
            ForkResult::Error(e) => fork_error(e),
            ForkResult::Child => fork_child(),
            ForkResult::Parent(child_pid) => fork_parent(child_pid),
        }
    }
}

/// Called when `fork()` is an error.
fn fork_error(e: isize) {
    let wrapped_error = Error::from(e);
    println!("Fork failed: {:?}", wrapped_error);
    let _ = sleep(2);
}

/// Called from the child after `fork()`.
fn fork_child() {
    let arg0 = b"shell";
    let arg1 = b"-i";
    let arg2 = b"test";
    let args = [arg0.as_ptr(), arg1.as_ptr(), arg2.as_ptr(), null()];
    let args_ptr = args.as_ptr();
    // Yes, above can be done simpler in Rust, but this is to show you the data types that
    // will be handed to your kernel to execute `/bin/shell`.
    if let Err(result) = execve("/bin/shell", args_ptr, null()) {
        // `execve` does not return on success, so here we know we got an error.
        eprintln!("Spawning shell FAILED: {:?}", result);
        let _ = sleep(2);
    } else {
        eprintln!("Spawning shell FAILED, but you said it succeeded!!??");
        eprintln!("execve returned, but it had a positive (or zero) return code.");
    }
}

/// Called from the parent after `fork()`.
fn fork_parent(_child_pid: u16) {
    loop {
        // Call `wait` instead of `waitpid` in case anyone has been
        // reparented to us.
        let _ = wait(false);
    }
}
