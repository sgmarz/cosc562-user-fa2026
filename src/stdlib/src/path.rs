//! # Filesystem path types for `no_std` environments.
//! ## Overview
//! Provides [`Path`] (borrowed) and [`PathBuf`] (owned), closely mirroring
//! `std::path::Path` and `std::path::PathBuf`.  Only Unix-style `/`
//! separators are supported, and there is no Windows path logic.
//! ## Examples
//! ```rust
//! use crate::path::{Path, PathBuf};
//!
//! let p = Path::new("/usr/bin/rustc");
//! assert_eq!(p.file_name(), Some("rustc"));
//! assert_eq!(p.extension(), None);
//! assert_eq!(p.parent().unwrap().as_str(), "/usr/bin");
//!
//! let mut buf = PathBuf::from("/etc");
//! buf.push("fstab");
//! assert_eq!(buf.as_str(), "/etc/fstab");
//! buf.set_extension("bak");
//! assert_eq!(buf.as_str(), "/etc/fstab.bak");
//! ```
//! ## Authors
//! * © Stephen Marz - 21 May 2025

use alloc::{borrow::ToOwned, string::String};
use core::{fmt, ops::Deref};

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

const SEPARATOR: char = '/';
const SEPARATOR_BYTE: u8 = b'/';

// ---------------------------------------------------------------------------
// Component / Components
// ---------------------------------------------------------------------------

/// A single component of a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Component<'a> {
    /// The root directory `/`.
    RootDir,
    /// A reference to the current directory `.`.
    CurDir,
    /// A reference to the parent directory `..`.
    ParentDir,
    /// A normal path component (file or directory name).
    Normal(&'a str),
}

impl<'a> Component<'a> {
    /// The string representation of this component.
    pub fn as_str(&self) -> &'a str {
        match self {
            Self::RootDir => "/",
            Self::CurDir => ".",
            Self::ParentDir => "..",
            Self::Normal(s) => s,
        }
    }
}

impl<'a> fmt::Display for Component<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An iterator over the [`Component`]s of a [`Path`].
///
/// Created by [`Path::components()`].
#[derive(Clone, Debug)]
pub struct Components<'a> {
    path: &'a str,
    pos: usize,
    emitted_root: bool,
}

impl<'a> Iterator for Components<'a> {
    type Item = Component<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let bytes = self.path.as_bytes();

        // Emit RootDir once if the path starts with `/`.
        if !self.emitted_root && bytes.first() == Some(&SEPARATOR_BYTE) {
            self.emitted_root = true;
            // Skip past leading slashes.
            self.pos = 1;
            while self.pos < bytes.len() && bytes[self.pos] == SEPARATOR_BYTE {
                self.pos += 1;
            }
            return Some(Component::RootDir);
        }

        // Skip any separator run.
        while self.pos < bytes.len() && bytes[self.pos] == SEPARATOR_BYTE {
            self.pos += 1;
        }

        if self.pos >= bytes.len() {
            return None;
        }

        // Find the end of this component.
        let start = self.pos;
        while self.pos < bytes.len() && bytes[self.pos] != SEPARATOR_BYTE {
            self.pos += 1;
        }

        let segment = &self.path[start..self.pos];
        Some(match segment {
            "." => Component::CurDir,
            ".." => Component::ParentDir,
            _ => Component::Normal(segment),
        })
    }
}

// ---------------------------------------------------------------------------
// Ancestors
// ---------------------------------------------------------------------------

/// An iterator over the ancestors of a [`Path`].
///
/// Created by [`Path::ancestors()`].
#[derive(Clone, Debug)]
pub struct Ancestors<'a> {
    next: Option<&'a Path>,
}

impl<'a> Iterator for Ancestors<'a> {
    type Item = &'a Path;

    fn next(&mut self) -> Option<Self::Item> {
        let current = self.next?;
        self.next = current.parent();
        Some(current)
    }
}

// ---------------------------------------------------------------------------
// Iter (convenience iterator over &str segments)
// ---------------------------------------------------------------------------

