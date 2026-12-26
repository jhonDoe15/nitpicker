//! Where a file sits: its package, the crate whose module tree reaches it, and its module path in that crate. Finding
//! it compares the path with every crate of the package and may search their module trees, so a file's `Cache` keeps
//! it.
use crate::rust::crates::{Package, normal};
use std::path::Path;
use std::sync::Arc;

#[cfg(test)]
mod tests;

/// A crate of the workspace: a package and the index of one of its crates.
#[derive(Clone)]
pub(super) struct Home {
    pub package: Arc<Package>,
    pub root: usize,
}

impl Home {
    pub fn same(&self, other: &Home) -> bool {
        self.root == other.root && Arc::ptr_eq(&self.package, &other.package)
    }
}

pub(super) struct Located {
    pub package: Option<Arc<Package>>,
    /// The crate whose module tree reaches the file, and the file's module path in it.
    pub home: Option<(Home, Vec<String>)>,
}

impl Located {
    pub fn of(file: &Path, package_of: impl Fn(&Path) -> Option<Arc<Package>>) -> Located {
        let path = normal(file);
        let package = package_of(&path);
        let home = package.as_ref().and_then(|package| {
            let (root, module) = package.home_of(&path)?;
            let package = package.clone();
            Some((Home { package, root }, module))
        });
        Located { package, home }
    }
}
