//! Storage for state that a single interrupt handler owns, and for DMA
//! buffers whose contents are written by hardware.
use core::cell::UnsafeCell;

/// State touched by exactly one non-reentrant interrupt handler.
pub struct IsrOwned<T>(UnsafeCell<T>);

// SAFETY: the contract of `get_mut` limits access to a single context.
unsafe impl<T: Send> Sync for IsrOwned<T> {}

impl<T> IsrOwned<T> {
    pub const fn new(value: T) -> Self {
        Self(UnsafeCell::new(value))
    }

    /// # Safety
    /// Call only from the owning interrupt handler, and do not let the
    /// returned reference outlive that invocation or alias another one.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn get_mut(&self) -> &mut T {
        &mut *self.0.get()
    }
}

/// Word-aligned buffer that the USB DMA engine reads and writes. Rust code
/// only handles its address; it never forms references to the contents.
#[repr(C, align(4))]
pub struct DmaBuf<const N: usize>(UnsafeCell<[u8; N]>);

// SAFETY: no references to the contents are handed out, only raw pointers.
unsafe impl<const N: usize> Sync for DmaBuf<N> {}

impl<const N: usize> DmaBuf<N> {
    pub const fn new() -> Self {
        Self(UnsafeCell::new([0; N]))
    }

    pub fn as_mut_ptr(&self) -> *mut u8 {
        self.0.get().cast()
    }

    pub fn read_byte(&self, index: usize) -> u8 {
        assert!(index < N);
        // SAFETY: in bounds; the pointer is derived from the buffer itself.
        unsafe { core::ptr::read_volatile(self.as_mut_ptr().add(index)) }
    }

    pub fn write_byte(&self, index: usize, value: u8) {
        assert!(index < N);
        // SAFETY: in bounds; the pointer is derived from the buffer itself.
        unsafe { core::ptr::write_volatile(self.as_mut_ptr().add(index), value) }
    }

    /// Copies `src` to the start of the buffer.
    pub fn copy_from(&self, src: &[u8]) {
        assert!(src.len() <= N);
        // SAFETY: in bounds, and `src` cannot overlap the DMA buffer's storage
        // because that is only reachable through this type's raw pointers.
        unsafe { core::ptr::copy_nonoverlapping(src.as_ptr(), self.as_mut_ptr(), src.len()) }
    }

    /// Reads the first eight bytes (a SETUP packet) with one volatile read.
    pub fn read_setup(&self) -> [u8; 8] {
        const { assert!(N >= 8) };
        // SAFETY: N >= 8, and the buffer is word-aligned.
        unsafe { core::ptr::read_volatile(self.as_mut_ptr().cast::<[u8; 8]>()) }
    }
}
