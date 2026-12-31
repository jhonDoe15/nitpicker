//! `import module m;` of Java 25 imports every package the module exports, on demand. The engine knows the exports of
//! `java.base`; a file that imports another module is handed back, as its names cannot be resolved.

use crate::engine::source::{SourceFile, children};
use tree_sitter::Node;

/// Why such a file is handed back.
pub const UNKNOWN: &str = "imports a module the engine cannot look into";

pub const JAVA_BASE: &[&str] = &[
    "java.io",
    "java.lang",
    "java.lang.annotation",
    "java.lang.classfile",
    "java.lang.classfile.attribute",
    "java.lang.classfile.constantpool",
    "java.lang.classfile.instruction",
    "java.lang.constant",
    "java.lang.foreign",
    "java.lang.invoke",
    "java.lang.module",
    "java.lang.ref",
    "java.lang.reflect",
    "java.lang.runtime",
    "java.math",
    "java.net",
    "java.net.spi",
    "java.nio",
    "java.nio.channels",
    "java.nio.channels.spi",
    "java.nio.charset",
    "java.nio.charset.spi",
    "java.nio.file",
    "java.nio.file.attribute",
    "java.nio.file.spi",
    "java.security",
    "java.security.cert",
    "java.security.interfaces",
    "java.security.spec",
    "java.text",
    "java.text.spi",
    "java.time",
    "java.time.chrono",
    "java.time.format",
    "java.time.temporal",
    "java.time.zone",
    "java.util",
    "java.util.concurrent",
    "java.util.concurrent.atomic",
    "java.util.concurrent.locks",
    "java.util.function",
    "java.util.jar",
    "java.util.random",
    "java.util.regex",
    "java.util.spi",
    "java.util.stream",
    "java.util.zip",
    "javax.crypto",
    "javax.crypto.interfaces",
    "javax.crypto.spec",
    "javax.net",
    "javax.net.ssl",
    "javax.security.auth",
    "javax.security.auth.callback",
    "javax.security.auth.login",
    "javax.security.auth.spi",
    "javax.security.auth.x500",
    "javax.security.cert",
];

pub fn name<'f>(file: &'f SourceFile, import: Node) -> &'f str {
    children(import)
        .into_iter()
        .find(|part| matches!(part.kind(), "scoped_identifier" | "identifier"))
        .map_or("", |part| file.text_of(part))
}

/// Whether the file has an `import module`, which PMD's tree here does not carry as PMD's does.
pub fn any_import(file: &SourceFile) -> bool {
    children(file.tree.root_node())
        .into_iter()
        .any(|node| node.kind() == "module_import_declaration")
}

/// Whether the file imports a module whose packages the engine does not know.
pub fn unknown_import(file: &SourceFile) -> bool {
    children(file.tree.root_node())
        .into_iter()
        .any(|node| node.kind() == "module_import_declaration" && name(file, node) != "java.base")
}
