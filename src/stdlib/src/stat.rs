//! # File Stats (metadata)
//! ## Authors
//! * © Stephen Marz - 10 August 2026

use crate::{error::Error, posix::stat};
use alloc::string::String;

#[derive(Debug, Default, Clone, Copy)]
#[repr(C)]
pub struct Stat {
    pub mode: u16,
    pub blkdev: u16,
    pub uid: u16,
    pub gid: u16,
    pub inode: u32,
    pub nlink: u32,
    pub majmin: u32,
    pub size: u32,
    pub atime: u32,
    pub mtime: u32,
    pub ctime: u32,
}
const _: () = {
    assert!(core::mem::size_of::<Stat>() == 36);
};

impl Stat {
    pub fn get(path: &str) -> Result<Self, Error> {
        stat(path)
    }
    pub fn permissions(&self) -> u16 {
        self.mode & 0o777
    }

    pub fn file_type(&self) -> u16 {
        self.mode & S_IFMT
    }

    pub fn major(&self) -> u32 {
        self.majmin >> 8
    }

    pub fn minor(&self) -> u32 {
        self.majmin & 0xFF
    }

    pub fn make_combined_list(&self) -> String {
        make_combined_list(self.mode)
    }
}

/// # Create a permissions/type combined list
pub fn make_combined_list(mode: u16) -> String {
    let mut ret = String::with_capacity(10);
    ret.push(match mode & S_IFMT {
        S_IFDIR => 'd',
        S_IFLNK => 'l',
        S_IFBLK => 'b',
        S_IFCHR => 'c',
        S_IFSOCK => 's',
        S_IFIFO => 'p',
        _ => '-',
    });
    // Owner
    ret.push(if 0 != mode & S_IRUSR { 'r' } else { '-' });
    ret.push(if 0 != mode & S_IWUSR { 'w' } else { '-' });
    ret.push(if 0 != mode & S_IXUSR { 'x' } else { '-' });
    // Group
    ret.push(if 0 != mode & S_IRGRP { 'r' } else { '-' });
    ret.push(if 0 != mode & S_IWGRP { 'w' } else { '-' });
    ret.push(if 0 != mode & S_IXGRP { 'x' } else { '-' });
    // Other
    ret.push(if 0 != mode & S_IROTH { 'r' } else { '-' });
    ret.push(if 0 != mode & S_IWOTH { 'w' } else { '-' });
    ret.push(if 0 != mode & S_IXOTH { 'x' } else { '-' });
    ret
}

/// POSIX permissions and masking constants.
pub const S_IFMT: u16 = 0o170000;
pub const S_IFSOCK: u16 = 0o140000;
pub const S_IFLNK: u16 = 0o120000;
pub const S_IFREG: u16 = 0o100000;
pub const S_IFBLK: u16 = 0o60000;
pub const S_IFDIR: u16 = 0o40000;
pub const S_IFCHR: u16 = 0o20000;
pub const S_IFIFO: u16 = 0o10000;
pub const S_ISUID: u16 = 0o4000;
pub const S_ISGID: u16 = 0o2000;
pub const S_ISVTX: u16 = 0o1000;

pub const S_IRWXU: u16 = 0o700;
pub const S_IRUSR: u16 = 0o400;
pub const S_IWUSR: u16 = 0o200;
pub const S_IXUSR: u16 = 0o100;

pub const S_IRWXG: u16 = 0o70;
pub const S_IRGRP: u16 = 0o40;
pub const S_IWGRP: u16 = 0o20;
pub const S_IXGRP: u16 = 0o10;

pub const S_IRWXO: u16 = 0o7;
pub const S_IROTH: u16 = 0o4;
pub const S_IWOTH: u16 = 0o2;
pub const S_IXOTH: u16 = 0o1;
