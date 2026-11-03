# stdlib

**A `no_std`-based user space standard library and core program suite for student-built operating systems.**

COSC 562 — Fall 2026 · University of Tennessee, Knoxville

---

## What this is

Every student in this course builds their own operating system kernel. There is a common high-level interface, but students have the freedom to design his or her kernel.

What they *don't* differ in is the **system call interface**. The ABI is standardized across the
entire class, which means the user space built here runs unmodified on any student's kernel that
correctly implements the specification.

This repository is that user space. It contains one library and three programs:

| Component | Description |
| :--- | :--- |
| **`stdlib`** | The user space standard library. Syscall wrappers, allocator, collections, I/O, and process primitives. Everything else links against this. |
| **`init`** | The init process. Granted PID 1, started by the kernel, responsible for bringing up the rest of user space and reaping orphans. |
| **`shell`** | A console-based shell. Command parsing, built-ins, process spawning, and job control over the serial console. |
| **`terminal`** | A GPU-based terminal emulator. Font rasterization and framebuffer rendering against the GPU device, with input from the keyboard and mouse devices. |

> You will build a fourth user application that will use the `stdlib` library.

---

## Why a shared user space

**It makes the ABI real.** A specification you only implement against your own tests is a
specification you can quietly get wrong. When your kernel has to run code written by thirty other
people, ABI conformance stops being theoretical. If `init` doesn't come up on your kernel, you have
a bug.

**It separates the two halves of the problem.** Debugging user space on a kernel you also wrote
means every bug has two possible homes. Pulling the library into a shared, reviewed, known-good
repository means that when something breaks, you can reason about which side it broke on.

**It's how real systems work.** Nobody writes a libc per kernel. The interface is the contract, and
the contract is what lets independent work function properly. This repository is a small version of
that arrangement.

---

## Repository layout

```text
.
├── stdlib/              # The user space standard library
│   ├── src/
│   │   ├── lib.rs       # Crate root; #![no_std], lint configuration
│   │   ├── syscall.rs   # Raw syscall entry
│   │   ├── mem.rs       # Heap allocator, GlobalAlloc implementation
│   │   ├── panic.rs     # Global panic handler
│   │   ├── process.rs   # Rust-level wrappers for processes
│   │   └── ...
│   └── Cargo.toml
├── init/                # PID 1
├── shell/               # Console shell
├── terminal/            # GPU terminal emulator
├── CONTRIBUTING.md      # Pull request and commit message requirements
├── LICENSE              # MIT public-use license
└── README.md            # This readme file
```

---

## The system call interface

Three rules govern changes to it:

1. **The ABI is frozen** except by announced revision. A change here invalidates every student's
   kernel simultaneously, so it does not happen casually.
2. **A pull request that requires an ABI change cannot be merged as a library change.** Say so
   explicitly in the PR description (see §3 of `CONTRIBUTING.md`) and expect it to be discussed
   before any code lands.
3. **Undefined behavior in the specification is a bug in the specification.** If you find a case the
   document doesn't cover, open an issue rather than picking an interpretation and encoding it in
   the library. Your interpretation and someone else's will differ, and the divergence will surface
   three weeks later as a mysterious failure on their kernel.

Syscall wrappers live in `stdlib/src/posix.rs`. 

The system caller itself lives in `stdlib/src/syscall.rs`.

---

## Building

### Prerequisites

