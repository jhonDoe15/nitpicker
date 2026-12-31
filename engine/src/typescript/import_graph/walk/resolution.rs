//! Where a module name leads: a module of the platform, a file, or nothing. A `.js` name without its file goes to the
//! TypeScript file that compiles to it.
use super::Resolution;
use super::names::is_core;
use crate::typescript::import_graph::request::Cruise;
use crate::typescript::imports::gather::walk::{extension, node_extname};
use crate::typescript::imports::resolve::{Answer, Resolver};
use std::path::{Component, Path, PathBuf};

const COMPILED: [&str; 4] = [".js", ".jsx", ".mjs", ".cjs"];
const TYPESCRIPT: [&str; 4] = [".ts", ".tsx", ".cts", ".mts"];

/// `path.relative(base, file)` for two absolute paths, written with `/`.
fn relative(base: &Path, file: &Path) -> Option<String> {
    let mut left = base.components().peekable();
    let mut right = file.components().peekable();
    while left.peek().is_some() && left.peek() == right.peek() {
        left.next();
        right.next();
    }
    let up = left.map(|_| Component::ParentDir);
    let path: PathBuf = up.chain(right).collect();
    path.to_str().map(|text| text.replace(std::path::MAIN_SEPARATOR, "/"))
}

pub struct Names<'c> {
    cruise: &'c Cruise,
    resolver: Resolver,
}

impl<'c> Names<'c> {
    pub fn new(cruise: &'c Cruise) -> Names<'c> {
        Names {
            cruise,
            resolver: Resolver::new(cruise.options.extensions.clone(), cruise.request.mapping.clone()),
        }
    }

    fn once(&self, folder: &Path, name: &str) -> Option<Resolution> {
        let options = &self.cruise.options;
        let unresolved = Resolution {
            resolved: name.to_string(),
            core_module: false,
            could_not_resolve: false,
            followable: false,
        };
        if is_core(name, &options.built_ins, &self.cruise.request.builtin_modules) {
            return Some(Resolution {
                core_module: true,
                ..unresolved
            });
        }
        match self.resolver.answer(folder, name) {
            Answer::Unknown => None,
            Answer::Missing => Some(Resolution {
                could_not_resolve: true,
                ..unresolved
            }),
            Answer::Found(file) => {
                let resolved = relative(self.cruise.base(), Path::new(&file))?;
                Some(Resolution {
                    followable: options.followable.contains(extension(&resolved)),
                    resolved,
                    ..unresolved
                })
            }
        }
    }

    /// Where `name` leads from a file in `folder`, `None` when only dependency-cruiser can tell.
    pub fn resolve(&self, folder: &Path, name: &str) -> Option<Resolution> {
        let found = self.once(folder, name)?;
        let ending = node_extname(name);
        if !found.could_not_resolve || !COMPILED.contains(&ending) {
            return Some(found);
        }
        let source = self.once(folder, &name[..name.len() - ending.len()])?;
        let is_source = TYPESCRIPT.contains(&node_extname(&source.resolved));
        Some(if is_source { source } else { found })
    }
}

#[cfg(test)]
mod tests {
    use super::relative;
    use std::path::Path;

    #[test]
    fn a_path_is_told_from_the_base() {
        let from = |file: &str| relative(Path::new("/a/b"), Path::new(file)).expect("text");
        assert_eq!(from("/a/b/c.ts"), "c.ts");
        assert_eq!(from("/a/b/c/d.ts"), "c/d.ts");
        assert_eq!(from("/a/x/c.ts"), "../x/c.ts");
        assert_eq!(from("/a/bc/d.ts"), "../bc/d.ts");
        assert_eq!(from("/a/b"), "");
    }
}
