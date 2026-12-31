//! What the text of a module name says before anything is looked up: its protocol and the name dependency-cruiser goes
//! on with, and whether it is a module of the platform.
use crate::typescript::import_graph::config::options::BuiltIns;
use std::collections::HashSet;

const PROTOCOLS: [&str; 4] = ["node:", "file:", "data:", "bun:"];
/// Modules that only go by their name with the protocol.
const PROTOCOL_ONLY: [&str; 9] = [
    "node:sea",
    "node:sqlite",
    "node:test",
    "node:test/reporters",
    "bun:ffi",
    "bun:jsc",
    "bun:sqlite",
    "bun:test",
    "bun:wrap",
];
const LINE_ENDS: [char; 4] = ['\n', '\r', '\u{2028}', '\u{2029}'];

#[derive(Debug, PartialEq)]
pub struct Name {
    pub module: String,
    pub protocol: Option<String>,
    pub mime_type: Option<String>,
}

impl Name {
    pub fn of(text: &str) -> Name {
        let plain = Name {
            module: text.to_string(),
            protocol: None,
            mime_type: None,
        };
        let Some(protocol) = PROTOCOLS.into_iter().find(|protocol| text.starts_with(protocol)) else {
            return plain;
        };
        let rest = &text[protocol.len()..];
        let named = |rest: &str| !rest.is_empty() && !rest.contains(LINE_ENDS);
        let typed = rest
            .split_once(',')
            .filter(|(mime, rest)| !mime.is_empty() && named(rest));
        let (mime_type, module) = match typed {
            Some((mime, module)) => (Some(mime.to_string()), module),
            None if named(rest) => (None, rest),
            None => return plain,
        };
        let whole = format!("{protocol}{module}");
        let short = matches!(protocol, "node:" | "bun:") && !PROTOCOL_ONLY.contains(&whole.as_str());
        Name {
            module: if short { module.to_string() } else { whole },
            protocol: Some(protocol.to_string()),
            mime_type,
        }
    }
}

/// Whether the name is a module of the platform. `node` lists `builtinModules` of the Node that runs nitpicker.
pub fn is_core(name: &str, built_ins: &BuiltIns, node: &HashSet<String>) -> bool {
    if let Some(instead) = &built_ins.instead {
        return instead.iter().any(|known| known == name);
    }
    let in_node = node.contains(name)
        || name
            .strip_prefix("node:")
            .is_some_and(|bare| !bare.starts_with("node:") && node.contains(bare));
    in_node || name.starts_with("bun:") || built_ins.added.iter().any(|known| known == name)
}

#[cfg(test)]
mod tests {
    use super::{Name, is_core};
    use crate::typescript::import_graph::config::options::BuiltIns;

    fn read(text: &str) -> (String, String, String) {
        let name = Name::of(text);
        (
            name.module,
            name.protocol.unwrap_or_default(),
            name.mime_type.unwrap_or_default(),
        )
    }

    fn row(module: &str, protocol: &str, mime_type: &str) -> (String, String, String) {
        (module.to_string(), protocol.to_string(), mime_type.to_string())
    }

    #[test]
    fn a_protocol_is_read_off_the_name() {
        assert_eq!(read("node:fs"), row("fs", "node:", ""));
        assert_eq!(read("node:test"), row("node:test", "node:", ""));
        assert_eq!(
            read("data:text/javascript,x"),
            row("data:x", "data:", "text/javascript")
        );
        assert_eq!(read("file:abc"), row("file:abc", "file:", ""));
        assert_eq!(read("bun:foo"), row("foo", "bun:", ""));
        assert_eq!(read("node:"), row("node:", "", ""));
        assert_eq!(read("data:a,"), row("data:a,", "data:", ""));
        assert_eq!(read("./a"), row("./a", "", ""));
    }

    #[test]
    fn a_project_can_name_the_modules_of_its_platform() {
        let node = ["fs", "node:test"].map(str::to_string).into();
        let core = |name: &str, built_ins: &BuiltIns| is_core(name, built_ins, &node);
        let none = BuiltIns::default();
        assert!(core("fs", &none) && core("node:fs", &none) && core("node:test", &none) && core("bun:x", &none));
        assert!(!core("test", &none));
        let instead = BuiltIns {
            instead: Some(vec!["custom".to_string()]),
            added: Vec::new(),
        };
        assert!(core("custom", &instead) && !core("fs", &instead));
        let added = BuiltIns {
            instead: None,
            added: vec!["extra".to_string()],
        };
        assert!(core("extra", &added) && core("fs", &added));
    }
}
