# Contributing Guide

This repository contains the course's **user-space Rust library** that runs on the operating system we have been building this semester. Everyone contributes through **pull requests (PRs)**. Nobody, including me, pushes directly to `master`.

Read this document once, all the way through, before you open your first PR. Most PRs that get sent back are sent back for formatting and process reasons, not for bad code.

---

## 1. Before You Write Any Code

1. **Claim the work.** Open or comment on an issue describing what you intend to do. This prevents three people from writing the same `Vec` wrapper.
2. **Sync your fork / clone.**
   ```sh
   git checkout master
   git pull --ff-only upstream master
   ```
3. **Branch.** Never work on `master`.

### Branch naming

```
<type>/<issue-number>-<short-kebab-description>
```

| Type | Use for |
| --- | --- |
| `feat` | New functionality |
| `fix` | Bug fix |
| `docs` | Documentation only |
| `test` | Tests only |
| `refactor` | Behavior-preserving restructuring |
| `perf` | Performance work |
| `build` | Build system, `Cargo.toml`, linker scripts, target JSON |
| `chore` | Tooling, CI, formatting config |

Examples:

```
feat/42-add-syscall-write-wrapper
fix/57-null-deref-in-heap-free
docs/61-document-unsafe-contract-of-sysbrk
```

---

## 2. Commit Hygiene

### One logical change per commit

A commit should be the smallest unit that leaves the tree in a **compiling, testable state**. If you cannot describe your commit without the word "and," it is probably two commits.

Do **not** submit:
- `WIP`, `asdf`, `fix typo`, `fix fix`, `addressing comments`
- One giant commit containing an entire assignment
- Merge commits from `master` into your branch — **rebase instead**

```sh
git fetch upstream
git rebase upstream/master
```

### Every commit must build

Each commit in your PR must independently pass:

```sh
cargo fmt --check
cargo clippy --target <course-target>.json -- -D warnings
cargo build --target <course-target>.json --release
cargo test        # host-side tests, where applicable
```

---

## 3. Commit Message Format

Use a conventional commits-style subject with a Linux kernel style body and trailer block.

```
<type>(<scope>): <imperative summary, <= 50 chars, no trailing period>
<blank line>
<body: wrapped at 72 columns. Explain WHAT changed and WHY.
Explain the problem the change solves. Describe the previous
behavior and the new behavior. Note any assumptions about the
kernel ABI, memory layout, or alignment.>
<blank line>
<optional: Breaking change / safety notes>
<blank line>
Fixes: #<issue>
Signed-off-by: Your Full Name <your_netid@vols.utk.edu>
```

### The subject line

- Maximum **50 characters** (hard limit 72).
- **Imperative mood**: "Add", "Fix", "Remove" — not "Added", "Fixes", "Adding".
  - Mental test: the subject completes the sentence *"If applied, this commit will ___."*
- Lowercase after the colon; no period at the end.
- `<scope>` is the module or subsystem you touched: `alloc`, `syscall`, `io`, `string`, `sync`, `panic`, `build`.

Good:
```
feat(syscall): add safe wrapper for sys_write
fix(alloc): correct 16-byte alignment in bump allocator
```

Bad:
```
Added a bunch of syscall stuff and fixed the allocator too.
updates
fix(alloc): fixed the thing that was broken.
```

### The body

Separate from the subject by **one blank line**. Wrap at **72 columns**. Required for anything other than a one-line trivial change.

Answer, in order:

1. **What was the situation before?** What was broken, missing, or awkward?
2. **Why is this change the right fix?** Mention alternatives you rejected.
3. **What does the change actually do?** At the level of design, not line-by-line diff — the diff is already in the commit.
4. **What are the consequences?** API changes, new `unsafe` invariants, performance effects, kernel interactions.

Because this is a **freestanding `no_std` user-space library**, the body **must** call out any of the following if present:

- New or modified `unsafe` blocks, and the invariant the caller must uphold
- Any assumption about the syscall ABI (register usage, `ecall` numbering, return/error encoding)
- Any assumption about alignment, page size, stack layout, or linker symbols
- Any change that requires a matching kernel-side change (reference the kernel commit or issue)

### Trailers

Trailers go in one block at the very end, no blank lines between them:

| Trailer | Meaning |
| --- | --- |
| `Fixes: #123` | Closes a bug issue |
| `Closes: #123` | Closes a non-bug issue |
| `Refs: #123` | Related, but does not close |
| `Co-authored-by: Name <their_netid@vols.utk.edu>` | Pair/group work. One line per partner |
| `Reviewed-by: Name <reviewer_netid@utk.edu>` | Added by reviewer, not by you |
| `Signed-off-by: Name <email>` | **Required on every commit** |

---

## 4. The `Signed-off-by` Field

**Every commit in every PR must carry a `Signed-off-by` line.** PRs with unsigned commits will be closed without review.

### What it means here

