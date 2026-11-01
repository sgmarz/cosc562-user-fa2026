//! # Directory Functions
//! ## Authors
//! * © Stephen Marz - 10 October 2026

use core::ffi::CStr;

use crate::{error::Error, posix::getdirents, stat::Stat};
use alloc::{
    string::{String, ToString},
    vec::Vec,
};

/// # A raw directory entry from the kernel.
#[repr(C)]
#[derive(Debug, Copy, Clone)]
pub struct RawDirEntry {
    pub name: [u8; crate::MAX_C_STRING_SIZE],
    pub stat: Stat,
}

impl RawDirEntry {
    /// # Get the directory entries of the given path.
    pub fn get(path: &str) -> Result<Vec<Self>, Error> {
        let mut ret = Vec::with_capacity(crate::MAX_DIRENTS);
        ret.resize(crate::MAX_DIRENTS, Self::default());
        let size = getdirents(path, &mut ret)?;
        ret.resize(size, Self::default());
        Ok(ret)
    }
}
impl core::fmt::Display for RawDirEntry {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let s = CStr::from_bytes_until_nul(&self.name)
            .expect("invalid name")
            .to_string_lossy();
        core::fmt::Display::fmt(&s, f)
    }
}

impl Default for RawDirEntry {
    fn default() -> Self {
        Self {
            stat: Stat::default(),
            name: [0_u8; crate::MAX_C_STRING_SIZE],
        }
    }
}

/// Since this buffer is being sent to the kernel, we have to
/// make sure Rust doesn't do any weird stuff to it.
/// Buffer is 64-byte name + 36-byte stat = 100 bytes.
const _: () = assert!(core::mem::size_of::<RawDirEntry>() == 100);

/// # Synthesized directory entry.
///
/// Made from a [`crate::dir::RawDirEntry`].
#[derive(Debug)]
pub struct DirEntry {
    /// The single name of the entry. Is *not* a path.
    pub name: String,
    /// Synthesized [`crate::stat::Stat`] node.
    pub stat: Stat,
}
impl DirEntry {
    /// # Create a new directory entry
    pub fn new(name: String, stat: Stat) -> Self {
        Self { name, stat }
    }
    /// # Get a set of directory entries for a given path
    pub fn get(path: &str) -> Result<Vec<Self>, Error> {
        let results = RawDirEntry::get(path)?;
        Ok(results.into_iter().map(Self::from).collect::<Vec<Self>>())
    }
}
impl From<RawDirEntry> for DirEntry {
    fn from(value: RawDirEntry) -> Self {
        Self::new(value.to_string(), value.stat)
    }
}
