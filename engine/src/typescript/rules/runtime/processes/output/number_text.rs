//! `number.toLocaleString('en-US')` of a positive finite number, as JavaScript writes it.

/// The shortest digits that read back as the number and the position of the decimal point in them. When two
/// candidates of that length are equally close to the number, JavaScript takes the one that ends in an even digit.
fn shortest_digits(number: f64) -> (Vec<u8>, i32) {
    let scientific = format!("{number:e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let mut digits: Vec<u8> = mantissa.bytes().filter(u8::is_ascii_digit).collect();
    let point = exponent.parse::<i32>().unwrap_or(0) + 1;
    let longer = format!("{number:.*e}", digits.len() + 30);
    let longer = longer.split_once('e').map_or(longer.as_str(), |(mantissa, _)| mantissa);
    let longer: Vec<u8> = longer.bytes().filter(u8::is_ascii_digit).collect();
    let tie = longer[digits.len()] == b'5' && longer[digits.len() + 1..].iter().all(|digit| *digit == b'0');
    if tie {
        let mut candidate: Vec<u8> = longer[..digits.len()].to_vec();
        if candidate[digits.len() - 1] % 2 == 1 {
            let last = candidate.len() - 1;
            candidate[last] += 1;
        }
        let text = format!("0.{}e{point}", String::from_utf8_lossy(&candidate));
        if candidate.last().is_some_and(|last| *last <= b'9') && text.parse::<f64>().is_ok_and(|read| read == number) {
            digits = candidate;
        }
    }
    (digits, point)
}

/// `number.toLocaleString('en-US')`: grouped by thousands, with at most three fraction digits, rounded half up.
pub fn locale_text(number: f64) -> String {
    let (shortest, point) = shortest_digits(number);
    let length = shortest.len() as i32;
    let (whole, fraction): (Vec<u8>, Vec<u8>) = if point <= 0 {
        (
            vec![b'0'],
            std::iter::repeat_n(b'0', point.unsigned_abs() as usize)
                .chain(shortest)
                .collect(),
        )
    } else if point >= length {
        (
            shortest
                .iter()
                .copied()
                .chain(std::iter::repeat_n(b'0', (point - length) as usize))
                .collect(),
            Vec::new(),
        )
    } else {
        (shortest[..point as usize].to_vec(), shortest[point as usize..].to_vec())
    };
    let mut digits: Vec<u8> = whole.iter().map(|digit| digit - b'0').collect();
    let mut kept: Vec<u8> = fraction.iter().take(3).map(|digit| digit - b'0').collect();
    if fraction.get(3).is_some_and(|digit| *digit >= b'5') {
        let mut carry = true;
        for digit in kept.iter_mut().rev().chain(digits.iter_mut().rev()) {
            if !carry {
                break;
            }
            *digit += 1;
            carry = *digit == 10;
            if carry {
                *digit = 0;
            }
        }
        if carry {
            digits.insert(0, 1);
        }
    }
    while kept.last() == Some(&0) {
        kept.pop();
    }
    let mut text = String::new();
    for (index, digit) in digits.iter().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(char::from(b'0' + digit));
    }
    if !kept.is_empty() {
        text.push('.');
        text.extend(kept.iter().map(|digit| char::from(b'0' + digit)));
    }
    text
}
