//! What a handler or middleware argument runs: its own text, or the project files its import leads to.
use crate::typescript::ParsedFile;
use crate::typescript::resolve::Modules;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, View};
use crate::typescript::rules::writes::imports::{ImportedBinding, imported_bindings};
use regex::Regex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const FUNCTIONS: [&str; 3] = ["ArrowFunctionExpression", "FunctionExpression", "FunctionDeclaration"];
/// Middleware packages that neither parse a body nor handle errors.
const PLAIN: [&str; 8] = [
    "compression",
    "cookie-parser",
    "cors",
    "express-rate-limit",
    "express-session",
    "helmet",
    "morgan",
    "passport",
];

static READS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\breq(?:uest)?\s*\.\s*body\b|\{[^{}]*\bbody\b[^{}]*\}\s*=\s*req(?:uest)?\b").expect("pattern")
});
static PARSES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"\b(?:express|bodyParser)\s*\.\s*(?:json|urlencoded|raw|text)\s*\(|(?:^|[^.\w])(?:json|urlencoded)\s*\(",
        r#"|body-?[pP]arser|[fF]ile-?[uU]pload|multipart|multer|busboy"#,
        r#"|formidable|raw-body|\.on\(\s*['"]data['"]|\.pipe\("#
    ))
    .expect("pattern")
});
/// A body read or set by hand.
static STREAMED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"raw-body|getRawBody|co-body|busboy|formidable|multiparty|for\s+await\s*\([^)]*\breq\b",
        r#"|\breq(?:uest)?\s*\.\s*on\(\s*['"]data|\breq(?:uest)?\s*\.\s*body\s*=[^=]"#
    ))
    .expect("pattern")
});
static QUOTED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"//[^\n]*|(?s:/\*.*?\*/)|'[^'\n]*'|"[^"\n]*""#).expect("pattern"));
/// A handler for whatever goes wrong answers with a server error and picks out no kind of error.
static SERVER_ERROR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b500\b|INTERNAL_SERVER_ERROR").expect("pattern"));
static SELECTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"SyntaxError|entity\.|\binstanceof\b|\.(?:type|name|code)\s*[!=]==|EBADCSRFTOKEN",
        r"|\b40\d\b|JSON\b|[pP]ars(?:e|ing)\b"
    ))
    .expect("pattern")
});
static MOUNTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\bRouter\s*\(|\.(?:get|post|put|patch|delete|route)\s*\(\s*['\x22/`]").expect("pattern")
});
static RAISES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\bthrow\b|\bnext\s*\(\s*[^)\s]|\bcallback\s*\(\s*new\b|\bpassport\b|\bcors\s*\(\s*\{")
        .expect("pattern")
});
static CATCHES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\(\s*_?e(?:rr|rror)?\b[^()]*,[^(),]*,[^(),]*,[^(),]*\)|[eE]rror[hH]andler").expect("pattern")
});
static FAILS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:next|throw|async|await)\b").expect("pattern"));
static RELATIVE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?:\bfrom|\brequire\s*\(|\bimport\s*\()\s*['"](\.[^'"]*)['"]"#).expect("pattern"));

pub struct Sources<'v, 'f> {
    scopes: &'f Scopes<'f, 'f>,
    file: &'f ParsedFile<'f>,
    bindings: HashMap<String, ImportedBinding>,
    _view: std::marker::PhantomData<&'v ()>,
}

/// The source text of a project module and of what it imports, two levels down; `None` when it cannot be read.
fn module_text(specifier: &str, from: &Path, depth: usize) -> Option<String> {
    if !specifier.starts_with('.') {
        return None;
    }
    let file: PathBuf = Modules::shared().project_file(specifier, from)?;
    let text = crate::engine::encoding::read_typescript(&file).ok()?;
    let mut all = text
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    if depth > 0 {
        for imported in RELATIVE.captures_iter(&text) {
            all.push('\n');
            all.push_str(&module_text(&imported[1], &file, depth - 1).unwrap_or_default());
        }
    }
    Some(all)
}

impl<'v, 'f> Sources<'v, 'f> {
    pub fn new(view: &'v View, scopes: &'f Scopes<'f, 'f>, file: &'f ParsedFile<'f>) -> Self {
        let bindings = imported_bindings(view.program());
        Sources {
            scopes,
            file,
            bindings,
            _view: std::marker::PhantomData,
        }
    }

    fn slice(&self, node: Node) -> &str {
        self.file
            .text
            .get(node.start() as usize..node.end() as usize)
            .unwrap_or_default()
    }

    /// The local function or value an identifier names.
    fn declared<'n>(&self, identifier: Node<'n>) -> Option<Node<'n>>
    where
        'f: 'n,
    {
        let symbol = self.scopes.referenced(identifier)?;
        let definition = self.scopes.defs(symbol).into_iter().next()?.node;
        match definition.kind() {
            "VariableDeclarator" => definition.node("init"),
            "FunctionDeclaration" => Some(definition),
            _ => None,
        }
    }

    pub fn parameters(&self, argument: Node) -> Vec<String> {
        let function = match argument.kind() {
            "Identifier" => self.declared(argument),
            _ => Some(argument),
        };
        let Some(function) = function.filter(|function| FUNCTIONS.contains(&function.kind())) else {
            return Vec::new();
        };
        let named = function.list("params").into_iter().flatten();
        named
            .map(|at| at.name().map(|name| name.into_owned()).unwrap_or_default())
            .collect()
    }

    /// Everything the argument runs, or `None` when it cannot be seen.
    fn text_of(&self, argument: Node) -> Option<String> {
        let from = Path::new(self.file.path);
        match argument.kind() {
            "SpreadElement" => return None,
            "ArrayExpression" => {
                let elements = argument.list("elements").into_iter().flatten();
                return elements
                    .map(|element| self.text_of(element))
                    .collect::<Option<Vec<_>>>()
                    .map(|all| all.concat());
            }
            _ => {}
        }
        let mut root = argument;
        while let Some(inner) = root.node("callee").or_else(|| root.node("object")) {
            root = inner;
        }
        if root.name().is_some_and(|name| name == "require") {
            let specifier = argument.list("arguments").into_iter().flatten().next()?.text("value")?;
            return module_text(&specifier, from, 2);
        }
        let mut text = self.slice(argument).to_string();
        if FUNCTIONS.contains(&argument.kind()) {
            for (name, binding) in &self.bindings {
                if text.contains(name.as_str()) && binding.module.starts_with('.') {
                    text.push_str(&module_text(&binding.module, from, 1)?);
                }
            }
            return Some(text);
        }
        let Some(name) = root.name() else { return Some(text) };
        if let Some(binding) = self.bindings.get(name.as_ref()) {
            let module = binding.module.as_str();
            return match module {
                "express" if self.slice(argument).contains(".static(") => Some(String::new()),
                "express" | "body-parser" => Some(text),
                _ if PLAIN.contains(&module) => Some(String::new()),
                _ if module.starts_with('.') => module_text(module, from, 2),
                _ => None,
            };
        }
        let declared = self.declared(root)?;
        text.push_str(self.slice(declared));
        Some(text)
    }

    pub fn cannot_parse(&self, argument: Node) -> bool {
        self.text_of(argument).is_some_and(|text| !PARSES.is_match(&text))
    }

    pub fn cannot_catch(&self, argument: Node) -> bool {
        self.text_of(argument).is_some_and(|text| !CATCHES.is_match(&text))
    }

    /// Inline handlers that neither throw, wait nor pass an error on, such as a health check.
    pub fn cannot_fail(&self, handlers: &[Node]) -> bool {
        handlers
            .iter()
            .all(|handler| FUNCTIONS.contains(&handler.kind()) && !FAILS.is_match(self.slice(*handler)))
    }

    /// A handler that cannot be seen may parse the body itself.
    pub fn reads_unparsed_body(&self, handlers: &[Node]) -> bool {
        let Some(texts) = handlers
            .iter()
            .map(|handler| self.text_of(*handler))
            .collect::<Option<Vec<String>>>()
        else {
            return false;
        };
        let reads = texts.iter().any(|text| READS.is_match(&QUOTED.replace_all(text, "")));
        reads
            && !texts
                .iter()
                .any(|text| PARSES.is_match(text) || STREAMED.is_match(text))
    }

    pub fn passes_no_error(&self, argument: Node) -> bool {
        let written = self.slice(argument);
        self.text_of(argument)
            .is_some_and(|text| !RAISES.is_match(written) && !RAISES.is_match(&text))
    }

    pub fn reads_the_stream(&self) -> bool {
        STREAMED.is_match(self.file.text)
    }

    pub fn catches_everything(&self, handler: Node) -> bool {
        self.text_of(handler)
            .is_some_and(|text| SERVER_ERROR.is_match(&text) && !SELECTS.is_match(&text))
    }

    pub fn mounts_routes(&self, argument: Node) -> bool {
        self.text_of(argument).is_some_and(|text| MOUNTS.is_match(&text))
    }
}
