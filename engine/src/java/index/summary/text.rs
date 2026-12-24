use super::{Summary, files};
use std::path::PathBuf;

const LARGEST_RESOURCE: u64 = 1 << 20;

fn part(letter: char) -> bool {
    letter.is_alphanumeric() || "_$.#".contains(letter)
}

impl Summary {
    pub(super) fn string(&mut self, text: &str) {
        if !text.is_empty() && text.len() <= 200 && text.chars().all(part) {
            let id = self.names.intern(text);
            self.named.insert(id);
        }
    }

    pub(super) fn resources(&mut self, folders: &[PathBuf]) {
        for file in folders.iter().flat_map(|folder| files(folder)) {
            if std::fs::metadata(&file).is_ok_and(|found| found.len() <= LARGEST_RESOURCE)
                && let Ok(text) = std::fs::read_to_string(&file)
            {
                for word in text.split(|letter| !part(letter)) {
                    self.string(word.trim_matches('.'));
                }
            }
        }
    }
}

pub(super) fn declaring(method: &str) -> &str {
    let Some(rest) = method.strip_prefix("lambda$") else { return method };
    match rest.rsplit_once('$').map_or(rest, |(name, _)| name) {
        "new" => "<init>",
        "static" => "<clinit>",
        name => name,
    }
}

pub(super) fn class_names(text: &str) -> Vec<&str> {
    let (mut found, mut at) = (Vec::new(), 0);
    let bytes = text.as_bytes();
    while at < bytes.len() {
        if bytes[at] == b'L' || bytes[at] == b'T' {
            let end = text[at..].find([';', '<', ':']).map_or(bytes.len(), |end| at + end);
            if bytes.get(end) != Some(&b':') {
                if bytes[at] == b'L' {
                    found.push(&text[at + 1..end]);
                }
                at = end;
            }
        }
        at += 1;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_class_names_of_signatures() {
        let signature = "<L:Ljava/lang/Object;>(Ljava/util/List<+Lp/A;>;[Lp/B;TL;I)Lp/C;";
        assert_eq!(class_names(signature), ["java/lang/Object", "java/util/List", "p/A", "p/B", "p/C"]);
    }

    #[test]
    fn a_lambda_body_belongs_to_its_method() {
        assert_eq!(
            ["lambda$load$3", "lambda$new$0", "lambda$static$1", "run"].map(declaring),
            ["load", "<init>", "<clinit>", "run"]
        );
    }
}
