//! The `--xpath-rules` files read lately, by text: requests whose files say the same parse them once, also when each
//! module of a build has a file of its own. A file is read every time, so a rewrite is never missed. Only the last few
//! texts are kept, so a process that serves a whole build does not hold the rules of every module.
use super::rules::Written;
use std::sync::PoisonError;
use std::sync::{Arc, Mutex};

const KEPT_FILES: usize = 8;

type Entry = (String, Arc<Vec<Written>>);

static READ: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

/// The rules of the file at `path`, or what is wrong with it.
pub fn read(path: &str) -> Result<Arc<Vec<Written>>, String> {
    let text = std::fs::read_to_string(path).map_err(|problem| format!("cannot read {path}: {problem}"))?;
    let mut kept = READ.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(at) = kept.iter().position(|(parsed, _)| *parsed == text) {
        let entry = kept.remove(at);
        let rules = entry.1.clone();
        kept.push(entry);
        return Ok(rules);
    }
    let rules: Arc<Vec<Written>> =
        Arc::new(serde_json::from_str(&text).map_err(|problem| format!("{path} is no rule list: {problem}"))?);
    if kept.len() >= KEPT_FILES {
        kept.remove(0);
    }
    kept.push((text, rules.clone()));
    Ok(rules)
}

#[cfg(test)]
mod tests {
    use super::read;

    fn file_with(name: &str, text: &str) -> String {
        let folder = std::env::temp_dir().join(format!("np-rule-file-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("folder");
        let path = folder.join(name);
        std::fs::write(&path, text).expect("rule file");
        path.display().to_string()
    }

    #[test]
    fn the_same_file_is_parsed_once() {
        let path = file_with("same.json", r#"[{"name":"A","xpath":"//X"}]"#);
        let (first, second) = (read(&path).expect("rules"), read(&path).expect("rules"));
        assert!(std::sync::Arc::ptr_eq(&first, &second));
    }

    #[test]
    fn two_files_with_the_same_text_are_parsed_once() {
        let text = r#"[{"name":"Twice","xpath":"//X"}]"#;
        let (first, second) = (
            read(&file_with("one.json", text)).expect("rules"),
            read(&file_with("two.json", text)).expect("rules"),
        );
        assert!(std::sync::Arc::ptr_eq(&first, &second));
    }

    #[test]
    fn a_file_rewritten_with_the_same_length_is_read_again() {
        let path = file_with("same-length.json", r#"[{"name":"A","xpath":"//X"}]"#);
        let first = read(&path).expect("rules");
        std::fs::write(&path, r#"[{"name":"B","xpath":"//X"}]"#).expect("rewrite");
        let second = read(&path).expect("rules");
        assert_eq!((first[0].name.as_str(), second[0].name.as_str()), ("A", "B"));
    }

    #[test]
    fn a_file_that_changed_is_read_again() {
        let path = file_with("changed.json", r#"[{"name":"A","xpath":"//X"}]"#);
        let first = read(&path).expect("rules");
        std::fs::write(&path, r#"[{"name":"A","xpath":"//X"},{"name":"B","xpath":"//Y"}]"#).expect("rewrite");
        let second = read(&path).expect("rules");
        assert_eq!((first.len(), second.len()), (1, 2));
    }

    #[test]
    fn a_missing_or_broken_file_says_what_is_wrong() {
        assert!(
            read("/nonexistent/rules.json")
                .err()
                .expect("missing")
                .starts_with("cannot read /nonexistent/rules.json")
        );
        let path = file_with("broken.json", "{");
        assert!(read(&path).err().expect("broken").contains("is no rule list"));
    }
}
