//! # Command Set for Terminal Emulator
//! ## Overview
//! The child is forked to handle keyboard, mouse, and tablet input. When
//! the parent needs information, it can send a command to the child via
//! the pipe since that's our only IPC.
//! ## Authors
//! * © Stephen Marz - 19 October 2026
use core::slice::{from_raw_parts, from_raw_parts_mut};
use stdlib::{error::Error, event::InputEvent};

/// # Parent-to-child IPC commands
#[repr(u8)]
#[derive(PartialEq, Eq, Clone, Default)]
pub enum Command {
    #[default]
    Quit,
    Keyboard,
    Mouse,
    Tablet,
}
impl Command {
    pub fn as_bytes(&self) -> &[u8] {
        let ptr = self as *const Command as *const u8;
        unsafe { from_raw_parts(ptr, size_of::<Self>()) }
    }
    pub fn as_bytes_mut(&mut self) -> &mut [u8] {
        let ptr = self as *mut Command as *mut u8;
        unsafe { from_raw_parts_mut(ptr, size_of::<Self>()) }
    }
}
impl From<u8> for Command {
    fn from(value: u8) -> Self {
        match value {
            1 => Self::Keyboard,
            2 => Self::Mouse,
            3 => Self::Tablet,
            _ => Self::Quit,
        }
    }
}
impl From<Command> for u8 {
    fn from(value: Command) -> Self {
        match value {
            Command::Quit => 0,
            Command::Keyboard => 1,
            Command::Mouse => 2,
            Command::Tablet => 3,
        }
    }
}

#[repr(C)]
#[derive(Clone, Default)]
pub struct ChildToParentResponse {
    pub command: Command,
    pub event: InputEvent,
}
impl ChildToParentResponse {
    pub const fn new(command: Command, event: InputEvent) -> Self {
        Self { command, event }
    }
    pub fn new_from(command: &Command, event: &InputEvent) -> Self {
        let command = command.clone();
        let event = event.clone();
        Self::new(command, event)
    }
    pub fn new_from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < size_of::<Self>() {
            return None;
        }
        let ptr = bytes.as_ptr() as *const Self;
        Some(unsafe { (*ptr).clone() })
    }
    pub fn as_bytes(&self) -> &[u8] {
        let ptr = self as *const Self as *const u8;
        unsafe { from_raw_parts(ptr, size_of::<Self>()) }
    }
    pub fn as_bytes_mut(&mut self) -> &mut [u8] {
        let ptr = self as *mut Self as *mut u8;
        unsafe { from_raw_parts_mut(ptr, size_of::<Self>()) }
    }
}
impl TryFrom<&[u8]> for ChildToParentResponse {
    type Error = Error;
    fn try_from(value: &[u8]) -> Result<Self, Self::Error> {
        if value.len() < size_of::<Self>() {
            return Err(Error::InvalidArgument);
        }
        let ptr = value.as_ptr() as *const Self;
        Ok(unsafe { (*ptr).clone() })
    }
}