- A Rust toolchain, installed via [rustup](https://rustup.rs)
- The `rust-src` component, for building the core library against the target
- QEMU, for running against your kernel

```bash
rustup component add rust-src rustfmt clippy
```

### Build everything

```bash
cargo build --release
```

### Build a single program

```bash
cargo build --release -p init
cargo build --release -p shell
cargo build --release -p terminal
```

### Check before you push

Run this locally. It is the same set of checks CI runs, and catching a formatting failure on your
own machine is considerably faster than catching it in a pull request:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo build --release
```

---

## Running on your kernel

The minimum bar for a working kernel is:

1. The kernel loads and starts `init` as PID 1.
2. `init` spawns `shell` on the console using the `fork()` and `execve()` system calls.
3. The shell accepts input and executes a built-in.

If you reach step 3, your syscall layer is substantially correct. If `init` panics immediately,
start with your `exit` and `write` implementations. Those two are exercised before anything else,
and a fault there looks like a crash in code that has nothing to do with them.

---

## Starting your own program

This repository is the shared,
reviewed core. Your scratch code is yours. You are required to write a final application that you may link to this standard library. You may also use `init`, `shell`, and `terminal` to guide you on how to write your final application.

The goal is a separate Cargo project that depends on `stdlib` from here, so you get the same syscall
wrappers, allocator, and I/O the core programs use, and so a fix that lands upstream reaches you by
changing one line.

### 1. Create the repository and the crate

```bash
cargo new --bin hello
cd hello
git init
```

### 2. Depend on `stdlib`

This is the step that does the actual work. Add a **git dependency** to your `Cargo.toml`:

```toml
[package]
name = "hello"
version = "0.1.0"
edition = "2024"

[dependencies]
stdlib = { git = "https://github.com/sgmarz/cosc562-user-fa2026.git", tag = "v1.0.0" }
```

**Pin to a tag or a `rev`, not to a branch.** A branch dependency silently changes under you: code
that built this morning fails this afternoon because someone merged a pull request, and you lose an
hour deciding whether the bug is yours. Pinning means upgrades happen when *you* choose, by editing
one line:

```toml
stdlib = { git = "https://github.com/sgmarz/cosc562-user-fa2026.git", rev = "4d40c0b" }
```

Then `cargo update -p stdlib` when you want the newer code.

If the repository is private and Cargo cannot authenticate, tell it to use your existing git
credentials rather than its built-in fetcher:

```toml
# .cargo/config.toml
[net]
git-fetch-with-cli = true
```

### 3. Configure the target

Your crate has to build for the course target, not for your laptop. Create
`.cargo/config.toml` in the project root:

```toml
[build]
target = "riscv64gc-unknown-none-elf"

[unstable]
build-std = ["core", "alloc"]
```

and pin the toolchain so everyone builds with the same compiler:

```toml
# rust-toolchain.toml
[toolchain]
channel = "stable"
components = ["rust-src", "rustfmt", "clippy"]
targets = ["riscv64gc-unknown-none-elf"]
```

With these two files present, a plain `cargo build --release` does the right thing and you never
have to remember a `--target` flag.

### 4. Write the program

`cargo new` gives you a hosted `main.rs`, which will not compile here. Replace it:

```rust
#![no_std]
#![no_main]

extern crate alloc;

use stdlib::prelude::*;

#[unsafe(no_mangle)]
pub extern "C" fn main() -> isize {
    println!("hello from user space");
    0
}
```

The `stdlib` provides a healthy prelude through `stdlib::prelude::*`. The standard library also contains `_start`, which sets up the arguments and calls your `main()`. 

### 5. Build and load it

```bash
cargo build --release
```

The binary lands in `target/riscv64-unknown-none-elf/release/hello`. Getting it onto your system is the same
process you already use for `shell`.

### Working on `stdlib` and your program at the same time

When you're changing both, a git dependency is painful: every edit needs a commit and a push before
your program sees it. Use a **path override** instead, which redirects the dependency to a local
checkout without touching your `Cargo.toml`:

```toml
# .cargo/config.toml
[patch."https://github.com/sgmarz/cosc562-user-fa2026.git"]
stdlib = { path = "../cosc562-user-fa2026/src/stdlib" }
```

Clone this repository next to your project, point the path at it, and your program builds against
your working tree immediately.

Two cautions. **Keep the override out of your committed `Cargo.toml`**, and instead, put it in
`.cargo/config.toml` as shown, so it stays a local development setting and doesn't break anyone who
clones your repository on a machine without that directory. And **remove or comment it out before
you submit anything**, or you'll be graded on code that builds only on your laptop.

### If you need `stdlib` to change

Don't copy the file into your project and edit it. A local fork diverges, and the divergence surfaces
later as behavior nobody else can reproduce.

Open a pull request here instead. See [`CONTRIBUTING.md`](CONTRIBUTING.md). A missing wrapper or an
awkward interface is useful information about the library, and you are not the only person who hit
it. In the meantime, the path override above lets you work against your own branch without waiting
for the review to finish.

---

## Documentation

The source code is heavily commented so that `cargo doc` can produce the required documentation. 
If you need to view it using an http server, you may use mine.

### Local HTTP Server

```
~> cargo install --git https://github.com/sgmarz/rust-http-server.git --tag v1.1.15
~> http-server --help
A simple static HTTP/HTTPS file server

Usage: http-server [OPTIONS] <ROOT>

Arguments:
  <ROOT>  Root directory to serve files from

Options:
  -b, --background         Send the server to the background
  -p, --port <PORT>        Port to listen on [default: 8080]
  -a, --address <ADDRESS>  Address to bind to [default: localhost]
  -d, --no-dir-listing     Disable directory listing when no index.html is found
  -i, --no-index           Always produce a dir listing even if index.html is found
  -c, --cache <CACHE>      Cache-Control max-age in seconds (0 disables caching) [default: 0]
  -s, --silent             Silences per-request log lines
  -q, --quiet              Silences all non-error output
  -t, --tls                Enable TLS. If true, you must specify the key and cert files
  -k, --key <KEY>          Key PEM file for TLS
  -e, --cert <CERT>        Cert PEM file for TLS
  -r, --https              Redirect HTTP to HTTPS when using TLS
  -m, --md                 Convert Markdown and Asciidoctor into HTML on the fly. Only applies to .md and .adoc files
      --adoc <ADOC>        Asciidoctor generator path [default: asciidoctor]
  -h, --help               Print help
  -V, --version            Print version
~> cargo doc
~> http-server -s -q target/riscv64gc-unknown-none-elf/doc/
```

### Forwarding Server Using SSH

By default, this binds to `localhost:8080`. If you are remotely attaching to your computer, you can use `ssh` to forward the ports:

```
windows C:> ssh -L8080:localhost:8080 my_server
```

As long as you keep the `ssh` session open, when you attach to the local computer's port 8080, it will forward it to `my_server`.

---

## Contributing

**Read [`CONTRIBUTING.md`](CONTRIBUTING.md) before opening your first pull request.** It is not
boilerplate. It specifies the commit message format, the required `Signed-off-by` trailer, and the
criteria under which a pull request is rejected without review.

The short version:

- One logical change per commit; every commit builds on its own.
- Imperative subject line, under 50 characters, no trailing period.
- A body that explains *why*, not *what*. The diff already says what.
- A `Signed-off-by:` line on every commit, added with `git commit -s`.
- New `unsafe` requires a documented invariant in a `Safety` header. No exceptions.

Pull requests are reviewed by your peers as well as by the instructor and/or GTA (if there is one).

---

## A note on correctness

This is a standard library. Code here runs underneath everything else, which means a subtle bug does
not announce itself. Instead, it surfaces as inexplicable behavior in someone else's program, on someone
else's kernel, at an inconvenient time.

Write accordingly. Document your assumptions, especially about alignment, lifetime, and who owns
what memory. When you write `unsafe`, write down what makes it sound. If you find yourself unsure
whether an invariant holds, that uncertainty is information: resolve it before merging rather than
after.

---

## License

See [`LICENSE`](LICENSE).

All contributions you make will be bound to this license. No exceptions.
