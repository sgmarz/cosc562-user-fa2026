//! # Graphical Terminal Emulator
//! ## Authors
//! * © Stephen Marz - 19 October 2026
#![no_std]
#![no_main]

use alloc::collections::VecDeque;
use command::{ChildToParentResponse, Command};
use stdlib::prelude::*;

/// How long do we pause if nothing happened (in ms)?
const IDLE_PAUSE: u64 = 500;
/// How long to wait after receiving keyboard/tablet inputs (in ms)?
const INPUT_PAUSE: u64 = 400;
/// What error code should be returned on a child wait problem?
const CHILD_WAIT_FAILURE: isize = -2;
/// What is the leftmost vertical line for the cursor
const CURSOR_LEFT_EDGE: u32 = 15;
/// Where to start the cursor when the program starts
const CURSOR_START: Point = Point::new(CURSOR_LEFT_EDGE, 50);
/// Tennessee Orange (255, 130, 0)
const TN_ORANGE: Pixel = Pixel::new(255, 130, 0, 255);
/// Bright White (255, 255, 255)
const WHITE: Pixel = Pixel::new(255, 255, 255, 255);
/// Tennessee Smokey Gray (75, 75, 75)
const SMOKEY: Pixel = Pixel::new(75, 75, 75, 255);
/// Font scaling factor (5x tall and 5x wide)
const FONT_SCALE: Point = Point::new(5, 5);
/// Regular font
const FONT: Font = Font::new(
    WHITE,
    TN_ORANGE,
    FONT_SCALE.y as usize,
    FONT_SCALE.x as usize,
);
/// Error font
const ERR_FONT: Font = Font::new(WHITE, SMOKEY, FONT_SCALE.y as usize, FONT_SCALE.x as usize);
/// Maximum number of events that can be stored for each buffer
const MAX_EVENTS: usize = 100;
/// Number of retries for `waitpid`
const WAITING_RETRIES: usize = 10;

#[unsafe(no_mangle)]
fn main() -> isize {
    let (child_pid, duplex) = spawn(child).expect("unable to spawn child");
    let err_code = parent(duplex);
    for _ in 0..WAITING_RETRIES {
        match wait(false) {
            Ok((child, status)) => {
                println!("{} exited as {:?}", child, status);
                return err_code;
            }
            Err(e) => {
                eprintln!("ERROR waiting on {}: {:?}", child_pid, e);
            }
        }
    }
    CHILD_WAIT_FAILURE
}

/// # Parent manages the framebuffer
/// ## Arguments
/// * `duplex` - communication channel to the child as a [`Duplex`].
/// ## Returns
/// Returns an error code back to `main`.
fn parent(mut duplex: Duplex) -> isize {
    let mut fbcon =
        FileDescriptor::read(FBCON_DEV_FL).expect("unable to open framebuffer control device");
    let mut fb = FileDescriptor::read(FB_DEV_FL).expect("unable to open framebuffer");
    let (width, height) =
        get_fb_dimensions(&mut fbcon).expect("unable to get framebuffer dimensions");
    let mut framebuffer = Framebuffer::new(width, height);
    let mut cursor = CURSOR_START;
    let mut command_buffer = [0_u8; 32];
    let mut command_cursor = 0_usize;
    let mut command_len = 0_usize;

    // First, clear the screen
    framebuffer.clear(FONT.bgcolor);
    framebuffer
        .write_all_to_stream_now(&mut fb)
        .expect("unable to write to FB stream");
    {
        let drawn = framebuffer.draw_str("COSC562 Terminal Emulator (Fall 2026)", cursor, ERR_FONT);
        let _ = framebuffer.write_to_stream_now(&mut fb, drawn);
        cursor.x = (cursor.x + drawn.width) % width as u32;
        cursor.y = (cursor.y + drawn.height) % height as u32;
    }
    let mut handled: bool;
    let mut blink: bool = true;
    'evloop: loop {
        handled = false;
        let mut response = ChildToParentResponse::default();
        let response_as_bytes = response.as_bytes_mut();
        if duplex.poll_read().expect("unable to poll child") > 0 {
            duplex.read_exact(response_as_bytes).expect("invalid read");
            if response.command == Command::Keyboard && command_buffer.len() > command_len {
                command_len += 1;
                command_buffer[command_cursor] = response.event.value as u8;
                command_cursor += 1;
                if command_buffer.starts_with(b"quit") {
                    break 'evloop;
                }
            }
        }
        // If nothing happened, just blink the cursor
        if !handled {
            blink = !blink;
            if blink {
                // No need to store the drawn rectangle. Instead, we will just
                // make it ourselves.
                let _ = framebuffer.draw_char('_', cursor, FONT);
            }
            let drawn = Rectangle::new(
                cursor.x,
                cursor.y,
                FONT.width_scale as u32,
                FONT.height_scale as u32,
            );
            // Draw here. If the cursor is on, above will turn it off, otherwise, we draw
            // what we wrote on the previous iteration of this loop.
            if framebuffer.write_to_stream(&mut fb, drawn).is_err() {
                eprintln!("Unable to write framebuffer.");
            }

            // Remove the cursor (if it's on) on our framebuffer only. If anything updates, the cursor
            // will be removed once the update is transferred. Since we are not writing it to the stream
            // it'll just be ready in case anything else writes to the framebuffer.
            let _ = framebuffer.draw_char(' ', cursor, FONT);
            // Pause for half a second
            let _ = usleep(IDLE_PAUSE);
        }
    }
    // Send quit signal to child
    let command = Command::Quit;
    duplex.write(command.as_bytes()).is_ok() as isize
}

