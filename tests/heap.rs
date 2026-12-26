// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Memory for the programs that use alloc, that is never given back
struct Heap;
static mut HEAP_AT: usize = 0;
static mut HEAP_END: usize = 0;

unsafe impl core::alloc::GlobalAlloc for Heap {
    unsafe fn alloc(&self, l: core::alloc::Layout) -> *mut u8 {
        unsafe {
            let mut start = HEAP_AT.next_multiple_of(l.align());
            if start + l.size() > HEAP_END {
                let size = l.size() + 0x100000;
                HEAP_AT = linux_call(222, 0, size as u64, 3, 0x22, u64::MAX, 0) as usize;
                HEAP_END = HEAP_AT + size;
                start = HEAP_AT.next_multiple_of(l.align());
            }
            HEAP_AT = start + l.size();
            start as *mut u8
        }
    }
    unsafe fn dealloc(&self, _p: *mut u8, _l: core::alloc::Layout) { }
}

#[global_allocator]
static HEAP: Heap = Heap;
