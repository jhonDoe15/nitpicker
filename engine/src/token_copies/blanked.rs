//! The files of the second scan with their names and values blanked, without those that cannot hold a copy.
use super::settings::{Renamed, Settings};
use crate::typescript::renamed::{blanked, copies};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Serialize)]
pub struct Unparsed {
    file: String,
    reason: String,
}

/// Leaves out the texts that share no run of `tokens` tokens. Texts with markup are compared among themselves.
fn only_sharing(texts: Vec<(String, String)>, tokens: usize) -> HashMap<String, String> {
    let (markup, plain): (Vec<_>, Vec<_>) = texts.into_iter().partition(|(file, _)| file.ends_with('x'));
    let mut kept = HashMap::new();
    for pool in [plain, markup] {
        let Some((first, _)) = pool.first() else { continue };
        let length = copies::run_length(first, tokens);
        let read: Vec<&str> = pool.iter().map(|(_, text)| text.as_str()).collect();
        let shares = copies::sharing(&read, length);
        kept.extend(
            pool.into_iter()
                .zip(shares)
                .filter_map(|(text, shares)| shares.then_some(text)),
        );
    }
    kept
}

/// The blanked texts by file, and the files that do not parse. When the scan leaves code out or folds case, a text's
/// own words do not tell what it can hold, so all of them stay.
pub fn texts(settings: &Settings, renamed: &Renamed) -> (HashMap<String, String>, Vec<Unparsed>) {
    let read: Vec<(String, Result<String, String>)> = renamed
        .files
        .par_iter()
        .map(|file| {
            let text = crate::engine::guard::file(super::PASS, file, || blanked(file, false));
            (file.clone(), text.and_then(|text| text))
        })
        .collect();
    let (mut texts, mut unparsed) = (Vec::new(), Vec::new());
    for (file, text) in read {
        match text {
            Ok(text) => texts.push((file, text)),
            Err(reason) => unparsed.push(Unparsed { file, reason }),
        }
    }
    let reads_plain_text = !settings.ignore_case && settings.ignore_pattern.is_empty();
    let texts = if reads_plain_text {
        only_sharing(texts, renamed.min_tokens)
    } else {
        texts.into_iter().collect()
    };
    (texts, unparsed)
}