/// An iterator over the components of a [`Path`] as `&str` slices.
///
/// Created by [`Path::iter()`].
#[derive(Clone, Debug)]
pub struct Iter<'a> {
    inner: Components<'a>,
}

impl<'a> Iterator for Iter<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next().map(|c| c.as_str())
    }
}

// ---------------------------------------------------------------------------
// Path (borrowed, like str)
// ---------------------------------------------------------------------------

/// A borrowed reference to a filesystem path (analogous to `str`).
///
/// This is an **unsized** type. You always work with it behind a reference
/// (`&Path`) or inside a [`PathBuf`].
#[derive(PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct Path {
    inner: str,
}

impl Path {
    // -- Construction ------------------------------------------------------

    /// Wrap a string slice as a `&Path` with zero cost.
    pub fn new<S: AsRef<str> + ?Sized>(s: &S) -> &Path {
        // Safety: Path is #[repr(transparent)] over str.
        unsafe { &*(s.as_ref() as *const str as *const Path) }
    }

    // -- Accessors ---------------------------------------------------------

    /// The underlying string.
    pub fn as_str(&self) -> &str {
        &self.inner
    }

    /// The underlying bytes.
    pub fn as_bytes(&self) -> &[u8] {
        self.inner.as_bytes()
    }

    /// True if the path has zero length.
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// True if the path starts with `/`.
    pub fn is_absolute(&self) -> bool {
        self.inner.as_bytes().first() == Some(&SEPARATOR_BYTE)
    }

    /// True if the path does not start with `/`.
    pub fn is_relative(&self) -> bool {
        !self.is_absolute()
    }

    // -- Components --------------------------------------------------------

