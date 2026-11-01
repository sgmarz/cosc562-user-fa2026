//! # Memory Management (Alloc/Dealloc)
//! ## Authors
//! * © Stephen Marz - 10 October 2026

#![allow(dead_code)]
use crate::{CHUNK_SIZE, HEAP_ALLOC_METHOD, HEAP_SIZE, PAGE_SIZE};
use crate::{
    error::Error,
    posix,
    sync::{Mutex, OnceMutex},
    syscall::{SyscallNumbers, make_syscall},
};
use core::{alloc::GlobalAlloc, ptr::null_mut, slice::from_raw_parts_mut};

type Allocator = ChunkAllocator<CHUNK_SIZE>;

/// Heap Growth Method
#[derive(PartialEq, Eq)]
pub(super) enum Hgm {
    /// Use `sbrk` to allocate the heap
    SetBreak,
    /// Use anonymous `mmap` to allocate the heap
    Mmap,
}

/// The chunk allocator manages a pool of chunks and keeps track of allocated and free chunks using a bitset book.
/// It provides methods to allocate and deallocate chunks, ensuring efficient use of memory and minimizing fragmentation.
struct ChunkAllocator<const N: usize> {
    book: &'static mut [u8], // Bitset book to track allocated chunks (1 = allocated, 0 = free)
    pool: &'static mut [Chunk<N>], // Pool of chunks to allocate from
}
/// Represents one chunk from the chunk allocator. For page allocators, this is typically
/// 4,096 bytes (4 KiB), which is the typical page size on many systems.
struct Chunk<const N: usize> {
    data: [u8; N],
}
impl<const N: usize> ChunkAllocator<N> {
    /// Creates a new ChunkAllocator with the given starting address and number of chunks.
    pub fn new(addr: usize, num: usize) -> Self {
        let total_bytes = num * N;
        // We need 1 bit per chunk, so we round up to the nearest byte.
        let book_bytes = num.div_ceil(8);
        let book = unsafe { from_raw_parts_mut(addr as *mut u8, book_bytes) };
        // Clear the book to mark all chunks as free.
        book.fill(0);
        // The pool of chunks starts immediately after the book.
        let pool_start = (addr + book_bytes + N - 1) & !(N - 1);

        let used_bytes = pool_start - addr;
        let pool_bytes = total_bytes.saturating_sub(used_bytes);
        let actual_num_chunks = pool_bytes / N;
        debug_assert!(
            actual_num_chunks > 0,
            "ChunkAllocator must have at least one chunk."
        );
        let pool = unsafe { from_raw_parts_mut(pool_start as *mut Chunk<N>, actual_num_chunks) };
        Self { book, pool }
    }

    /// Checks if a chunk is free or allocated. Returns true if the chunk is free, false if it is allocated.
    pub fn is_free(&self, chunk_index: usize) -> bool {
        let byte_index = chunk_index / 8;
        let bit_index = chunk_index % 8;
        (self.book[byte_index] >> bit_index) & 1 == 0
    }

    /// Checks if a chunk is allocated or free. Returns true if the chunk is allocated, false if it is free.
    pub fn is_taken(&self, chunk_index: usize) -> bool {
        let byte_index = chunk_index / 8;
        let bit_index = chunk_index % 8;
        (self.book[byte_index] >> bit_index) & 1 == 1
    }

    /// INTERNAL: Marks a chunk as taken in the book.
    fn take(&mut self, chunk_index: usize) {
        let byte_index = chunk_index / 8;
        let bit_index = chunk_index % 8;
        self.book[byte_index] |= 1 << bit_index;
    }

    /// INTERNAL: Marks a chunk as free in the book. This does not zero the chunk data.
    fn free(&mut self, chunk_index: usize) {
        let byte_index = chunk_index / 8;
        let bit_index = chunk_index % 8;
        self.book[byte_index] &= !(1 << bit_index);
    }

