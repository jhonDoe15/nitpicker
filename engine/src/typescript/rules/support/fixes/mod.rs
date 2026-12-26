//! Fixes and suggestions as ESLint hands them out: each a single replacement of a range of the text ESLint reads
//! (UTF-16 units, a byte order mark dropped). A rule gives byte ranges of the file; `resolve` merges them the way
//! ESLint merges the fixes of one report, so the row the engine writes is the `fix` ESLint would print.

pub mod edits;
pub mod imports;
pub mod names;
pub mod placement;
pub mod wrapping;

use crate::typescript::lines::LineTable;

/// A replacement of the bytes `start..end` of the file by `text`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Edit {
    pub start: u32,
    pub end: u32,
    pub text: String,
}

impl Edit {
    pub fn replace(start: u32, end: u32, text: impl Into<String>) -> Edit {
        Edit {
            start,
            end,
            text: text.into(),
        }
    }

    pub fn remove(start: u32, end: u32) -> Edit {
        Edit::replace(start, end, "")
    }

    pub fn insert(at: u32, text: impl Into<String>) -> Edit {
        Edit::replace(at, at, text)
    }
}

/// A suggestion by its message id, with the values its message interpolates: `None` when the rule passes no
/// `data`, an empty list when it passes `{}`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Suggestion {
    pub message_id: String,
    pub data: Option<Vec<(String, String)>>,
    pub edits: Vec<Edit>,
}

/// What a report offers to change: the fix `--fix` applies, and the suggestions an editor offers.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Fixes {
    pub fix: Vec<Edit>,
    pub suggest: Vec<Suggestion>,
}

impl Fixes {
    pub fn fix(edits: Vec<Edit>) -> Fixes {
        Fixes {
            fix: edits,
            suggest: Vec::new(),
        }
    }

    /// One suggestion without `data`, as the plugin's `suggestible` helper offers it; nothing without an edit.
    pub fn suggestion(message_id: &str, edit: Option<Edit>) -> Fixes {
        Fixes::suggesting(message_id, edit.map(|edit| vec![edit]))
    }

    /// The same for a suggestion of several edits.
    pub fn suggesting(message_id: &str, edits: Option<Vec<Edit>>) -> Fixes {
        let suggest = edits.map(|edits| Suggestion {
            message_id: message_id.into(),
            data: None,
            edits,
        });
        Fixes {
            fix: Vec::new(),
            suggest: suggest.into_iter().collect(),
        }
    }
}

/// One edit in ESLint's units: `[start, end, text]`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Resolved {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

/// The index ESLint gives a byte offset of `text`: UTF-16 units, without a leading byte order mark.
pub fn eslint_index(text: &str, lines: &LineTable, offset: u32) -> usize {
    let mut offset = (offset as usize).min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    let units = lines.utf16_index(text, offset as u32) as usize;
    units - usize::from(text.starts_with('\u{feff}') && offset > 0)
}

/// The edits of one report merged as ESLint's `mergeFixes` does: sorted by range, the text between them copied.
/// `None` when there is nothing to change, or when two edits overlap (ESLint throws on those).
pub fn resolve(text: &str, lines: &LineTable, edits: &[Edit]) -> Option<Resolved> {
    let mut edits: Vec<&Edit> = edits.iter().collect();
    edits.sort_by_key(|edit| (edit.start, edit.end));
    let (first, last) = (edits.first()?, edits.last()?);
    let (start, end) = (first.start as usize, last.end as usize);
    let mut merged = String::new();
    let mut reached = start;
    for edit in &edits {
        let (from, to) = (edit.start as usize, edit.end as usize);
        if from < reached || to < from || to > text.len() {
            return None;
        }
        merged.push_str(text.get(reached..from)?);
        merged.push_str(&edit.text);
        reached = to;
    }
    Some(Resolved {
        start: eslint_index(text, lines, start as u32),
        end: eslint_index(text, lines, end as u32),
        text: merged,
    })
}

/// A report's fix and suggestions resolved against the file's text, ready for the row.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Offered {
    pub fix: Option<Resolved>,
    /// Each suggestion's message id, its `data` as JSON object text (empty when it has none), and its edit.
    pub suggest: Vec<(String, String, Resolved)>,
}

