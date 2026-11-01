//! # print and println macros
//! ## Authors
//! * © Stephen Marz - 10 August 2026

/// Print to standard output (FD 1)
#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => ({
        let s = format_args!($($arg)*);
        $crate::printer::print_fmt(s);
    })
}
/// Print to standard output (FD 1) and append a newline to the end.
#[macro_export]
macro_rules! println {
    () => ({
        $crate::print!("\r\n");
    });
    ($($arg:tt)*) => ({
        let s = format_args!($($arg)*);
        $crate::printer::print_fmt(s);
        $crate::print!("\r\n");
    })
}

/// Standard Output Printer
pub struct StdOutPrinter;
impl core::fmt::Write for StdOutPrinter {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        use crate::fs::Write;
        let bytes = s.as_bytes();
        if let Some(stdout) = crate::STDOUT.get()
            && let Some(mut out) = stdout.try_lock()
        {
            let _ = out.write_all(bytes);
        }
        Ok(())
    }
}

/// Print the given args to standard output.
pub fn print_fmt(args: core::fmt::Arguments) {
    use core::fmt::Write;
    let _ = StdOutPrinter {}.write_fmt(args);
}

/// Print to standard error (FD 2)
#[macro_export]
macro_rules! eprint {
    ($($arg:tt)*) => ({
        let s = format_args!($($arg)*);
        $crate::printer::eprint_fmt(s);
    })
}
/// Print to standard error (FD 2) and append a newline to the end.
#[macro_export]
macro_rules! eprintln {
    () => ({
        $crate::eprint!("\r\n");
    });
    ($($arg:tt)*) => ({
        let s = format_args!($($arg)*);
        $crate::printer::eprint_fmt(s);
        $crate::eprint!("\r\n");
    })
}

/// Standard Error Printer
pub struct StdErrPrinter;
impl core::fmt::Write for StdErrPrinter {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        use crate::fs::Write;
        let bytes = s.as_bytes();
        if let Some(stderr) = crate::STDERR.get()
            && let Some(mut out) = stderr.try_lock()
        {
            let _ = out.write_all(bytes);
        }
        Ok(())
    }
}

/// Print the given args to standard error.
pub fn eprint_fmt(args: core::fmt::Arguments) {
    use core::fmt::Write;
    let _ = StdErrPrinter {}.write_fmt(args);
}
