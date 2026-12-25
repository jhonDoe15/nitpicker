use std::arch::asm;

const WIDE: usize = size_of::<u128>();

#[inline(always)]
unsafe fn ends<T: Copy>(to: *mut u8, from: *const u8, count: usize) {
    unsafe {
        let last = count - size_of::<T>();
        let (head, tail) = (
            from.cast::<T>().read_unaligned(),
            from.add(last).cast::<T>().read_unaligned(),
        );
        to.cast::<T>().write_unaligned(head);
        to.add(last).cast::<T>().write_unaligned(tail);
    }
}

#[inline(always)]
unsafe fn short(to: *mut u8, from: *const u8, count: usize) {
    unsafe {
        match count {
            0 => {}
            1 => *to = *from,
            2..=3 => ends::<u16>(to, from, count),
            4..=7 => ends::<u32>(to, from, count),
            8..=16 => ends::<u64>(to, from, count),
            17..=32 => ends::<u128>(to, from, count),
            _ => ends::<[u128; 2]>(to, from, count),
        }
    }
}

#[inline(always)]
fn stay_a_loop() {
    unsafe { asm!("", options(nostack, preserves_flags)) }
}

#[inline(always)]
pub unsafe fn forward(to: *mut u8, from: *const u8, count: usize) {
    unsafe {
        if count <= 4 * WIDE {
            return short(to, from, count);
        }
        let last = count - 2 * WIDE;
        let tail = from.add(last).cast::<[u128; 2]>().read_unaligned();
        let mut at = 0;
        while at < last {
            let block = from.add(at).cast::<[u128; 2]>().read_unaligned();
            to.add(at).cast::<[u128; 2]>().write_unaligned(block);
            at += 2 * WIDE;
            stay_a_loop();
        }
        to.add(last).cast::<[u128; 2]>().write_unaligned(tail);
    }
}

#[inline(always)]
unsafe fn backward(to: *mut u8, from: *const u8, count: usize) {
    unsafe {
        let head = from.cast::<[u128; 2]>().read_unaligned();
        let mut left = count;
        while left > 2 * WIDE {
            left -= 2 * WIDE;
            let block = from.add(left).cast::<[u128; 2]>().read_unaligned();
            to.add(left).cast::<[u128; 2]>().write_unaligned(block);
            stay_a_loop();
        }
        to.cast::<[u128; 2]>().write_unaligned(head);
    }
}

#[inline(always)]
pub unsafe fn either_way(to: *mut u8, from: *const u8, count: usize) {
    unsafe {
        if count > 4 * WIDE && (to as usize).wrapping_sub(from as usize) < count {
            backward(to, from, count);
        } else {
            forward(to, from, count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{either_way, forward};

    const SIZES: std::ops::Range<usize> = 0..300;

    fn numbered(length: usize) -> Vec<u8> {
        (0..length).map(|at| (at * 31 + 7) as u8).collect()
    }

    #[test]
    fn copies_exactly_the_bytes_asked_for() {
        for count in SIZES {
            for shift in 0..5 {
                let source = numbered(count + shift);
                let mut target = vec![0xAA; count + shift + 8];
                unsafe { forward(target.as_mut_ptr().add(shift), source.as_ptr().add(shift), count) }
                assert_eq!(
                    target[shift..shift + count],
                    source[shift..],
                    "{count} bytes at {shift}"
                );
                assert!(
                    target[..shift]
                        .iter()
                        .chain(&target[shift + count..])
                        .all(|byte| *byte == 0xAA),
                    "{count} bytes at {shift}"
                );
            }
        }
    }

    #[test]
    fn moves_overlapping_bytes_both_ways() {
        for count in SIZES {
            for distance in [0, 1, 3, 8, 15, 16, 17, 31, 32, 33, 63, 64, 65, 200] {
                for (from, to) in [(0, distance), (distance, 0)] {
                    let mut bytes = numbered(count + distance);
                    let mut wanted = bytes.clone();
                    wanted.copy_within(from..from + count, to);
                    let start = bytes.as_mut_ptr();
                    unsafe { either_way(start.add(to), start.add(from), count) }
                    assert_eq!(bytes, wanted, "{count} bytes from {from} to {to}");
                }
            }
        }
    }
}