/// `fixes` resolved against `text`; a suggestion whose edits ESLint would refuse is dropped, as ESLint drops one
/// without a fix.
pub fn offer(text: &str, lines: &LineTable, fixes: &Fixes) -> Offered {
    let suggest = fixes
        .suggest
        .iter()
        .filter_map(|suggestion| {
            let data = suggestion.data.as_ref().map_or_else(String::new, |data| {
                let data: serde_json::Map<String, serde_json::Value> = data
                    .iter()
                    .map(|(key, value)| (key.clone(), value.as_str().into()))
                    .collect();
                serde_json::Value::Object(data).to_string()
            });
            let edit = resolve(text, lines, &suggestion.edits)?;
            Some((suggestion.message_id.clone(), data, edit))
        })
        .collect();
    Offered {
        fix: resolve(text, lines, &fixes.fix),
        suggest,
    }
}

fn edit_cell(resolved: &Resolved) -> serde_json::Value {
    serde_json::json!([resolved.start, resolved.end, resolved.text])
}

/// The fix and suggestion cells of a finding row: `[start, end, text]` and `[[messageId, [start, end, text], data]]`,
/// `null` for what the report does not offer.
pub fn cells(offered: &Offered) -> [serde_json::Value; 2] {
    let fix = offered.fix.as_ref().map_or(serde_json::Value::Null, edit_cell);
    let suggest = offered
        .suggest
        .iter()
        .map(|(id, data, edit)| {
            let data: serde_json::Value = serde_json::from_str(data).unwrap_or_default();
            serde_json::json!([id, edit_cell(edit), data])
        })
        .collect::<Vec<_>>();
    [
        fix,
        if suggest.is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::Value::Array(suggest)
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_merge_as_eslint_merges_them() {
        let text = "let a = b + c;";
        let merged = resolve(
            text,
            &LineTable::of(text),
            &[Edit::replace(12, 13, "d"), Edit::insert(4, "_")],
        )
        .expect("merged");
        assert_eq!(
            merged,
            Resolved {
                start: 4,
                end: 13,
                text: "_a = b + d".to_string()
            }
        );
        assert_eq!(
            resolve(
                text,
                &LineTable::of(text),
                &[Edit::insert(4, "x"), Edit::insert(4, "y")]
            )
            .expect("merged")
            .text,
            "xy"
        );
        assert_eq!(
            resolve(text, &LineTable::of(text), &[Edit::remove(0, 5), Edit::remove(4, 6)]),
            None
        );
        assert_eq!(resolve(text, &LineTable::of(text), &[]), None);
    }

    #[test]
    fn ranges_count_utf16_units_without_the_byte_order_mark() {
        let text = "\u{feff}const s = \"😀\"; // x";
        let comment = text.find("//").expect("comment") as u32;
        let resolved = resolve(text, &LineTable::of(text), &[Edit::remove(comment, text.len() as u32)]).expect("fix");
        assert_eq!((resolved.start, resolved.end), (16, 20));
        assert_eq!(eslint_index(text, &LineTable::of(text), 0), 0);
    }

    #[test]
    fn indexes_match_a_count_of_the_text_before_them() {
        let text = "\u{feff}a\u{e9}\u{1f600}\r\n\u{2028}\u{4e2d}z";
        let lines = LineTable::of(text);
        for offset in 0..text.len() as u32 + 3 {
            let mut at = (offset as usize).min(text.len());
            while !text.is_char_boundary(at) {
                at -= 1;
            }
            let counted = text[..at].encode_utf16().count() - usize::from(at > 0);
            assert_eq!(eslint_index(text, &lines, offset), counted, "{offset}");
        }
    }

    #[test]
    fn suggestions_carry_their_message_id_and_data() {
        let fixes = Fixes {
            fix: Vec::new(),
            suggest: vec![
                Suggestion {
                    message_id: "rename".into(),
                    data: Some(vec![("name".into(), "b".into()), ("count".into(), "2".into())]),
                    edits: vec![Edit::replace(0, 1, "b")],
                },
                Suggestion {
                    message_id: "drop".into(),
                    data: None,
                    edits: vec![Edit::remove(0, 1)],
                },
                Suggestion {
                    message_id: "plain".into(),
                    data: Some(Vec::new()),
                    edits: vec![Edit::remove(0, 1)],
                },
                Suggestion {
                    message_id: "refused".into(),
                    data: None,
                    edits: vec![Edit::remove(0, 1), Edit::remove(0, 1)],
                },
            ],
        };
        let [fix, suggest] = cells(&offer("a", &LineTable::of("a"), &fixes));
        assert_eq!(fix, serde_json::Value::Null);
        assert_eq!(
            suggest,
            serde_json::json!([["rename", [0, 1, "b"], {"count": "2", "name": "b"}], ["drop", [0, 1, ""], null], ["plain", [0, 1, ""], {}]])
        );
    }
}
