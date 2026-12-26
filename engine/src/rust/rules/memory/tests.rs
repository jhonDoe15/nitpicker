use super::UnboundedInputAllocation;
use crate::rust::rules::{lines, messages};

fn body(text: &str) -> String {
    format!("async fn f(stream: &mut S, buf: &mut B) -> Result<()> {{\n{text}\n    Ok(())\n}}\n")
}

fn found(text: &str) -> Vec<usize> {
    lines(&UnboundedInputAllocation, "src/a.rs", &body(text))
}

const NONE: [usize; 0] = [];

#[test]
fn each_source_is_read() {
    for source in [
        "stream.read_u32().await?",
        "stream.read_i64().await?",
        "stream.read_u32_le().await?",
        "stream.read_u32::<BigEndian>()?",
        "buf.get_u32()",
        "buf.get_u64_le()",
        "u32::from_be_bytes(head)",
        "i32::from_le_bytes(head[..4].try_into()?)",
        "usize::from_ne_bytes(head)",
        "u32::decode(r)?",
        "BigEndian::read_u32(&head)",
        "map_err!(u32::decode(r))?",
        "match stream.read_i32().await { Ok(n) => n, Err(e) => return Err(e) }",
    ] {
        let text = format!("    let n = {source};\n    let v = Vec::with_capacity(n as usize);");
        assert_eq!(found(&text), [3], "{source}");
    }
}

#[test]
fn each_sink_is_read() {
    for sink in [
        "Vec::with_capacity(n)",
        "Vec::<u8>::with_capacity(n)",
        "vec![0u8; n]",
        "BytesMut::with_capacity(n)",
        "String::with_capacity(n)",
        "out.resize(n, 0)",
        "out.reserve(n)",
        "out.reserve_exact(n)",
    ] {
        let text = format!("    let n = buf.get_u32() as usize;\n    let v = {sink};");
        assert_eq!(found(&text), [3], "{sink}");
    }
    assert_eq!(found("    let v = vec![0; buf.get_u32() as usize];"), [2]);
}

#[test]
fn casts_conversions_and_arithmetic_are_followed() {
    let chain = "    let len = stream.read_i32().await?;\n    let n: usize = usize::try_from(len)?;\n\
        let body = n * 4;\n    let v = vec![0u8; body];";
    assert_eq!(found(chain), [5]);
    let under = "    let len = stream.read_i32().await?;\n    let v = vec![0u8; len as usize - 4];";
    let said = messages(&UnboundedInputAllocation, &body(under));
    assert!(said[0].contains("`len as usize - 4` also underflows"), "{said:?}");
}

#[test]
fn a_bound_before_the_allocation_passes() {
    for bound in [
        "if len > MAX { return Err(TooBig); }",
        "if !(4..=MAX).contains(&len) { return Err(TooBig); }",
        "let len = len.min(MAX);",
        "let len = len.clamp(4, MAX);",
        "ensure!(len <= MAX, TooBig);",
        "assert!(len < MAX);",
        "if buf.remaining() < len as usize { return Err(Short); }",
        "check_length(len)?;",
        "match len { 0..=64 => {} _ => return Err(TooBig) }",
        "let len = Some(len).filter(|n| fits(n)).ok_or(TooBig)?;",
    ] {
        let text = format!("    let len = buf.get_u32();\n    {bound}\n    let v = vec![0u8; len as usize];");
        assert_eq!(found(&text), NONE, "{bound}");
    }
}

#[test]
fn a_test_against_zero_is_no_bound() {
    let zero = "    let len = buf.get_u32();\n    if len == 0 { return Ok(()); }\n    let v = vec![0u8; len as usize];";
    assert_eq!(found(zero), [4]);
}

#[test]
fn sizes_of_data_in_memory_narrow_reads_and_unknown_calls_pass() {
    for size in [
        "data.len()",
        "buf.get_u16() as usize",
        "buf.get_u8() as usize",
        "config.get_u32(\"size\") as usize",
        "limited(buf.get_u32())",
        "u32::MAX as usize",
    ] {
        assert_eq!(
            found(&format!("    let v = Vec::with_capacity({size});")),
            NONE,
            "{size}"
        );
    }
    assert_eq!(found("    let v = vec![buf.get_u32(), 2];\n    pool.reserve(4);"), NONE);
}

#[test]
fn a_number_passed_in_and_test_code_pass() {
    assert_eq!(
        lines(
            &UnboundedInputAllocation,
            "src/a.rs",
            "fn f(n: u32) { let v = Vec::with_capacity(n as usize); }\n"
        ),
        NONE
    );
    let tested = "#[test]\nfn t() {\n    let v = Vec::with_capacity(buf.get_u32() as usize);\n}\n";
    assert_eq!(lines(&UnboundedInputAllocation, "src/a.rs", tested), NONE);
}

#[test]
fn values_bounded_by_their_shape_pass_and_derived_or_helper_checks_bound() {
    for text in [
        "    let n = u32::from_le_bytes([h[0], h[1], h[2], 0]);",
        "    let n = u16::try_from(buf.get_u32())?;",
        "    let n = buf.get_u32() as u8;",
        "    let n: u16 = buf.get_u32().try_into()?;",
        "    let n = buf.get_u32();\n    let bytes = n * 8;\n    if bytes > MAX { return Err(TooBig); }",
        "    let n = buf.get_u32();\n    reject_oversized(n)?;",
    ] {
        assert_eq!(
            found(&format!("{text}\n    let v = Vec::with_capacity(n as usize);")),
            NONE,
            "{text}"
        );
    }
}

#[test]
fn lower_bounds_and_calls_that_only_sound_like_checks_do_not_bound() {
    for text in [
        "    let n = buf.get_u32().checked_sub(4).ok_or_else(bad)?;",
        "    let n = buf.get_u32().saturating_sub(4);",
        "    let n = buf.get_u32();\n    if 0 < n {}",
        "    let n = buf.get_u32();\n    let total = HEADER.checked_add(n);",
        "    let n = buf.get_u32();\n    let limited = r.take(n);",
    ] {
        assert_eq!(
            found(&format!("{text}\n    let v = BytesMut::zeroed(n as usize);")).len(),
            1,
            "{text}"
        );
    }
}
