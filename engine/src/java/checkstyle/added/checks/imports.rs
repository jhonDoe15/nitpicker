use crate::java::checkstyle::added::module::{Message, Module, Unread, compiled};
use crate::java::checkstyle::layout::Layout;
use crate::java::checkstyle::report::Report;
use crate::java::checkstyle::tree::Id;
use fancy_regex::Regex;

pub const UNUSED: Message = Message::new("import.unused", "Unused import - {0}.");
const ILLEGAL: Message = Message::new("import.illegal", "Illegal import - {0}.");
const FROM_LANG: Message = Message::new("import.lang", "Redundant import from the java.lang package - {0}.");
const FROM_PACKAGE: Message = Message::new("import.same", "Redundant import from the same package - {0}.");
const DUPLICATE: Message = Message::new("import.duplicate", "Duplicate import to line {0} - {1}.");

const KINDS: [&str; 3] = ["IMPORT", "STATIC_IMPORT", "MODULE_IMPORT"];

/// IllegalImport: an import from a package or of a class or module that the module lists, by name or by pattern. Each
/// list holds for every kind of import.
pub struct Illegal {
    module: Module,
    names: Names,
}

enum Names {
    Written { packages: Vec<String>, whole: Vec<String> },
    Patterns(Vec<Regex>),
}

impl Names {
    fn hold(&self, path: &str) -> bool {
        match self {
            Names::Written { packages, whole } => {
                packages.iter().any(|package| path.starts_with(package.as_str()))
                    || whole.iter().any(|name| name == path)
            }
            Names::Patterns(patterns) => patterns.iter().any(|pattern| pattern.is_match(path).unwrap_or(false)),
        }
    }

    fn of(packages: Vec<&str>, whole: Vec<&str>, is_pattern: bool) -> Result<Names, Unread> {
        if !is_pattern {
            return Ok(Names::Written {
                packages: packages.iter().map(|package| format!("{package}.")).collect(),
                whole: whole.into_iter().map(str::to_string).collect(),
            });
        }
        let packages = packages.iter().map(|package| format!("{package}\\..*"));
        let written = packages.chain(whole.into_iter().map(str::to_string));
        let patterns: Result<_, _> = written.map(|pattern| whole_match(&pattern)).collect();
        patterns.map(Names::Patterns)
    }
}

fn whole_match(pattern: &str) -> Result<Regex, Unread> {
    compiled(pattern)?;
    compiled(&format!("\\A(?:{pattern})\\z"))
}

impl Illegal {
    pub fn of(module: Module) -> Result<Illegal, Unread> {
        let is_pattern = module.is_on("regexp", false);
        let listed = |property| module.list(property).unwrap_or_default();
        let packages = module.list("illegalPkgs").unwrap_or_else(|| vec!["sun"]);
        let whole = [listed("illegalClasses"), listed("illegalModules")].concat();
        Ok(Illegal {
            names: Names::of(packages, whole, is_pattern)?,
            module,
        })
    }

    pub fn find(&self, layout: &Layout, report: &mut Report) {
        let source = self.module.source("imports");
        for (id, _, path) in layout.imports().filter(|(_, _, path)| self.names.hold(path)) {
            layout.report_from(id, &source, self.module.message(ILLEGAL, &[&path]), report);
        }
    }
}

impl Layout<'_, '_> {
    /// RedundantImport: a type of `java.lang` or of the file's package, or an import the file already has.
    pub fn redundant_imports(&self, module: &Module, report: &mut Report) {
        let source = module.source("imports");
        let package = self.tree.ids().find(|id| self.tree.kind(*id) == "PACKAGE_DEF");
        let package = package.and_then(|id| self.named(id));
        let mut types: Vec<(usize, String)> = Vec::new();
        let mut members: Vec<(usize, String)> = Vec::new();
        for (id, kind, path) in self.imports() {
            let is_type = kind == "IMPORT";
            let mut tell = |message, arguments: &[&str]| {
                self.report_from(id, &source, module.message(message, arguments), report);
            };
            if is_type && is_direct_member(&path, "java.lang") {
                tell(FROM_LANG, &[&path]);
            } else if is_type && package.as_deref().is_some_and(|own| is_direct_member(&path, own)) {
                tell(FROM_PACKAGE, &[&path]);
            }
            let seen = if is_type { &mut types } else { &mut members };
            for (line, _) in seen.iter().filter(|(_, earlier)| *earlier == path) {
                tell(DUPLICATE, &[&grouped(*line), &path]);
            }
            seen.push((self.first_name_line(id) + 1, path));
        }
    }

    /// The imports in order: token, kind and the name each writes.
    fn imports(&self) -> impl Iterator<Item = (Id, &'static str, String)> {
        let before_types = self.tree.ids().take_while(|id| self.tree.kind(*id) != "OBJBLOCK");
        before_types.filter_map(|id| {
            let kind = self.tree.kind(id);
            KINDS.contains(&kind).then_some(())?;
            Some((id, kind, self.named(id)?))
        })
    }

    /// The line of the first name, which may stand below the `import`.
    fn first_name_line(&self, id: Id) -> usize {
        let is_named = |child: &Id| matches!(self.tree.kind(*child), "DOT" | "IDENT");
        let path = self.tree.children(id).iter().copied().find(is_named);
        let first = std::iter::successors(path, |at| self.tree.first(*at)).last();
        self.line_of(first.unwrap_or(id))
    }

    fn named(&self, id: Id) -> Option<String> {
        let names = self.tree.children(id).iter().copied();
        self.dotted(
            names
                .into_iter()
                .find(|child| matches!(self.tree.kind(*child), "DOT" | "IDENT"))?,
        )
    }
}

/// A number as `MessageFormat` writes it, with a comma before each group of three digits.
fn grouped(number: usize) -> String {
    match number {
        0..1000 => number.to_string(),
        _ => format!("{},{:03}", grouped(number / 1000), number % 1000),
    }
}

fn is_direct_member(path: &str, package: &str) -> bool {
    path.strip_prefix(package)
        .and_then(|rest| rest.strip_prefix('.'))
        .is_some_and(|name| !name.contains('.'))
}
