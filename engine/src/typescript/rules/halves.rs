//! Findings whose texts quote a string holding a lone surrogate half. The engine keeps such a half as the file's
//! stand-in character; the report writes it as `JSON.stringify` does, `\udXXX`, which a JSON value cannot hold.
use super::Reported;
use crate::typescript::strings::Halves;

/// The file's halves when a text of the finding holds one of them.
pub fn held(reported: &Reported, halves: Halves) -> Option<Halves> {
    let mut texts = std::iter::once(&reported.finding.message)
        .chain(reported.conditions.iter().flat_map(|(kind, value)| [kind, value]))
        .chain(reported.offered.fix.iter().map(|edit| &edit.text))
        .chain(reported.offered.suggest.iter().map(|(_, _, edit)| &edit.text));
    texts.any(|text| halves.any(text)).then_some(halves)
}

/// The report `write` makes of the findings, with every kept half written as its escape. Each text that holds one
/// is first replaced by a marker the plain report does not contain and its number, then the marker by the text.
pub fn written(findings: &[Reported], write: impl Fn(&[Reported]) -> String) -> String {
    let plain = write(findings);
    if findings.iter().all(|reported| reported.halves.is_none()) {
        return plain;
    }
    let mut marker = String::from('\u{fdd0}');
    while plain.contains(&marker) {
        marker.push('\u{fdd0}');
    }
    let mut kept = Vec::new();
    let mut mark = |text: &mut String, halves: Halves| {
        if halves.any(text) {
            let quoted = halves.quoted(text);
            kept.push(quoted[1..quoted.len() - 1].to_string());
            *text = format!("{marker}{}{marker}", kept.len() - 1);
        }
    };
    let mut marked = findings.to_vec();
    for reported in &mut marked {
        let Some(halves) = reported.halves else { continue };
        mark(&mut reported.finding.message, halves);
        for (kind, value) in &mut reported.conditions {
            mark(kind, halves);
            mark(value, halves);
        }
        for edit in reported
            .offered
            .fix
            .iter_mut()
            .chain(reported.offered.suggest.iter_mut().map(|(_, _, edit)| edit))
        {
            mark(&mut edit.text, halves);
        }
    }
    let text = write(&marked);
    let mut out = String::with_capacity(text.len());
    for (at, piece) in text.split(marker.as_str()).enumerate() {
        let index = (at % 2 == 1).then(|| piece.parse::<usize>().ok()).flatten();
        out.push_str(index.and_then(|index| kept.get(index)).map_or(piece, String::as_str));
    }
    out
}