By adding `Signed-off-by`, you are certifying as a matter of academic integrity for this course that:

1. You wrote the contribution yourself, **or** you have the right to submit it under this repository's license;
2. Any code you did not write is clearly attributed in the commit body (source, URL, license), and its license permits inclusion;
3. Any use of AI assistance is disclosed in the commit body (see §5);
4. You understand the contribution is public, is retained in the repository's permanent history under your name, and is subject to the course's academic honesty policy.

This is the same mechanism the Linux kernel uses for its Developer Certificate of Origin. Treat it with the same seriousness.

### Format

```
Signed-off-by: Stephen Marz <sgm@utk.edu>
```

- Your **real, full name** as it appears on the class roster. No handles or initials.
- Your **university email address**, in angle brackets.
- Exactly one space after the colon and no trailing whitespace.
- It must be the **last line** of the message except for later reviewers' trailers.

### Generating it automatically

Configure git once:

```sh
git config user.name "Stephen Marz"
git config user.email "sgm@utk.edu"
```

Then sign off every commit with `-s`:

```sh
git commit -s
git commit -s --amend            # add a sign-off you forgot
git rebase --signoff mybranch    # sign off an entire branch
```

> Do not hand-type the sign-off. `-s` guarantees the format matches your git identity.

### If CI rejects your sign-off

Most failures are one of:
- Name/email in the trailer doesn't match the commit author
- Missing on one commit in the middle of the series
- Typo'd domain or a personal email instead of the university one

Fix with an interactive rebase and force-push to **your branch only**:

```sh
git rebase -i upstream/master    # mark offending commits as 'edit'
git commit --amend -s --author="Stephen Marz <sgm@utk.edu>"
git rebase --continue
git push --force-with-lease origin <your-branch>
```

Never force-push to `master`.

### Optional: SSH-signed commits

A `Signed-off-by` line is only text, so nothing stops someone from setting `user.email` to your address and committing as you. A cryptographic signature prevents that. You are not required to sign commits, but you may, and you are encouraged to if you want your history to be provably yours.

Use **SSH signing**, not GPG. You already have an SSH key for pushing, and GPG on Windows is a reliable way to lose an afternoon.

**1. Point git at the key you already have:**

```sh
git config --global gpg.format ssh
git config --global user.signingkey ~/.ssh/id_ed25519.pub
git config --global commit.gpgsign true
```

If you do not have a key yet:

```sh
ssh-keygen -t ed25519 -C "smarz1@utk.edu"
```

**2. Upload the *public* key a second time.**

This is the step everyone misses. Even if the key is already on your account for push access, GitHub will not verify your commits unless the same key is also registered in the signing role.

- Copy the contents of `~/.ssh/id_ed25519.pub` (the `.pub` file).
  - The `.pub` file is the **public** key.
  - The other file without an extension is the *private* key. Keep it safe!
- GitHub: *Settings → SSH and GPG keys → New SSH key*, and set **Key type: Signing Key**.

You will end up with the same key listed twice, once as an authentication key and once as a signing key. That is expected and correct.

**3. Verify it worked:**

```sh
git commit -S -s -m "test: verify commit signing"
git log --show-signature -1
```

Push it and confirm GitHub shows a **Verified** badge next to the commit.

> Signing and signing off are independent. `git commit -S -s` does both. `git commit -S` alone still fails CI, because the `Signed-off-by` trailer is what the DCO check reads.

If signing breaks your workflow mid-assignment, turn it off and keep going — it is optional, the sign-off is not:

```sh
git config --global commit.gpgsign false
```

---

## 5. AI Assistance Disclosure

If you used an AI tool to generate or substantially revise code, add a trailer **before** your sign-off:

```
Assisted-by: <tool name and version>
```

and state in the body which portions it touched and how you verified them. Undisclosed AI-generated code combined with a `Signed-off-by` is an academic integrity violation, because the sign-off asserts the opposite.

---

## 6. Complete Commit Message Examples

### Example A — new feature

```
feat(syscall): add safe wrapper for sys_write

User code currently calls sys_write through a raw inline-asm ecall
copied into each program. This duplicates the ABI knowledge, and
three of those copies already disagree about whether a7 or a0 holds
the syscall number.

Introduce io::write(fd, &[u8]) -> Result<usize, Errno>, which owns
the single correct ecall sequence and converts the negative-errno
return value into a Result. The raw entry point remains available as
syscall::raw::write for the two places that need to avoid the slice
bounds check in the panic handler.

The wrapper is safe because it takes a borrowed slice, so the kernel
can never be handed a dangling pointer or a length that exceeds the
mapped region. The underlying raw::write remains unsafe: callers must
guarantee the (ptr, len) pair points to readable, mapped memory for
the duration of the call.

Requires kernel syscall number 64 to be registered (see kernel#88).

Refs: #88
Closes: #42
Signed-off-by: Stephen Marz <sgm@utk.edu>
```

