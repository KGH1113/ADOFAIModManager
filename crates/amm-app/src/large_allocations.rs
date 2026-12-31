//! macOS keeps recently freed multi-megabyte images in empty malloc regions.
//! Give large buffers their own mapping so the last owner can return the pages.
//! Only the desktop executable opts in. Library callers keep their own allocator.
use std::alloc::{GlobalAlloc, Layout, System};
use std::ptr;

#[global_allocator]
static ALLOCATOR: LargeAllocations = LargeAllocations;

struct LargeAllocations;

const LARGE: usize = 512 * 1024;

fn mapped(layout: Layout) -> bool {
    // macOS on both x86_64 and arm64 aligns mappings to at least 4 KiB.
    layout.size() >= LARGE && layout.align() <= 4096
}

// SAFETY: The allocation layout alone selects the backing allocator. Mappings
// satisfy the requested size and alignment and never overlap other live storage.
unsafe impl GlobalAlloc for LargeAllocations {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if !mapped(layout) {
            return unsafe { System.alloc(layout) };
        }
        // SAFETY: Request a new private anonymous mapping at a kernel-chosen address.
        let address = unsafe {
            libc::mmap(
                ptr::null_mut(),
                layout.size(),
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_ANON | libc::MAP_PRIVATE,
                -1,
                0,
            )
        };
        if address == libc::MAP_FAILED {
            ptr::null_mut()
        } else {
            address.cast()
        }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: Anonymous pages are zero-filled. Forward all other layouts unchanged.
        if mapped(layout) {
            unsafe { self.alloc(layout) }
        } else {
            unsafe { System.alloc_zeroed(layout) }
        }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: GlobalAlloc requires the original pointer and layout.
        if mapped(layout) {
            unsafe { libc::munmap(ptr.cast(), layout.size()) };
        } else {
            unsafe { System.dealloc(ptr, layout) };
        }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: GlobalAlloc::realloc requires a valid size at the original alignment.
        let new_layout = unsafe { Layout::from_size_align_unchecked(new_size, layout.align()) };
        if !mapped(layout) && !mapped(new_layout) {
            return unsafe { System.realloc(ptr, layout, new_size) };
        }
        // SAFETY: As in GlobalAlloc's default implementation, only release the old
        // allocation after a successful, non-overlapping allocation and copy.
        unsafe {
            let new = self.alloc(new_layout);
            if !new.is_null() {
                ptr::copy_nonoverlapping(ptr, new, layout.size().min(new_size));
                self.dealloc(ptr, layout);
            }
            new
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn growing_and_shrinking_across_the_mapping_boundary_preserves_data() {
        let mut bytes = vec![17u8; 128];
        bytes.resize(LARGE + 1, 42);
        assert_eq!(bytes[0], 17);
        bytes.resize(3 * LARGE, 99);
        assert_eq!(bytes[LARGE], 42);
        bytes.truncate(256);
        bytes.shrink_to_fit();
        assert_eq!(bytes[127..129], [17, 42]);
    }

    #[test]
    fn anonymous_pages_are_zeroed_and_overaligned_layouts_use_system() {
        let bytes = vec![0u8; LARGE + 1];
        assert!(bytes.iter().all(|&byte| byte == 0));
        assert!(!mapped(Layout::from_size_align(LARGE, 8192).unwrap()));
    }
}
