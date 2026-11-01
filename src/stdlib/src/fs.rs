//! # Input and Output Functions and Traits
//! ## Authors
//! * © Stephen Marz - 10 October 2026

use crate::{
    error::Error,
    posix::{close, dup, ftruncate, open, poll, read, seek, write},
    syscall::{SyscallNumbers, make_syscall},
};

/// Type a [`core::result::Result`] with the error side always being [`crate::error::Error`].
pub type IoResult<T> = core::result::Result<T, Error>;

/// # Write trait for streams that can be written
pub trait Write {
    /// # Write to the stream from the passed `data`
    /// ## Arguments
    /// * `data` - a reference to a byte slice to read from to write into the stream.
    /// ## Returns
    /// * [`IoResult::Err`] - if data could not be written, it returns an [`crate::error::Error`]
    /// * [`IoResult::Ok`] - if data could be written, even some, it returns the number of bytes it could write.
    fn write(&mut self, data: &[u8]) -> IoResult<usize>;
    /// # Write all data from the passed `data` to the stream
    /// ## Arguments
    /// * `data` - a reference to a byte slice to read from to write into the stream.
    /// ## Returns
    /// * [`IoResult::Err`] - if data could not be written or if the entire `data` buffer was not written.
    /// * [`IoResult::Ok`] - if data could be written and the number of bytes is >= the buffer size.
    fn write_all(&mut self, data: &[u8]) -> IoResult<usize> {
        let len = data.len();
        let mut amt = 0;
        while amt < len {
            amt += self.write(&data[amt..])?;
        }
        Ok(amt)
    }
}

/// # Read trait for streams that can be read
pub trait Read {
    /// # Read as much data that will fit in the passed buffer.
    /// ## Arguments
    /// * `data` - a mutable reference to a byte slice to read into.
    /// ## Returns
    /// * Ok(x) - x is the number of bytes written into `data`
    fn read(&mut self, data: &mut [u8]) -> IoResult<usize>;
    /// # Read exactly the number of bytes to fill in the passed buffer.
    fn read_exact(&mut self, data: &mut [u8]) -> IoResult<usize> {
        let len = data.len();
        let mut amt = 0_usize;
        while amt < len {
            amt += self.read(&mut data[amt..])?;
        }
        Ok(amt)
    }
}

/// # Seek *whence* for seeking within a stream
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
#[repr(isize)]
pub enum SeekFrom {
    /// Seek from the start of the stream. May only be a positive offset.
    Start(usize),
    /// Seek from the current cursor. May be negative (backwards) or positive (forwards).
    Current(isize),
    /// Seek from the end of the stream. May be 0 or negative.
    End(isize),
}

/// # Trait to control the cursor within a stream
pub trait Seek {
    /// # Seek the cursor to a position in the stream
    fn seek(&mut self, sf: SeekFrom) -> IoResult<usize>;
    /// # Tell the cursor position in the stream
    ///
    /// This method just calls `seek` with `Current(0)` by default.
    ///
    /// ### Returns
    ///
    /// * `IoResult::Ok(position)` - position wrapped in a result.
    /// * `IoResult::Err(x)` - the position could not be retrieved.
    fn tell(&mut self) -> IoResult<usize> {
        self.seek(SeekFrom::Current(0))
    }
}

/// # Trait of a stream that can be truncated.
///
/// Truncation is used to both shrink and grow (zero-fill) a file stream.
pub trait Truncate {
    /// # Truncate a stream to the given size
    fn truncate(&mut self, to: usize) -> IoResult<usize>;
}

/// # Trait of a stream that can be flushed.
pub trait Flush {
    /// # Flush the stream
    fn flush(&mut self) -> IoResult<()>;
}

/// # A pollable item, such as a file or socket.
pub trait Poll {
    fn poll(&self) -> IoResult<usize>;
}

const FD_LEAKED_BIT: u8 = 1;