    /// Allocate a single chunk.
    pub fn alloc(&mut self) -> Option<&'static mut [u8]> {
        self.nalloc(1)
    }

    /// Allocate a single chunk, then zero it.
    pub fn alloc_zeroed(&mut self) -> Option<&'static mut [u8]> {
        self.nalloc_zeroed(1)
    }

    /// Allocate a number of contiguous chunks and return a ChunkAllocation structure.
    pub fn nalloc(&mut self, num: usize) -> Option<&'static mut [u8]> {
        let mut start = None;
        let mut count = 0;
        // We can use is_taken/is_free here, but we can also just check the bits directly for performance.
        for (i, byte) in self.book.iter().enumerate() {
            for bit in 0..8 {
                if (byte >> bit) & 1 == 0 {
                    // Found a free chunk
                    if start.is_none() {
                        start = Some(i * 8 + bit);
                    }
                    count += 1;
                    if count == num {
                        // We found the number of pages we want, mark pages as allocated.
                        let begin = start.unwrap();
                        for j in begin..begin + num {
                            self.take(j);
                        }
                        let addr = begin * N + self.pool_addr();
                        let ptr = addr as *mut u8;
                        let slice = unsafe { from_raw_parts_mut(ptr, num * N) };
                        return Some(slice);
                    }
                } else {
                    // Found an allocated chunk, reset
                    start = None;
                    count = 0;
                }
            }
        }
        None // Not enough contiguous chunks found
    }

    /// Allocate a number of contiguous chunks, zero out the memory, and return a ChunkAllocation structure.
    pub fn nalloc_zeroed(&mut self, num: usize) -> Option<&'static mut [u8]> {
        let allocation = self.nalloc(num)?;
        allocation.fill(0);
        Some(allocation)
    }

    // Deallocates a previously allocated block of chunks.
    pub fn dealloc(&mut self, a: &'static mut [u8]) {
        let addr = a.as_ptr() as usize;
        let num = a.len() / N;
        // Check to make sure this is actually one of our allocations.
        if !self.check_allocation(addr, num) {
            return;
        }
        let start_chunk = (addr - self.pool_addr()) / N;
        for i in start_chunk..start_chunk + num {
            self.free(i);
        }
    }

    /// Zero the memory then deallocate it to prevent leaking data in memory.
    pub fn dealloc_zeroed(&mut self, a: &'static mut [u8]) {
        a.fill(0);
        self.dealloc(a);
    }

    /// Get the starting address of the book (bitset) for this chunk allocator.
    pub fn book_addr(&self) -> usize {
        self.book.as_ptr() as usize
    }

    /// Get the starting address of the pool (chunks) for this chunk allocator.
    pub fn pool_addr(&self) -> usize {
        self.pool.as_ptr() as usize
    }

    /// Get the number of bytes per chunk
    pub const fn chunk_len(&self) -> usize {
        N
    }

    /// Get the length of the book (bitset) for this chunk allocator, in bytes.
    pub fn book_len(&self) -> usize {
        self.book.len()
    }

    /// Get the length of the pool (chunks) for this chunk allocator, in bytes.
    pub fn pool_len(&self) -> usize {
        self.pool.len() * N
    }

    /// Calculate the amount of waste from the book in per myriad ‱ (per 10000) units.
    /// This is the ratio of the book size to the total size of the allocator.
    pub fn book_waste_permyriad(&self) -> usize {
        10000 * self.book_len() / self.pool_len()
    }

    /// Calculate the amount of waste from the book in per mille ‰ (per 1000) units.
    /// This is the ratio of the book size to the total size of the allocator.
    pub fn book_waste_permille(&self) -> usize {
        self.book_waste_permyriad() / 10
    }

    /// Calculate the amount of waste from the book in percent % (per 100) units.
    /// This is the ratio of the book size to the total size of the allocator.
    pub fn book_waste_percent(&self) -> usize {
        self.book_waste_permyriad() / 100
    }

    /// Get the number of chunks that can still be allocated.
    pub fn chunks_free(&self) -> usize {
        let mut num_free = 0;
        for i in 0..(self.pool_len() / self.chunk_len()) {
            if self.is_free(i) {
                num_free += 1;
            }
        }
        num_free
    }

    /// Get the number of chunks allocated.
    pub fn chunks_taken(&self) -> usize {
        let mut num_taken = 0;
        for i in 0..(self.pool_len() / self.chunk_len()) {
            if self.is_taken(i) {
                num_taken += 1;
            }
        }
        num_taken
    }

    /// Calculate the amount of waste from the book in percent % (per 100) units.
    ///
    /// Gives the whole digit and two fractional digits. This is because in the
    /// kernel, it might be dangerous to use floating point numbers.
    pub fn book_waste_percent_00(&self) -> (usize, usize, usize) {
        let waste = self.book_waste_permyriad();
        let waste_whole = waste / 100;
        let waste_frac1 = (waste / 10) % 10;
        let waste_frac2 = waste % 10;
        (waste_whole, waste_frac1, waste_frac2)
    }

    /// Check to see if the allocation is good to go.
    fn check_allocation(&self, allocation: usize, num: usize) -> bool {
        self.check_n(allocation, num)
    }

    fn check_n(&self, start: usize, n: usize) -> bool {
        if start < self.pool_addr() {
            return false;
        }
        let end_addr = self.pool_addr() + self.pool_len();
        let end = start + n * self.chunk_len();
        if end > end_addr {
            return false;
        }
        true
    }
}