/// # Child manages inputs
/// ## Arguments
/// * `duplex` - communication channel to the parent as [`Duplex`].
/// ## Returns
/// The exit code handed back to the parent.
fn child(mut duplex: Duplex) -> isize {
    let mut keyboard =
        FileDescriptor::read(KEYBOARD_DEV_FL).expect("unable to open keyboard input device.");
    let mut tablet = FileDescriptor::read(TABLET_DEV_FL).expect("unable to open tablet device");
    let mut keyboard_events: VecDeque<InputEvent> = VecDeque::new();
    let mut tablet_events: VecDeque<InputEvent> = VecDeque::new();
    let mut parent_command = Command::Quit;
    let mut handled: bool;
    loop {
        handled = false;
        if duplex.poll_read().expect("unable to poll parent") > 0 {
            let bytes = parent_command.as_bytes_mut();
            let _ = duplex.read(bytes);
            if parent_command == Command::Quit {
                // Quit code
                return 0;
            } else if parent_command == Command::Keyboard {
                // Keyboard
                if let Some(event) = keyboard_events.pop_front() {
                    let response = ChildToParentResponse::new(Command::Keyboard, event);
                    let bytes = response.as_bytes();
                    let _ = duplex.write_all(bytes);
                } else {
                    let response =
                        ChildToParentResponse::new(Command::Keyboard, InputEvent::default());
                    let bytes = response.as_bytes();
                    let _ = duplex.write_all(bytes);
                }
            } else if parent_command == Command::Tablet {
                // Tablet
                if let Some(event) = tablet_events.pop_front() {
                    let response = ChildToParentResponse::new(Command::Tablet, event);
                    let bytes = response.as_bytes();
                    let _ = duplex.write_all(bytes);
                } else {
                    let response =
                        ChildToParentResponse::new(Command::Tablet, InputEvent::default());
                    let bytes = response.as_bytes();
                    let _ = duplex.write_all(bytes);
                }
            }
            handled = true;
        }
        if keyboard.poll().expect("keyboard is closed") > 0 {
            let mut input_buffer = InputEvent::default();
            let as_bytes = input_buffer.as_bytes_mut();
            keyboard
                .read_exact(as_bytes)
                .expect("unable to read from keyboard");
            if input_buffer.etype == ET_KEY && keyboard_events.len() < MAX_EVENTS {
                keyboard_events.push_back(input_buffer);
            }
            handled = true;
        }
        if tablet.poll().expect("tablet is closed") > 0 {
            let mut input_buffer = InputEvent::default();
            let as_bytes = input_buffer.as_bytes_mut();
            tablet
                .read_exact(as_bytes)
                .expect("unable to read from tablet");
            if (input_buffer.etype == ET_KEY || input_buffer.etype == ET_ABS)
                && tablet_events.len() < MAX_EVENTS
            {
                tablet_events.push_back(input_buffer);
            }
            handled = true;
        }
        // Sleep if there is nothing to do. This just gives the child a pause
        // so that it doesn't eat up the CPU.
        if !handled {
            let _ = usleep(INPUT_PAUSE);
        }
    }
    // Return is done when [`Command::Quit`] is received
}

pub mod command;