### Example B — bug fix

```
fix(alloc): correct 16-byte alignment in bump allocator

alloc() rounded the bump pointer up using (ptr + align) & !align,
which is only correct when align is one less than a power of two.
For the 16-byte alignment required by our target's ABI, this returned
pointers that were 16-byte aligned only by accident, and callers
storing a u128 or a repr(align(16)) struct could fault.

Round up with (ptr + align - 1) & !(align - 1), and debug_assert that
align is a non-zero power of two so the mask is well formed.

Added a regression test allocating alternating 1-byte and 16-byte
requests and asserting the alignment of every returned pointer.

Fixes: #57
Signed-off-by: Stephen Marz <sgm@utk.edu>
```

### Example C — group work with AI disclosure

```
docs(sync): document the unsafe contract of SpinLock::force_unlock

force_unlock had no documentation, and two PRs this week used it to
"fix" a deadlock by unlocking a mutex held by another context, which
silently breaks the aliasing guarantee of the returned guard.

Document the invariant: the caller must prove no live Guard exists
for this lock, which in practice means it may only be called from the
panic handler during single-threaded teardown. Added a deny-by-default
clippy allow with an explanatory comment at the one legitimate call
site.

No functional change.

Co-authored-by: Jimbob Donut <jdonut4@vols.utk.edu>
Assisted-by: ONEchat (wording of the safety section only)
Refs: #71
Signed-off-by: Stephen Marz <sgm@utk.edu>
```

---

## 7. Opening the Pull Request

### PR title

Same format as a commit subject: `<type>(<scope>): <imperative summary>`.

If your PR contains exactly one commit, the title must match that commit's subject.

### PR description template

```markdown
## Summary
One or two sentences. What does this PR do, and why?

## Related issues
Fixes #___

## Changes
- Bullet per logical change, mapped to commits.

## Kernel dependencies
Does this require a kernel-side change? Which syscall numbers,
ABI details, or linker symbols does it depend on? If none, say
"None."

## Safety
List every new or modified `unsafe` block and the invariant that
makes it sound. If there is no new `unsafe`, say "No new unsafe."

## Testing
How did you verify this? Include the exact commands and the
output. For anything touching the syscall boundary, include the
result of running on the actual OS under the emulator, not just
host-side `cargo test`.

## Checklist
- [ ] `cargo fmt --check` passes
- [ ] `cargo clippy -- -D warnings` passes
- [ ] Every commit builds independently
- [ ] Every commit has a `Signed-off-by`
- [ ] No merge commits. Branch rebased on latest `master` before pushing.
- [ ] Public items have doc comments
- [ ] AI assistance disclosed, if any
```

### Size

Keep PRs under roughly **400 changed lines** excluding generated files and tests. Large PRs get slow reviews. Split them.

### Draft PRs

Open a draft early if you want feedback on direction. Mark it ready for review only when the checklist passes.

---

## 8. Review Process

- **Two approvals required**: one peer, one instructor (or GTA).
- You are expected to **review others' PRs**.
- Respond to every comment with a change or with a reason you disagree. "Done" with no commit is not a response.
- Address feedback by **amending or fixing up** the relevant commit, then force-pushing with `--force-with-lease`. Do not append `address review comments` commits. The history that lands on `master` should read as if you got it right the first time.

```sh
git commit --fixup <commit_id>
git rebase -i --autosquash upstream/master
git push --force-with-lease
```

- Merges are **rebase-and-merge** or **fast-forward only**.

### Review etiquette

Comment on the code, not the person. Prefer "this will double-free if `drop` runs twice" over "this is wrong." If you are asking for a change, say so explicitly. If you are curious, label it `nit:` or `question:`.

---

## 9. Quick Reference

```sh
# start work
git checkout -b feat/42-add-syscall-write-wrapper upstream/master

# commit with sign-off, open editor for a full message
git commit -s

# keep up to date
git fetch upstream && git rebase upstream/master

# verify before pushing
cargo fmt --check && cargo clippy -- -D warnings && cargo build --release

# confirm every commit is signed off
git log upstream/master..HEAD --format='%H %s%n%(trailers:key=Signed-off-by)'

# push
git push --force-with-lease origin HEAD
```

---

## 10. Automatic Rejection Criteria

A PR is closed without review if any of the following are true:

1. Any commit lacks a valid `Signed-off-by` matching the commit author.
2. The branch contains merge commits from `master`.
3. `cargo fmt --check` or `cargo clippy -- -D warnings` fails.
4. Any commit in the series fails to build.
5. The PR description is empty or the template is unfilled.
6. Commit subjects are non-descriptive (`update`, `wip`, `fix`).
7. New `unsafe` code with no documented invariant or `Safety` section.
8. Any new file, function, method, structure, or enumeration is not documented using `///` and/or `//!`

Run the quick reference commands before you push and none of this will ever come up.
