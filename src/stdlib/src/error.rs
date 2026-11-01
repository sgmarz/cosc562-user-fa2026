//! # Error Enumeration and Conversion Utilities
//! ## Authors
//! * © Stephen Marz - 10 October 2026

/// Possible error codes. These are *positive* numbers, but they
/// come from the kernel as negative numbers.
#[non_exhaustive]
#[derive(Copy, Clone)]
#[repr(isize)]
pub enum Error {
    /// (0) Unknown or invalid error
    Success, // 0
    /// (-1) Operation did not permission to execute
    OperationNotPermitted,
    /// (-2) Neither the file nor directory were present in the path
    NoSuchFileOrDirectory,
    /// (-3) Usually for `waitpid` with an invalid PID
    NoSuchProcess,
    /// (-4) If there happens to be an error during processing a system call
    InterruptedSystemCall,
    /// (-5) General input/output error
    IoError, // 5
    /// (-6) Gave a memory address, but couldn't be found in page table
    NoSuchAddress,
    /// (-7) For `execve`, when `argv` or `envp` exceeds 16 elements
    ArgumentListTooLong,
    /// (-8) For `execve` and `runelf` when the ELF file is invalid
    ExecFormatError,
    /// (-9) For any file descriptor that isn't allocated to this process
    BadFileNumber,
    /// (-10) For `waitpid(-1,X,X)`. When waiting on children but none exist
    NoChildProcesses, // 10
    /// (-11) An unspecified, but recoverable, error occurred
    TryAgain,
    /// (-12) Memory could not be allocated to complete the system call
    OutOfMemory,
    /// (-13) Changing to a directory without execute permission or `getdirents` without read permission
    PermissionDenied,
    /// (-14) Gave the kernel a buffer with an invalid address
    BadAddress,
    /// (-15) An invalid block device was given or a partition was not found
    BlockDeviceRequired, // 15
    /// (-16) Too many requests are waiting for a device
    DeviceOrResourceBusy,
    /// (-17) `O_EXCL` specified with a file that exists with `O_CREAT`
    FileExists,
    /// (-18) Tried to hard link across a VFS mount boundary
    CrossDeviceLink,
    /// (-19) A major, minor file device did not match any driver
    NoSuchDevice,
    /// (-20) Tried to `rmdir` or `chdir` to a file that is not a directory
    NotADirectory, // 20
    /// (-21) Tried to read or write to a file descriptior that describes a directory
    IsADirectory,
    /// (-22) General system call argument did not make sense
    InvalidArgument,
    /// (-23) File table in RCB overflowed
    FileTableOverflow,
    /// (-24) Too many open files, differs from [`Error::FileTableOverflow`] for open files only
    TooManyOpenFiles,
    /// (-25) Tried to open a console terminal from a device that is not a tele-type device (`tty`)
    NotATypewriter, // 25
    /// (-26) Tried to overwrite or remove an executable that is currently being executed
    TextFileBusy,
    /// (-27) Wrote to a file, but it exceeded the maximum size
    FileTooLarge,
    /// (-28) Tried to write to a block device, but not enough inodes or blocks exist
    NoSpaceLeftOnDevice,
    /// (-29) Tried to seek on a device that does not allow seeking
    IllegalSeek,
    /// (-30) Tried to write to a file system mounted `ro`
    ReadOnlyFileSystem, // 30
    /// (-31) A symbolic link loop was detected
    TooManyLinks,
    /// (-32) Tried to write to a file descriptor that closed in the process
    BrokenPipe,
    /// (-33) Read data, but didn't get all of it
    UnexpectedEof,
    /// (-34) Tried to read data, but the cursor was beyond the file size
    ReadOutOfBounds,
    /// (-35) Just like [`Error::ReadOutOfBounds`] except in the write direction
    WriteOutOfBounds, // 35
    /// (-36) Invalid system call
    InvalidSystemCall = 100,
}
impl core::cmp::PartialEq for Error {
    fn eq(&self, other: &Self) -> bool {
        let myi = isize::from(*self);
        let oti = isize::from(*other);
        myi.abs() == oti.abs()
    }
}
impl core::cmp::Eq for Error {}
impl core::cmp::PartialOrd for Error {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl core::cmp::Ord for Error {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        let myi = isize::from(*self);
        let oti = isize::from(*other);
        myi.cmp(&oti)
    }
}
impl Error {
    pub fn as_str(&self) -> &'static str {
        let num = usize::from(*self);
        ERROR_STRINGS[num]
    }
    pub fn as_neg_error(&self) -> isize {
        -(*self as isize).abs()
    }
}
impl core::fmt::Debug for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let num = usize::from(*self);
        write!(f, "{} (os errno {})", self.as_str(), num)
    }
}
impl From<Error> for isize {
    fn from(value: Error) -> Self {
        value as Self
    }
}
impl From<Error> for usize {
    fn from(value: Error) -> Self {
        let f = isize::from(value);
        f.unsigned_abs()
    }
}
impl From<isize> for Error {
    fn from(value: isize) -> Self {
        Self::from(value.unsigned_abs())
    }
}
impl From<usize> for Error {
    fn from(value: usize) -> Self {
        match value {
            1 => Error::OperationNotPermitted,
            2 => Error::NoSuchFileOrDirectory,
            3 => Error::NoSuchProcess,
            4 => Error::InterruptedSystemCall,
            5 => Error::IoError,
            6 => Error::NoSuchAddress,
            7 => Error::ArgumentListTooLong,
            8 => Error::ExecFormatError,
            9 => Error::BadFileNumber,
            10 => Error::NoChildProcesses,
            11 => Error::TryAgain,
            12 => Error::OutOfMemory,
            13 => Error::PermissionDenied,
            14 => Error::BadAddress,
            15 => Error::BlockDeviceRequired,
            16 => Error::DeviceOrResourceBusy,
            17 => Error::FileExists,
            18 => Error::CrossDeviceLink,
            19 => Error::NoSuchDevice,
            20 => Error::NotADirectory,
            21 => Error::IsADirectory,
            22 => Error::InvalidArgument,
            23 => Error::FileTableOverflow,
            24 => Error::TooManyOpenFiles,
            25 => Error::NotATypewriter,
            26 => Error::TextFileBusy,
            27 => Error::FileTooLarge,
            28 => Error::NoSpaceLeftOnDevice,
            29 => Error::IllegalSeek,
            30 => Error::ReadOnlyFileSystem,
            31 => Error::TooManyLinks,
            32 => Error::BrokenPipe,
            33 => Error::UnexpectedEof,
            34 => Error::ReadOutOfBounds,
            35 => Error::WriteOutOfBounds,
            _ => Error::InvalidSystemCall,
        }
    }
}

const ERROR_STRINGS: &[&str] = &[
    "Unknown error", // 0
    "Operation not permitted",
    "No such file or directory",
    "No such process",
    "Interrupted system call",
    "I/O error", // 5
    "No such address",
    "Argument list too long",
    "Exec format error",
    "Bad file number",
    "No child processes", // 10
    "Try again",
    "Out of memory",
    "Permission denied",
    "Bad address",
    "Block device required", // 15
    "Device or resource busy",
    "File exists",
    "Cross-device link",
    "No such device",
    "Not a directory", // 20
    "Is a directory",
    "Invalid argument",
    "File table overflow",
    "Too many open files",
    "Not a typewriter", // 25
    "Text file busy",
    "File too large",
    "No space left on device",
    "Illegal seek",
    "Read-only file system", // 30
    "Too many links",
    "Broken pipe",
    "Unexpected EOF",
    "Read out of bounds",
    "Write out of bounds", // 35
    "Invalid system call",
];
