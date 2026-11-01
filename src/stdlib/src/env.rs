//! # Runtime environment routines (args and environment)
//! ## Examples
//! ### Getting Command Line Arguments
//! Arguments can be collected into a vector.
//! ```rust
//! let args_as_vec = copy_args();
//! ```
//! Or they can be iterated.
//! ```rust
//! for (i, arg) in args().enumerate() {
//!     println!("  [{}] = {}", i, arg);
//! }
//! ```
//! ### Environment
//! Environment variables are key, value pairs.
//! ```rust
//! for (key, value) in env() {
//!     println!("  {} = {}", key, value);
//! }
//! ```
//! ## Authors
//! * © Stephen Marz - 10 October 2026

use alloc::{collections::BTreeMap, string::String, vec::Vec};

#[unsafe(link_section = ".data.args")]
static ARGS: crate::sync::OnceLock<Vec<String>> = crate::sync::OnceLock::new();
#[unsafe(link_section = ".data.env")]
static ENV: crate::sync::OnceLock<BTreeMap<String, String>> = crate::sync::OnceLock::new();

pub(super) fn set(args: Vec<String>, envp: BTreeMap<String, String>) {
    let _ = ARGS.set(args);
    let _ = ENV.set(envp);
}

/// # Clones the command line arguments and returns the cloned vector.
pub fn copy_args() -> Vec<String> {
    ARGS.get().expect("arguments are not initialized").clone()
}

/// # Clones the environment variables and returns the cloned map.
pub fn copy_env() -> BTreeMap<String, String> {
    ENV.get()
        .expect("environment variables are not initialized")
        .clone()
}

/// # Get an iterator over the command line arguments
pub fn args<'a>() -> core::slice::Iter<'a, String> {
    ARGS.get().expect("arguments are not initialized").iter()
}

/// # Get an iterator over the local copy of the environment variables
pub fn env<'a>() -> alloc::collections::btree_map::Iter<'a, String, String> {
    ENV.get().expect("environment is not initialized").iter()
}
