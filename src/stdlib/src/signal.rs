//! # POSIX Signals
//! ## Authors
//! * © Stephen Marz - 10 October 2026

/// POSIX Signal values
#[repr(isize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub enum Signal {
    Hangup = 1,
    Interrupt = 2,
    Quit = 3,
    IllegalInstruction = 4,
    Trap = 5,
    Abort = 6,
    Bus = 7,
    FloatingPointException = 8,
    Kill = 9,
    User1 = 10,
    SegmentationViolation = 11,
    User2 = 12,
    Pipe = 13,
    Alarm = 14,
    Terminate = 15,
    Child = 17,
    Continue = 18,
    Stop = 19,
}
impl From<Signal> for isize {
    fn from(value: Signal) -> Self {
        value as isize
    }
}
impl From<isize> for Signal {
    fn from(value: isize) -> Self {
        match value {
            1 => Signal::Hangup,
            2 => Signal::Interrupt,
            3 => Signal::Quit,
            4 => Signal::IllegalInstruction,
            5 => Signal::Trap,
            6 => Signal::Abort,
            7 => Signal::Bus,
            8 => Signal::FloatingPointException,
            9 => Signal::Kill,
            10 => Signal::User1,
            11 => Signal::SegmentationViolation,
            12 => Signal::User2,
            13 => Signal::Pipe,
            14 => Signal::Alarm,
            15 => Signal::Terminate,
            17 => Signal::Child,
            18 => Signal::Continue,
            19 => Signal::Stop,
            _ => {
                panic!("invalid signal number #{}", value);
            }
        }
    }
}

pub type Action = fn(signum: u32);

#[repr(isize)]
pub enum SigProcMaskHow {
    Block = 0,
    Unblock = 1,
    Replace = 2,
}
impl From<SigProcMaskHow> for isize {
    fn from(value: SigProcMaskHow) -> Self {
        value as isize
    }
}