/// A file descriptor structure. Wraps a file descriptor integer.
///
/// This structure maintains the state the file descriptor was opened, but it
/// can become desynchronized if the internal FD is changed without using
/// one of these methods.
pub struct FileDescriptor {
    internal_fd: isize,
    flags: OpenFlags,
    state: u8,
}
impl FileDescriptor {
    /// # Wrap a numeric file descriptor into this structure.
    /// ## Arguments
    /// * `internal_fd` - the file descriptor to wrap
    /// * `flags` - the flags that were used to open `internal_fd`
    /// ## Returns
    /// * a wrapped [`crate::fs::FileDescriptor`]
    /// ## SAFETY
    /// This is inherently unsafe because there is no way to verify that the flags
    /// passed are the flags of the internal file descriptor. We also don't know
    /// whether the file descriptor is opened or closed or the direction
    /// (read, write, or both).
    pub(super) unsafe fn wrap(internal_fd: isize, flags: OpenFlags) -> Self {
        Self {
            internal_fd,
            flags,
            state: 0,
        }
    }
    /// # Open a path read-only
    pub fn read(path: &str) -> IoResult<Self> {
        let flags = OpenFlags::new().read();
        open(path, flags, 0)
    }
    pub fn write_continue(path: &str) -> IoResult<Self> {
        let flags = OpenFlags::new().write();
        open(path, flags, 0)
    }
    /// # Open a path write-only
    pub fn write(path: &str) -> IoResult<Self> {
        let flags = OpenFlags::new().write().truncate();
        open(path, flags, 0)
    }
    pub fn create_exclusive(path: &str, mode: u16) -> IoResult<Self> {
        let flags = OpenFlags::new()
            .read()
            .write()
            .create()
            .exclusive()
            .truncate();
        open(path, flags, mode)
    }
    /// # Open a path
    pub fn create(path: &str, mode: u16) -> IoResult<Self> {
        let flags = OpenFlags::new().read().write().create().truncate();
        open(path, flags, mode)
    }
    /// # Return the internal file descriptor number of this stream.
    pub fn fd(&self) -> isize {
        self.internal_fd
    }
    /// # Duplicate this stream
    pub fn dup(&self) -> IoResult<Self> {
        self.dup2(-1)
    }
    /// # Duplicate this stream to a particular file descriptor number
    pub fn dup2(&self, to: isize) -> IoResult<Self> {
        let newfd = dup(self.fd(), to)?;
        let wrapped = unsafe { Self::wrap(newfd, self.flags) };
        IoResult::Ok(wrapped)
    }
    /// # Read at a given offset without moving the cursor
    pub fn read_at(&mut self, offset: usize, bytes: &mut [u8]) -> IoResult<usize> {
        let old_seek = self.seek(SeekFrom::Current(0))?;
        self.seek(SeekFrom::Start(offset))?;
        self.read(bytes)?;
        self.seek(SeekFrom::Start(old_seek))
    }
    /// # Write to a given offset without moving the cursor.
    pub fn write_at(&mut self, offset: usize, bytes: &[u8]) -> IoResult<usize> {
        let old_seek = self.seek(SeekFrom::Current(0))?;
        self.seek(SeekFrom::Start(offset))?;
        self.write(bytes)?;
        self.seek(SeekFrom::Start(old_seek))
    }
    /// # Leak the file descriptor so it does not close when it Drops.
    /// This is useful when handing off a [`FileDescriptor`] to a child
    pub fn leak(&mut self) {
        self.state |= FD_LEAKED_BIT;
    }
}
impl Clone for FileDescriptor {
    fn clone(&self) -> Self {
        let result = match make_syscall!(SyscallNumbers::Dup, self.internal_fd, -1) {
            Err(e) => panic!("Unable to clone file descriptor: {:?}", e),
            Ok(r) => r,
        };
        Self {
            internal_fd: result,
            flags: self.flags,
            state: self.state,
        }
    }
}
impl Read for FileDescriptor {
    fn read(&mut self, data: &mut [u8]) -> IoResult<usize> {
        if !self.flags.is_read() {
            return IoResult::Err(Error::InvalidArgument);
        }
        read(self.internal_fd, data)
    }
}
impl Write for FileDescriptor {
    fn write(&mut self, data: &[u8]) -> IoResult<usize> {
        if !self.flags.is_write() {
            return IoResult::Err(Error::InvalidArgument);
        }
        write(self.internal_fd, data)
    }
}
impl Flush for FileDescriptor {
    fn flush(&mut self) -> IoResult<()> {
        crate::posix::flush(self.fd())
    }
}

