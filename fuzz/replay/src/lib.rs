#[must_use]
pub fn reserve(length: usize) -> *mut u8 {
    let block: Box<[u8]> = vec![0; length].into();
    Box::into_raw(block).cast()
}

#[macro_export]
macro_rules! fuzz_target {
    (|$data:ident: &[u8]| $body:block) => {
        #[unsafe(no_mangle)]
        pub extern "C" fn reserve(length: usize) -> *mut u8 {
            $crate::reserve(length)
        }

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn replay(start: *mut u8, length: usize) {
            // SAFETY: the host writes `length` bytes in the block that `reserve` gave it, then calls once.
            let input = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(start, length)) };
            let $data: &[u8] = &input;
            $body
        }
    };
}