impl<const N: usize> core::fmt::Debug for Chunk<N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Chunk")
            .field("length", &self.data.len())
            .finish()
    }
}
impl<const N: usize> core::fmt::Debug for ChunkAllocator<N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ChunkAllocator")
            .field("book_len", &self.book.len())
            .field("pool_len", &self.pool.len())
            .finish()
    }
}

pub(super) fn init() {
    let start_addr = match HEAP_ALLOC_METHOD {
        Hgm::SetBreak => match make_syscall!(SyscallNumbers::SetBreak, HEAP_SIZE as isize) {
            Err(e) => panic!("Unable to allocate heap memory with sbrk: {:?}", e),
            Ok(result) => result.unsigned_abs(),
        },
        Hgm::Mmap => {
            let len = (HEAP_SIZE + PAGE_SIZE - 1) & !(PAGE_SIZE - 1);
            let result = posix::mmap(
                0,
                len,
                Protection::new().read().write(),
                Flags::new().anonymous(),
                -1,
                0,
            );
            if let Err(e) = result {
                panic!("Unable to allocate heap memory: {:?}", e);
            }
            result.unwrap()
        }
    };
    let num_chunks = HEAP_SIZE / CHUNK_SIZE;
    let allocator = Allocator::new(start_addr, num_chunks);
    let _ = HEAD.set(Mutex::new(allocator));
}

#[unsafe(link_section = ".data.memory")]
static HEAD: OnceMutex<Allocator> = OnceMutex::<Allocator>::new();

struct GA;
unsafe impl GlobalAlloc for GA {
    unsafe fn alloc(&self, layout: core::alloc::Layout) -> *mut u8 {
        let mut allocator = HEAD.get().expect("heap is not initialized").lock();
        let num_chunks = layout.size().div_ceil(CHUNK_SIZE);
        match allocator.nalloc(num_chunks) {
            Some(x) => x.as_mut_ptr(),
            None => null_mut(),
        }
    }
    unsafe fn alloc_zeroed(&self, layout: core::alloc::Layout) -> *mut u8 {
        let mut allocator = HEAD.get().expect("heap is not initialized").lock();
        let num_chunks = layout.size().div_ceil(CHUNK_SIZE);
        match allocator.nalloc_zeroed(num_chunks) {
            Some(x) => x.as_mut_ptr(),
            None => null_mut(),
        }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: core::alloc::Layout) {
        let mut allocator = HEAD.get().expect("heap is not initialized").lock();
        let num_chunks = layout.size().div_ceil(CHUNK_SIZE);
        let size = num_chunks * CHUNK_SIZE;
        unsafe {
            allocator.dealloc(from_raw_parts_mut(ptr, size));
        }
    }
}