    /// Iterate over the [`Component`]s of this path.
    pub fn components(&self) -> Components<'_> {
        Components {
            path: &self.inner,
            pos: 0,
            emitted_root: false,
        }
    }

    /// Iterate over the components as `&str` slices.
    pub fn iter(&self) -> Iter<'_> {
        Iter {
            inner: self.components(),
        }
    }

    // -- Decomposition -----------------------------------------------------

    /// The parent directory, or `None` if this is `/` or a bare filename.
    pub fn parent(&self) -> Option<&Path> {
        let s = self.trimmed();
        if s.is_empty() {
            return None;
        }
        if s == "/" {
            return None;
        }
        match s.rfind(SEPARATOR) {
            Some(0) => Some(Path::new("/")),
            Some(pos) => Some(Path::new(&self.inner[..pos])),
            None => {
                if self.inner.is_empty() {
                    None
                } else {
                    Some(Path::new(""))
                }
            }
        }
    }

    /// Iterate over this path and all of its ancestors.
    ///
    /// ```rust
    /// let p = Path::new("/a/b/c");
    /// let mut ancestors = p.ancestors();
    /// assert_eq!(ancestors.next(), Some(Path::new("/a/b/c")));
    /// assert_eq!(ancestors.next(), Some(Path::new("/a/b")));
    /// assert_eq!(ancestors.next(), Some(Path::new("/a")));
    /// assert_eq!(ancestors.next(), Some(Path::new("/")));
    /// assert_eq!(ancestors.next(), None);
    /// ```
    pub fn ancestors(&self) -> Ancestors<'_> {
        Ancestors { next: Some(self) }
    }

    /// The final component, if any, stripped of any trailing separators.
    ///
    /// Returns `None` for `/`, `.`, and `..`.
    pub fn file_name(&self) -> Option<&str> {
        let s = self.trimmed();
        match s.rsplit_once(SEPARATOR) {
            Some((_, name)) => Self::normal_or_none(name),
            None => Self::normal_or_none(s),
        }
    }

    /// The file stem — the portion of [`file_name`](Self::file_name) before
    /// the last `.`, if any.
    ///
    /// - `"foo.tar.gz"` → `Some("foo.tar")`
    /// - `"foo"` → `Some("foo")`
    /// - `".hidden"` → `Some(".hidden")`
    pub fn file_stem(&self) -> Option<&str> {
        let name = self.file_name()?;
        match name.rfind('.') {
            Some(0) | None => Some(name),
            Some(pos) => Some(&name[..pos]),
        }
    }

    /// The file extension — the portion of [`file_name`](Self::file_name)
    /// after the last `.`, if any.
    ///
    /// - `"foo.tar.gz"` → `Some("gz")`
    /// - `"foo"` → `None`
    /// - `".hidden"` → `None`
    pub fn extension(&self) -> Option<&str> {
        let name = self.file_name()?;
        match name.rfind('.') {
            Some(0) | None => None,
            Some(pos) => Some(&name[pos + 1..]),
        }
    }

    /// The prefix up to (but not including) the final component.
    ///
    /// Equivalent to `self.parent()` for most cases, but preserves
    /// trailing separators.  Returns `""` for bare filenames.
    pub fn directory(&self) -> &Path {
        let s = self.trimmed();
        match s.rfind(SEPARATOR) {
            Some(0) => Path::new("/"),
            Some(pos) => Path::new(&self.inner[..pos]),
            None => Path::new(""),
        }
    }

    // -- Joining -----------------------------------------------------------

    /// Create an owned [`PathBuf`] by joining `child` onto this path.
    ///
    /// If `child` is absolute, it replaces `self` entirely.
    pub fn join<P: AsRef<Path>>(&self, child: P) -> PathBuf {
        let mut buf = self.to_path_buf();
        buf.push(child);
        buf
    }

    // -- Predicates --------------------------------------------------------

    /// True if this path starts with the given prefix.
    pub fn starts_with<P: AsRef<Path>>(&self, base: P) -> bool {
        let base = base.as_ref();
        let mut self_comps = self.components();
        let mut base_comps = base.components();

        loop {
            match (base_comps.next(), self_comps.next()) {
                (None, _) => return true,
                (Some(_), None) => return false,
                (Some(a), Some(b)) => {
                    if a != b {
                        return false;
                    }
                }
            }
        }
    }

    /// True if this path ends with the given suffix.
    pub fn ends_with<P: AsRef<Path>>(&self, child: P) -> bool {
        let child = child.as_ref();
        let self_comps: alloc::vec::Vec<_> = self.components().collect();
        let child_comps: alloc::vec::Vec<_> = child.components().collect();

        if child_comps.len() > self_comps.len() {
            return false;
        }

        self_comps[self_comps.len() - child_comps.len()..] == child_comps[..]
    }

    /// Strip a prefix from this path, returning the remainder.
    pub fn strip_prefix<P: AsRef<Path>>(&self, base: P) -> Option<&Path> {
        let base = base.as_ref();
        let base_str = base.as_str().trim_end_matches(SEPARATOR);

        if base_str.is_empty() && self.is_absolute() {
            // Stripping "" or "/" from an absolute path.
            let rest = self.inner.trim_start_matches(SEPARATOR);
            return Some(Path::new(rest));
        }

        let self_str = &self.inner;
        if let Some(rest) = self_str.strip_prefix(base_str) {
            let after_sep = rest.trim_start_matches(SEPARATOR);
            Some(Path::new(after_sep))
        } else {
            None
        }
    }

    // -- Normalization -----------------------------------------------------

    /// Return a normalized [`PathBuf`] that resolves `.` and `..` components
    /// lexically (without touching the filesystem).
    ///
    /// ```rust
    /// let p = Path::new("/a/b/../c/./d");
    /// assert_eq!(p.normalize().as_str(), "/a/c/d");
    /// ```
    pub fn normalize(&self) -> PathBuf {
        let mut parts: alloc::vec::Vec<&str> = alloc::vec::Vec::new();
        let absolute = self.is_absolute();

        for component in self.components() {
            match component {
                Component::RootDir | Component::CurDir => {}
                Component::ParentDir => {
                    if !parts.is_empty() {
                        parts.pop();
                    }
                }
                Component::Normal(s) => parts.push(s),
            }
        }

        let mut result = String::new();
        if absolute {
            result.push(SEPARATOR);
        }
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                result.push(SEPARATOR);
            }
            result.push_str(part);
        }

        if result.is_empty() {
            result.push('.');
        }

        PathBuf { inner: result }
    }

    // -- Conversion --------------------------------------------------------

    /// Create an owned [`PathBuf`] from this borrowed path.
    pub fn to_path_buf(&self) -> PathBuf {
        PathBuf {
            inner: String::from(&self.inner),
        }
    }

    // -- Internal helpers --------------------------------------------------

    /// The inner string with trailing separators removed (except for root).
    fn trimmed(&self) -> &str {
        let s = self.inner.trim_end_matches(SEPARATOR);
        if s.is_empty() && self.inner.starts_with(SEPARATOR) {
            "/"
        } else {
            s
        }
    }

    /// Return `Some(name)` only if `name` is a normal component.
    fn normal_or_none(name: &str) -> Option<&str> {
        match name {
            "" | "." | ".." => None,
            _ => Some(name),
        }
    }
}

