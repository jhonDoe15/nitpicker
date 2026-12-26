use super::{Summary, extension, files};
use std::path::{Path, PathBuf};

const LARGEST_RESOURCE: u64 = 1 << 20;

fn part(letter: char) -> bool {
    letter.is_alphanumeric() || "_$.#".contains(letter)
}

impl Summary {
    pub(super) fn code_string(&mut self, text: &str) {
        self.string(text);
        self.setting_names(text);
    }

    pub(super) fn string(&mut self, text: &str) {
        for word in text.split(|letter| !part(letter)) {
            let word = word.trim_matches('.');
            if !word.is_empty() && word.len() <= 200 {
                for spelled in std::iter::once(word)
                    .chain(word.split(['.', '#']))
                    .filter(|word| !word.is_empty())
                {
                    let id = self.names.intern(spelled);
                    self.named.insert(id);
                }
            }
        }
    }

    pub(super) fn resources(&mut self, folders: &[PathBuf]) {
        for folder in folders {
            for file in files(folder, &mut self.problems) {
                if std::fs::metadata(&file).is_ok_and(|found| found.len() <= LARGEST_RESOURCE)
                    && let Ok(text) = std::fs::read_to_string(&file)
                {
                    self.string(&text);
                    self.resource_settings(&file, &text);
                }
            }
        }
    }

    pub(super) fn source(&mut self, file: &Path) {
        if !matches!(extension(file), "java" | "kt" | "groovy" | "scala") {
            return;
        }
        let Ok(text) = std::fs::read(file) else {
            self.problems.push(format!("unreadable source {}", file.display()));
            return;
        };
        let text = String::from_utf8_lossy(&text);
        if file
            .file_stem()
            .is_some_and(|stem| stem == "module-info" || stem == "package-info")
        {
            self.string(&text);
        }
        let path = self.names.intern(&file.to_string_lossy());
        let letters = |letter: char| letter.is_alphanumeric() || letter == '_';
        for word in text.split(|letter| !letters(letter)) {
            if word.starts_with(char::is_uppercase) {
                let word = self.names.intern(word);
                let seen = self.mentioned.entry((word, path)).or_insert(0);
                *seen = seen.saturating_add(1);
            }
        }
    }
}

pub(in crate::java::index) fn declaring(method: &str) -> &str {
    let Some(rest) = method.strip_prefix("lambda$") else {
        return method;
    };
    match rest.rsplit_once('$').map_or(rest, |(name, _)| name) {
        "new" => "<init>",
        "static" => "<clinit>",
        name => name,
    }
}

pub(in crate::java::index) fn class_names(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let (mut found, mut open, mut last, mut at): (Vec<String>, Vec<Option<String>>, Option<String>, usize) =
        (Vec::new(), Vec::new(), None, 0);
    let end_of = |from: usize| {
        text[from..]
            .find([';', '<', '.', ':'])
            .map_or(bytes.len(), |end| from + end)
    };
    while at < bytes.len() {
        match bytes[at] {
            b'L' | b'T' if bytes.get(end_of(at)) != Some(&b':') => {
                let end = if bytes[at] == b'T' {
                    text[at..].find(';').map_or(bytes.len(), |end| at + end)
                } else {
                    end_of(at)
                };
                if bytes[at] == b'L' {
                    last = Some(text[at + 1..end].to_string());
                    found.extend(last.clone());
                }
                at = end;
                continue;
            }
            b'<' => open.push(last.take()),
            b'>' => last = open.pop().flatten(),
            b'.' => {
                if let Some(outer) = &last {
                    let end = end_of(at + 1);
                    last = Some(format!("{outer}${}", &text[at + 1..end]));
                    found.extend(last.clone());
                    at = end;
                    continue;
                }
            }
            b';' => last = None,
            _ => {}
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
        assert_eq!(
            class_names(signature),
            ["java/lang/Object", "java/util/List", "p/A", "p/B", "p/C"]
        );
        assert_eq!(class_names("Lp/O<Lp/A;>.In<TT;>;"), ["p/O", "p/A", "p/O$In"]);
    }

    #[test]
    fn a_lambda_body_belongs_to_its_method() {
        assert_eq!(
            ["lambda$load$3", "lambda$new$0", "lambda$static$1", "run"].map(declaring),
            ["load", "<init>", "<clinit>", "run"]
        );
    }
}
