//! Line starts as the TypeScript compiler and ESLint count them: `\n`, `\r\n`, `\r`, U+2028 and U+2029 end a line.
pub struct LineTable {
    starts: Vec<u32>,
    /// Each character of more than one byte: where it ends, and how many more bytes than UTF-16 units the text up to
    /// there has. Columns are then found by a search and not by counting the line again for each finding.
    wide: std::sync::OnceLock<Vec<(u32, u32)>>,
}

impl LineTable {
    pub fn of(text: &str) -> LineTable {
        let bytes = text.as_bytes();
        let mut starts = vec![0u32];
        for at in memchr::memchr3_iter(b'\n', b'\r', 0xE2, bytes) {
            let end = match &bytes[at..] {
                [b'\r', b'\n', ..] => continue,
                [0xE2, 0x80, 0xA8 | 0xA9, ..] => at + 3,
                [0xE2, ..] => continue,
                _ => at + 1,
            };
            starts.push(end as u32);
        }
        LineTable {
            starts,
            wide: std::sync::OnceLock::new(),
        }
    }
    /// 1-based line of a byte offset.
    pub fn line(&self, offset: u32) -> u32 {
        self.starts.partition_point(|start| *start <= offset) as u32
    }
    pub fn count(&self) -> u32 {
        self.starts.len() as u32
    }
    /// 0-based column in UTF-16 units, as ESLint and the compiler report it.
    pub fn column_utf16(&self, text: &str, offset: u32) -> u32 {
        let start = self.starts[self.line(offset) as usize - 1];
        self.utf16_index(text, offset) - self.utf16_index(text, start)
    }

    /// The UTF-16 index of a byte offset of `text`, the text the table was made of.
    pub fn utf16_index(&self, text: &str, offset: u32) -> u32 {
        assert!(
            text.is_char_boundary(offset as usize),
            "offset {offset} is not at a character"
        );
        let wide = self.wide.get_or_init(|| wide_characters(text));
        offset
            - wide
                .partition_point(|(end, _)| *end <= offset)
                .checked_sub(1)
                .map_or(0, |found| wide[found].1)
    }
}

fn wide_characters(text: &str) -> Vec<(u32, u32)> {
    let mut surplus = 0;
    let mut wide = Vec::new();
    for (at, character) in text.char_indices().filter(|(_, character)| !character.is_ascii()) {
        surplus += (character.len_utf8() - character.len_utf16()) as u32;
        wide.push(((at + character.len_utf8()) as u32, surplus));
    }
    wide
}

#[cfg(test)]
mod tests {
    use super::LineTable;

    fn counted(lines: &LineTable, text: &str, offset: usize) -> u32 {
        let start = lines.starts[lines.line(offset as u32) as usize - 1] as usize;
        text[start..offset].encode_utf16().count() as u32
    }

    #[test]
    fn columns_count_utf16_units_of_the_line() {
        let text = "a\u{e9}b\r\n\u{1f600}x\u{2028}\u{4e2d}y\u{f0000}z\n\u{e9}\u{e9}q";
        let lines = LineTable::of(text);
        for (offset, _) in text.char_indices() {
            assert_eq!(
                lines.column_utf16(text, offset as u32),
                counted(&lines, text, offset),
                "{offset}"
            );
        }
        assert_eq!(
            lines.column_utf16(text, text.len() as u32),
            counted(&lines, text, text.len())
        );
    }

    #[test]
    fn every_line_break_of_the_compiler_starts_a_line() {
        let text = "a\n\nb\r\r\nc\u{2028}\u{2029}\u{2027}d\n\r";
        assert_eq!(LineTable::of(text).starts, [0, 2, 3, 5, 7, 11, 14, 19, 20]);
    }

    #[test]
    fn columns_of_an_ascii_line_are_byte_counts() {
        let text = "x".repeat(1_000);
        let lines = LineTable::of(&text);
        assert_eq!(lines.column_utf16(&text, 999), 999);
    }
}
