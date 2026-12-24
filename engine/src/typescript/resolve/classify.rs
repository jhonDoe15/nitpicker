use super::{Modules, is_declaration, is_installed, is_package_specifier};
use std::path::{Path, PathBuf};

const BUILTIN_MODULES: &str = "_http_agent _http_client _http_common _http_incoming _http_outgoing _http_server \
_stream_duplex _stream_passthrough _stream_readable _stream_transform _stream_wrap _stream_writable _tls_common \
_tls_wrap assert assert/strict async_hooks buffer child_process cluster \
console constants crypto dgram diagnostics_channel dns dns/promises domain events fs fs/promises http http2 https inspector \
inspector/promises module net os path path/posix path/win32 perf_hooks process punycode querystring readline \
readline/promises repl stream stream/consumers stream/promises stream/web string_decoder sys timers \
timers/promises tls trace_events tty url util util/types v8 vm wasi worker_threads zlib";

const SCHEME_ONLY: [&str; 4] = ["sea", "sqlite", "test", "test/reporters"];

/// What a module name stands for, as knip's `addImport` tells apart.
#[derive(Debug, Clone, PartialEq)]
pub enum Resolution {
    Builtin,
    Project(PathBuf),
    Package(PathBuf),
    Missing,
    Unsure,
}

/// `isBuiltin` of `node:module`.
pub fn is_builtin(specifier: &str) -> bool {
    let listed = |name: &str| BUILTIN_MODULES.split(' ').any(|builtin| builtin == name);
    match specifier.strip_prefix("node:") {
        Some(rest) => listed(rest) || SCHEME_ONLY.contains(&rest),
        None => listed(specifier),
    }
}

impl Modules {
    /// `specifier` written in `containing`: a project file, a file of an installed package, nothing at all, or a
    /// name this resolver does not settle the way knip's does.
    pub fn classify(&self, specifier: &str, containing: &Path) -> Resolution {
        if is_builtin(specifier) {
            return Resolution::Builtin;
        }
        if let Some(found) = self.followed(specifier, containing) {
            return Resolution::Project(found);
        }
        let Some(project) = containing.parent().and_then(|directory| self.usable(directory)) else {
            return Resolution::Unsure;
        };
        if specifier.starts_with(['-', '!']) {
            return Resolution::Unsure;
        }
        let local = specifier.starts_with('.') || Path::new(specifier).is_absolute();
        if !local && !is_package_specifier(specifier) {
            return Resolution::Unsure;
        }
        match project.resolved(specifier, containing) {
            None if local && has_sibling(specifier, containing) => Resolution::Unsure,
            None => Resolution::Missing,
            Some((file, _)) if !local && only_types(&file, specifier) => Resolution::Missing,
            Some((file, _)) if local && swapped_extension(&file, specifier) => Resolution::Unsure,
            Some((file, external)) if external || is_installed(&file) => Resolution::Package(file),
            Some((file, _)) if is_declaration(&file) && !local => Resolution::Package(file),
            Some(_) => Resolution::Unsure,
        }
    }
}

const SOURCE_EXTENSIONS: [&str; 8] = [".js", ".mjs", ".cjs", ".jsx", ".ts", ".mts", ".cts", ".tsx"];

fn only_types(file: &Path, specifier: &str) -> bool {
    let name = file.to_string_lossy().replace('\\', "/");
    name.contains("/node_modules/@types/") && !specifier.starts_with("@types/")
}

fn has_sibling(specifier: &str, containing: &Path) -> bool {
    let Some(directory) = containing.parent() else { return false };
    let base = SOURCE_EXTENSIONS.iter().find_map(|ending| specifier.strip_suffix(ending)).unwrap_or(specifier);
    SOURCE_EXTENSIONS.iter().chain([&".d.ts"]).any(|ending| directory.join(format!("{base}{ending}")).is_file())
}

fn swapped_extension(file: &Path, specifier: &str) -> bool {
    let typed = [".ts", ".mts", ".cts", ".tsx"].iter().any(|ending| specifier.ends_with(ending));
    let name = file.to_string_lossy();
    typed && [".js", ".mjs", ".cjs", ".jsx"].iter().any(|ending| name.ends_with(ending))
}