impl Seek for FileDescriptor {
    fn seek(&mut self, sf: SeekFrom) -> IoResult<usize> {
        seek(self.internal_fd, sf)
    }
}
impl Truncate for FileDescriptor {
    fn truncate(&mut self, to: usize) -> IoResult<usize> {
        ftruncate(self.fd(), to as isize).map(|x| x as usize)
    }
}
impl Poll for FileDescriptor {
    fn poll(&self) -> IoResult<usize> {
        poll(self.fd())
    }
}
impl Drop for FileDescriptor {
    fn drop(&mut self) {
        if 0 == FD_LEAKED_BIT & self.state {
            let _ = close(self.internal_fd);
        }
    }
}

/// # Wrap `stdin` and get a single character.
pub fn getchar() -> Option<u8> {
    let mut buffer = [0_u8; 1];
    let mut stdin = unsafe { FileDescriptor::wrap(0, OpenFlags::new().read()) };
    match stdin.read(&mut buffer) {
        IoResult::Ok(1) => Some(buffer[0]),
        _ => None,
    }
}

/// # Wrap `stdout` and write a single character.
pub fn putchar(c: char) {
    let buffer = [c as u8];
    let mut stdout = unsafe { FileDescriptor::wrap(1, OpenFlags::new().write()) };
    let _ = stdout.write(&buffer);
}

/// # Open flags to use with `open` system call.
mod open_flags {
    pub const READ: isize = 0o001;
    pub const WRITE: isize = 0o002;
    pub const CREATE: isize = 0o100;
    pub const EXCL: isize = 0o200;
    pub const TRUNC: isize = 0o1000;
    pub const APPEND: isize = 0o2000 | READ | WRITE;
    pub const DIRECTORY: isize = 0o200000;
}

/// # Flags used to open a file descriptor
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct OpenFlags(isize);
impl OpenFlags {
    pub const fn new() -> Self {
        Self::wrap(0)
    }
    pub fn is_create(&self) -> bool {
        self.0 & open_flags::CREATE != 0
    }
    pub fn create(self) -> Self {
        Self::wrap(self.0 | open_flags::CREATE)
    }
    pub fn is_read(&self) -> bool {
        self.0 & open_flags::READ != 0
    }
    pub fn read(self) -> Self {
        Self::wrap(self.0 | open_flags::READ)
    }
    pub fn is_write(&self) -> bool {
        self.0 & open_flags::WRITE != 0
    }
    pub fn write(self) -> Self {
        Self::wrap(self.0 | open_flags::WRITE)
    }
    pub fn is_exclusive(&self) -> bool {
        self.0 & open_flags::EXCL != 0
    }
    pub fn exclusive(self) -> Self {
        Self::wrap(self.0 | open_flags::EXCL)
    }
    pub fn is_truncate(&self) -> bool {
        self.0 & open_flags::TRUNC != 0
    }
    pub fn truncate(self) -> Self {
        Self::wrap(self.0 | open_flags::TRUNC)
    }
    pub fn is_append(&self) -> bool {
        self.0 & open_flags::APPEND != 0
    }
    pub fn append(self) -> Self {
        Self::wrap(self.0 | open_flags::APPEND)
    }
    pub fn is_directory(&self) -> bool {
        self.0 & open_flags::DIRECTORY != 0
    }
    pub fn directory(self) -> Self {
        Self::wrap(self.0 | open_flags::DIRECTORY)
    }
    const fn wrap(flags: isize) -> Self {
        Self(flags)
    }
}
impl From<OpenFlags> for isize {
    fn from(value: OpenFlags) -> Self {
        value.0
    }
}
