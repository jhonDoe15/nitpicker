//! What the dropped test callback rule asks beyond the basic questions: the contextual type of a function and
//! where a declaration lives relative to the folder of the project's tsconfig.
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::server::Type;
use serde_json::json;

/// `path.relative(from, to)` for absolute paths with forward slashes.
fn relative(from: &str, to: &str) -> String {
    let from: Vec<&str> = from.split('/').filter(|part| !part.is_empty()).collect();
    let to: Vec<&str> = to.split('/').filter(|part| !part.is_empty()).collect();
    let shared = from.iter().zip(&to).take_while(|(left, right)| left == right).count();
    let mut parts = vec![".."; from.len() - shared];
    parts.extend(&to[shared..]);
    parts.join("/")
}

impl Types {
    /// `getContextualType` of the compiler's node of this kind and extent (byte offsets of the engine's tree).
    pub fn contextual_type(&mut self, kind: u32, start: u32, end: u32) -> Option<Type> {
        let Some(handle) = self.handle_at(Some(kind), start, end) else {
            self.refuse("no compiler node for an ESTree node");
            return None;
        };
        self.contextual_type_at(&handle)
    }

    /// The same for a node of any file of the program, by its handle.
    pub fn contextual_type_at(&mut self, handle: &str) -> Option<Type> {
        let found: Result<Option<Type>, String> = self.session.ask("getContextualType", json!({ "location": handle }));
        self.answered(found)
    }

    /// The file of a declaration, relative to the folder of the project's tsconfig.
    pub fn path_below_config(&self, declaration: &str) -> Option<String> {
        let (_, _, path) = parse_handle(declaration)?;
        Some(relative(&self.session.directory, path))
    }
}

#[cfg(test)]
mod tests {
    use super::relative;

    #[test]
    fn walks_up_and_down_like_node() {
        assert_eq!(relative("/a/b", "/a/b/src/x.ts"), "src/x.ts");
        assert_eq!(relative("/a/b", "/a/c/x.ts"), "../c/x.ts");
        assert_eq!(relative("/a/b", "/a/b"), "");
        assert_eq!(relative("/a/b/c", "/x.ts"), "../../../x.ts");
    }
}
