//! A source file of the run that a check of another file asks for.
use super::JavaProject;
use crate::engine::runner;
use crate::engine::source::SourceFile;
use crate::java::Java;
use std::sync::Arc;

impl JavaProject {
    /// The file parsed: the one the visit keeps, else read again. Checks read other files as UTF-8, so in a run with
    /// another encoding the kept file is not the one they ask for.
    pub fn source(&self, path: &str) -> Option<Arc<SourceFile>> {
        let kept = self.encoding.is_none().then(|| self.kept.get(path.as_ref()));
        kept.flatten()
            .or_else(|| runner::parse(&path.into(), &Java).map(Arc::new))
    }
}
