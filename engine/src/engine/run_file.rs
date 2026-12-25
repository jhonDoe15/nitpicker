//! `--run <file.json>`: a JSON object whose keys are flags without their `--`, in place of writing them on the
//! command line. `true` is a switch that is on, `false` and `null` leave the flag out, a text or number is its value
//! and a list gives the flag once per item (`"custom-rules": ["a", "b"]`).
use serde_json::Value;

pub fn expanded(args: Vec<String>) -> Result<Vec<String>, String> {
    let mut out = Vec::with_capacity(args.len());
    let mut items = args.into_iter();
    while let Some(arg) = items.next() {
        if arg != "--run" {
            out.push(arg);
            continue;
        }
        let file = items.next().ok_or("--run needs a file")?;
        let text = std::fs::read_to_string(&file).map_err(|problem| format!("cannot read {file}: {problem}"))?;
        let Value::Object(keys) =
            serde_json::from_str(&text).map_err(|problem| format!("{file} is not JSON: {problem}"))?
        else {
            return Err(format!("{file}: a run file is one JSON object"));
        };
        for (key, value) in keys {
            if key == "run" {
                return Err(format!("{file}: a run file cannot name another one"));
            }
            flags(&format!("--{key}"), &value, &mut out).map_err(|problem| format!("{file}: {key}: {problem}"))?;
        }
    }
    Ok(out)
}

fn flags(flag: &str, value: &Value, out: &mut Vec<String>) -> Result<(), String> {
    match value {
        Value::Bool(true)
            if super::settings::SETTINGS
                .iter()
                .any(|setting| setting.flag == flag && setting.value.is_some()) =>
        {
            return Err("takes a value, not true".to_string());
        }
        Value::Bool(true) => out.push(flag.to_string()),
        Value::Bool(false) | Value::Null => {}
        Value::String(text) => out.extend([flag.to_string(), text.clone()]),
        Value::Number(number) => out.extend([flag.to_string(), number.to_string()]),
        Value::Array(items) if items.is_empty() => {
            return Err("an empty list gives the flag no value; write \"\" for an empty one".to_string());
        }
        Value::Array(items) => {
            for item in items {
                match item {
                    Value::String(_) | Value::Number(_) => flags(flag, item, out)?,
                    _ => return Err("list items are texts or numbers".to_string()),
                }
            }
        }
        Value::Object(_) => return Err("a value is a text, number, true, false, null or a list".to_string()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::expanded;

    #[test]
    fn keys_become_flags_where_the_run_file_was_named() {
        let file = std::env::temp_dir().join(format!("nitpicker-run-file-{}.json", std::process::id()));
        std::fs::write(
            &file,
            r#"{"custom-rules": ["x", "y"], "lombok": true, "release": 17, "rules": "A,B", "test-only": false}"#,
        )
        .expect("write");
        let args = vec![
            "src".to_string(),
            "--run".to_string(),
            file.display().to_string(),
            "--out".to_string(),
            "r.json".to_string(),
        ];
        let found = expanded(args).expect("expanded");
        let _ = std::fs::remove_file(&file);
        let expected = [
            "src",
            "--custom-rules",
            "x",
            "--custom-rules",
            "y",
            "--lombok",
            "--release",
            "17",
            "--rules",
            "A,B",
            "--out",
            "r.json",
        ];
        assert_eq!(found, expected.map(String::from));
    }
}
