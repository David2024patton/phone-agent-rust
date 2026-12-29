//! The C library surface the tree-sitter C code needs when
//! the engine is built for wasm32-unknown-unknown (T-I.14).
//!
//! The wasm target stays zero capability (spec section 4):
//! the module imports nothing from the host, so there is no
//! WASI libc to link against. Instead the handful of libc
//! functions the tree-sitter core and grammar parsers use
//! are implemented here in Rust on top of the module's own
//! allocator, and the matching freestanding headers live in
//! engine/csys/include (build-wasm.sh puts them on the C
//! include path). Native builds use the system libc and
//! compile none of this.
//!
//! Only the allocation family is implemented here: the
//! parse path calls malloc, calloc, realloc and free
//! (string and memory primitives resolve to compiler
//! builtins). The remaining libc symbols the C code
//! references at link time (stdio formatting and file
//! stubs, clock, string to number) are satisfied by the
//! small C translation unit csys/shim.c, compiled only
//! for wasm by build.rs; its stdio output paths are the
//! debug and error formatting paths the eval path never
//! calls, and they accept and discard. If a future grammar
//! ever pulls in another libc symbol, the wasm link fails
//! loudly with the symbol named, which is the intended
//! tripwire: extend this module deliberately, never by
//! accident.
//!
//! Allocation layout: every block carries its payload size
//! in a 16 byte header so realloc and free can recover it.
//! The returned pointer is 16 byte aligned, which satisfies
//! every C alignment requirement in the linked code.

use std::alloc::{alloc, dealloc, Layout};

const HEADER: usize = 16;
const ALIGN: usize = 16;

fn layout_for(payload: usize) -> Option<Layout> {
    Layout::from_size_align(payload.checked_add(HEADER)?, ALIGN).ok()
}

#[no_mangle]
pub extern "C" fn malloc(size: usize) -> *mut u8 {
    if size == 0 {
        return std::ptr::null_mut();
    }
    let Some(layout) = layout_for(size) else {
        return std::ptr::null_mut();
    };
    unsafe {
        let base = alloc(layout);
        if base.is_null() {
            return base;
        }
        (base as *mut usize).write(size);
        base.add(HEADER)
    }
}

#[no_mangle]
pub extern "C" fn calloc(count: usize, size: usize) -> *mut u8 {
    let Some(total) = count.checked_mul(size) else {
        return std::ptr::null_mut();
    };
    let ptr = malloc(total);
    if !ptr.is_null() && total > 0 {
        unsafe { std::ptr::write_bytes(ptr, 0, total) }
    }
    ptr
}

#[no_mangle]
pub extern "C" fn free(ptr: *mut u8) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        let base = ptr.sub(HEADER);
        let size = (base as *const usize).read();
        if let Some(layout) = layout_for(size) {
            dealloc(base, layout);
        }
    }
}

#[no_mangle]
pub extern "C" fn realloc(ptr: *mut u8, size: usize) -> *mut u8 {
    if ptr.is_null() {
        return malloc(size);
    }
    if size == 0 {
        free(ptr);
        return std::ptr::null_mut();
    }
    let old_size = unsafe { ((ptr.sub(HEADER)) as *const usize).read() };
    let new_ptr = malloc(size);
    if new_ptr.is_null() {
        return new_ptr;
    }
    unsafe { std::ptr::copy_nonoverlapping(ptr, new_ptr, old_size.min(size)) }
    free(ptr);
    new_ptr
}

#[no_mangle]
pub extern "C" fn strdup(text: *const u8) -> *mut u8 {
    if text.is_null() {
        return std::ptr::null_mut();
    }
    let len = unsafe {
        let mut n = 0usize;
        while *text.add(n) != 0 {
            n += 1;
        }
        n
    };
    let ptr = malloc(len + 1);
    if ptr.is_null() {
        return ptr;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(text, ptr, len);
        *ptr.add(len) = 0;
    }
    ptr
}

#[no_mangle]
pub extern "C" fn strncmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    unsafe {
        for i in 0..n {
            let (x, y) = (*a.add(i), *b.add(i));
            if x != y {
                return x as i32 - y as i32;
            }
            if x == 0 {
                return 0;
            }
        }
        0
    }
}

#[no_mangle]
pub extern "C" fn strcmp(a: *const u8, b: *const u8) -> i32 {
    unsafe {
        let mut i = 0usize;
        loop {
            let (x, y) = (*a.add(i), *b.add(i));
            if x != y {
                return x as i32 - y as i32;
            }
            if x == 0 {
                return 0;
            }
            i += 1;
        }
    }
}

#[no_mangle]
pub extern "C" fn strchr(s: *const u8, c: i32) -> *mut u8 {
    unsafe {
        let mut i = 0usize;
        loop {
            let x = *s.add(i);
            if x == c as u8 {
                return s.add(i) as *mut u8;
            }
            if x == 0 {
                return std::ptr::null_mut();
            }
            i += 1;
        }
    }
}

#[no_mangle]
pub extern "C" fn strstr(haystack: *const u8, needle: *const u8) -> *mut u8 {
    unsafe {
        if *needle == 0 {
            return haystack as *mut u8;
        }
        let mut i = 0usize;
        loop {
            let x = *haystack.add(i);
            if x == 0 {
                return std::ptr::null_mut();
            }
            let mut j = 0usize;
            loop {
                let n = *needle.add(j);
                if n == 0 {
                    return haystack.add(i) as *mut u8;
                }
                if *haystack.add(i + j) != n {
                    break;
                }
                j += 1;
            }
            i += 1;
        }
    }
}
