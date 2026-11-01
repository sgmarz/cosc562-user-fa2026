//! # Panic Handler
//! ## Authors
//! * © Stephen Marz - 10 October 2026

use crate::posix::exit;
use core::panic::PanicInfo;

/// # Panic Handler
///
/// Rust needs a panic handler when it either is called explicitly (`panic!()`)
/// or if some unrecoverable operation occurs. Since we are in user space, this
/// is fine since the user space application will terminate.
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    print!("[\x1B[31mPANIC\x1B[0m]: ");
    if let Some(location) = info.location() {
        println!(
            "{}:{} -> {}",
            location.file(),
            location.line(),
            info.message()
        );
    } else {
        println!("{}", info.message());
    }
    // Copy Rust's error code 101 on panic.
    exit(101)
}
