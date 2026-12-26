use super::reader::modified_utf8;

#[test]
fn a_supplementary_character_stays_one_character() {
    let surrogates = [0xED, 0xA0, 0xB5, 0xED, 0xB2, 0x9C];
    assert_eq!(modified_utf8(&surrogates), "\u{1D49C}");
}

#[test]
fn the_two_byte_nul_is_a_nul() {
    assert_eq!(modified_utf8(&[b'a', 0xC0, 0x80, b'b']), "a\0b");
}

#[test]
fn a_cut_sequence_is_a_replacement_character() {
    assert_eq!(modified_utf8(&[b'a', 0xE2, 0x82]), "a\u{FFFD}\u{FFFD}");
}