#[global_allocator]
static GS: GA = GA {};

const PROT_READ: isize = 1;
const PROT_WRITE: isize = 2;
const PROT_EXEC: isize = 4;

/// Read, Write, and Execute Protection Flags
#[derive(Debug, Copy, Clone)]
pub struct Protection(isize);
impl Default for Protection {
    fn default() -> Self {
        Self::new()
    }
}
impl Protection {
    const fn wrap(v: isize) -> Self {
        Self(v)
    }
    const fn append(self, v: isize) -> Self {
        Self::wrap(self.0 | v)
    }
    /// Create new, empty protection flags.
    pub const fn new() -> Self {
        Self(0)
    }
    /// Set the flags as readable.
    pub fn read(self) -> Self {
        self.append(PROT_READ)
    }
    /// Do these flags allow reads?
    pub fn is_read(&self) -> bool {
        self.0 & PROT_READ != 0
    }
    /// Set the flags as writeable.
    pub fn write(self) -> Self {
        self.append(PROT_WRITE)
    }
    /// Do these flags allow writes?
    pub fn is_write(&self) -> bool {
        self.0 & PROT_WRITE != 0
    }
    /// Set the flags as executable.
    pub fn execute(self) -> Self {
        self.append(PROT_EXEC)
    }
    /// Do these flags allow instruction fetches?
    pub fn is_execute(&self) -> bool {
        self.0 & PROT_EXEC != 0
    }
}
impl From<Protection> for isize {
    fn from(value: Protection) -> Self {
        value.0
    }
}

const MAP_SHARED: isize = 1;
const MAP_PRIVATE: isize = 2;
const MAP_ANONYMOUS: isize = 0x20;

/// Memory mapping flags
#[derive(Debug, Copy, Clone)]
pub struct Flags(isize);
impl Default for Flags {
    fn default() -> Self {
        Self::new()
    }
}
impl Flags {
    const fn wrap(v: isize) -> Self {
        Self(v)
    }
    const fn append(self, v: isize) -> Self {
        Self::wrap(self.0 | v)
    }
    /// Create empty flags
    pub const fn new() -> Self {
        Self(0)
    }
    /// Mark the memory as *shared*
    pub fn shared(self) -> Self {
        self.append(MAP_SHARED)
    }
    /// Is this marked shared?
    pub fn is_shared(&self) -> bool {
        self.0 & MAP_SHARED != 0
    }
    /// Mark the memory as *private*
    pub fn private(self) -> Self {
        self.append(MAP_PRIVATE)
    }
    /// Is this marked private?
    pub fn is_private(&self) -> bool {
        self.0 & MAP_PRIVATE != 0
    }
    /// Mark the memory as anonymous
    pub fn anonymous(self) -> Self {
        self.append(MAP_ANONYMOUS)
    }
    /// Is this an anonymous page?
    pub fn is_anonymous(&self) -> bool {
        self.0 & MAP_ANONYMOUS != 0
    }
}
impl From<Flags> for isize {
    fn from(value: Flags) -> Self {
        value.0
    }
}

/// Represents a memory mapping at `[addr..addr+length]`
#[derive(Debug)]
pub struct Mapping {
    addr: usize,
    length: usize,
}
impl Mapping {
    /// Create a new anonymous mapping
    pub fn new_anonymous(rqaddr: usize, length: usize, prot: Protection) -> Result<Self, Error> {
        let flags = Flags::new().anonymous().private();
        let result = posix::mmap(rqaddr, length, prot, flags, -1, 0);
        result.map(|addr| Self { addr, length })
    }
}
impl Drop for Mapping {
    fn drop(&mut self) {
        let _ = posix::munmap(self.addr, self.length);
    }
}
