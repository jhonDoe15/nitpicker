use super::super::Listing;

const EXTENSIONS: &[&str] = &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];
const SWAPPED: &[(&str, &str)] = &[(".js", ".ts"), (".jsx", ".tsx"), (".mjs", ".mts"), (".cjs", ".cts")];

fn joined(folder: &str, specifier: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in specifier.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

pub fn resolve(listing: &Listing, from: &str, specifier: &str) -> Option<String> {
    let folder = from.rsplit_once('/').map_or("", |(folder, _)| folder);
    let base = joined(folder, specifier)?;
    let swapped = SWAPPED
        .iter()
        .filter_map(|(written, real)| base.strip_suffix(written).map(|stem| format!("{stem}{real}")));
    let extended = EXTENSIONS.iter().map(|extension| format!("{base}.{extension}"));
    let indexed = EXTENSIONS.iter().map(|extension| format!("{base}/index.{extension}"));
    std::iter::once(base.clone())
        .chain(swapped)
        .chain(extended)
        .chain(indexed)
        .find(|candidate| listing.files.contains(candidate.as_str()))
}
