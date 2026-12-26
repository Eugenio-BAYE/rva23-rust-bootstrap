// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// malloc and the functions around it.
//
// Each block has a size that is a power of 2. A free block is in the list of its size, and
// malloc takes the first one. If the list is empty, the block is cut from a large area that
// Linux gave. A block of more than LARGE bytes has its own area, that free gives back.
//
// The 16 bytes before the address that malloc gives are the Header of the block.

use crate::lock::Lock;
use crate::{linux, linux_result};

const LINUX_MUNMAP: u64 = 215;
const LINUX_MMAP: u64 = 222;
const LINUX_MPROTECT: u64 = 226;
const READ_WRITE: u64 = 1 | 2;
// 0x4000: do not count the pages that the program does not use
const PRIVATE_WITHOUT_FILE: u64 = 0x2 | 0x20 | 0x4000;
const NO_FILE: u64 = u64::MAX;

const ERROR_NO_MEMORY: i32 = 12;

const PAGE: usize = 4096;
const AREA: usize = 1 << 20;
const LARGE: usize = 1 << 17;
const SMALLEST: usize = 32;
const HEADER: usize = size_of::<Header>();

#[repr(C)]
struct Header {
    // Start of the block, before the header and the bytes lost for the alignment
    start: usize,
    // Size from start
    size: usize,
}

struct FreeBlock {
    next: *mut FreeBlock,
}

struct Heap {
    // By power of 2
    free: [*mut FreeBlock; 64],
    // The part of the last area that no block uses yet
    unused: usize,
    unused_end: usize,
}

static mut HEAP: Heap = Heap {
    free: [core::ptr::null_mut(); 64],
    unused: 0,
    unused_end: 0,
};
static HEAP_LOCK: Lock = Lock::new();

// 0 if there is no memory
pub unsafe fn new_area(size: usize) -> usize {
    let arguments = [0, size as u64, READ_WRITE, PRIVATE_WITHOUT_FILE, NO_FILE, 0];
    let address = unsafe { linux_result(linux(LINUX_MMAP, arguments)) };
    if address == -1 {
        return 0;
    }
    address as usize
}

// Nobody can read or write there any more
pub unsafe fn protect(address: usize, size: usize) {
    unsafe { linux(LINUX_MPROTECT, [address as u64, size as u64, 0, 0, 0, 0]) };
}

// A block of this size, a power of 2. 0 if there is no memory
unsafe fn take_block(size: usize) -> usize {
    let heap = unsafe { &mut *&raw mut HEAP };
    let list = &mut heap.free[size.trailing_zeros() as usize];
    if !list.is_null() {
        let block = *list;
        *list = unsafe { (*block).next };
        return block as usize;
    }
    if heap.unused_end - heap.unused < size {
        let area = unsafe { new_area(AREA) };
        if area == 0 {
            return 0;
        }
        heap.unused = area;
        heap.unused_end = area + AREA;
    }
    let block = heap.unused;
    heap.unused += size;
    block
}

// align is a power of 2
unsafe fn allocate(size: usize, align: usize) -> *mut u8 {
    // A block starts at a multiple of 16 or more, so the header is always at the right place
    let lost = if align > HEADER { align } else { 0 };
    let Some(needed) = size.checked_add(HEADER + lost + PAGE) else {
        return core::ptr::null_mut();
    };
    let needed = (needed - PAGE).max(SMALLEST);
    let is_large = needed > LARGE;
    let (start, block_size) = if is_large {
        let whole_pages = needed.next_multiple_of(PAGE);
        (unsafe { new_area(whole_pages) }, whole_pages)
    } else {
        let block_size = needed.next_power_of_two();
        HEAP_LOCK.lock();
        let block = unsafe { take_block(block_size) };
        HEAP_LOCK.unlock();
        (block, block_size)
    };
    if start == 0 {
        return core::ptr::null_mut();
    }
    let address = (start + HEADER).next_multiple_of(align);
    let header = (address - HEADER) as *mut Header;
    unsafe {
        header.write(Header {
            start,
            size: block_size,
        })
    }
    address as *mut u8
}

unsafe fn header_of(address: *mut u8) -> &'static Header {
    unsafe { &*(address.sub(HEADER) as *const Header) }
}

#[no_mangle]
pub unsafe extern "C" fn malloc(size: usize) -> *mut u8 {
    unsafe { allocate(size, HEADER) }
}

#[no_mangle]
pub unsafe extern "C" fn calloc(count: usize, size: usize) -> *mut u8 {
    let Some(total) = count.checked_mul(size) else {
        return core::ptr::null_mut();
    };
    let address = unsafe { malloc(total) };
    if !address.is_null() {
        unsafe { address.write_bytes(0, total) }
    }
    address
}

#[no_mangle]
pub unsafe extern "C" fn posix_memalign(to: *mut *mut u8, align: usize, size: usize) -> i32 {
    let address = unsafe { allocate(size, align.max(HEADER)) };
    if address.is_null() {
        return ERROR_NO_MEMORY;
    }
    unsafe { *to = address }
    0
}

#[no_mangle]
pub unsafe extern "C" fn realloc(old: *mut u8, size: usize) -> *mut u8 {
    if old.is_null() {
        return unsafe { malloc(size) };
    }
    let header = unsafe { header_of(old) };
    let old_size = header.start + header.size - old as usize;
    if size <= old_size {
        return old;
    }
    let address = unsafe { malloc(size) };
    if !address.is_null() {
        unsafe {
            address.copy_from_nonoverlapping(old, old_size);
            free(old);
        }
    }
    address
}

#[no_mangle]
pub unsafe extern "C" fn free(address: *mut u8) {
    if address.is_null() {
        return;
    }
    let &Header { start, size } = unsafe { header_of(address) };
    if size > LARGE {
        unsafe { linux(LINUX_MUNMAP, [start as u64, size as u64, 0, 0, 0, 0]) };
        return;
    }
    HEAP_LOCK.lock();
    unsafe {
        let list = &raw mut HEAP.free[size.trailing_zeros() as usize];
        let block = start as *mut FreeBlock;
        block.write(FreeBlock { next: *list });
        *list = block;
    }
    HEAP_LOCK.unlock();
}

#[no_mangle]
pub unsafe extern "C" fn mmap64(
    address: *mut u8,
    size: usize,
    rights: i32,
    flags: i32,
    file: i32,
    from: i64,
) -> *mut u8 {
    let arguments = [
        address as u64,
        size as u64,
        rights as u64,
        flags as u64,
        file as u64,
        from as u64,
    ];
    unsafe { linux_result(linux(LINUX_MMAP, arguments)) as *mut u8 }
}

#[no_mangle]
pub unsafe extern "C" fn munmap(address: *mut u8, size: usize) -> i32 {
    let arguments = [address as u64, size as u64, 0, 0, 0, 0];
    unsafe { linux_result(linux(LINUX_MUNMAP, arguments)) as i32 }
}

#[no_mangle]
pub unsafe extern "C" fn mprotect(address: *mut u8, size: usize, rights: i32) -> i32 {
    let arguments = [address as u64, size as u64, rights as u64, 0, 0, 0];
    unsafe { linux_result(linux(LINUX_MPROTECT, arguments)) as i32 }
}