// -- Trait impls for Path ---------------------------------------------------

impl fmt::Debug for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{}\"", &self.inner)
    }
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.inner)
    }
}

impl AsRef<Path> for Path {
    fn as_ref(&self) -> &Path {
        self
    }
}

impl AsRef<str> for Path {
    fn as_ref(&self) -> &str {
        &self.inner
    }
}

impl AsRef<Path> for str {
    fn as_ref(&self) -> &Path {
        Path::new(self)
    }
}

impl AsRef<Path> for String {
    fn as_ref(&self) -> &Path {
        Path::new(self.as_str())
    }
}

impl<'a> From<&'a str> for &'a Path {
    fn from(s: &'a str) -> Self {
        Path::new(s)
    }
}

impl ToOwned for Path {
    type Owned = PathBuf;

    fn to_owned(&self) -> PathBuf {
        self.to_path_buf()
    }
}

// ---------------------------------------------------------------------------
// PathBuf (owned, like String)
// ---------------------------------------------------------------------------

/// An owned, mutable filesystem path (analogous to `String`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct PathBuf {
    inner: String,
}

impl PathBuf {
    // -- Construction ------------------------------------------------------

    /// Create an empty `PathBuf`.
    pub fn new() -> Self {
        Self {
            inner: String::new(),
        }
    }

    /// Create a `PathBuf` with the given capacity.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            inner: String::with_capacity(capacity),
        }
    }

    /// Create a `PathBuf` from a string.
    pub fn from<S: Into<String>>(s: S) -> Self {
        Self { inner: s.into() }
    }

    // -- Mutation -----------------------------------------------------------

    /// Append `child` to this path.
    ///
    /// If `child` is absolute, it replaces the entire path.
    /// Otherwise a separator is inserted if needed and `child` is appended.
    pub fn push<P: AsRef<Path>>(&mut self, child: P) {
        let child = child.as_ref();

        // Absolute child replaces everything.
        if child.is_absolute() {
            self.inner.clear();
            self.inner.push_str(child.as_str());
            return;
        }

        // Empty child is a no-op.
        if child.is_empty() {
            return;
        }

        // Ensure a separator between existing content and the new component.
        if !self.inner.is_empty() && !self.inner.ends_with(SEPARATOR) {
            self.inner.push(SEPARATOR);
        }

        self.inner.push_str(child.as_str());
    }

    /// Remove the last component.  Returns `false` if nothing was removed
    /// (path was empty or root).
    pub fn pop(&mut self) -> bool {
        match self.parent().map(|p| p.as_str().len()) {
            Some(len) if len < self.inner.len() => {
                self.inner.truncate(len);
                // Ensure we don't leave a bare empty string for root paths.
                if self.inner.is_empty() && len == 0 {
                    // Originally something like "file" — now empty.
                }
                true
            }
            _ => false,
        }
    }

    /// Replace the file name (final component).
    ///
    /// If there is no file name, this is equivalent to `push`.
    pub fn set_file_name<S: AsRef<str>>(&mut self, name: S) {
        if self.file_name().is_some() {
            self.pop();
        }
        self.push(name.as_ref());
    }

    /// Replace (or add) the extension.
    ///
    /// - If `ext` is empty, the extension (and its `.`) is removed.
    /// - If there is no file name, this is a no-op and returns `false`.
    ///
    /// Returns `true` if the extension was changed.
    pub fn set_extension<S: AsRef<str>>(&mut self, ext: S) -> bool {
        let ext = ext.as_ref();

        let file_name = match self.file_name() {
            Some(f) => String::from(f),
            None => return false,
        };

        // Compute the new file name.
        let stem = match file_name.rfind('.') {
            Some(0) | None => file_name.as_str(),
            Some(pos) => &file_name[..pos],
        };

        let mut new_name = String::from(stem);
        if !ext.is_empty() {
            new_name.push('.');
            new_name.push_str(ext);
        }

        self.set_file_name(&new_name);
        true
    }

    /// Clear the path, making it empty.
    pub fn clear(&mut self) {
        self.inner.clear();
    }

    /// Reserve capacity for at least `additional` more bytes.
    pub fn reserve(&mut self, additional: usize) {
        self.inner.reserve(additional);
    }

    /// The current capacity in bytes.
    pub fn capacity(&self) -> usize {
        self.inner.capacity()
    }

    // -- Conversion --------------------------------------------------------

    /// Consume this `PathBuf` and return the underlying `String`.
    pub fn into_string(self) -> String {
        self.inner
    }

    /// View as a borrowed `&Path`.
    pub fn as_path(&self) -> &Path {
        Path::new(&self.inner)
    }
}

