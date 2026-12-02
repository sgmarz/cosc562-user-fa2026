#![no_std]
#![no_main]
use stdlib::prelude::*;

/// How many characters can be in the input line?
const MAX_INPUT: usize = 36;

#[unsafe(no_mangle)]
fn main() -> isize {
    println!("Arguments\n~~~~~~~~~");
    for (i, arg) in args().enumerate() {
        println!("  [{}] = {}", i, arg);
    }
    println!("\nEnvironment\n~~~~~~~~~~~");
    for (key, value) in env() {
        println!("  {} = {}", key, value);
    }
    let mut input = [0u8; MAX_INPUT];
    let mut i = 0;
    loop {
        print_prompt();
        loop {
            if let Some(c) = getchar() {
                if c == b'\n' || c == b'\r' {
                    println!();
                    if i > 0 {
                        run_command(&input[..i]);
                    }
                    break;
                }
                if c == 8 || c == 127 {
                    if i > 0 {
                        i -= 1;
                        print!("\x08 \x08");
                    }
                    continue;
                }
                if i >= input.len() {
                    continue;
                }
                if c == 0x1b {
                    let esc1 = getchar().unwrap_or(0_u8);
                    let esc2 = getchar().unwrap_or(0_u8);
                    if esc1 == 0x5b {
                        match esc2 {
                            0x41 => println!("UP"),    // Up arrow
                            0x42 => println!("DOWN"),  // Down arrow
                            0x43 => println!("RIGHT"), // Right arrow
                            0x44 => println!("LEFT"),  // Left arrow
                            _ => {}
                        }
                    }
                    continue;
                }
                if c == 4 {
                    // Ctrl-D
                    println!();
                    println!("EOF received, bye!");
                    return 0;
                }
                input[i] = c;
                i += 1;
                print!("{}", c as char);
            } else {
                let _ = usleep(50);
            }
        }
    }
}

fn print_prompt() {
    let tm = RealTime::now().unwrap_or_default();
    let cwd = getcwd().expect("unable to get CWD");
    print!(
        "{:>02}:{:>02}:{:>02} {}> ",
        tm.get_clock_hours(),
        tm.get_clock_minutes(),
        tm.get_clock_seconds(),
        cwd,
    );
}

struct Command {
    name: &'static str,
    description: &'static str,
    handler: fn(),
}

const COMMANDS: &[Command] = &[
    Command {
        name: "?",
        description: "Show this message",
        handler: print_help,
    },
    Command {
        name: "help",
        description: "Show this message",
        handler: print_help,
    },
    Command {
        name: "quit",
        description: "Power off the system",
        handler: poweroff_handler,
    },
    Command {
        name: "exit",
        description: "Exit the console.",
        handler: exit_handler,
    },
    Command {
        name: "hl",
        description: "Run a heavy loop for testing",
        handler: heavy_loop,
    },
    Command {
        name: "ps",
        description: "Show process information",
        handler: ps_handler,
    },
    Command {
        name: "ls",
        description: "List directory entries",
        handler: ls_handler,
    },
    Command {
        name: "clock",
        description: "Show the current time",
        handler: clock,
    },
];

fn exit_handler() {
    println!("Exiting the console. Bye!");
    exit(0);
}

fn ps_handler() {
    let ps_result = stdlib::posix::ps();
    if ps_result.is_err() {
        return;
    }
    let ps = ps_result.unwrap();
    for p in ps {
        println!("{:?}", p);
    }
}

fn poweroff_handler() {
    println!("Powering off the system...");
    poweroff();
}

fn print_help() {
    println!("Available commands:");
    for cmd in COMMANDS {
        println!("   {:<10} - {}", cmd.name, cmd.description);
    }
}

fn heavy_loop() {
    let mut v: i32 = 0;
    let x = &raw mut v;
    for _ in 0..1_000_000_000 {
        unsafe {
            let z = x.read_volatile();
            x.write_volatile(z + 1);
        }
    }
    println!("Loop done, value = {}", v);
}

fn clock() {
    loop {
        let c = getchar();
        if c.is_some() {
            println!();
            break;
        }
        let tm = RealTime::now().unwrap_or_default();
        print!(
            "\r{:02}:{:02}:{:02}                                     \r",
            tm.get_clock_hours(),
            tm.get_clock_minutes(),
            tm.get_clock_seconds()
        );
        let _ = sleep(1);
    }
}

fn ls_handler() {
    let cwd = match getcwd() {
        Err(e) => {
            eprintln!("{:?}", e);
            return;
        }
        Ok(x) => x,
    };
    let mut entries = match DirEntry::get(&cwd) {
        Err(e) => {
            eprintln!("{:?}", e);
            return;
        }
        Ok(x) => x,
    };
    entries.sort_by(|left, right| left.name.cmp(&right.name));
    println!("{} entries.", entries.len());
    let mut i = 0_u8;
    for dent in entries {
        print!("{:<13} ", dent.name);
        if i >= 8 {
            println!();
            i = 0;
        } else {
            i += 1;
        }
    }
}

fn run_command(cmd: &[u8]) {
    for command in COMMANDS {
        if cmd == command.name.as_bytes() {
            (command.handler)();
            return;
        }
    }
    println!(
        "Unknown command: {}",
        core::str::from_utf8(cmd).unwrap_or("<invalid utf-8>")
    );
}

/// # Get a character from standard input.
fn getchar() -> Option<u8> {
    match STDIN.get().expect("invalid STDIN").try_lock() {
        Some(mut stdin) => {
            let mut buffer = [0_u8; 1];
            match stdin.read(&mut buffer) {
                Ok(1) => Some(buffer[0]),
                Ok(_) | Err(_) => None,
            }
        }
        _ => None,
    }
}
