use std::cmp::Ordering;

#[inline(always)]
unsafe fn halves(at: *const u8) -> (u64, u64) {
    unsafe {
        (
            at.cast::<u64>().read_unaligned().to_be(),
            at.add(8).cast::<u64>().read_unaligned().to_be(),
        )
    }
}

#[inline(always)]
unsafe fn ends<T: Copy>(at: *const u8, count: usize) -> (T, T) {
    unsafe {
        (
            at.cast::<T>().read_unaligned(),
            at.add(count - size_of::<T>()).cast::<T>().read_unaligned(),
        )
    }
}

#[inline(always)]
fn sign(order: Ordering) -> i32 {
    order as i32
}

#[inline(always)]
pub unsafe fn order(left: *const u8, right: *const u8, count: usize) -> i32 {
    unsafe {
        if count >= 16 {
            let last = count - 16;
            let mut at = 0;
            loop {
                let (a, b) = (
                    left.add(at).cast::<u128>().read_unaligned(),
                    right.add(at).cast::<u128>().read_unaligned(),
                );
                if a != b {
                    return sign(halves(left.add(at)).cmp(&halves(right.add(at))));
                }
                if at == last {
                    return 0;
                }
                at = (at + 16).min(last);
            }
        }
        if count >= 8 {
            let ((a, b), (c, d)) = (ends::<u64>(left, count), ends::<u64>(right, count));
            return sign((a.to_be(), b.to_be()).cmp(&(c.to_be(), d.to_be())));
        }
        if count >= 4 {
            let ((a, b), (c, d)) = (ends::<u32>(left, count), ends::<u32>(right, count));
            return sign((a.to_be(), b.to_be()).cmp(&(c.to_be(), d.to_be())));
        }
        for at in 0..count {
            let (a, b) = (*left.add(at), *right.add(at));
            if a != b {
                return i32::from(a) - i32::from(b);
            }
        }
        0
    }
}

#[cfg(test)]
mod tests {
    use super::order;
    use std::cmp::Ordering;

    fn compared(left: &[u8], right: &[u8]) -> Ordering {
        unsafe { order(left.as_ptr(), right.as_ptr(), left.len()) }.cmp(&0)
    }

    #[test]
    fn finds_the_first_byte_that_differs() {
        for count in 0..100 {
            let base: Vec<u8> = (0..count).map(|at| (at * 37) as u8).collect();
            assert_eq!(compared(&base, &base), Ordering::Equal, "{count} bytes");
            for at in 0..count {
                let mut other = base.clone();
                other[at] = other[at].wrapping_add(128);
                other[at + 1..]
                    .iter_mut()
                    .for_each(|byte| *byte = byte.wrapping_add(77));
                assert_eq!(compared(&base, &other), base.cmp(&other), "{count} bytes, byte {at}");
                assert_eq!(compared(&other, &base), other.cmp(&base), "{count} bytes, byte {at}");
            }
        }
    }
}