// -- Deref to Path (the key ergonomic trait) --------------------------------

impl Deref for PathBuf {
    type Target = Path;

    fn deref(&self) -> &Path {
        Path::new(&self.inner)
    }
}

impl AsRef<Path> for PathBuf {
    fn as_ref(&self) -> &Path {
        self.as_path()
    }
}

impl AsRef<str> for PathBuf {
    fn as_ref(&self) -> &str {
        &self.inner
    }
}

impl core::borrow::Borrow<Path> for PathBuf {
    fn borrow(&self) -> &Path {
        self.as_path()
    }
}

// -- Trait impls for PathBuf ------------------------------------------------

impl fmt::Debug for PathBuf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{}\"", self.inner)
    }
}

impl fmt::Display for PathBuf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.inner)
    }
}

impl From<String> for PathBuf {
    fn from(s: String) -> Self {
        Self { inner: s }
    }
}

impl From<&str> for PathBuf {
    fn from(s: &str) -> Self {
        Self {
            inner: String::from(s),
        }
    }
}

impl From<PathBuf> for String {
    fn from(p: PathBuf) -> Self {
        p.inner
    }
}

impl core::iter::FromIterator<PathBuf> for PathBuf {
    fn from_iter<I: IntoIterator<Item = PathBuf>>(iter: I) -> Self {
        let mut buf = PathBuf::new();
        for p in iter {
            buf.push(p);
        }
        buf
    }
}

impl<'a> core::iter::FromIterator<&'a str> for PathBuf {
    fn from_iter<I: IntoIterator<Item = &'a str>>(iter: I) -> Self {
        let mut buf = PathBuf::new();
        for s in iter {
            buf.push(s);
        }
        buf
    }
}

// -- Write support: allows using write!() with PathBuf ----------------------

impl fmt::Write for PathBuf {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.inner.push_str(s);
        Ok(())
    }
}

// -- PartialEq cross-type comparisons --------------------------------------

impl PartialEq<str> for Path {
    fn eq(&self, other: &str) -> bool {
        self.inner == *other
    }
}

impl PartialEq<&str> for Path {
    fn eq(&self, other: &&str) -> bool {
        self.inner == **other
    }
}

impl PartialEq<str> for PathBuf {
    fn eq(&self, other: &str) -> bool {
        self.inner == *other
    }
}

impl PartialEq<&str> for PathBuf {
    fn eq(&self, other: &&str) -> bool {
        self.inner == **other
    }
}

impl PartialEq<Path> for PathBuf {
    fn eq(&self, other: &Path) -> bool {
        self.inner == other.inner
    }
}

impl PartialEq<PathBuf> for Path {
    fn eq(&self, other: &PathBuf) -> bool {
        self.inner == other.inner
    }
}
